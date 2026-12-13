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
        let layout = sdocx::layout_document(&doc);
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
    env: JNIEnv,
    _: JClass,
    index: i32,
    width: i32,
    mode: i32,
    weight: i32,
) -> jbyteArray {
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
            let (layout, index) = if weight == 100 {
                (layout, index)
            } else {
                let mut p = layout.pages.get(index)?.clone();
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
