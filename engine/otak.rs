//! Belajar tanpa fine-tune: bobot gabungan + memori contoh, disimpan di Neon.
use crate::{forensik, model::Model};
use image::{imageops, DynamicImage, ImageDecoder, ImageReader, RgbImage};
use postgres::Client;
use serde_json::{json, Value};

// x = [bias, logit AI, 4 fitur forensik]; awalnya hanya percaya model
const AWAL: [f32; 6] = [0.0, 1.0, 0.0, 0.0, 0.0, 0.0];
fn e<T: std::fmt::Display>(x: T) -> String { x.to_string() }

pub fn sambung() -> Result<Client, String> {
    let akar = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    let tls = rustls::ClientConfig::builder_with_provider(rustls::crypto::ring::default_provider().into())
        .with_safe_default_protocol_versions().map_err(e)?.with_root_certificates(akar).with_no_client_auth();
    let url = std::env::var("DATABASE_URL").map_err(e)?.replace("&channel_binding=require", "").replace("channel_binding=require&", "");
    let mut db = Client::connect(&url, tokio_postgres_rustls::MakeRustlsConnect::new(tls)).map_err(|x| format!("{x:?}"))?;
    db.batch_execute("CREATE TABLE IF NOT EXISTS mesin_contoh(id text PRIMARY KEY, emb real[] NOT NULL, x real[] NOT NULL, ai boolean, dibuat timestamptz NOT NULL DEFAULT now());
        CREATE TABLE IF NOT EXISTS mesin_bobot(id int PRIMARY KEY, w real[] NOT NULL);
        INSERT INTO mesin_bobot VALUES (1, '{0,1,0,0,0,0}') ON CONFLICT DO NOTHING").map_err(|x| format!("{x:?}"))?;
    Ok(db)
}

fn peluang(w: &[f32], x: &[f32]) -> f32 {
    1.0 / (1.0 + (-w.iter().zip(x).map(|(a, b)| a * b).sum::<f32>()).exp())
}

fn buka(file: &[u8]) -> Result<DynamicImage, String> {
    let mut r = ImageReader::new(std::io::Cursor::new(file)).with_guessed_format().map_err(e)?;
    let mut lim = image::Limits::default();
    lim.max_image_width = Some(8192); lim.max_image_height = Some(8192);
    r.limits(lim);
    let mut d = r.into_decoder().map_err(e)?;
    let arah = d.orientation().map_err(e)?;
    let mut img = DynamicImage::from_decoder(d).map_err(e)?;
    img.apply_orientation(arah);
    Ok(img)
}

/// Potongan 224x224 mulai (x, y); bagian di luar gambar menjadi tepi hitam
fn potong(rgb: &RgbImage, x: i64, y: i64) -> RgbImage {
    let mut k = RgbImage::new(224, 224);
    imageops::replace(&mut k, rgb, -x, -y);
    k
}

fn tengah(rgb: &RgbImage) -> RgbImage {
    potong(rgb, (rgb.width() as i64 - 224) / 2, (rgb.height() as i64 - 224) / 2)
}

/// Posisi petak yang menutupi seluruh panjang sisi
fn posisi(panjang: u32) -> Vec<i64> {
    let lebih = panjang.saturating_sub(224) as i64;
    let n = panjang.div_ceil(224).max(1) as i64;
    if n == 1 { return vec![(panjang as i64 - 224) / 2]; }
    (0..n).map(|i| lebih * i / (n - 1)).collect()
}

/// Gambar utuh sekali pandang, lalu petak-petak yang menutupi seluruh gambar.
/// Embedding memori diambil dari pandangan utuh.
fn lihat(m: &Model, img: &DynamicImage) -> (Vec<f32>, f32, usize, bool) {
    let mulai = std::time::Instant::now();
    let kecil = |sisi: u32| if img.width().max(img.height()) > sisi {
        img.resize(sisi, sisi, imageops::FilterType::Triangle).to_rgb8()
    } else {
        img.to_rgb8()
    };
    let (emb, utuh) = m.run(tengah(&kecil(224)).as_raw());
    if img.width().max(img.height()) <= 224 { return (emb, utuh, 1, true); }
    let rgb = kecil(672);
    let (cx, cy) = ((rgb.width() as i64 - 224) / 2, (rgb.height() as i64 - 224) / 2);
    let mut petak: Vec<(i64, i64)> = posisi(rgb.height()).iter().flat_map(|&y| posisi(rgb.width()).into_iter().map(move |x| (x, y))).collect();
    // dari tengah ke pinggir, supaya bagian utama selalu terperiksa kalau waktu habis
    petak.sort_by_key(|&(x, y)| (x - cx).pow(2) + (y - cy).pow(2));
    let semua = petak.len();
    let (mut total, mut n) = (0.0, 0);
    for (x, y) in petak {
        if mulai.elapsed().as_secs() >= 50 { break; }
        total += m.run(potong(&rgb, x, y).as_raw()).1;
        n += 1;
    }
    (emb, (utuh + total / n.max(1) as f32) / 2.0, n + 1, n == semua)
}

pub fn tebak(m: &Model, id: &str, file: &[u8]) -> Result<Value, String> {
    let img = buka(file)?;
    let lap = forensik::periksa(file, &img.to_luma8());
    let (emb, logit, potongan, lengkap) = lihat(m, &img);
    drop(img);
    let x = vec![1.0, logit.clamp(-8.0, 8.0), lap.fitur[0], lap.fitur[1], lap.fitur[2], lap.fitur[3]];
    let mut db = sambung()?;
    let w: Vec<f32> = db.query_one("SELECT w FROM mesin_bobot WHERE id=1", &[]).map_err(e)?.get(0);
    let mirip: Option<(f32, bool)> = db.query("SELECT emb, ai FROM mesin_contoh WHERE ai IS NOT NULL ORDER BY dibuat DESC LIMIT 3000", &[]).map_err(e)?
        .iter().map(|r| (r.get::<_, Vec<f32>>(0).iter().zip(&emb).map(|(a, b)| a * b).sum::<f32>(), r.get::<_, bool>(1)))
        .max_by(|a, b| a.0.total_cmp(&b.0));
    let p = peluang(&w, &x);
    let (ai, yakin, dari) = match (mirip, lap.pasti) {
        (Some((s, a)), _) if s >= 0.995 => (a, s.min(1.0), "memori"),
        (_, Some(a)) => (a, 0.99, "metadata"),
        _ => (p >= 0.5, p.max(1.0 - p), "gabungan"),
    };
    db.execute("INSERT INTO mesin_contoh(id,emb,x) VALUES($1,$2,$3) ON CONFLICT (id) DO NOTHING", &[&id, &emb, &x]).map_err(e)?;
    Ok(json!({ "verdict": if ai { "ai" } else { "real" }, "confidence": yakin, "dari": dari, "temuan": lap.temuan, "potongan": potongan, "lengkap": lengkap }))
}

/// Dipakai untuk jawaban benar maupun salah. Satu contoh hanya dihitung sekali per label.
pub fn belajar(id: &str, ai: bool) -> Result<Value, String> {
    let mut db = sambung()?;
    let mut t = db.transaction().map_err(e)?;
    let mut w: Vec<f32> = t.query_one("SELECT w FROM mesin_bobot WHERE id=1 FOR UPDATE", &[]).map_err(e)?.get(0);
    let r = t.query_opt("SELECT x, ai FROM mesin_contoh WHERE id=$1", &[&id]).map_err(e)?.ok_or("contoh tidak ada")?;
    let (x, lama): (Vec<f32>, Option<bool>) = (r.get(0), r.get(1));
    if lama != Some(ai) {
        let err = ai as u8 as f32 - peluang(&w, &x);
        for i in 0..6 { w[i] = (w[i] + 0.05 * (err * x[i] - 0.01 * (w[i] - AWAL[i]))).clamp(-4.0, 4.0); }
        t.execute("UPDATE mesin_bobot SET w=$1 WHERE id=1", &[&w]).map_err(e)?;
        t.execute("UPDATE mesin_contoh SET ai=$2 WHERE id=$1", &[&id, &ai]).map_err(e)?;
    }
    t.commit().map_err(e)?;
    Ok(json!({ "ok": true }))
}
