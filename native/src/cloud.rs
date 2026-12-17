use crate::{
    DriveRow, Reader,
    drive::{Drive, Item},
    engine::Result,
    state::State,
};
use rfd::{MessageButtons, MessageDialog, MessageDialogResult};
use slint::ModelRc;
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread,
    time::{Duration, Instant},
};

enum Task {
    Downloads(Option<PathBuf>),
    Connect,
    Logout,
    Sync,
    Open(Item),
    Folder(String),
    Edit(Item, String, String),
    Trash(Item),
    Upload(Vec<(PathBuf, Option<String>)>, String),
}
enum Update {
    Library(String, PathBuf, Vec<Item>, (PathBuf, bool, Vec<PathBuf>)),
    Progress(String, f32),
    Open(PathBuf, String, String),
    Imported(String),
    Done(String),
}
fn size(n: u64) -> String {
    if n < 1024 {
        format!("{n} B")
    } else if n < 1048576 {
        format!("{:.0} KB", n as f64 / 1024.)
    } else {
        format!("{:.1} MB", n as f64 / 1048576.)
    }
}
fn snapshot(d: &Drive) -> Update {
    Update::Library(
        d.session.email.clone(),
        d.dir.clone(),
        d.items.clone(),
        d.locations(),
    )
}
fn execute(d: &mut Drive, task: Task, cancel: &AtomicBool, tx: &Sender<Update>) -> Result<String> {
    match task {
        Task::Downloads(folder) => {
            d.set_downloads(folder)?;
            return Ok("Download location saved.".into());
        }
        Task::Connect => {
            d.connect(cancel)?;
            return Ok("Connected to Google Drive".into());
        }
        Task::Logout => {
            d.disconnect()?;
            return Ok("Signed out on this PC".into());
        }
        Task::Sync => {
            d.sync()?;
            return Ok("Library up to date".into());
        }
        Task::Open(item) => {
            let mut last = None;
            let path = d.download(&item, cancel, |done, total| {
                if last.is_some_and(|t: Instant| t.elapsed() < Duration::from_millis(80))
                    && done != total
                {
                    return;
                }
                last = Some(Instant::now());
                let (text, fraction) = if total > 0 {
                    (
                        format!("{}%   {} / {}", done * 100 / total, size(done), size(total)),
                        (done as f32 / total as f32).min(1.),
                    )
                } else {
                    (size(done), -1.)
                };
                let _ = tx.send(Update::Progress(
                    format!("Downloading {}  ·  {text}", item.name),
                    fraction,
                ));
            })?;
            let _ = tx.send(Update::Open(
                path,
                item.name,
                format!("{}:{}", crate::auth::digest(&d.session.account), item.id),
            ));
            return Ok("Available offline".into());
        }
        Task::Folder(name) => {
            d.ensure_folder(&name)?;
        }
        Task::Edit(item, name, folder) => {
            d.edit(&item, &name, &folder)?;
        }
        Task::Trash(item) => {
            d.trash(&item)?;
        }
        Task::Upload(files, folder) => {
            for (index, (file, replace)) in files.iter().enumerate() {
                let _ = tx.send(Update::Progress(
                    format!(
                        "Uploading {} of {} · {}",
                        index + 1,
                        files.len(),
                        file.file_name().unwrap_or_default().to_string_lossy()
                    ),
                    index as f32 / files.len() as f32,
                ));
                if let Err(e) = d.upload(file, &folder, replace.as_deref()) {
                    let _ = d.sync();
                    return Err(format!(
                        "{} of {} uploaded. {}",
                        index,
                        files.len(),
                        message(e.as_ref())
                    )
                    .into());
                }
            }
            d.sync()
                .map_err(|_| "Files uploaded. Sync again to refresh the library.")?;
            let _ = tx.send(Update::Imported(folder));
            return Ok(if files.len() == 1 {
                "Imported 1 file".into()
            } else {
                format!("Imported {} files", files.len())
            });
        }
    }
    d.sync()
        .map_err(|_| "Change saved. Sync again to refresh the library.")?;
    Ok("Library updated".into())
}
fn message(e: &(dyn std::error::Error + 'static)) -> String {
    if let Some(err) = e.downcast_ref::<reqwest::Error>() {
        if err.is_connect() || err.is_timeout() {
            return "Offline. Open downloaded notes or retry Sync.".into();
        }
        return "Network request failed. Please retry.".into();
    }
    e.to_string().chars().take(170).collect()
}
fn confirm(text: &str) -> bool {
    MessageDialog::new()
        .set_title("SNote Reader · Google Drive")
        .set_description(text)
        .set_buttons(MessageButtons::YesNo)
        .show()
        == MessageDialogResult::Yes
}
fn destination(items: &[Item], selected: &str, new: Option<&str>) -> Result<String> {
    if let Some(value) = new {
        let name = value.trim();
        if !crate::drive::section(name) {
            return Err("Enter a valid folder name up to 64 bytes without slashes.".into());
        }
        if items
            .iter()
            .any(|i| i.is_folder && i.name.eq_ignore_ascii_case(name))
        {
            return Err("That folder already exists. Select it under Existing folder.".into());
        }
        return Ok(name.to_owned());
    }
    if !selected.is_empty() && !items.iter().any(|i| i.is_folder && i.name == selected) {
        return Err("This folder is no longer available. Choose another.".into());
    }
    Ok(selected.to_owned())
}

// Keep the original model index for open, move, rename and trash actions.
fn visible_item(item: &Item, folder: &str, query: &str) -> bool {
    if folder.is_empty() {
        if query.is_empty() {
            return item.is_folder || item.folder.is_empty();
        }
    } else if item.is_folder || item.folder != folder {
        return false;
    }
    query.is_empty() || item.name.to_lowercase().contains(query)
}
type Batch = Vec<(PathBuf, Option<String>)>;
fn plan(paths: &[PathBuf], items: &[Item], folder: &str) -> Result<Batch> {
    let mut files = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for path in paths {
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or("Invalid file name.")?;
        crate::drive::key(folder, name)?;
        if !seen.insert(name) {
            return Err("Two selected files have the same name. Rename one first.".into());
        }
        let info = path.metadata().map_err(|_| format!("Cannot read {name}"))?;
        if !info.is_file() || info.len() == 0 {
            return Err(format!("Choose a nonempty file. Check {name}").into());
        }
        let existing = items
            .iter()
            .find(|i| !i.is_folder && i.folder == folder && i.name == name);
        files.push((path.clone(), existing.map(|i| i.id.clone())));
    }
    Ok(files)
}

#[path = "note_files.rs"]
mod note_files;
#[derive(Clone)]
enum NoteTarget {
    Trashed(PathBuf, PathBuf),
    Local(PathBuf),
    Drive(Item),
}
pub struct Cloud {
    note: Option<NoteTarget>,
    deleted: Option<(PathBuf, PathBuf)>,
    catalog: crate::catalog::Catalog,
    tasks: Sender<Task>,
    updates: Receiver<Update>,
    cancel: Arc<AtomicBool>,
    items: Vec<Item>,
    dir: PathBuf,
    locations: Vec<PathBuf>,
    folder: String,
    query: String,
    editor: String,
    pending: Vec<PathBuf>,
}
impl Cloud {
    pub fn new(ui: &Reader) -> Self {
        let (tasks, rx) = mpsc::channel();
        let (tx, updates) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        ui.set_busy(true);
        thread::spawn(move || {
            let Some(local) = crate::state::data_home() else {
                let _ = tx.send(Update::Done("Local app data directory unavailable".into()));
                return;
            };
            let root = PathBuf::from(local).join("SNoteNative").join("Drive");
            let mut d = match Drive::new(root.clone()) {
                Ok(d) => d,
                Err(_) => {
                    let _ = tx.send(Update::Done("Could not initialize Google Drive.".into()));
                    return;
                }
            };
            let _ = tx.send(snapshot(&d));
            if d.session.account.is_empty() {
                let _ = tx.send(Update::Done(if root.join("session.bin").exists() {
                    "Saved sign-in unavailable. Reconnect Google Drive.".into()
                } else {
                    String::new()
                }));
            } else {
                // The cached index is usable even before the network is available.
                let _ = tx.send(Update::Done("Refreshing library…".into()));
                let result = d.sync();
                let _ = tx.send(snapshot(&d));
                let _ = tx.send(Update::Progress(
                    result
                        .map(|_| "Library up to date".into())
                        .unwrap_or_else(|e| message(e.as_ref())),
                    -1.,
                ));
            }
            while let Ok(task) = rx.recv() {
                let result =
                    execute(&mut d, task, &flag, &tx).unwrap_or_else(|e| message(e.as_ref()));
                if tx.send(snapshot(&d)).is_err() {
                    break;
                }
                if tx.send(Update::Done(result)).is_err() {
                    break;
                }
            }
        });
        Self {
            note: None,
            deleted: None,
            catalog: crate::catalog::Catalog::new(),
            tasks,
            updates,
            cancel,
            items: vec![],
            dir: PathBuf::new(),
            locations: vec![],
            folder: String::new(),
            query: String::new(),
            editor: String::new(),
            pending: vec![],
        }
    }
    fn reset(&mut self, ui: &Reader) {
        ui.set_selection(-1);
        ui.set_edit_label("".into());
        ui.set_search("".into());
        self.query.clear();
        self.editor.clear();
    }
    fn list(&mut self, ui: &Reader) {
        ui.set_catalog_dirty(true);
        self.query = ui.get_search().trim().to_lowercase();
        let mut counts = std::collections::HashMap::new();
        for item in self
            .items
            .iter()
            .filter(|item| !item.is_folder && !item.folder.is_empty())
        {
            *counts.entry(item.folder.as_str()).or_insert(0usize) += 1;
        }
        ui.set_folder_name(if self.folder.is_empty() {
            "My library".into()
        } else {
            self.folder.clone().into()
        });
        ui.set_in_folder(!self.folder.is_empty());
        let rows = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| visible_item(item, &self.folder, &self.query))
            .map(|(index, item)| {
                let cached = item.existing(&self.locations).is_some();
                let detail = if item.is_folder {
                    match counts.get(item.name.as_str()).copied().unwrap_or(0) {
                        0 => "Empty folder".into(),
                        1 => "1 file".into(),
                        n => format!("{n} files"),
                    }
                } else {
                    let status = if cached { "Offline copy" } else { "Drive" };
                    format!(
                        "{status}  ·  {}{}",
                        size(item.size),
                        if item.folder.is_empty() || !self.folder.is_empty() {
                            String::new()
                        } else {
                            format!("  ·  {}", item.folder)
                        }
                    )
                };
                DriveRow {
                    index: index as i32,
                    name: item.name.clone().into(),
                    detail: detail.into(),
                    folder: item.is_folder,
                    cached,
                }
            })
            .collect::<Vec<_>>();
        ui.set_entries(ModelRc::from(rows.as_slice()));
    }
    pub fn tick(&mut self, ui: &Reader, app: &mut State) {
        while let Ok(update) = self.updates.try_recv() {
            match update {
                Update::Library(email, dir, items, (location, custom, dirs)) => {
                    ui.set_download_path(location.to_string_lossy().as_ref().into());
                    ui.set_custom_downloads(custom);
                    self.locations = dirs;
                    if dir != self.dir {
                        self.folder.clear();
                        self.reset(ui);
                    }
                    self.dir = dir;
                    self.note = None;
                    ui.set_note_dialog(0);
                    self.items = items;
                    ui.set_signed_in(!email.is_empty());
                    ui.set_email(email.into());
                    if !self
                        .items
                        .iter()
                        .any(|i| i.is_folder && i.name == self.folder)
                    {
                        self.folder.clear();
                    }
                    ui.set_selection(-1);
                    ui.set_edit_label("".into());
                    self.list(ui);
                    if !self.pending.is_empty() {
                        self.destinations(ui);
                    }
                }
                Update::Progress(text, p) => {
                    ui.set_cloud_status(text.into());
                    ui.set_progress(p);
                }
                Update::Open(path, name, id) => {
                    app.open_drive(ui, path, name, id);
                }
                Update::Imported(folder) => {
                    self.reset(ui);
                    self.folder = folder;
                }
                Update::Done(text) => {
                    if ui.get_saving_location() {
                        ui.set_location_status(text.clone().into());
                        ui.set_saving_location(false);
                    }
                    ui.set_cloud_status(text.into());
                    ui.set_progress(-1.);
                    ui.set_busy(false);
                    ui.set_cancellable(false);
                }
            }
        }
        if ui.get_search().trim().to_lowercase() != self.query {
            ui.set_selection(-1);
            self.list(ui);
        }
        if ui.get_library() {
            self.catalog.tick(
                ui,
                app,
                &self.items,
                &self.dir,
                &self.locations,
                &self.folder,
            );
        }
    }
    fn start(&self, ui: &Reader, task: Task, text: &str) {
        self.cancel.store(false, Ordering::Relaxed);
        let cancel = matches!(task, Task::Open(_) | Task::Connect);
        if self.tasks.send(task).is_err() {
            ui.set_cloud_status("Restart the app to retry Drive.".into());
            return;
        }
        ui.set_busy(true);
        ui.set_cancellable(cancel);
        ui.set_cloud_status(text.into());
        ui.set_selection(-1);
        ui.set_edit_label("".into());
    }
    fn destinations(&self, ui: &Reader) {
        let mut folders = vec![slint::SharedString::default()];
        folders.extend(
            self.items
                .iter()
                .filter(|i| i.is_folder)
                .map(|i| slint::SharedString::from(i.name.as_str())),
        );
        ui.set_destinations(ModelRc::from(folders.as_slice()));
    }
    fn clear_import(&mut self, ui: &Reader) {
        self.pending.clear();
        ui.set_import_files(ModelRc::default());
        ui.set_import_error("".into());
        ui.set_new_folder("".into());
    }
    fn submit_import(&mut self, ui: &Reader) -> Result<()> {
        if self.pending.is_empty() {
            return Ok(());
        }
        let new = ui.get_new_folder();
        let folder = destination(
            &self.items,
            ui.get_destination().as_str(),
            ui.get_create_folder().then_some(new.as_str()),
        )?;
        let mut files = plan(&self.pending, &self.items, &folder)?;
        files.retain(|(path, duplicate)| {
            duplicate.is_none()
                || confirm(&format!(
                    "Replace the existing Drive copy of {}? Choose No to skip this file.",
                    path.file_name().unwrap_or_default().to_string_lossy()
                ))
        });
        if files.is_empty() {
            return Err("All files were skipped. Choose another folder or cancel.".into());
        }
        self.clear_import(ui);
        self.start(ui, Task::Upload(files, folder), "Starting import…");
        Ok(())
    }
    fn note_action(&mut self, ui: &Reader, app: &mut State, cmd: &str, index: i32) -> Result<()> {
        if cmd == "note-find-trash" {
            if let Some(dir) = rfd::FileDialog::new()
                .set_title("Choose an existing SNote Trash folder")
                .pick_folder()
            {
                if dir.file_name() != Some("SNote Trash".as_ref())
                    || !dir.symlink_metadata()?.is_dir()
                {
                    return Err("Choose a folder named SNote Trash.".into());
                }
                let parent = dir.parent().ok_or("Missing original folder")?;
                for entry in std::fs::read_dir(&dir)?.flatten() {
                    let p = entry.path();
                    if note_files::validate_trash(&p).is_ok()
                        && app.settings["trash"][p.to_string_lossy().as_ref()].is_null()
                    {
                        app.settings["trash"][p.to_string_lossy().as_ref()] =
                            serde_json::json!(parent.join(entry.file_name()));
                    }
                }
                app.save_library(ui);
            }
            return Ok(());
        }
        if matches!(cmd, "note-restore" | "note-purge") {
            let Some(NoteTarget::Trashed(bin, path)) = self.note.clone() else {
                return Err("Choose a deleted note.".into());
            };
            note_files::validate_trash(&bin)?;
            if bin.parent().and_then(|p| p.parent()) != path.parent()
                || app.settings["trash"][bin.to_string_lossy().as_ref()].as_str() != path.to_str()
            {
                return Err("Invalid trash location.".into());
            }
            if cmd == "note-restore" {
                let mut dest = path.clone();
                let mut n = 1;
                while dest.try_exists()? {
                    dest = path.with_file_name(format!(
                        "{} restored ({n}).{}",
                        path.file_stem().unwrap_or_default().to_string_lossy(),
                        path.extension().unwrap_or_default().to_string_lossy()
                    ));
                    n += 1;
                }
                note_files::relocate(&bin, &dest)?;
                app.relocate_note(ui, &bin, &dest, false);
                ui.set_message(format!("Restored {}", dest.display()).into());
            } else {
                note_files::purge(&bin)?;
                if let Some(obj) = app.settings.as_object_mut() {
                    obj.remove(&crate::state::key(&bin));
                }
                if let Some(obj) = app.settings["trash"].as_object_mut() {
                    obj.remove(bin.to_string_lossy().as_ref());
                }
                app.save_library(ui);
                ui.set_message("Note permanently deleted.".into());
            }
            if self.deleted.as_ref().is_some_and(|(p, _)| *p == bin) {
                self.deleted = None;
                ui.set_note_undo(false);
            }
            self.note = None;
            ui.set_note_dialog(0);
            return Ok(());
        }
        if cmd == "note-undo" {
            if let Some((bin, path)) = self.deleted.clone() {
                note_files::relocate(&bin, &path)?;
                app.relocate_note(ui, &bin, &path, false);
                self.deleted = None;
                ui.set_note_undo(false);
                ui.set_message("Note restored.".into());
            }
            return Ok(());
        }
        if cmd == "note-menu" {
            let card = self
                .catalog
                .card(index)
                .ok_or("Refresh the library first.")?;
            let target = if card.index == -2 {
                let p = self.catalog.local(index).ok_or("Missing trash entry")?;
                let original = PathBuf::from(
                    app.settings["trash"][p.to_string_lossy().as_ref()]
                        .as_str()
                        .ok_or("Missing original location")?,
                );
                ui.set_note_location(original.to_string_lossy().as_ref().into());
                NoteTarget::Trashed(p, original)
            } else if card.index < 0 {
                let p = self.catalog.local(index).ok_or("Missing file path")?;
                ui.set_note_location(p.to_string_lossy().as_ref().into());
                NoteTarget::Local(p)
            } else {
                let i = self
                    .items
                    .get(card.index as usize)
                    .filter(|i| !i.is_folder)
                    .ok_or("Refresh Drive first.")?
                    .clone();
                ui.set_note_location(format!("Google Drive / {}", i.folder).into());
                NoteTarget::Drive(i)
            };
            ui.set_note_drive(card.index >= 0);
            ui.set_note_name(card.title.clone());
            ui.set_note_input(card.title);
            ui.set_note_error("".into());
            ui.set_note_dialog(if card.index == -2 { 4 } else { 1 });
            self.note = Some(target);
            return Ok(());
        }
        let rename = cmd == "note-rename";
        if !rename && cmd != "note-delete" {
            return Ok(());
        }
        let input = ui.get_note_input();
        match self.note.clone().ok_or("Choose a note first.")? {
            NoteTarget::Trashed(_, _) => return Err("Choose Restore or Permanently delete.".into()),
            NoteTarget::Drive(i) => {
                if rename {
                    let name = note_files::filename(&i.name, input.as_str())?;
                    let folder = i.folder.clone();
                    if name != i.name {
                        self.start(ui, Task::Edit(i, name, folder), "Renaming note...");
                    }
                } else {
                    self.start(ui, Task::Trash(i), "Moving to Drive Trash...");
                }
                ui.set_message("".into());
            }
            NoteTarget::Local(path) => {
                if rename {
                    let name = note_files::filename(
                        &path.file_name().unwrap_or_default().to_string_lossy(),
                        input.as_str(),
                    )?;
                    let dest = path.with_file_name(name);
                    note_files::relocate(&path, &dest)?;
                    app.relocate_note(ui, &path, &dest, false);
                    ui.set_message("Note renamed.".into());
                } else {
                    let bin = note_files::trash(&path)?;
                    app.relocate_note(ui, &path, &bin, true);
                    self.deleted = Some((bin, path));
                    ui.set_note_undo(true);
                    ui.set_message("Moved to SNote Trash.".into());
                }
            }
        }
        self.note = None;
        ui.set_note_dialog(0);
        Ok(())
    }
    pub fn command(&mut self, ui: &Reader, app: &mut State, cmd: &str, index: i32) {
        if cmd.starts_with("note-") {
            if !ui.get_library() || ui.get_busy() {
                return;
            }
            if let Err(e) = self.note_action(ui, app, cmd, index) {
                if cmd == "note-find-trash" {
                    ui.set_message(e.to_string().into());
                } else if cmd == "note-undo" {
                    ui.set_message(format!("Restore failed: {e}").into());
                } else {
                    ui.set_note_error(e.to_string().into());
                }
            }
            return;
        }
        if cmd == "local" {
            if let Some(path) = self.catalog.local(index) {
                app.open(ui, path);
            }
            return;
        }
        if cmd == "cancel" {
            self.cancel.store(true, Ordering::Relaxed);
            ui.set_cloud_status("Cancelling…".into());
            return;
        }
        if ui.get_busy() {
            return;
        }
        let item = self.items.get(index as usize).cloned();
        match cmd {
            "downloads" | "default-downloads" => {
                let folder = if cmd == "downloads" {
                    let Some(selected) = rfd::FileDialog::new()
                        .set_title("Choose a folder for offline downloads")
                        .pick_folder()
                    else {
                        return;
                    };
                    Some(selected)
                } else {
                    None
                };
                ui.set_saving_location(true);
                self.start(ui, Task::Downloads(folder), "Checking download location...")
            }
            "connect" => self.start(ui, Task::Connect, "Complete sign-in in your browser…"),
            "sync" => self.start(ui, Task::Sync, "Syncing library…"),
            "logout" => {
                if confirm("Sign out on this PC? Downloaded files will stay on this device.") {
                    self.start(ui, Task::Logout, "Signing out…")
                }
            }
            "back" => {
                self.folder.clear();
                self.reset(ui);
                self.list(ui);
            }
            "open" => {
                if let Some(i) = item {
                    if i.is_folder {
                        self.folder = i.name;
                        self.reset(ui);
                        self.list(ui);
                    } else if let Some(path) = i.existing(&self.locations) {
                        app.open_drive(
                            ui,
                            path,
                            i.name,
                            format!(
                                "{}:{}",
                                self.dir.file_name().unwrap_or_default().to_string_lossy(),
                                i.id
                            ),
                        );
                    } else {
                        self.start(ui, Task::Open(i), "Starting download…")
                    }
                }
            }
            "upload" => {
                let Some(paths) = rfd::FileDialog::new()
                    .add_filter("Notes and PDFs", &["sdocx", "pdf"])
                    .pick_files()
                else {
                    return;
                };
                if paths.is_empty() {
                    return;
                }
                self.pending = paths;
                self.destinations(ui);
                ui.set_destination(self.folder.clone().into());
                ui.set_create_folder(false);
                ui.set_import_error("".into());
                let names = self
                    .pending
                    .iter()
                    .map(|path| {
                        slint::SharedString::from(
                            path.file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .as_ref(),
                        )
                    })
                    .collect::<Vec<_>>();
                ui.set_import_files(ModelRc::from(names.as_slice()));
            }
            "cancel-import" => self.clear_import(ui),
            "confirm-import" => {
                if let Err(err) = self.submit_import(ui) {
                    ui.set_import_error(err.to_string().into());
                }
            }
            "folder" | "rename" | "move" => {
                let (label, value) = match (cmd, item) {
                    ("folder", _) => ("New folder", String::new()),
                    ("move", Some(i)) => ("Destination folder. Leave blank for root.", i.folder),
                    ("rename", Some(i)) if i.is_folder => ("Rename empty folder", i.name),
                    ("rename", Some(i)) => (
                        "Rename note",
                        i.name
                            .rsplit_once('.')
                            .map(|x| x.0)
                            .unwrap_or(&i.name)
                            .to_owned(),
                    ),
                    _ => return,
                };
                self.editor = cmd.into();
                ui.set_selection(-1);
                ui.set_edit_index(index);
                ui.set_edit_value(value.into());
                ui.set_edit_label(label.into());
            }
            "submit" => {
                let value = ui.get_edit_value().trim().to_string();
                if value.is_empty() && self.editor != "move" {
                    ui.set_cloud_status("Enter a name first.".into());
                    return;
                }
                let task = match (self.editor.as_str(), item) {
                    ("folder", _) => Task::Folder(value),
                    ("rename", Some(i)) => {
                        let name = if i.is_folder {
                            value
                        } else {
                            format!(
                                "{}.{}",
                                value,
                                i.name.rsplit('.').next().unwrap_or_default()
                            )
                        };
                        let folder = i.folder.clone();
                        Task::Edit(i, name, folder)
                    }
                    ("move", Some(i)) => Task::Edit(i.clone(), i.name, value),
                    _ => return,
                };
                self.start(ui, task, "Saving…");
            }
            "trash" => {
                if let Some(i) = item {
                    if confirm(&format!("Move “{}” to Google Drive Trash?", i.name)) {
                        self.start(ui, Task::Trash(i), "Moving to Trash…")
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_filters_folder_contents_and_scopes_search() {
        let items = [
            Item {
                name: "TOC".into(),
                is_folder: true,
                ..Item::default()
            },
            Item {
                name: "Lecture.pdf".into(),
                folder: "TOC".into(),
                ..Item::default()
            },
            Item {
                name: "Lecture.pdf".into(),
                ..Item::default()
            },
            Item {
                name: "Lecture.sdocx".into(),
                folder: "OS".into(),
                ..Item::default()
            },
            Item {
                name: "OS".into(),
                is_folder: true,
                ..Item::default()
            },
        ];
        let shown = |folder: &str, q: &str| {
            items
                .iter()
                .enumerate()
                .filter(|(_, i)| visible_item(i, folder, q))
                .map(|(n, _)| n)
                .collect::<Vec<_>>()
        };
        assert_eq!(shown("", ""), [0, 2, 4]);
        assert_eq!(shown("TOC", ""), [1]);
        assert_eq!(shown("", "lec"), [1, 2, 3]);
        assert_eq!(shown("OS", "lec"), [3]);
        assert_eq!(shown("", "toc"), [0]);
        assert!(shown("TOC", "os").is_empty());
    }

    #[test]
    fn choose_destination() {
        let folders = [Item {
            name: "University".into(),
            is_folder: true,
            ..Item::default()
        }];
        assert_eq!(destination(&folders, "", None).unwrap(), "");
        assert_eq!(
            destination(&folders, "University", None).unwrap(),
            "University"
        );
        assert_eq!(
            destination(&folders, "University", Some("  Semester 2  ")).unwrap(),
            "Semester 2"
        );
        for bad in ["university", " ", "foo/bar", ".."] {
            assert!(destination(&folders, "", Some(bad)).is_err());
        }
        assert!(destination(&folders, "Removed", None).is_err());
    }

    #[test]
    fn import_mixed_files_and_scope_conflicts() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("snote-batch-{}", std::process::id()));
        std::fs::create_dir(&dir)?;
        let paths = [dir.join("lecture.sdocx"), dir.join("assignment.pdf")];
        for path in &paths {
            std::fs::write(path, b"test")?;
        }
        let items = [Item {
            name: "lecture.sdocx".into(),
            folder: "University".into(),
            id: "old".into(),
            ..Item::default()
        }];
        std::fs::OpenOptions::new()
            .write(true)
            .open(&paths[0])?
            .set_len(129 * 1024 * 1024)?;
        let existing = plan(&paths, &items, "University")?;
        assert_eq!(existing.len(), 2);
        assert_eq!(existing[0].1.as_deref(), Some("old"));
        assert!(existing[1].1.is_none());
        assert!(plan(&paths, &items, "Other")?.iter().all(|f| f.1.is_none()));
        assert!(plan(&[paths[0].clone(), paths[0].clone()], &items, "").is_err());
        std::fs::remove_file(&paths[1])?;
        assert!(plan(&paths, &items, "Other").is_err());
        std::fs::remove_file(&paths[0])?;
        std::fs::remove_dir(dir)?;
        Ok(())
    }
}
