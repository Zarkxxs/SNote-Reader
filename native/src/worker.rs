use crate::engine::{self, Bitmap, Document};
use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    path::PathBuf,
    sync::mpsc::{self, Receiver, Sender},
    thread,
};

pub enum Job {
    Open(u64, PathBuf),
    Render(u64, usize, u32, u8, engine::Ink),
}
pub enum Reply {
    Opened(u64, PathBuf, Result<(Vec<f32>, Vec<i32>), String>),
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
                        active = Some((id, doc));
                        Ok((sizes, colors))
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
