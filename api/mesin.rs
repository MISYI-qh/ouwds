//! Mesin hybrid ouwds: model AI + pemeriksa forensik + belajar dari umpan balik (disimpan di Neon).
#[path = "../engine/forensik.rs"] mod forensik;
#[path = "../engine/model.rs"] mod model;
#[path = "../engine/otak.rs"] mod otak;
use http_body_util::BodyExt;
use std::sync::OnceLock;
use vercel_runtime::{run, service_fn, Error, Request, Response, ResponseBody};

static FILE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/model.owd"));

fn mesin() -> Result<&'static model::Model, String> {
    static M: OnceLock<Result<model::Model, String>> = OnceLock::new();
    M.get_or_init(|| model::Model::load(FILE)).as_ref().map_err(Clone::clone)
}

fn jawab(kode: u16, v: serde_json::Value) -> Result<Response<ResponseBody>, Error> {
    Ok(Response::builder().status(kode).header("content-type", "application/json").header("cache-control", "no-store").body(ResponseBody::from(v.to_string()))?)
}

async fn handler(req: Request) -> Result<Response<ResponseBody>, Error> {
    // GET: cek kesehatan (model + database), hasilnya disimpan per instance
    if req.method() == "GET" {
        let hasil = tokio::task::spawn_blocking(|| {
            static H: OnceLock<serde_json::Value> = OnceLock::new();
            if let Some(v) = H.get() { return Ok(v.clone()); }
            let t = std::time::Instant::now();
            let logit = mesin()?.run(&vec![127u8; 224 * 224 * 3]).1;
            otak::sambung()?;
            Ok::<_, String>(H.get_or_init(|| serde_json::json!({ "ok": true, "ms": t.elapsed().as_millis() as u64, "logit": logit })).clone())
        }).await?;
        return match hasil { Ok(v) => jawab(200, v), Err(e) => { eprintln!("{e}"); jawab(500, serde_json::json!({ "ok": false })) } };
    }
    let ambil = |n: &str| req.headers().get(n).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    let (kunci, id, aksi) = (ambil("x-key"), ambil("x-id"), ambil("x-aksi"));
    let rahasia = std::env::var("OUWDS_KEY").unwrap_or_default();
    if rahasia.is_empty() || kunci != rahasia { return jawab(401, serde_json::json!({ "error": "kunci salah" })); }
    if id.is_empty() || id.len() > 64 { return jawab(400, serde_json::json!({ "error": "id" })); }
    let body = req.into_body().collect().await?.to_bytes();
    let hasil = tokio::task::spawn_blocking(move || match aksi.as_str() {
        "tebak" => otak::tebak(mesin()?, &id, &body),
        "belajar" => match body.as_ref() {
            b"ai" => otak::belajar(&id, true),
            b"real" => otak::belajar(&id, false),
            _ => Err("label".into()),
        },
        _ => Err("aksi".into()),
    }).await?;
    match hasil { Ok(v) => jawab(200, v), Err(e) => { eprintln!("{e}"); jawab(400, serde_json::json!({ "error": "gagal" })) } }
}

#[tokio::main]
async fn main() -> Result<(), Error> {
    run(service_fn(handler)).await
}
