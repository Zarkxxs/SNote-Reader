use crate::engine::{self, Bitmap, Document};
use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    path::PathBuf,
    sync::mpsc::{self, Receiver, Sender},
    thread,
};

pub type Photo = (usize, usize, [f32; 4], resvg::tiny_skia::Pixmap);
pub struct Original {
    pub offset: usize,
    pub bounds: [f32; 4],
    pub alpha: u8,
    pub width: f32,
    pub rgb: i32,
    pub points: Vec<[f32; 2]>,
}
pub enum Job {
    Open(u64, PathBuf),
    Render(u64, usize, u32, u8, engine::Ink),
}
pub enum Reply {
    Opened(
        u64,
        PathBuf,
        Result<(Vec<f32>, Vec<i32>, Vec<Vec<Original>>, Vec<Photo>), String>,
    ),
    Page(u64, usize, u32, u8, engine::Ink, Result<Bitmap, String>),
}
pub fn start() -> (Sender<Job>, Receiver<Reply>) {
    let (send, jobs) = mpsc::channel();
    let (results, recv) = mpsc::channel();
    thread::spawn(move || {
        let init = engine::init().map_err(|e| e.to_string());
        let mut active = None;
        while let Ok(job) = jobs.recv() {
            let answer = match job {
                Job::Open(id, path) => {
                    let result = catch_unwind(AssertUnwindSafe(|| -> engine::Result<_> {
                        if path
                            .extension()
                            .is_some_and(|x| x.eq_ignore_ascii_case("pdf"))
                        {
                            if let Err(e) = &init {
                                return Err(e.clone().into());
                            }
                        }
                        let doc = Document::open(&path)?;
                        let sizes = doc.ratios()?;
                        let colors = doc.colors();
                        let geometry = match &doc {
                            Document::Note(_, layout) => layout
                                .pages
                                .iter()
                                .map(|p| {
                                    let w = p.page.width as f32;
                                    let h = p.page.height as f32;
                                    p.page
                                        .objects
                                        .iter()
                                        .filter_map(|obj| {
                                            let sdocx::PageObjectContent::Stroke(s) = &obj.content
                                            else {
                                                return None;
                                            };
                                            if !engine::editable(obj) {
                                                return None;
                                            }
                                            let points: Vec<_> = s
                                                .points
                                                .iter()
                                                .map(|v| [v.x as f32 / w, v.y as f32 / h])
                                                .collect();
                                            let mut bounds = [1., 1., 0., 0.];
                                            for &[x, y] in &points {
                                                bounds = [
                                                    x.min(bounds[0]),
                                                    y.min(bounds[1]),
                                                    x.max(bounds[2]),
                                                    y.max(bounds[3]),
                                                ];
                                            }
                                            let c = s.color.as_ref()?;
                                            Some(Original {
                                                offset: obj.source_offset?,
                                                rgb: i32::from_be_bytes([0, c.r, c.g, c.b]),
                                                width: engine::ink_metrics::width(s) / w,
                                                points,
                                                bounds,
                                                alpha: s
                                                    .rendering
                                                    .as_ref()
                                                    .and_then(|r| r.style.color_argb)
                                                    .map(|v| (v >> 24) as u8)
                                                    .unwrap_or(255),
                                            })
                                        })
                                        .collect()
                                })
                                .collect(),
                            _ => Vec::new(),
                        };
                        let mut photos = Vec::new();
                        if let Document::Note(note, layout) = &doc {
                            for (i, page) in layout.pages.iter().enumerate() {
                                let p = &page.page;
                                for o in &p.objects {
                                    if let Some((offset, rect, png)) = engine::ink_metrics::photo(
                                        note,
                                        o,
                                        p.width as f32,
                                        p.height as f32,
                                    ) && let Ok(image) =
                                        resvg::tiny_skia::Pixmap::decode_png(png)
                                    {
                                        photos.push((i, offset, rect, image));
                                    }
                                }
                            }
                        }
                        active = Some((id, doc));
                        Ok((sizes, colors, geometry, photos))
                    }))
                    .map_err(|_| "Could not decode this document".to_string())
                    .and_then(|r| r.map_err(|e| e.to_string()));
                    Reply::Opened(id, path, result)
                }
                Job::Render(id, n, width, mode, ink) => {
                    let Some((seq, doc)) = &active else { continue };
                    if id != *seq {
                        continue;
                    }
                    let result =
                        catch_unwind(AssertUnwindSafe(|| doc.render(n, width, mode, &ink)))
                            .map_err(|_| "Page rendering failed".to_string())
                            .and_then(|r| r.map_err(|e| e.to_string()));
                    Reply::Page(id, n, width, mode, ink, result)
                }
            };
            if results.send(answer).is_err() {
                break;
            }
        }
    });
    (send, recv)
}
