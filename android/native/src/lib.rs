#[path = "../../../native/src/ink_metrics.rs"]
mod ink_metrics;
use jni::{
    objects::{JClass, JString},
    sys::jbyteArray,
    JNIEnv,
};
use resvg::{tiny_skia::*, usvg};
use std::{
    cell::RefCell,
    panic::{catch_unwind, AssertUnwindSafe},
};

thread_local! {static NOTE:RefCell<Option<(sdocx::Document,sdocx::LayoutDocument)>>=RefCell::new(None);}

#[no_mangle]
pub extern "system" fn Java_local_snotes_companion_NativeReader_open(
    mut env: JNIEnv,
    _: JClass,
    path: JString,
) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        let path: String = env.get_string(&path).ok()?.into();
        let doc = sdocx::parse(std::path::Path::new(&path)).ok()?;
        let layout = ink_metrics::layout(&doc);
        let count = layout.pages.len();
        NOTE.with(|n| n.replace(Some((doc, layout))));
        Some(count as i32)
    }))
    .ok()
    .flatten()
    .unwrap_or(0)
}

#[no_mangle]
pub extern "system" fn Java_local_snotes_companion_NativeReader_draw(
    mut env: JNIEnv,
    _: JClass,
    index: i32,
    width: i32,
    mode: i32,
    weight: i32,
    edits: JString,
) -> jbyteArray {
    let text: String = match env.get_string(&edits) {
        Ok(v) => v.into(),
        Err(_) => return std::ptr::null_mut(),
    };
    let live = text == "live";
    catch_unwind(AssertUnwindSafe(|| {
        NOTE.with(|n| {
            let note = n.borrow();
            let (doc, layout) = note.as_ref()?;
            let mut opts = sdocx::RenderOptions::default();
            opts.color_mode = match mode {
                1 => sdocx::RenderColorMode::Light,
                2 => sdocx::RenderColorMode::Dark,
                _ => sdocx::RenderColorMode::Auto,
            };
            let index = index as usize;
            let edited;
            let (layout, index) = if weight == 100 && !live {
                (layout, index)
            } else {
                let mut p = layout.pages.get(index)?.clone();
                if live {
                    let(w,h)=(p.page.width as f32,p.page.height as f32);
                    p.page.objects.retain(|o|ink_metrics::photo(doc,o,w,h).is_none() && !matches!(&o.content,sdocx::PageObjectContent::Stroke(s) if o.source_offset.is_some() && !s.points.is_empty() && s.color.is_some() && !s.rendering.as_ref().is_some_and(|r|r.properties.eraser)));
                }
                let factor = weight.clamp(50, 350) as f32 / 100.;
                for stroke in p.page.strokes_mut() {
                    if stroke
                        .rendering
                        .as_ref()
                        .is_some_and(|r| r.properties.eraser)
                    {
                        continue;
                    }
                    stroke.pen_width *= factor;
                    if let Some(r) = &mut stroke.rendering {
                        let style = &mut r.style;
                        for width in [&mut style.pen_size, &mut style.fixed_width]
                            .into_iter()
                            .flatten()
                        {
                            *width *= factor;
                        }
                    }
                }
                edited = sdocx::LayoutDocument {
                    pages: vec![p],
                    stored_page_count: layout.stored_page_count,
                    omitted_trailing_blank_page: layout.omitted_trailing_blank_page,
                };
                (&edited, 0)
            };
            let page = sdocx::render_layout_page_svg(doc, layout, index, &opts)?;
            let mut opts = usvg::Options::default();
            opts.image_href_resolver.resolve_string = Box::new(|_, _| None);
            thread_local! {static FONTS:std::sync::Arc<usvg::fontdb::Database>={
            let mut db=usvg::fontdb::Database::new();
            db.load_fonts_dir("/system/fonts");
            db.set_sans_serif_family("Roboto");
            std::sync::Arc::new(db)
            };}
            opts.fontdb = FONTS.with(Clone::clone);
            opts.font_family = "Roboto".into();
            let tree = usvg::Tree::from_str(&page.svg, &opts).ok()?;
            let size = tree.size();
            let w = width.clamp(320, 2048) as u32;
            let h = (w as f32 * size.height() / size.width()).round() as u32;
            if h > 8192 || w * h > 8000000 {
                return None;
            }
            let mut pix = Pixmap::new(w, h)?;
            resvg::render(
                &tree,
                Transform::from_scale(w as f32 / size.width(), h as f32 / size.height()),
                &mut pix.as_mut(),
            );
            Some(env.byte_array_from_slice(pix.data()).ok()?.into_raw())
        })
    }))
    .ok()
    .flatten()
    .unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_local_snotes_companion_NativeReader_ratio(
    _: JNIEnv,
    _: JClass,
    i: i32,
) -> f32 {
    NOTE.with(|n| {
        n.borrow()
            .as_ref()
            .and_then(|(_, layout)| layout.pages.get(i as usize))
            .map(|p| p.page.height as f32 / p.page.width as f32)
            .unwrap_or(1.4)
    })
}

#[path = "../../../native/src/sdocx_write.rs"]
mod writer;

#[no_mangle]
pub extern "system" fn Java_local_snotes_companion_NativeReader_writeDocument(
    mut env: JNIEnv,
    _: JClass,
    source: JString,
    target: JString,
    strokes: JString,
) -> jni::sys::jstring {
    let result = catch_unwind(AssertUnwindSafe(
        || -> Result<(), Box<dyn std::error::Error>> {
            let from: String = env.get_string(&source)?.into();
            let to: String = env.get_string(&target)?.into();
            let data: String = env.get_string(&strokes)?.into();
            use base64::Engine;
            #[derive(serde::Deserialize)]
            struct Photo {
                page: usize,
                rect: [f32; 4],
                png: String,
            }
            #[derive(serde::Deserialize)]
            struct Edits {
                percent: i32,
                lines: Vec<writer::Stroke>,
                changes: Vec<(usize, usize, i32)>,
                images: Vec<Photo>,
                moves: Vec<(usize, usize, Option<[f32; 4]>)>,
            }
            let mut edits: Edits = serde_json::from_str(&data)?;
            if !(50..=250).contains(&edits.percent) {
                return Err("Invalid width".into());
            }
            for line in &mut edits.lines {
                line.width *= edits.percent as f32 / 100.;
            }
            let changes = edits
                .changes
                .into_iter()
                .map(|(p, o, c)| ((p, o), c))
                .collect();
            let mut pictures = Vec::new();
            for p in edits.images {
                pictures.push(writer::Picture {
                    page: p.page,
                    rect: p.rect,
                    png: base64::engine::general_purpose::STANDARD.decode(p.png)?,
                });
            }
            if from == to {
                writer::replace(from.as_ref(), &edits.lines, &changes, &pictures)?;
            } else {
                writer::commit_scaled(
                    from.as_ref(),
                    to.as_ref(),
                    &edits.lines,
                    &changes,
                    &pictures,
                    edits.percent,
                    &edits
                        .moves
                        .into_iter()
                        .map(|(page, offset, rect)| ((page, offset), rect))
                        .collect(),
                )?;
            }
            Ok(())
        },
    ));
    let message = match result {
        Ok(Ok(())) => String::new(),
        Ok(Err(e)) => e.to_string(),
        Err(_) => "Could not write SDOCX".to_string(),
    };
    env.new_string(message)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_local_snotes_companion_NativeReader_geometry(
    env: JNIEnv,
    _: JClass,
    index: i32,
) -> jbyteArray {
    NOTE.with(|n| {
        let note = n.borrow();
        let Some(page) = note.as_ref().and_then(|(_, l)| l.pages.get(index as usize)) else {
            return std::ptr::null_mut();
        };
        let w = page.page.width as f32;
        let h = page.page.height as f32;
        let mut data = Vec::new();
        for o in &page.page.objects {
            if let Some((offset, rect, png)) =
                ink_metrics::photo(&note.as_ref().unwrap().0, o, w, h)
            {
                data.extend((-1i32).to_le_bytes());
                data.extend((offset as u32).to_le_bytes());
                for v in rect {
                    data.extend(v.to_le_bytes());
                }
                data.extend((png.len() as u32).to_le_bytes());
                data.extend(png);
                continue;
            }
            let sdocx::PageObjectContent::Stroke(s) = &o.content else {
                continue;
            };
            let (Some(off), Some(c)) = (o.source_offset, &s.color) else {
                continue;
            };
            if s.points.is_empty() || s.rendering.as_ref().is_some_and(|r| r.properties.eraser) {
                continue;
            }
            data.extend((off as u32).to_le_bytes());
            data.extend([
                c.b,
                c.g,
                c.r,
                s.rendering
                    .as_ref()
                    .and_then(|r| r.style.color_argb)
                    .map(|v| (v >> 24) as u8)
                    .unwrap_or(255),
            ]);
            data.extend((ink_metrics::width(s) * 1000. / w).to_le_bytes());
            data.extend((s.points.len() as u32).to_le_bytes());
            for p in &s.points {
                data.extend((p.x as f32 / w).to_le_bytes());
                data.extend((p.y as f32 / h).to_le_bytes());
            }
        }
        env.byte_array_from_slice(&data)
            .map(|v| v.into_raw())
            .unwrap_or(std::ptr::null_mut())
    })
}
