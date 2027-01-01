// Menyatukan potongan model (batas GitHub 100 MB per file)
fn main() {
    let mut data = Vec::new();
    for p in ["model/ouwds-q4.owd.part00", "model/ouwds-q4.owd.part01"] {
        println!("cargo:rerun-if-changed={p}");
        data.extend(std::fs::read(p).expect(p));
    }
    std::fs::write(format!("{}/model.owd", std::env::var("OUT_DIR").unwrap()), data).unwrap();
}
