//! Sistem pemeriksa: metadata (bukti kuat) dan statistik piksel (petunjuk lemah).
use image::GrayImage;

pub const NAMA: [&str; 4] = ["noise", "noise_tidak_merata", "pola_berulang", "kamera"];
pub struct Laporan { pub fitur: [f32; 4], pub temuan: Vec<String>, pub pasti: Option<bool> } // true = AI

fn berisi(b: &[u8], s: &str) -> bool { b.windows(s.len()).any(|w| w.eq_ignore_ascii_case(s.as_bytes())) }

pub fn periksa(file: &[u8], g: &GrayImage) -> Laporan {
    let mut temuan = Vec::new();
    let mut pasti = None;
    // Penanda hanya dicari di awal dan akhir file (tempat metadata), bukan di data piksel
    let kepala = &file[..file.len().min(65536)];
    let ekor = &file[file.len().saturating_sub(65536)..];
    for s in ["trainedAlgorithmicMedia", "Steps: ", "Negative prompt:", "\"class_type\"", "Midjourney", "DALL-E", "Stable Diffusion", "Adobe Firefly"] {
        if berisi(kepala, s) || berisi(ekor, s) {
            temuan.push(format!("Metadata menyebut pembuat AI: {}", s.trim_end_matches([':', ' '])));
            pasti = Some(true);
            break;
        }
    }
    let kamera = exif::Reader::new().read_from_container(&mut std::io::Cursor::new(file)).ok().is_some_and(|e| {
        [exif::Tag::Make, exif::Tag::Model, exif::Tag::ExposureTime].iter().all(|t| e.get_field(*t, exif::In::PRIMARY).is_some())
    });
    if kamera { temuan.push("Ada data kamera (bisa dipalsukan)".into()); }

    // noise = selisih piksel dengan rata-rata tetangga, diukur per blok 32x32
    let (w, h) = g.dimensions();
    let px = |x: u32, y: u32| g.get_pixel(x, y)[0] as f32;
    let mut blok = Vec::new();
    let (mut lompat8, mut lompat) = (0f32, 0f32);
    for by in 0..(h / 32).min(64) { for bx in 0..(w / 32).min(64) {
        let mut s = 0.0;
        for y in by * 32 + 1..by * 32 + 31 { for x in bx * 32 + 1..bx * 32 + 31 {
            s += (px(x, y) - (px(x - 1, y) + px(x + 1, y) + px(x, y - 1) + px(x, y + 1)) / 4.0).abs();
            let beda = (px(x, y) - px(x - 1, y)).abs();
            lompat += beda;
            if x % 8 == 0 { lompat8 += beda; }
        }}
        blok.push(s / 900.0);
    }}
    let n = blok.len().max(1) as f32;
    let mean = blok.iter().sum::<f32>() / n;
    let cv = (blok.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / n).sqrt() / (mean + 1e-3);
    let pola = if lompat > 0.0 { (lompat8 * 8.0 / lompat - 1.0).clamp(-1.0, 1.0) } else { 0.0 };
    if mean < 1.0 { temuan.push("Permukaan sangat mulus (petunjuk lemah)".into()); }
    Laporan { fitur: [(mean / 8.0).min(2.0), cv.min(3.0) / 3.0, pola, kamera as u8 as f32], temuan, pasti }
}
