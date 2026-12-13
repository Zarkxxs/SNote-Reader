//! Compare renderer versions with identical release builds and the same local note.
#[path = "../src/engine.rs"]
mod engine;
use sha2::{Digest, Sha256};
use std::{path::PathBuf, time::Instant};
fn main() -> engine::Result<()> {
    let path = PathBuf::from(std::env::args_os().nth(1).ok_or("Supply an SDOCX path")?);
    engine::init()?;
    let start = Instant::now();
    let doc = engine::Document::open(&path)?;
    let pages = doc.ratios()?.len();
    let colors = doc.colors();
    let open = start.elapsed().as_secs_f64() * 1e3;

    let mut changed = engine::Ink::default();
    changed.width = 175;
    if let Some(c) = colors.first() {
        changed.replacements.insert(*c, 0x20bb82);
    }
    let mut rows = vec![];
    for (label, width, mode) in [
        ("normal", 960, 0),
        ("ink", 960, 0),
        ("zoom", 1440, 0),
        ("light", 960, 1),
        ("dark", 960, 2),
    ] {
        let ink = if label == "ink" {
            changed.clone()
        } else {
            Default::default()
        };
        for n in 0..pages {
            let t = Instant::now();
            let bmp = doc.render(n, width, mode, &ink)?;
            let ms = t.elapsed().as_secs_f64() * 1000.;
            let hash = format!("{:x}", Sha256::digest(&bmp.data));
            rows.push((label, n, ms, bmp.width, bmp.height, hash));
        }
    }
    println!(
        "{}",
        serde_json::json!({"open":open,"pages":pages,"rows":rows})
    );
    Ok(())
}
