#[path = "ink_metrics.rs"]
pub mod ink_metrics;
use resvg::{tiny_skia, usvg};
use std::io::Cursor;
use std::path::Path;
#[cfg(target_os = "linux")]
#[path = "linux_pdf.rs"]
mod linux_pdf;
#[cfg(target_os = "linux")]
use linux_pdf::PdfDocument;
#[cfg(windows)]
use windows::{
    Data::Pdf::{PdfDocument, PdfPageRenderOptions},
    Storage::{
        StorageFile,
        Streams::{DataReader, InMemoryRandomAccessStream},
    },
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize},
    core::HSTRING,
};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}
pub enum Document {
    Note(Box<sdocx::Document>, sdocx::LayoutDocument),
    Pdf(PdfDocument),
}
pub fn init() -> Result<()> {
    #[cfg(windows)]
    unsafe {
        RoInitialize(RO_INIT_MULTITHREADED)?;
    }
    Ok(())
}

#[derive(Clone, PartialEq)]
pub struct Ink {
    pub width: i32,
    pub editing: bool,
    pub replacements: std::collections::BTreeMap<i32, i32>,
}
impl Default for Ink {
    fn default() -> Self {
        Self {
            width: 100,
            editing: false,
            replacements: Default::default(),
        }
    }
}
fn rgb(c: &sdocx::Color) -> i32 {
    i32::from_be_bytes([0, c.r, c.g, c.b])
}
impl Document {
    pub fn colors(&self) -> Vec<i32> {
        let mut counts = std::collections::BTreeMap::new();
        if let Self::Note(_, layout) = self {
            for stroke in layout.pages.iter().flat_map(|p| p.page.strokes()) {
                if stroke
                    .rendering
                    .as_ref()
                    .is_some_and(|r| r.properties.eraser)
                {
                    continue;
                }
                if let Some(c) = &stroke.color {
                    *counts.entry(rgb(c)).or_insert(0usize) += 1;
                }
            }
        }
        let mut colors: Vec<_> = counts.keys().copied().collect();
        colors.sort_by_key(|c| std::cmp::Reverse(counts[c]));
        colors
    }

    pub fn open(path: &Path) -> Result<Self> {
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        match ext.as_str() {
            "sdocx" => {
                let doc = sdocx::parse(path)?;
                let layout = ink_metrics::layout(&doc);
                Ok(Self::Note(Box::new(doc), layout))
            }
            #[cfg(target_os = "linux")]
            "pdf" => Ok(Self::Pdf(PdfDocument::open(path)?)),
            #[cfg(windows)]
            "pdf" => {
                let absolute = std::path::absolute(path)?;
                let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(absolute.as_os_str()))?
                    .get()?;
                Ok(Self::Pdf(PdfDocument::LoadFromFileAsync(&file)?.get()?))
            }
            _ => Err("Choose a Samsung Notes export (.sdocx) or PDF.".into()),
        }
    }
    pub fn ratios(&self) -> Result<Vec<f32>> {
        let mut ratios = Vec::new();
        match self {
            Self::Note(_, layout) => {
                for p in &layout.pages {
                    ratios.push(p.page.height as f32 / p.page.width as f32);
                }
            }
            #[cfg(target_os = "linux")]
            Self::Pdf(pdf) => ratios.extend_from_slice(&pdf.ratios),
            #[cfg(windows)]
            Self::Pdf(pdf) => {
                for i in 0..pdf.PageCount()? {
                    let page = pdf.GetPage(i)?;
                    let size = page.Size()?;
                    ratios.push(size.Height / size.Width);
                    page.Close()?;
                }
            }
        }
        if ratios.is_empty() || ratios.iter().any(|x| !x.is_finite() || *x <= 0.0) {
            return Err("No readable pages in this file.".into());
        }
        Ok(ratios)
    }
    pub fn render(&self, index: usize, width: u32, mode: u8, ink: &Ink) -> Result<Bitmap> {
        match self {
            Self::Note(doc, layout) => {
                let mut opts = sdocx::RenderOptions::default();
                opts.color_mode = match mode {
                    1 => sdocx::RenderColorMode::Light,
                    2 => sdocx::RenderColorMode::Dark,
                    _ => sdocx::RenderColorMode::Auto,
                };
                let edited;
                let (layout, index) =
                    if ink.width == 100 && ink.replacements.is_empty() && !ink.editing {
                        (layout, index)
                    } else {
                        let mut p = layout.pages.get(index).ok_or("Page not found")?.clone();
                        if ink.editing {
                            let (w, h) = (p.page.width as f32, p.page.height as f32);
                            p.page.objects.retain(|o| {
                                !editable(o) && ink_metrics::photo(doc, o, w, h).is_none()
                            });
                        }
                        let factor = ink.width as f32 / 100.;
                        for stroke in p.page.strokes_mut() {
                            if stroke
                                .rendering
                                .as_ref()
                                .is_some_and(|r| r.properties.eraser)
                            {
                                continue;
                            }
                            stroke.pen_width *= factor;
                            let target = stroke
                                .color
                                .as_ref()
                                .and_then(|c| ink.replacements.get(&rgb(c)))
                                .copied();
                            if let (Some(c), Some(v)) = (&mut stroke.color, target) {
                                let [_, r, g, b] = v.to_be_bytes();
                                c.r = r;
                                c.g = g;
                                c.b = b;
                            }
                            if let Some(r) = &mut stroke.rendering {
                                let style = &mut r.style;
                                for size in [&mut style.pen_size, &mut style.fixed_width]
                                    .into_iter()
                                    .flatten()
                                {
                                    *size *= factor;
                                }
                                if let (Some(argb), Some(v)) = (&mut style.color_argb, target) {
                                    *argb = (*argb & 0xff000000) | v as u32;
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
                let page = sdocx::render_layout_page_svg(doc, layout, index, &opts)
                    .ok_or("Page not found")?;
                let mut options = usvg::Options::default();
                // Only embedded images may be resolved from a note.
                options.image_href_resolver.resolve_string = Box::new(|_, _| None);
                let tree = usvg::Tree::from_str(&page.svg, &options)?;
                let size = tree.size();
                let (w, h) = dimensions(width, size.height() / size.width())?;
                let mut pix = tiny_skia::Pixmap::new(w, h).ok_or("Invalid image dimensions")?;
                let scale = tiny_skia::Transform::from_scale(
                    w as f32 / size.width(),
                    h as f32 / size.height(),
                );
                resvg::render(&tree, scale, &mut pix.as_mut());
                Ok(Bitmap {
                    width: w,
                    height: h,
                    data: pix.take(),
                })
            }
            #[cfg(target_os = "linux")]
            Self::Pdf(doc) => doc.render(index, width),
            #[cfg(windows)]
            Self::Pdf(doc) => {
                let page = doc.GetPage(index as u32)?;
                let size = page.Size()?;
                let (w, h) = dimensions(width, size.Height / size.Width)?;
                let opts = PdfPageRenderOptions::new()?;
                opts.SetDestinationWidth(w)?;
                opts.SetDestinationHeight(h)?;
                let stream = InMemoryRandomAccessStream::new()?;
                page.RenderWithOptionsToStreamAsync(&stream, &opts)?.get()?;
                page.Close()?;
                let len = u32::try_from(stream.Size()?)?;
                let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
                reader.LoadAsync(len)?.get()?;
                let mut bytes = vec![0u8; len as usize];
                reader.ReadBytes(&mut bytes)?;
                decode_pdf(bytes)
            }
        }
    }
}
fn dimensions(width: u32, ratio: f32) -> Result<(u32, u32)> {
    if !ratio.is_finite() || ratio <= 0.0 {
        return Err("Invalid page size".into());
    }
    let w = (width as f32)
        .min(6144.)
        .min(6144. / ratio)
        .min((12_000_000. / ratio).sqrt())
        .floor()
        .max(1.);
    Ok((w as u32, (w * ratio).round().clamp(1., 6144.) as u32))
}

fn decode_pdf(bytes: Vec<u8>) -> Result<Bitmap> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info()?;
    let mut data = vec![0; reader.output_buffer_size().ok_or("PDF bitmap too large")?];
    let info = reader.next_frame(&mut data)?;
    data.truncate(info.buffer_size());
    match info.color_type {
        png::ColorType::Rgb => {
            data = data
                .chunks_exact(3)
                .flat_map(|p| [p[0], p[1], p[2], 255])
                .collect()
        }
        png::ColorType::Rgba => {
            for p in data.chunks_exact_mut(4) {
                let alpha = p[3] as u16;
                for c in &mut p[..3] {
                    *c = ((*c as u16 * alpha + 127) / 255) as u8;
                }
            }
        }
        _ => return Err("Unexpected PDF image format".into()),
    }
    Ok(Bitmap {
        width: info.width,
        height: info.height,
        data,
    })
}

pub fn editable(o: &sdocx::PageObject) -> bool {
    matches!(&o.content,sdocx::PageObjectContent::Stroke(s) if o.source_offset.is_some() && !s.points.is_empty() && s.color.is_some() && !s.rendering.as_ref().is_some_and(|r|r.properties.eraser))
}
