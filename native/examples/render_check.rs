#[path = "../src/engine.rs"]
mod engine;

fn main() -> engine::Result<()> {
    engine::init()?;
    for path in std::env::args_os().skip(1) {
        let doc = engine::Document::open(std::path::Path::new(&path))?;
        let ratios = doc.ratios()?;
        if let Some(source) = doc.colors().first() {
            let mut ink = engine::Ink::default();
            let base = doc.render(0, 960, 0, &ink)?.data;
            ink.width = 200;
            assert!(
                doc.render(0, 960, 0, &ink)?.data != base,
                "Width had no effect"
            );
            ink.width = 100;
            ink.replacements.insert(*source, 0x20bb82);
            let recolored = doc.render(0, 960, 0, &ink)?.data;
            assert!(recolored != base, "Replacement had no effect");
            assert!(
                doc.render(0, 960, 0, &Default::default())?.data == base,
                "Reset mismatch"
            );
            println!("Ink width, recoloring and reset passed");
        }
        for (i, ratio) in ratios.iter().enumerate() {
            let bitmap = doc.render(i, 960, 0, &Default::default())?;
            assert_eq!(
                bitmap.data.len(),
                (bitmap.width * bitmap.height * 4) as usize
            );
            assert!((bitmap.height as f32 / bitmap.width as f32 - ratio).abs() < 0.01);
            let nonblank = bitmap
                .data
                .chunks_exact(4)
                .any(|px| px != &bitmap.data[..4]);
            println!(
                "Page {}   {} x {}   content={}",
                i + 1,
                bitmap.width,
                bitmap.height,
                nonblank
            );
        }
        println!("Rendered {} pages", ratios.len());
    }
    Ok(())
}
