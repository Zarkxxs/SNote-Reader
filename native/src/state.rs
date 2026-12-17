#[path = "pen.rs"]
mod pen;
use crate::{
    Bookmark, Reader, Sheet,
    engine::Bitmap,
    worker::{self, Job, Reply},
};
use serde_json::{Value, json};
use slint::{ComponentHandle, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer};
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
pub(crate) fn key(path: &Path) -> String {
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
    layer: pen::Layer,
    redraw: Option<usize>,
    refresh_original: bool,
    tx: Sender<Job>,
    rx: Receiver<Reply>,
    request: u64,
    active: u64,
    opening: bool,
    downloaded: bool,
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
    pub(crate) settings: Value,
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
        ui.set_rows(settings["rows"].as_bool().unwrap_or(false));
        ui.set_expanded(settings["sidebar"].as_bool().unwrap_or(true));
        let legacy_theme = match settings["dark"].as_bool() {
            Some(true) => 2,
            Some(false) => 1,
            None => 0,
        };
        ui.set_theme(
            settings["theme"]
                .as_u64()
                .filter(|v| *v < 3)
                .unwrap_or(legacy_theme) as i32,
        );
        ui.set_hue(settings["accent"].as_u64().filter(|v| *v < 6).unwrap_or(0) as i32);
        ui.set_continuous(settings["continuous"].as_bool().unwrap_or(true));
        Self {
            redraw: None,
            refresh_original: false,
            layer: Default::default(),
            tx,
            rx,
            request: 0,
            active: 0,
            opening: false,
            downloaded: false,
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
        if self.opening || ui.get_drawing() {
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
        self.settings["rows"] = json!(ui.get_rows());
        self.settings["sidebar"] = json!(ui.get_expanded());
        self.settings["theme"] = json!(ui.get_theme());
        self.settings["accent"] = json!(ui.get_hue());
        self.settings["continuous"] = json!(ui.get_continuous());
        if !self.identity.is_empty() {
            self.settings[&self.identity] = json!({"page":self.page,"marks":self.marks,"names":self.names,"opened":self.settings[&self.identity]["opened"]});
        }
        self.save_at = Some(Instant::now() + Duration::from_millis(450));
    }
    pub fn save_library(&mut self, ui: &Reader) {
        self.save_at = Some(Instant::now());
        self.flush(ui);
        ui.set_catalog_dirty(true);
    }
    pub fn relocate_note(&mut self, ui: &Reader, old: &Path, new: &Path, hidden: bool) {
        if hidden {
            self.settings["trash"][new.to_string_lossy().as_ref()] = json!(old);
        } else if let Some(bin) = self.settings["trash"].as_object_mut() {
            bin.remove(old.to_string_lossy().as_ref());
        }
        let previous = key(old);
        let next = key(new);
        let files = self.settings["recent_files"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let mut entries: Vec<_> = files
            .into_iter()
            .filter(|v| {
                v.as_str().is_some_and(|s| {
                    let k = key(Path::new(s));
                    k != previous && k != next
                })
            })
            .collect();
        if !hidden {
            entries.insert(0, json!(new.to_string_lossy()));
        }
        self.settings["recent_files"] = json!(entries);
        if previous != next {
            if let Some(info) = self
                .settings
                .as_object_mut()
                .and_then(|obj| obj.remove(&previous))
            {
                self.settings[&next] = info;
            }
        }
        if self.identity == previous {
            self.identity = if hidden { String::new() } else { next };
        }
        self.save_at = Some(Instant::now());
        self.flush(ui);
        ui.set_catalog_dirty(true);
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
        ui.set_ink_width(self.ink.width as f32);
        ui.set_ink_target(mapped(source));
    }
    pub fn ink_action(&mut self, ui: &Reader, code: i32) {
        let source = ui.get_ink_source();
        let old = self.ink.clone();
        match code {
            -1 => {
                self.ink.width = 100;
                self.ink.replacements.clear();
            }
            -2 => self.ink.width = ui.get_ink_width().round().clamp(50., 250.) as i32,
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
        ui.set_pen_dirty(
            ui.get_drawing()
                && (self.layer.dirty()
                    || self.ink.width != 100
                    || !self.ink.replacements.is_empty()),
        );
        if old != self.ink && ui.get_drawing() {
            self.layer.schedule();
        }
        if old != self.ink {
            for picture in self.pictures.values_mut() {
                picture.width = 0;
            }
            self.raster_after =
                Instant::now() + Duration::from_millis(if code == -2 { 120 } else { 0 });
        }
    }
    pub fn style(&mut self, ui: &Reader, mode: i32) {
        self.mode = mode.clamp(0, 2) as u8;
        ui.set_mode(self.mode as i32);
        self.pictures.clear();
        self.shown.clear();
    }
    fn ready(&mut self, ui: &Reader, id: u64, path: PathBuf, ratios: Vec<f32>) {
        self.active = id;
        if self.cloud_file.is_none() {
            if let Ok(absolute) = std::path::absolute(&path) {
                let mut recent = self.settings["recent_files"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default();
                let entry = json!(absolute.to_string_lossy());
                recent.retain(|p| *p != entry);
                recent.insert(0, entry);
                recent.truncate(48);
                self.settings["recent_files"] = json!(recent);
            }
        }
        ui.set_edit_mark(-1);
        ui.set_library(false);
        ui.set_manager(false);

        self.downloaded = self.cloud_file.is_some();
        let (title, id) = self.cloud_file.take().unwrap_or_else(|| {
            (
                path.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
                key(&path),
            )
        });
        self.settings[&id]["opened"] = json!(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64
        );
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
        ui.set_drawing(false);
        ui.set_erasing(false);
        ui.set_pen_undo(false);
        ui.set_pen_dirty(false);

        ui.set_message("".into());
        self.layer = Default::default();
        if !ui.get_pdf() {
            match pen::Layer::load(path, self.ratios.len()) {
                Ok(layer) => self.layer = layer,
                Err(e) => ui.set_message(format!("Handwriting unavailable: {e}").into()),
            }
        }
        ui.set_pen_available(self.layer.page_count > 0);
        ui.set_can_replace(
            self.layer.saved.is_empty()
                && self
                    .layer
                    .source
                    .symlink_metadata()
                    .is_ok_and(|m| m.is_file() && !m.permissions().readonly()),
        );
    }
    fn receive(&mut self, ui: &Reader) {
        while let Ok(reply) = self.rx.try_recv() {
            match reply {
                Reply::Opened(id, path, result) if id == self.request => {
                    self.opening = false;
                    match result {
                        Ok((sizes, colors, geometry, photos)) => {
                            self.colors = colors;
                            self.ink = Default::default();
                            ui.set_swap_mode(false);
                            ui.set_ink_open(false);
                            ui.set_ink_source(*self.colors.first().unwrap_or(&0));
                            self.refresh_ink(ui);
                            self.ready(ui, id, path, sizes);
                            self.layer.originals = geometry;
                            self.layer.load_photos(photos);
                            self.clear_tools(ui);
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
    fn clear_tools(&mut self, ui: &Reader) {
        self.layer.end_drag();
        self.layer.moving = false;
        ui.set_moving_photo(false);
        self.layer.selected_photo = None;
        ui.set_photo_selected(false);
        self.layer.clear_selection();
        self.layer.pending = None;
        ui.set_selected_count(0);
        ui.set_lasso(false);
        ui.set_placing(false);
        self.shown.clear();
    }
    fn refresh_edit(&mut self, ui: &Reader) {
        ui.set_photo_selected(self.layer.selected_photo.is_some());
        ui.set_pen_dirty(
            ui.get_drawing()
                && (self.layer.dirty()
                    || self.ink.width != 100
                    || !self.ink.replacements.is_empty()),
        );
        ui.set_pen_undo(self.layer.can_undo());
        ui.set_selected_count(self.layer.count() as i32);
    }
    pub fn stroke(&mut self, ui: &Reader, page: i32, x: f32, y: f32, event: i32) {
        if !ui.get_drawing() || self.opening || page < 0 || page as usize >= self.layer.page_count {
            return;
        }
        let point = [x.clamp(0., 1.), y.clamp(0., 1.)];
        let n = page as usize;
        if self.layer.moving {
            self.layer
                .move_photo(n, point, event, self.width, self.width * self.ratios[n]);
            if event == 0 {
                self.shown.clear();
            }
            self.redraw = Some(n);
            self.refresh_edit(ui);
            return;
        }
        if event == 2 && !ui.get_lasso() {
            self.layer.schedule();
        }
        if ui.get_placing() {
            self.layer.place(n, point, event, self.ratios[n]);
            ui.set_placing(self.layer.pending.is_some());
            if event == 2 && self.layer.pending.is_none() {
                self.layer.moving = true;
                ui.set_moving_photo(true);
            }
            self.redraw = Some(n);
            self.refresh_edit(ui);
            return;
        }
        if ui.get_lasso() {
            self.layer.lasso(n, point, event);
            self.redraw = Some(n);
            self.refresh_edit(ui);
            return;
        }
        if ui.get_erasing() {
            let n = page as usize;
            if self.layer.erase(
                n,
                point,
                event,
                self.width,
                self.width * self.ratios[n],
                self.ink.width,
            ) {
                self.refresh_edit(ui);
                self.refresh_original = true;
                self.redraw = Some(n);
            }
            ui.set_pen_undo(self.layer.can_undo());
            return;
        }
        if event == 0 {
            ui.set_pen_undo(true);
            self.layer.draw(pen::Line {
                page: page as usize,
                rgb: ui.get_pen_color() as u32,
                width: ui.get_pen_size() as f32,
                points: vec![point],
            });
            ui.set_pen_dirty(true);
        } else if self.layer.active {
            self.layer.active = event == 1;
            if let Some(l) = self.layer.working.last_mut() {
                if l.page != page as usize || l.points.last() == Some(&point) {
                    return;
                }
                l.points.push(point);
            }
        } else {
            return;
        }
        self.redraw = Some(page as usize);
    }
    pub fn pen_command(&mut self, ui: &Reader, action: i32) {
        self.layer.end_drag();
        self.layer.finish();
        if matches!(action, 0 | 5 | 6) && ui.get_drawing() {
            self.layer.schedule();
        }
        if action == 5 || action == 6 {
            self.layer.apply_selection(if action == 5 {
                None
            } else {
                Some(ui.get_pen_color() as u32)
            });
            self.clear_tools(ui);
            self.refresh_edit(ui);
            return;
        }
        if action == 11 && self.layer.moving {
            self.layer.delete_photo();
            self.refresh_edit(ui);
            self.shown.clear();
            return;
        }
        if action == 10 {
            self.clear_tools(ui);
            ui.set_erasing(false);
            self.layer.moving = true;
            ui.set_moving_photo(true);
            return;
        }
        if action == 7 {
            let Some(path) = rfd::FileDialog::new()
                .add_filter("Images", &["png", "jpg", "jpeg"])
                .pick_file()
            else {
                return;
            };
            self.clear_tools(ui);
            match self.layer.image(&path) {
                Ok(()) => {
                    ui.set_placing(true);
                    ui.set_erasing(false);
                    ui.set_message("".into());
                }
                Err(e) => ui.set_message(format!("Cannot load image: {e}").into()),
            }
            return;
        }
        if action == 8 {
            self.clear_tools(ui);
            return;
        }
        if action == 0 {
            self.clear_tools(ui);
            self.layer.undo();
            ui.set_pen_undo(self.layer.can_undo());
            self.refresh_edit(ui);
            self.shown.clear();
            return;
        }
        if action == 1 || action == 2 {
            if ui.get_drawing()
                || self.opening
                || !ui.get_pen_available()
                || action == 1 && !ui.get_can_replace()
            {
                return;
            }
            if action == 1 && self.downloaded {
                let flag = self.layer.source.with_extension("sdocx.edited");
                if !flag.is_file()
                    && let Err(e) = std::fs::File::create_new(flag)
                {
                    ui.set_message(format!("Could not protect local edits: {e}").into());
                    return;
                }
            }
            match self.layer.begin(action == 2, ui.get_file().as_str()) {
                Err(e) => {
                    ui.set_pen_error(e.to_string().into());
                    ui.set_message(format!("Could not start editing: {e}").into());
                }
                Ok(path) => {
                    ui.set_message("".into());
                    if action == 2 {
                        self.downloaded = false;
                        ui.set_file(
                            path.file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .as_ref()
                                .into(),
                        );
                    }

                    ui.set_drawing(true);
                    self.ink.editing = true;
                    self.pictures.clear();
                    self.shown.clear();
                    ui.set_autosave("Saved".into());
                    if self.ink.width != 100 || !self.ink.replacements.is_empty() {
                        self.layer.schedule();
                    }
                    self.refresh_ink(ui);
                    self.refresh_edit(ui);
                    if !self.layer.saved.is_empty() {
                        self.layer.schedule();
                    }
                }
            }
            return;
        }
        if matches!(action, 4 | 9) && ui.get_drawing() {
            if !self.flush_edits(ui) {
                return;
            }
            let Some(dest) = self.layer.target.take() else {
                return;
            };
            self.clear_tools(ui);
            ui.set_pen_dirty(false);
            ui.set_drawing(false);
            ui.set_pen_undo(false);
            ui.set_erasing(false);
            if action == 9 {
                ui.set_library(true);
                ui.set_catalog_dirty(true);
                ui.set_manager(false);
                if !self.downloaded
                    && let Some(name) = dest.to_str()
                {
                    let mut recent = self.settings["recent_files"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default();
                    recent.retain(|p| p != name);
                    recent.insert(0, json!(name));
                    recent.truncate(48);
                    self.settings["recent_files"] = json!(recent);
                    self.remember(ui);
                }
            } else if self.downloaded {
                self.open_drive(ui, dest, ui.get_file().to_string(), self.identity.clone());
            } else {
                self.open(ui, dest);
            }
        }
    }
    pub fn flush_edits(&mut self, ui: &Reader) -> bool {
        if !ui.get_drawing() {
            return true;
        }
        if let Err(e) = self
            .layer
            .autosave(&self.ink.replacements, self.ink.width, true)
        {
            ui.set_message(format!("Could not save: {e}. Undo or retry before leaving.").into());
            ui.set_autosave("Not saved".into());
            return false;
        }
        true
    }
    pub fn tick(&mut self, ui: &Reader) {
        self.receive(ui);
        if ui.get_drawing() {
            match self
                .layer
                .autosave(&self.ink.replacements, self.ink.width, false)
            {
                Ok(()) => {
                    if ui.get_autosave() == "Not saved" {
                        ui.set_message("".into());
                    }
                    ui.set_autosave(
                        if self.layer.pending_save() {
                            "Saving..."
                        } else {
                            "Saved"
                        }
                        .into(),
                    );
                }
                Err(e) => {
                    ui.set_autosave("Not saved".into());
                    ui.set_message(format!("Could not save: {e}. Undo to revert.").into());
                }
            }
        }
        if self.settings["theme"].as_i64() != Some(ui.get_theme() as i64)
            || self.settings["accent"].as_i64() != Some(ui.get_hue() as i64)
            || self.settings["rows"].as_bool() != Some(ui.get_rows())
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
        if self.last_y == y as i32
            && !self.shown.is_empty()
            && self.redraw.is_none()
            && (self.busy || self.opening)
        {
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
        if let Some(n) = self.redraw.take() {
            if self.shown == visible {
                if let Some(index) = visible.iter().position(|&p| p == n) {
                    let model = ui.get_sheets();
                    if let Some(mut sheet) = model.row_data(index) {
                        if std::mem::take(&mut self.refresh_original) {
                            sheet.original_ink = self.layer.original_ink(
                                n,
                                self.width,
                                self.ratios[n],
                                &self.ink,
                                self.mode,
                            );
                        }
                        sheet.handwriting =
                            self.layer
                                .overlay(n, self.width, self.ratios[n], self.ink.width);
                        model.set_row_data(index, sheet);
                    }
                }
            }
        }
        if self.shown != visible {
            let sheets = visible
                .iter()
                .map(|&n| {
                    let pic = self.pictures.get(&n);
                    Sheet {
                        number: n as i32,
                        original_ink: self.layer.original_ink(
                            n,
                            self.width,
                            self.ratios[n],
                            &self.ink,
                            self.mode,
                        ),
                        handwriting: self.layer.overlay(
                            n,
                            self.width,
                            self.ratios[n],
                            self.ink.width,
                        ),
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
            // A background page render can finish halfway through a pen stroke.
            // Preserve the TouchArea holding the pointer grab across that refresh.
            let model = ui.get_sheets();
            if model.row_count() == sheets.len()
                && sheets
                    .iter()
                    .enumerate()
                    .all(|(i, s)| model.row_data(i).is_some_and(|old| old.number == s.number))
            {
                for (i, sheet) in sheets.into_iter().enumerate() {
                    model.set_row_data(i, sheet);
                }
            } else {
                ui.set_sheets(ModelRc::new(slint::VecModel::from(sheets)));
            }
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
