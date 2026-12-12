use crate::{
    Bookmark, Reader, Sheet,
    engine::Bitmap,
    worker::{self, Job, Reply},
};
use serde_json::{Value, json};
use slint::{ComponentHandle, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, Sender},
    time::{Duration, Instant},
};

pub fn data_home() -> Option<PathBuf> {
    #[cfg(windows)]
    return std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(target_os = "linux")]
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")))
}
fn settings_path() -> PathBuf {
    data_home()
        .unwrap_or_else(std::env::temp_dir)
        .join("SNoteNative")
        .join("reading.json")
}
fn key(path: &Path) -> String {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hash = DefaultHasher::new();
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
    #[cfg(target_os = "linux")]
    path.hash(&mut hash);
    #[cfg(windows)]
    path.to_string_lossy().to_lowercase().hash(&mut hash);
    format!("{:016x}", hash.finish())
}
struct Picture {
    image: Image,
    width: u32,
    error: String,
}
pub struct State {
    tx: Sender<Job>,
    rx: Receiver<Reply>,
    request: u64,
    active: u64,
    opening: bool,
    cloud_file: Option<(String, String)>,
    busy: bool,
    ratios: Vec<f32>,
    tops: Vec<f32>,
    width: f32,
    pictures: HashMap<usize, Picture>,
    shown: Vec<usize>,
    page: usize,
    marks: BTreeSet<i32>,
    names: BTreeMap<i32, String>,
    identity: String,
    settings: Value,
    store: PathBuf,
    save_at: Option<Instant>,
    layout_dirty: bool,
    force_jump: Option<f32>,
    ink: crate::engine::Ink,
    colors: Vec<i32>,
    mode: u8,
    raster_after: Instant,
    last_view: (i32, i32),
    last_y: i32,
}
impl State {
    pub fn new(ui: &Reader) -> Self {
        Self::with_store(ui, settings_path())
    }
    pub fn with_store(ui: &Reader, store: PathBuf) -> Self {
        let (tx, rx) = worker::start();
        let settings = std::fs::read(&store)
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .filter(|v| v.is_object())
            .unwrap_or(json!({}));
        ui.set_expanded(settings["sidebar"].as_bool().unwrap_or(true));
        ui.set_dark(settings["dark"].as_bool().unwrap_or(false));
        ui.set_continuous(settings["continuous"].as_bool().unwrap_or(true));
        Self {
            tx,
            rx,
            request: 0,
            active: 0,
            opening: false,
            cloud_file: None,
            busy: false,
            ratios: vec![],
            tops: vec![],
            width: 0.,
            pictures: HashMap::new(),
            shown: vec![],
            page: 0,
            marks: BTreeSet::new(),
            names: BTreeMap::new(),
            identity: String::new(),
            settings,
            store,
            save_at: None,
            layout_dirty: true,
            force_jump: None,
            ink: Default::default(),
            colors: vec![],
            mode: 0,
            raster_after: Instant::now(),
            last_view: (0, 0),
            last_y: -1,
        }
    }
    pub fn open(&mut self, ui: &Reader, path: PathBuf) {
        // A failed open must leave the previous document and worker in sync.
        if self.opening {
            return;
        }
        self.cloud_file = None;
        self.request += 1;
        self.opening = true;
        ui.set_message("Opening document…".into());
        let _ = self.tx.send(Job::Open(self.request, path));
    }
    pub fn open_drive(&mut self, ui: &Reader, path: PathBuf, name: String, id: String) {
        if !self.opening {
            self.open(ui, path);
            self.cloud_file = Some((name, id));
        }
    }
    fn remember(&mut self, ui: &Reader) {
        self.settings["sidebar"] = json!(ui.get_expanded());
        self.settings["dark"] = json!(ui.get_dark());
        self.settings["continuous"] = json!(ui.get_continuous());
        if !self.identity.is_empty() {
            self.settings[&self.identity] =
                json!({"page":self.page,"marks":self.marks,"names":self.names});
        }
        self.save_at = Some(Instant::now() + Duration::from_millis(450));
    }
    pub fn flush(&mut self, ui: &Reader) {
        if self.save_at.take().is_none() {
            return;
        }
        let result = (|| -> std::io::Result<()> {
            std::fs::create_dir_all(self.store.parent().unwrap())?;
            let tmp = self
                .store
                .with_extension(format!("{}.tmp", std::process::id()));
            std::fs::write(&tmp, self.settings.to_string())?;
            std::fs::rename(tmp, &self.store)
        })();
        if result.is_err() {
            ui.set_message("Unable to save preferences.".into());
        }
    }
    fn update_marks(&self, ui: &Reader) {
        ui.set_deleting(0);
        ui.set_marked(self.marks.contains(&(self.page as i32 + 1)));
        ui.set_markers(ModelRc::from(
            self.marks
                .iter()
                .map(|&page| Bookmark {
                    page,
                    title: self
                        .names
                        .get(&page)
                        .cloned()
                        .unwrap_or_else(|| format!("Page {page}"))
                        .into(),
                })
                .collect::<Vec<_>>()
                .as_slice(),
        ));
    }
    pub fn rename_bookmark(&mut self, ui: &Reader, page: i32, title: &str) {
        if !self.marks.contains(&page) {
            return;
        }
        let title = title.trim();
        if title.is_empty() || title == format!("Page {page}") {
            self.names.remove(&page);
        } else {
            self.names.insert(page, title.to_owned());
        }
        ui.set_renaming(0);
        self.update_marks(ui);
        self.remember(ui);
    }
    pub fn mark(&mut self, ui: &Reader) {
        if self.ratios.is_empty() {
            return;
        }
        let number = self.page as i32 + 1;
        if self.marks.contains(&number) {
            self.delete_bookmark(ui, number);
            return;
        }
        self.marks.insert(number);
        self.update_marks(ui);
        self.remember(ui);
    }
    pub fn delete_bookmark(&mut self, ui: &Reader, page: i32) {
        if !self.marks.remove(&page) {
            return;
        }
        self.names.remove(&page);
        if ui.get_renaming() == page {
            ui.set_renaming(0);
            ui.set_draft("".into());
        }
        self.update_marks(ui);
        self.remember(ui);
    }
    fn set_page(&mut self, ui: &Reader, n: usize) {
        self.page = n;
        ui.set_page(n as i32 + 1);
        ui.set_marked(self.marks.contains(&(n as i32 + 1)));
        self.remember(ui);
    }
    pub fn go(&mut self, ui: &Reader, n: i32) {
        if n < 1 || n as usize > self.ratios.len() {
            return;
        }
        self.set_page(ui, n as usize - 1);
        self.force_jump = Some(0.);
        self.layout_dirty = true;
    }
    fn fraction(&self, ui: &Reader) -> f32 {
        if self.width <= 0. || self.page >= self.tops.len() {
            return 0.;
        }
        let top = if ui.get_continuous() {
            self.tops[self.page]
        } else {
            16.
        };
        ((-ui.get_offset_y() - top + 16.) / (self.width * self.ratios[self.page])).clamp(0., 1.)
    }
    pub fn zoom(&mut self, ui: &Reader, step: i32) {
        let target = if step == 0 {
            100
        } else {
            (ui.get_zoom() + step).clamp(30, 400)
        };
        if target == ui.get_zoom() {
            return;
        }
        self.force_jump = Some(self.fraction(ui));
        ui.set_zoom(target);
        self.layout_dirty = true;
        self.raster_after = Instant::now() + Duration::from_millis(140);
    }
    pub fn toggle(&mut self, ui: &Reader) {
        self.force_jump = Some(self.fraction(ui));
        ui.set_continuous(!ui.get_continuous());
        self.layout_dirty = true;
        self.remember(ui);
    }
    fn refresh_ink(&self, ui: &Reader) {
        let source = ui.get_ink_source();
        let mapped = |c| self.ink.replacements.get(&c).copied().unwrap_or(c);
        let swatch = |code: i32| {
            let [_, r, g, b] = code.to_be_bytes();
            crate::InkSwatch {
                code,
                paint: slint::Color::from_rgb_u8(r, g, b),
            }
        };
        let originals: Vec<_> = self.colors.iter().copied().map(swatch).collect();
        let targets: Vec<_> = if ui.get_swap_mode() {
            self.colors
                .iter()
                .copied()
                .map(mapped)
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .map(swatch)
                .collect()
        } else {
            [
                0x151515, 0xffffff, 0x70798c, 0x2563eb, 0x62caff, 0x8048dc, 0xee509a, 0xe63838,
                0xff922b, 0xffda44, 0x20bb82, 0x007967,
            ]
            .into_iter()
            .filter(|c| !self.colors.contains(c))
            .chain(self.colors.iter().copied())
            .map(swatch)
            .collect()
        };
        ui.set_inks(ModelRc::from(originals.as_slice()));
        ui.set_targets(ModelRc::from(targets.as_slice()));
        ui.set_ink_width(self.ink.width);
        ui.set_ink_target(mapped(source));
    }
    pub fn ink_action(&mut self, ui: &Reader, code: i32) {
        let source = ui.get_ink_source();
        let old = self.ink.clone();
        match code {
            -1 => self.ink = Default::default(),
            -2 => self.ink.width = ui.get_ink_width().clamp(50, 250),
            -3 => {
                self.ink.replacements.remove(&source);
            }
            -4 => {}
            v => {
                if ui.get_swap_mode() {
                    let current = ui.get_ink_target();
                    for &c in &self.colors {
                        let value = old.replacements.get(&c).copied().unwrap_or(c);
                        if value == v {
                            self.ink.replacements.insert(c, current);
                        } else if value == current {
                            self.ink.replacements.insert(c, v);
                        }
                    }
                } else {
                    self.ink.replacements.insert(source, v);
                }
                self.ink.replacements.retain(|k, v| k != v);
            }
        }
        if code != -2 {
            self.refresh_ink(ui);
        }
        if old != self.ink {
            for picture in self.pictures.values_mut() {
                picture.width = 0;
            }
            self.raster_after =
                Instant::now() + Duration::from_millis(if code == -2 { 120 } else { 0 });
        }
    }
    pub fn style(&mut self, ui: &Reader) {
        self.mode = (self.mode + 1) % 3;
        ui.set_mode(self.mode as i32);
        self.pictures.clear();
        self.shown.clear();
    }
    fn ready(&mut self, ui: &Reader, id: u64, path: PathBuf, ratios: Vec<f32>) {
        self.active = id;
        let (title, id) = self.cloud_file.take().unwrap_or_else(|| {
            (
                path.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
                key(&path),
            )
        });
        self.identity = id;
        self.ratios = ratios;
        self.tops.clear();
        self.mode = 0;
        ui.set_mode(0);
        ui.set_zoom(100);
        ui.set_pdf(
            path.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("pdf")),
        );
        ui.set_file(title.into());
        ui.set_total(self.ratios.len() as i32);
        self.pictures.clear();
        self.shown.clear();
        let info = &self.settings[&self.identity];
        let page = info["page"]
            .as_u64()
            .unwrap_or(0)
            .min(self.ratios.len() as u64 - 1);
        self.marks = info["marks"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_i64)
            .filter(|n| *n > 0 && *n <= self.ratios.len() as i64)
            .map(|n| n as i32)
            .collect();
        // Old versions stored only an array of page numbers. Names are optional.
        self.names = self
            .marks
            .iter()
            .filter_map(|&n| {
                info["names"][n.to_string()]
                    .as_str()
                    .map(|name| (n, name.to_owned()))
            })
            .collect();
        ui.set_renaming(0);
        self.go(ui, page as i32 + 1);
        self.update_marks(ui);
        ui.set_message("".into());
    }
    fn receive(&mut self, ui: &Reader) {
        while let Ok(reply) = self.rx.try_recv() {
            match reply {
                Reply::Opened(id, path, result) if id == self.request => {
                    self.opening = false;
                    match result {
                        Ok((sizes, colors)) => {
                            self.colors = colors;
                            self.ink = Default::default();
                            ui.set_swap_mode(false);
                            ui.set_ink_open(false);
                            ui.set_ink_source(*self.colors.first().unwrap_or(&0));
                            self.refresh_ink(ui);
                            self.ready(ui, id, path, sizes)
                        }
                        Err(e) => ui.set_message(format!("Could not open file. {e}").into()),
                    }
                }
                Reply::Page(id, n, width, mode, ink, result) => {
                    self.busy = false;
                    if id != self.active || mode != self.mode || ink != self.ink {
                        continue;
                    }
                    let mut picture = Picture {
                        image: Image::default(),
                        width,
                        error: String::new(),
                    };
                    match result {
                        Ok(Bitmap {
                            width,
                            height,
                            data,
                        }) => {
                            let mut pixels = SharedPixelBuffer::<Rgba8Pixel>::new(width, height);
                            pixels.make_mut_bytes().copy_from_slice(&data);
                            picture.image = Image::from_rgba8_premultiplied(pixels);
                        }
                        Err(e) => {
                            picture.error = format!("Page {} could not be displayed. {e}", n + 1)
                        }
                    }
                    self.pictures.insert(n, picture);
                    self.shown.clear();
                }
                _ => {}
            }
        }
    }
    pub fn tick(&mut self, ui: &Reader) {
        self.receive(ui);
        if self.settings["dark"].as_bool() != Some(ui.get_dark())
            || self.settings["sidebar"].as_bool() != Some(ui.get_expanded())
        {
            self.remember(ui)
        }
        if self.save_at.is_some_and(|d| Instant::now() >= d) {
            self.flush(ui)
        }
        let w = ui.get_view_w();
        let h = ui.get_view_h();
        if self.ratios.is_empty() || w < 50. || h < 50. {
            return;
        }
        let multi = ui.get_continuous();
        if self.last_view != (w as i32, h as i32) {
            self.last_view = (w as i32, h as i32);
            if self.force_jump.is_none() {
                self.force_jump = Some(self.fraction(ui));
            }
            self.layout_dirty = true;
        }
        if self.layout_dirty {
            self.width = (w - 34.) * ui.get_zoom() as f32 / 100.;
            let mut top = 16.;
            self.tops = self
                .ratios
                .iter()
                .map(|ratio| {
                    let y = top;
                    top += self.width * ratio + 16.;
                    y
                })
                .collect();
            let height = if multi {
                top
            } else {
                self.ratios[self.page] * self.width + 32.
            };
            ui.set_paper_width(self.width);
            ui.set_paper_height(height);
            let f = self.force_jump.take().unwrap_or(0.);
            let y = if multi {
                self.tops[self.page] - 16.
            } else {
                0.
            };
            ui.set_offset_y(
                -(y + f * self.ratios[self.page] * self.width).min((height - h).max(0.)),
            );
            ui.set_offset_x(-((self.width + 32. - w) / 2.).max(0.));
            self.shown.clear();
            self.layout_dirty = false;
            self.last_y = -1;
        }
        let y = (-ui.get_offset_y()).max(0.);
        let width = ((self.width * ui.window().scale_factor()).ceil() as u32).clamp(64, 6144);
        if self.last_y == y as i32 && !self.shown.is_empty() && (self.busy || self.opening) {
            return;
        }
        let previous_y = self.last_y;
        self.last_y = y as i32;
        // Binary search the page offsets, keeping only the viewport and its immediate neighbors.
        let lookup = |pos: f32| self.tops.partition_point(|t| *t <= pos).saturating_sub(1);
        let (first, last) = if multi {
            (lookup(y + 15.), lookup(y + h))
        } else {
            (self.page, self.page)
        };
        let selected = if multi {
            if (previous_y == -1 || previous_y == y as i32)
                && self.page >= first
                && self.page <= last
                && y + h >= ui.get_paper_height() - 1.
            {
                self.page
            } else {
                lookup(y + (h * 0.33).min(150.))
            }
        } else {
            self.page
        };
        if selected != self.page {
            self.set_page(ui, selected)
        }
        let left = first.saturating_sub(1);
        let right = (last + 1).min(self.ratios.len() - 1);
        self.pictures.retain(|n, _| *n >= left && *n <= right);
        let visible: Vec<_> = if multi {
            (left..=right).collect()
        } else {
            vec![self.page]
        };
        if self.shown != visible {
            let sheets = visible
                .iter()
                .map(|&n| {
                    let pic = self.pictures.get(&n);
                    Sheet {
                        top: if multi { self.tops[n] } else { 16. },
                        tall: self.width * self.ratios[n],
                        pixels: pic.map(|p| p.image.clone()).unwrap_or_default(),
                        ready: pic.is_some_and(|p| p.error.is_empty()),
                        label: pic
                            .map(|p| p.error.clone())
                            .unwrap_or_else(|| format!("Rendering page {}…", n + 1))
                            .into(),
                    }
                })
                .collect::<Vec<_>>();
            ui.set_sheets(ModelRc::from(sheets.as_slice()));
            self.shown = visible;
        }
        if !self.busy && !self.opening && Instant::now() >= self.raster_after {
            let priority = std::iter::once(self.page)
                .chain(first..=last)
                .chain([right, left]);
            if let Some(n) = priority
                .into_iter()
                .find(|n| self.pictures.get(n).is_none_or(|p| p.width != width))
            {
                self.busy = self
                    .tx
                    .send(Job::Render(
                        self.active,
                        n,
                        width,
                        self.mode,
                        self.ink.clone(),
                    ))
                    .is_ok();
            }
        }
    }
}
