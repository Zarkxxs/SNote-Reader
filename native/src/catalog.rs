use crate::{
    Card, Reader,
    drive::Item,
    engine::{self, Bitmap, Document},
    state::{State, key},
};
use slint::{Image, Model, Rgba8Pixel, SharedPixelBuffer, VecModel};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    rc::Rc,
    sync::mpsc::{Receiver, Sender, channel},
};

type Job = (u64, usize, PathBuf);
pub struct Catalog {
    model: Rc<VecModel<Card>>,
    paths: Vec<Option<PathBuf>>,
    tx: Sender<Job>,
    rx: Receiver<(u64, usize, Option<Bitmap>)>,
    pending: std::collections::HashSet<(u64, usize)>,
    cache: std::collections::VecDeque<((PathBuf, u64, std::time::SystemTime), Image)>,
    generation: u64,
    loaded: HashMap<usize, Image>,
    filter: (i32, String, bool),
}
impl Catalog {
    pub fn new() -> Self {
        let (tx, jobs) = channel::<Job>();
        let (results, rx) = channel();
        let jobs = std::sync::Arc::new(std::sync::Mutex::new(jobs));
        for _ in 0..2 {
            let jobs = jobs.clone();
            let results = results.clone();
            std::thread::spawn(move || {
                if engine::init().is_err() {
                    return;
                }
                loop {
                    let Ok((generation, n, path)) = ({ jobs.lock().unwrap().recv() }) else {
                        break;
                    };
                    let image = std::panic::catch_unwind(|| {
                        let doc = Document::open(&path).ok()?;
                        doc.render(0, 360, 0, &Default::default()).ok()
                    })
                    .ok()
                    .flatten();
                    if results.send((generation, n, image)).is_err() {
                        break;
                    }
                }
            });
        }
        Self {
            model: Rc::new(VecModel::default()),
            paths: vec![],
            tx,
            rx,
            pending: Default::default(),
            cache: Default::default(),
            generation: 0,
            loaded: HashMap::new(),
            filter: Default::default(),
        }
    }
    pub fn card(&self, n: i32) -> Option<Card> {
        self.model.row_data(n as usize)
    }
    pub fn local(&self, n: i32) -> Option<PathBuf> {
        self.paths.get(n as usize)?.clone()
    }
    pub fn tick(
        &mut self,
        ui: &Reader,
        app: &State,
        items: &[Item],
        dir: &Path,
        locations: &[PathBuf],
        folder: &str,
    ) {
        let filter = (
            ui.get_section(),
            ui.get_find().trim().to_lowercase(),
            ui.get_alphabetical(),
        );
        if ui.get_catalog_dirty() || filter != self.filter {
            self.filter = filter;
            let (section, q, alpha) = &self.filter;
            let settings = &app.settings;
            let mut cards = vec![];
            let mut folders = vec![];
            let mut add =
                |name: String, id: String, index: i32, path: Option<PathBuf>, detail: String| {
                    let info = &settings[&id];
                    let rank = info["opened"].as_u64().unwrap_or(0);
                    let saved = info["marks"].as_array().is_some_and(|m| !m.is_empty());
                    if (*section == 1 && rank == 0)
                        || (*section == 2 && !saved)
                        || !name.to_lowercase().contains(q)
                    {
                        return;
                    }
                    let kind = if name.to_lowercase().ends_with(".pdf") {
                        "PDF"
                    } else {
                        "SDOCX"
                    };
                    let title = Path::new(&name)
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned();
                    cards.push((
                        rank,
                        Card {
                            title: title.into(),
                            detail: detail.into(),
                            kind: kind.into(),
                            index,
                            saved,
                            ..Default::default()
                        },
                        path,
                    ));
                };
            if *section == 3 {
                if let Some(entries) = settings["trash"].as_object() {
                    for (bin, original) in entries {
                        let p = PathBuf::from(bin);
                        let Some(dest) = original.as_str().map(Path::new) else {
                            continue;
                        };
                        if !p.is_file() {
                            continue;
                        }
                        add(
                            dest.file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .into_owned(),
                            key(&p),
                            -2,
                            Some(p),
                            dest.parent().unwrap_or(Path::new("")).display().to_string(),
                        );
                    }
                }
            } else if folder.is_empty() {
                for file in settings["recent_files"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|v| v.as_str())
                {
                    let p = PathBuf::from(file);
                    add(
                        p.file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned(),
                        key(&p),
                        -1,
                        Some(p),
                        "On this device".into(),
                    );
                }
            }
            for (i, item) in items.iter().enumerate() {
                if item.is_folder {
                    folders.push(crate::DriveRow {
                        name: item.name.clone().into(),
                        index: i as i32,
                        folder: true,
                        ..Default::default()
                    });
                    continue;
                }
                if *section == 3 || !folder.is_empty() && item.folder != folder {
                    continue;
                }
                let path = item.existing(locations);
                let source = if path.is_some() {
                    "Offline copy"
                } else {
                    "Google Drive"
                };
                let detail = if item.folder.is_empty() {
                    source.into()
                } else {
                    format!("{}   /   {source}", item.folder)
                };
                add(
                    item.name.clone(),
                    format!(
                        "{}:{}",
                        dir.file_name().unwrap_or_default().to_string_lossy(),
                        item.id
                    ),
                    i as i32,
                    path,
                    detail,
                );
            }
            cards.sort_by_cached_key(|(rank, c, _)| {
                (
                    if *alpha { 0 } else { u64::MAX - *rank },
                    c.title.to_lowercase(),
                )
            });
            self.generation += 1;
            self.loaded.clear();
            let (rows, paths): (Vec<_>, Vec<_>) = cards.into_iter().map(|(_, c, p)| (c, p)).unzip();
            self.paths = paths;
            self.model = Rc::new(VecModel::from(rows));
            ui.set_cards(self.model.clone().into());
            ui.set_folders(slint::ModelRc::from(folders.as_slice()));
            ui.set_catalog_dirty(false);
            ui.set_grid_y(0.);
        }
        let stamp = |p: &PathBuf| {
            let m = p.metadata().ok()?;
            Some((p.clone(), m.len(), m.modified().ok()?))
        };
        while let Ok((generation, n, bmp)) = self.rx.try_recv() {
            self.pending.remove(&(generation, n));
            if generation == self.generation {
                let image = bmp
                    .filter(|b| b.height <= 1600)
                    .map(|b| {
                        let mut buf = SharedPixelBuffer::<Rgba8Pixel>::new(b.width, b.height);
                        buf.make_mut_bytes().copy_from_slice(&b.data);
                        Image::from_rgba8_premultiplied(buf)
                    })
                    .unwrap_or_default();
                let mut row = self.model.row_data(n).unwrap();
                row.preview = image.clone();
                row.ready = image.size().width > 0;
                self.model.set_row_data(n, row);
                if image.size().width > 0
                    && let Some(k) = self.paths[n].as_ref().and_then(stamp)
                {
                    self.cache.retain(|(old, _)| old.0 != k.0);
                    self.cache.push_back((k, image.clone()));
                    while self.cache.len() > 64 {
                        self.cache.pop_front();
                    }
                }
                self.loaded.insert(n, image);
            }
        }

        let start = ui.get_first_card().max(0) as usize;
        let end = (start + ui.get_visible_cards() as usize).min(self.paths.len());
        if self.loaded.len() > 64 {
            self.loaded.retain(|n, _| {
                if (*n >= start.saturating_sub(8)) && *n < end + 8 {
                    return true;
                }
                if let Some(mut row) = self.model.row_data(*n) {
                    row.preview = Image::default();
                    row.ready = false;
                    self.model.set_row_data(*n, row);
                }
                false
            });
        }
        for n in start..end {
            if self.loaded.contains_key(&n) {
                continue;
            }
            if let Some(path) = &self.paths[n] {
                if self.pending.contains(&(self.generation, n)) {
                    continue;
                }
                if let Some(k) = stamp(path)
                    && let Some((_, img)) = self.cache.iter().find(|(cached, _)| *cached == k)
                {
                    let mut row = self.model.row_data(n).unwrap();
                    row.ready = true;
                    row.preview = img.clone();
                    self.model.set_row_data(n, row);
                    self.loaded.insert(n, img.clone());
                } else if self.pending.len() < 2
                    && self.tx.send((self.generation, n, path.clone())).is_ok()
                {
                    self.pending.insert((self.generation, n));
                }
            }
        }
    }
}
