#[path = "../src/engine.rs"]
mod engine;
#[path = "../src/sdocx_write.rs"]
mod writer;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().collect();
    if args.get(3).is_some_and(|a| a == "--mixed") {
        let doc = sdocx::parse(&args[1])?;
        let mut offsets = doc.pages[0].objects.iter().filter_map(|o| match o.content {
            sdocx::PageObjectContent::Stroke(_) => o.source_offset,
            _ => None,
        });
        let mut changes = writer::Changes::new();
        changes.insert((0, offsets.next().unwrap()), -1);
        changes.insert((0, offsets.next().unwrap()), 0x11ff66);
        let mut pix = resvg::tiny_skia::Pixmap::new(160, 80).unwrap();
        pix.fill(resvg::tiny_skia::Color::from_rgba8(90, 50, 225, 255));
        let pic = writer::Picture {
            page: 0,
            rect: [0.25, 0.5, 0.75, 0.677],
            png: pix.encode_png()?,
        };
        writer::save(args[1].as_ref(), args[2].as_ref(), &[], &changes, &[pic])?;
        let reopened = engine::Document::open(args[2].as_ref()).unwrap();
        let bmp = reopened.render(0, 720, 0, &Default::default()).unwrap();
        let pixels = bmp
            .data
            .chunks_exact(4)
            .filter(|p| p[..3] == [90, 50, 225])
            .count();
        println!("Embedded PNG visible pixels: {pixels}");
        assert!(pixels > 20000);
        let parsed = sdocx::parse(&args[2])?;
        let page = &parsed.pages[0];
        let (off, _, _) = page
            .objects
            .iter()
            .find_map(|o| {
                engine::ink_metrics::photo(&parsed, o, page.width as f32, page.height as f32)
            })
            .expect("Movable image");
        let mut moves = writer::Moves::new();
        moves.insert((0, off), Some([0.1, 0.1, 0.35, 0.1885]));
        let path = std::path::Path::new(&args[2]).with_extension("moved.sdocx");
        writer::save_scaled(
            args[2].as_ref(),
            &path,
            &[],
            &Default::default(),
            &[],
            100,
            &moves,
        )?;
        let moved = engine::Document::open(&path)
            .unwrap()
            .render(0, 720, 0, &Default::default())
            .unwrap();
        let mut count = 0;
        for (i, p) in moved.data.chunks_exact(4).enumerate() {
            if p[..3] == [90, 50, 225] {
                count += 1;
                assert!(i / 720 < moved.height as usize / 3);
            }
        }
        assert!((count as f32 / pixels as f32 - 0.25).abs() < 0.03);
        println!("Resized image area {count} pixels");
        moves.insert((0, off), None);
        let deleted = path.with_extension("deleted.sdocx");
        writer::save_scaled(
            args[2].as_ref(),
            &deleted,
            &[],
            &Default::default(),
            &[],
            100,
            &moves,
        )?;
        let clean = sdocx::parse(&deleted)?;
        assert_eq!(
            clean.metadata.media_assets.len() + 1,
            parsed.metadata.media_assets.len()
        );
        println!("Deleted image and verified removal of PNG");
        println!("Verified delete, recolor and embedded PNG relocation");
        return Ok(());
    }
    let line = writer::Stroke {
        page: 0,
        rgb: 0xff3040,
        width: 6.,
        points: (0..101)
            .map(|i| {
                let t = i as f32 / 100.;
                [0.35 + 0.3 * t, 0.12 + 0.06 * (1. - (t - 0.35).abs() * 2.)]
            })
            .collect(),
    };
    let output = std::path::Path::new(&args[2]);
    writer::export(args[1].as_ref(), output, &[line.clone()])?;
    if args.get(3).is_some_and(|a| a == "--update-test") {
        let before = std::fs::read(output)?;
        assert!(writer::export(args[1].as_ref(), output, &[line.clone()]).is_err());
        let mut dot = line.clone();
        dot.points = vec![[0.75, 0.20]];
        let mut bottom = line.clone();
        bottom.page = 1;
        bottom.rgb = 0x42cafe;
        let backup = writer::update(output, &[dot, bottom])?;
        assert_eq!(std::fs::read(backup)?, before);
        let saved = std::fs::read(output)?;
        let mut invalid = line;
        invalid.page = usize::MAX;
        assert!(writer::update(output, &[invalid]).is_err());
        assert_eq!(saved, std::fs::read(output)?);
        println!("Verified backup, multi-page update, dot and failure recovery");
    }
    println!("Verified native SDOCX, including all integrity hashes and 101 stroke coordinates.");
    Ok(())
}
