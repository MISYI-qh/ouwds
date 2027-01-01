//! Pembaca .owd dan inference ViT-L/16.
use matrixmultiply::sgemm;
use std::collections::HashMap;

struct Tensor { q4: bool, shape: Vec<usize>, pos: usize, size: usize }
pub struct Model { t: HashMap<String, Tensor>, data: &'static [u8], heads: usize, depth: usize }

/// c = a[m,k] * b[k,n]; strides (baris, kolom) untuk a dan b
fn mm(m: usize, k: usize, n: usize, a: &[f32], sa: (isize, isize), b: &[f32], sb: (isize, isize)) -> Vec<f32> {
    assert!(a.len() >= m * k && b.len() >= k * n);
    let mut c = vec![0f32; m * n];
    // aman: ukuran sudah diperiksa dan stride menunjuk di dalam slice
    unsafe { sgemm(m, k, n, 1.0, a.as_ptr(), sa.0, sa.1, b.as_ptr(), sb.0, sb.1, 0.0, c.as_mut_ptr(), n as isize, 1) }
    c
}

impl Model {
    pub fn load(file: &'static [u8]) -> Result<Self, String> {
        if file.len() < 8 || &file[..4] != b"OWD1" { return Err("bukan file .owd".into()); }
        let n = u32::from_le_bytes(file[4..8].try_into().unwrap()) as usize;
        let h: serde_json::Value = serde_json::from_slice(file.get(8..8 + n).ok_or("header rusak")?).map_err(|e| e.to_string())?;
        let data = &file[8 + n..];
        let mut t = HashMap::new();
        for (name, v) in h["tensors"].as_object().ok_or("header rusak")? {
            let shape: Vec<usize> = v[1].as_array().ok_or("shape")?.iter().map(|x| x.as_u64().unwrap_or(0) as usize).collect();
            let x = Tensor { q4: v[0] == "q4", shape, pos: v[2].as_u64().ok_or("pos")? as usize, size: v[3].as_u64().ok_or("size")? as usize };
            if x.pos + x.size > data.len() { return Err(format!("tensor {name} terpotong")); }
            t.insert(name.clone(), x);
        }
        let depth = t.keys().filter(|k| k.ends_with(".attn.qkv.weight")).count();
        Ok(Model { t, data, heads: h["heads"].as_u64().unwrap_or(16) as usize, depth })
    }

    fn w(&self, name: &str) -> Vec<f32> {
        let x = &self.t[name];
        let raw = &self.data[x.pos..x.pos + x.size];
        let mut out = Vec::with_capacity(x.shape.iter().product());
        if x.q4 {
            for b in raw.chunks_exact(18) {
                let d = half::f16::from_le_bytes([b[0], b[1]]).to_f32();
                out.extend(b[2..].iter().map(|q| ((q & 15) as f32 - 8.0) * d));
                out.extend(b[2..].iter().map(|q| ((q >> 4) as f32 - 8.0) * d));
            }
        } else {
            out.extend(raw.chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())));
        }
        out
    }

    fn lin(&self, x: &[f32], rows: usize, name: &str) -> Vec<f32> {
        let key = format!("{name}.weight");
        let (out, inp) = (self.t[&key].shape[0], self.t[&key].shape[1]);
        let w = self.w(&key);
        // x * W^T
        let mut y = mm(rows, inp, out, x, (inp as isize, 1), &w, (1, inp as isize));
        let b = self.w(&format!("{name}.bias"));
        y.chunks_mut(out).for_each(|r| r.iter_mut().zip(&b).for_each(|(a, b)| *a += b));
        y
    }

    fn ln(&self, x: &[f32], name: &str) -> Vec<f32> {
        let (w, b) = (self.w(&format!("{name}.weight")), self.w(&format!("{name}.bias")));
        let d = w.len();
        let mut y = x.to_vec();
        for r in y.chunks_mut(d) {
            let mean = r.iter().sum::<f32>() / d as f32;
            let var = r.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / d as f32;
            let s = 1.0 / (var + 1e-6).sqrt();
            for i in 0..d { r[i] = (r[i] - mean) * s * w[i] + b[i]; }
        }
        y
    }

    /// `rgb`: potongan 224x224x3. Hasil: (embedding ternormalisasi, logit AI - logit asli)
    pub fn run(&self, rgb: &[u8]) -> (Vec<f32>, f32) {
        assert_eq!(rgb.len(), 224 * 224 * 3);
        let k = self.w("patch_embed.proj.weight");
        let d = self.t["patch_embed.proj.weight"].shape[0];
        let mut p = vec![0f32; 196 * 768];
        for i in 0..196 {
            let (py, px) = (i / 14, i % 14);
            for c in 0..3 { for h in 0..16 { for w in 0..16 {
                p[i * 768 + c * 256 + h * 16 + w] = rgb[((py * 16 + h) * 224 + px * 16 + w) * 3 + c] as f32 / 127.5 - 1.0;
            }}}
        }
        let mut emb = mm(196, 768, d, &p, (768, 1), &k, (1, 768));
        let bias = self.w("patch_embed.proj.bias");
        emb.chunks_mut(d).for_each(|r| r.iter_mut().zip(&bias).for_each(|(a, b)| *a += b));
        let mut x = self.w("cls_token");
        x.extend(emb);
        x.iter_mut().zip(self.w("pos_embed")).for_each(|(a, b)| *a += b);
        let (n, h, hd) = (197, self.heads, d / self.heads);
        for i in 0..self.depth {
            let b = format!("blocks.{i}");
            let qkv = self.lin(&self.ln(&x, &format!("{b}.norm1")), n, &format!("{b}.attn.qkv"));
            let mut ctx = vec![0f32; n * d];
            for head in 0..h {
                let part = |which: usize| -> Vec<f32> {
                    (0..n).flat_map(|t| { let s = t * 3 * d + which * d + head * hd; qkv[s..s + hd].iter().copied() }).collect()
                };
                let (q, key, v) = (part(0), part(1), part(2));
                let mut a = mm(n, hd, n, &q, (hd as isize, 1), &key, (1, hd as isize));
                let scale = 1.0 / (hd as f32).sqrt();
                for r in a.chunks_mut(n) {
                    let max = r.iter().fold(f32::MIN, |m, v| m.max(v * scale));
                    r.iter_mut().for_each(|v| *v = (*v * scale - max).exp());
                    let s: f32 = r.iter().sum();
                    r.iter_mut().for_each(|v| *v /= s);
                }
                let o = mm(n, n, hd, &a, (n as isize, 1), &v, (hd as isize, 1));
                for t in 0..n { ctx[t * d + head * hd..t * d + (head + 1) * hd].copy_from_slice(&o[t * hd..(t + 1) * hd]); }
            }
            let att = self.lin(&ctx, n, &format!("{b}.attn.proj"));
            x.iter_mut().zip(att).for_each(|(a, b)| *a += b);
            let mut m = self.lin(&self.ln(&x, &format!("{b}.norm2")), n, &format!("{b}.mlp.fc1"));
            let c = (2.0f32 / std::f32::consts::PI).sqrt();
            m.iter_mut().for_each(|v| *v = 0.5 * *v * (1.0 + (c * (*v + 0.044715 * *v * *v * *v)).tanh()));
            let m = self.lin(&m, n, &format!("{b}.mlp.fc2"));
            x.iter_mut().zip(m).for_each(|(a, b)| *a += b);
        }
        let mut f = self.ln(&x[..d], "norm");
        let z = self.lin(&f, 1, "head");
        let norm = f.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-9);
        f.iter_mut().for_each(|v| *v /= norm);
        (f, z[1] - z[0])
    }
}
