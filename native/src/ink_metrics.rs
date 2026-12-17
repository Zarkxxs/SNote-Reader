// Our writer emits constant-pressure, fixed-size strokes. The SVG fallback
// divides pen size by 2.5 and applies pressure a second time. Correct only
// the display layout, leaving the parsed document and saved records untouched.
fn authored(s: &sdocx::Stroke) -> bool {
    s.rendering.as_ref().is_some_and(|r| {
        r.style.initial_tolerance == Some(0.33)
            && r.style.fixed_width == r.style.pen_size
            && r.style.pen_size.is_some()
    }) && !s.pressures.is_empty()
        && s.pressures.iter().all(|&p| (p - 0.65).abs() < 0.00001)
}
pub fn layout(doc: &sdocx::Document) -> sdocx::LayoutDocument {
    let mut layout = sdocx::layout_document(doc);
    for page in &mut layout.pages {
        for s in page.page.strokes_mut() {
            if authored(s) {
                s.pen_width *= 2.5;
                s.pressures.fill(1.);
            }
        }
    }
    layout
}
pub fn width(s: &sdocx::Stroke) -> f32 {
    let paint = sdocx::stroke_paint(s, false);
    paint
        .segment_widths
        .as_ref()
        .filter(|v| !v.is_empty())
        .map(|v| v.iter().sum::<f64>() / v.len() as f64)
        .unwrap_or(paint.width) as f32
}

// Only our own unrotated rectangular PNG fills have a known editable record.
pub fn photo<'a>(
    doc: &'a sdocx::Document,
    o: &sdocx::PageObject,
    w: f32,
    h: f32,
) -> Option<(usize, [f32; 4], &'a [u8])> {
    let sdocx::PageObjectContent::Element(sdocx::PageElement::PlacedImage(pic)) = &o.content else {
        return None;
    };
    let asset = doc.metadata.media_assets.get(pic.media_index?)?;
    let (_, suffix) = asset.name.rsplit_once("@ink_")?;
    if !suffix.strip_suffix(".png")?.parse::<u64>().is_ok()
        || pic.rotation_degrees.unwrap_or(0.) != 0.
        || !asset.data.starts_with(b"\x89PNG")
    {
        return None;
    }
    let b = &pic.bbox;
    let rect = [
        b.x_min as f32 / w,
        b.y_min as f32 / h,
        b.x_max as f32 / w,
        b.y_max as f32 / h,
    ];
    if rect.iter().any(|v| !(0.0..=1.).contains(v)) || rect[0] >= rect[2] || rect[1] >= rect[3] {
        return None;
    }
    Some((o.source_offset?, rect, &asset.data))
}
