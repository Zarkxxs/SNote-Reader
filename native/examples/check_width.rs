#[path = "../src/engine.rs"]
mod engine;
#[path = "../src/sdocx_write.rs"]
mod writer;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = std::env::args_os().collect::<Vec<_>>();
    let source = std::path::Path::new(&args[1]);
    let target = std::path::Path::new(&args[2]);
    let doc = sdocx::parse(source)?;
    let layout = sdocx::layout_document(&doc);
    let page = layout.pages.len() - 1;
    let mut lines = Vec::new();
    for (i, width) in [2., 3., 6.].into_iter().enumerate() {
        lines.push(writer::Stroke {
            page,
            width,
            rgb: 0xff0000,
            points: (0..90)
                .map(|n| [0.2 + n as f32 / 150., 0.25 + i as f32 * 0.2])
                .collect(),
        });
    }
    writer::export(source, target, &lines)?;
    let d = engine::Document::open(target).unwrap();
    let bitmap = d.render(page, 2000, 0, &Default::default()).unwrap();
    for (i, line) in lines.iter().enumerate() {
        let y = (bitmap.height as f32 * line.points[0][1]) as usize;
        let strength: f32 = (y - 30..y + 30)
            .map(|j| {
                let p = &bitmap.data[4 * (j * bitmap.width as usize + 900)..];
                (p[0] as f32 - p[1].max(p[2]) as f32).max(0.) / 255.
            })
            .sum();
        assert!(
            (strength - line.width * 2.).abs() < 0.6,
            "Unexpected width {strength}"
        );
        println!("Expected {} measured {}", line.width * 2., strength);
    }
    let output = target.with_extension("scaled.sdocx");
    std::fs::File::create_new(&output)?;
    for percent in [150, 200, 75, 100] {
        writer::commit_scaled(
            target,
            &output,
            &[],
            &Default::default(),
            &[],
            percent,
            &Default::default(),
        )?;
        let reopened = sdocx::parse(&output)?;
        let last = reopened.pages[page].strokes().last().unwrap();
        let expected =
            lines[2].width * reopened.pages[page].width as f32 / 1000. * (percent as f32 / 100.);
        assert!((last.pen_width - expected).abs() < 0.001);
        println!("{percent}% verified after reopening: {}", last.pen_width);
    }
    assert_eq!(std::fs::read(&output)?, std::fs::read(target)?);
    Ok(())
}
