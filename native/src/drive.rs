use crate::{
    auth::{Session, digest, field, save},
    engine::Result,
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use reqwest::{
    blocking::{Client, RequestBuilder, Response},
    redirect::Policy,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

const FOLDER: &str = "application/vnd.google-apps.folder";
const FIELDS: &str = "id,name,mimeType,version,size,parents,appProperties";

fn valid(s: &str) -> bool {
    !s.trim().is_empty()
        && s != "."
        && s != ".."
        && !s.chars().any(|c| c.is_control() || c == '/' || c == '\\')
}
pub(crate) fn section(s: &str) -> bool {
    valid(s) && s.len() <= 64
}
fn ext(name: &str) -> Option<&'static str> {
    let n = name.to_ascii_lowercase();
    if n.ends_with(".pdf") {
        Some("pdf")
    } else if n.ends_with(".sdocx") {
        Some("sdocx")
    } else {
        None
    }
}
pub(crate) fn key(folder: &str, name: &str) -> Result<String> {
    if (!folder.is_empty() && !section(folder)) || !valid(name) || ext(name).is_none() {
        return Err("Invalid folder or note name.".into());
    }
    let path = if folder.is_empty() {
        name.to_string()
    } else {
        format!("{folder}/{name}")
    };
    let encoded = format!("{}.sdocx", B64.encode(path));
    if encoded.len() > 241 {
        return Err("Note and folder names are too long.".into());
    }
    Ok(digest(encoded))
}
fn safe_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub folder: String,
    pub is_folder: bool,
    pub version: String,
    pub size: u64,
    pub parent: String,
}
impl Item {
    fn parse(raw: &Value) -> Option<Self> {
        let id = field(raw, "id").ok()?;
        if !safe_id(&id) {
            return None;
        }
        let name = field(raw, "name").ok()?;
        let props = &raw["appProperties"];
        let parent = raw["parents"][0].as_str().unwrap_or_default().to_owned();
        let folder = props["notesReaderSection"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        let is_folder = raw["mimeType"] == FOLDER;
        if is_folder {
            if !section(&name) || props["notesReaderSectionId"] != digest(&name) {
                return None;
            }
        } else if props["notesReaderKey"] != key(&folder, &name).ok()? {
            return None;
        }
        Some(Self {
            id,
            name,
            folder,
            parent,
            is_folder,
            version: raw["version"].as_str().unwrap_or_default().into(),
            size: raw["size"]
                .as_str()
                .and_then(|n| n.parse().ok())
                .unwrap_or(0),
        })
    }
    pub fn cache(&self, dir: &Path) -> PathBuf {
        dir.join(format!(
            "{}.{}",
            digest(format!("{}:{}", self.id, self.version)),
            ext(&self.name).unwrap_or("bin")
        ))
    }
    pub fn existing(&self, dirs: &[PathBuf]) -> Option<PathBuf> {
        dirs.iter().find(|d| self.cached(d)).map(|d| self.cache(d))
    }
    pub fn cached(&self, dir: &Path) -> bool {
        !self.is_folder
            && self.cache(dir).metadata().is_ok_and(|m| {
                m.is_file()
                    && m.len() > 0
                    && (self.size == 0
                        || m.len() == self.size
                        || self.cache(dir).with_extension("sdocx.edited").is_file())
            })
    }
}
// The library index and credentials always stay in the application data directory.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Downloads {
    current: Option<PathBuf>,
    previous: Vec<PathBuf>,
}
impl Downloads {
    fn load(root: &Path) -> Self {
        fs::read(root.join("downloads.json"))
            .ok()
            .and_then(|data| serde_json::from_slice::<Self>(&data).ok())
            .filter(|s| s.current.iter().chain(&s.previous).all(|p| p.is_absolute()))
            .unwrap_or_default()
    }
    fn change(&mut self, root: &Path, folder: Option<PathBuf>) -> Result<()> {
        if let Some(path) = &folder {
            if !path.is_absolute() || !path.is_dir() {
                return Err("Choose an existing folder.".into());
            }
            let probe = path.join(format!(".snote-write-check-{}", std::process::id()));
            drop(
                fs::File::create_new(&probe)
                    .map_err(|_| "Cannot write here. Choose a writable folder.")?,
            );
            fs::remove_file(probe)?;
        }
        let mut next = self.clone();
        next.previous.retain(|p| Some(p) != folder.as_ref());
        if let Some(old) = &self.current {
            if Some(old) != folder.as_ref() {
                next.previous.insert(0, old.clone());
            }
        }
        next.current = folder;
        save(&root.join("downloads.json"), &serde_json::to_vec(&next)?)?;
        *self = next;
        Ok(())
    }
    fn dirs(&self, account_dir: &Path) -> Vec<PathBuf> {
        let Some(account) = account_dir.file_name() else {
            return vec![];
        };
        let mut dirs = vec![
            self.current
                .as_ref()
                .map(|p| p.join(account))
                .unwrap_or_else(|| account_dir.to_owned()),
        ];
        if dirs[0] != account_dir {
            dirs.push(account_dir.to_owned());
        }
        dirs.extend(self.previous.iter().map(|p| p.join(account)));
        dirs
    }
}
pub struct Drive {
    downloads: Downloads,
    pub session: Session,
    pub items: Vec<Item>,
    pub dir: PathBuf,
    root: PathBuf,
    http: Client,
    api: String,
    upload_url: String,
}
impl Drive {
    pub fn new(root: PathBuf) -> Result<Self> {
        let http = Client::builder()
            .connect_timeout(Duration::from_secs(12))
            .timeout(Duration::from_secs(90))
            .redirect(Policy::none())
            .build()?;
        let session = Session::load(&root).unwrap_or_default();
        let dir = root.join(digest(&session.account));
        let items = if session.account.is_empty() {
            vec![]
        } else {
            fs::read(dir.join("library.json"))
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default()
        };
        Ok(Self {
            downloads: Downloads::load(&root),
            root,
            dir,
            http,
            items,
            session,
            api: "https://www.googleapis.com/drive/v3".into(),
            upload_url: "https://www.googleapis.com/upload/drive/v3/files".into(),
        })
    }
    pub fn locations(&self) -> (PathBuf, bool, Vec<PathBuf>) {
        (
            self.downloads
                .current
                .clone()
                .unwrap_or_else(|| self.root.clone()),
            self.downloads.current.is_some(),
            self.downloads.dirs(&self.dir),
        )
    }
    pub fn set_downloads(&mut self, folder: Option<PathBuf>) -> Result<()> {
        self.downloads.change(&self.root, folder)
    }
    pub fn connect(&mut self, cancel: &AtomicBool) -> Result<()> {
        let mut next = Session::default();
        next.exchange(&self.http, true, cancel)?;
        let user: Value = checked(
            self.http
                .get(format!("{}/about", self.api))
                .query(&[("fields", "user(permissionId,emailAddress)")])
                .bearer_auth(&next.access)
                .send()?,
        )?
        .json()?;
        next.account = digest(format!("drive:{}", field(&user["user"], "permissionId")?));
        next.email = field(&user["user"], "emailAddress").unwrap_or("Google Drive".into());
        next.store(&self.root)?;
        self.dir = self.root.join(digest(&next.account));
        self.session = next;
        self.items.clear();
        self.sync()
    }
    pub fn disconnect(&mut self) -> Result<()> {
        Session::forget(&self.root)?;
        self.session = Session::default();
        self.items.clear();
        self.dir = PathBuf::new();
        Ok(())
    }
    fn refresh(&mut self) -> Result<()> {
        if self.session.account.is_empty() {
            return Err("Connect Google Drive first.".into());
        }
        self.session
            .exchange(&self.http, false, &AtomicBool::new(false))?;
        self.session.store(&self.root)
    }
    fn send(&mut self, req: RequestBuilder) -> Result<Response> {
        if self.session.expired() {
            self.refresh()?;
        }
        let retry = req.try_clone();
        let response = req.bearer_auth(&self.session.access).send()?;
        if response.status().as_u16() == 401
            && let Some(r) = retry
        {
            self.refresh()?;
            return checked(r.bearer_auth(&self.session.access).send()?);
        }
        checked(response)
    }
    fn files(&self) -> String {
        format!("{}/files", self.api)
    }
    fn endpoint(&self, id: &str) -> Result<String> {
        if !safe_id(id) {
            return Err("Invalid Drive identifier.".into());
        }
        Ok(format!("{}/{}", self.files(), id))
    }
    fn list(&mut self, query: &str) -> Result<Vec<Value>> {
        let mut out = vec![];
        let mut token = String::new();
        loop {
            let mut req = self.http.get(self.files()).query(&[
                ("q", format!("trashed = false and {query}")),
                ("fields", format!("nextPageToken,files({FIELDS})")),
                ("pageSize", "1000".into()),
            ]);
            if !token.is_empty() {
                req = req.query(&[("pageToken", &token)])
            }
            let page: Value = self.send(req)?.json()?;
            out.extend(
                page["files"]
                    .as_array()
                    .ok_or("Drive returned an incomplete listing")?
                    .iter()
                    .cloned(),
            );
            let Some(next) = page["nextPageToken"].as_str().filter(|s| !s.is_empty()) else {
                break;
            };
            if next == token {
                return Err("Drive returned a repeated page token.".into());
            }
            token = next.to_owned();
        }
        Ok(out)
    }
    pub fn sync(&mut self) -> Result<()> {
        let rows = self.list("mimeType != 'application/vnd.google-apps.shortcut'")?;
        self.items = rows.iter().filter_map(Item::parse).collect();
        self.items
            .sort_by_cached_key(|item| (!item.is_folder, item.name.to_lowercase()));
        save(
            &self.dir.join("library.json"),
            &serde_json::to_vec(&self.items)?,
        )
    }
    fn folder(
        &mut self,
        name: &str,
        marker: &str,
        value: &str,
        parent: Option<&str>,
    ) -> Result<String> {
        let mut q = format!(
            "mimeType='{FOLDER}' and appProperties has {{key='{marker}' and value='{value}'}}"
        );
        let mut body = json!({"name":name,"mimeType":FOLDER,"appProperties":{(marker):value}});
        if let Some(p) = parent {
            if !safe_id(p) {
                return Err("Invalid parent folder.".into());
            }
            q += &format!(" and '{p}' in parents");
            body["parents"] = json!([p]);
        }
        if let Some(entry) = self.list(&q)?.first() {
            return field(entry, "id");
        }
        let res = self.send(
            self.http
                .post(self.files())
                .json(&body)
                .query(&[("fields", "id")]),
        )?;
        field(&res.json()?, "id")
    }
    pub fn ensure_folder(&mut self, name: &str) -> Result<String> {
        if !name.is_empty() && !section(name) {
            return Err("Use a folder name up to 64 bytes without slashes.".into());
        }
        let root = self.folder("SNote Reader", "notesReaderFolder", "1", None)?;
        if name.is_empty() {
            return Ok(root);
        }
        self.folder(name, "notesReaderSectionId", &digest(name), Some(&root))
    }
    fn duplicate(&mut self, hash: &str) -> Result<Vec<Value>> {
        self.list(&format!(
            "appProperties has {{key='notesReaderKey' and value='{hash}'}}"
        ))
    }
    pub fn upload(&mut self, path: &Path, folder: &str, replace: Option<&str>) -> Result<()> {
        let name = path
            .file_name()
            .and_then(|x| x.to_str())
            .ok_or("Invalid file name")?;
        let hash = key(folder, name)?;
        let file = fs::File::open(path)?;
        let size = file.metadata()?.len();
        if size == 0 {
            return Err("Choose a nonempty file.".into());
        }
        let matches = self.duplicate(&hash)?;
        let mime = if ext(name) == Some("pdf") {
            "application/pdf"
        } else {
            "application/octet-stream"
        };
        let mut meta = json!({"name":name,"mimeType":mime,"appProperties":{"notesReaderKey":hash,"notesReaderSection":folder}});
        let req = match (matches.as_slice(), replace) {
            ([], None) => {
                meta["parents"] = json!([self.ensure_folder(folder)?]);
                self.http.post(&self.upload_url)
            }
            ([item], Some(id)) if item["id"] == id && safe_id(id) => {
                self.http.patch(format!("{}/{id}", self.upload_url))
            }
            _ => return Err("A file changed or already exists. Sync before replacing it.".into()),
        };
        let response = self.send(
            req.query(&[("uploadType", "resumable")])
                .json(&meta)
                .header("X-Upload-Content-Type", mime)
                .header("X-Upload-Content-Length", size),
        )?;
        let location = url::Url::parse(
            response
                .headers()
                .get("location")
                .ok_or("Missing upload destination")?
                .to_str()?,
        )?;
        if location.origin() != url::Url::parse(&self.upload_url)?.origin() {
            return Err("Unexpected upload destination.".into());
        }
        self.send(
            self.http
                .put(location)
                .timeout(Duration::from_secs(600))
                .body(file)
                .header("Content-Type", mime)
                .header("Content-Length", size),
        )?;
        Ok(())
    }
    pub fn edit(&mut self, item: &Item, name: &str, folder: &str) -> Result<()> {
        let url = self.endpoint(&item.id)?;
        if item.is_folder {
            if !section(name) {
                return Err("Invalid folder name.".into());
            }
            self.require_empty(item)?;
            if self
                .items
                .iter()
                .any(|i| i.is_folder && i.name == name && i.id != item.id)
            {
                return Err("A folder with that name exists.".into());
            }
            self.send(self.http.patch(url).json(
                &json!({"name":name,"appProperties":{"notesReaderSectionId":digest(name)}}),
            ))?;
        } else {
            let hash = key(folder, name)?;
            if self.duplicate(&hash)?.iter().any(|v| v["id"] != item.id) {
                return Err("That name is already in use.".into());
            }
            let mut req = self.http.patch(url);
            if folder != item.folder {
                let to = self.ensure_folder(folder)?;
                req = req.query(&[("addParents", to)]);
                if !item.parent.is_empty() {
                    req = req.query(&[("removeParents", &item.parent)])
                }
            }
            self.send(req.json(&json!({"name":name,"appProperties":{"notesReaderSection":folder,"notesReaderKey":hash}})))?;
        }
        Ok(())
    }
    fn require_empty(&mut self, item: &Item) -> Result<()> {
        if self
            .items
            .iter()
            .any(|n| !n.is_folder && n.folder == item.name)
            || !self.list(&format!("'{}' in parents", item.id))?.is_empty()
        {
            return Err("Move the notes out of this folder first.".into());
        }
        Ok(())
    }
    pub fn trash(&mut self, item: &Item) -> Result<()> {
        let url = self.endpoint(&item.id)?;
        if item.is_folder {
            self.require_empty(item)?;
        }
        self.send(self.http.patch(url).json(&json!({"trashed":true})))?;
        Ok(())
    }
    pub fn download(
        &mut self,
        item: &Item,
        cancel: &AtomicBool,
        mut report: impl FnMut(u64, u64),
    ) -> Result<PathBuf> {
        let dirs = self.downloads.dirs(&self.dir);
        if let Some(path) = item.existing(&dirs) {
            return Ok(path);
        }
        let dir = dirs.first().ok_or("Connect Google Drive first.")?;
        if self.downloads.current.as_ref().is_some_and(|p| !p.is_dir()) {
            return Err("Download folder unavailable. Choose another in Settings.".into());
        }
        fs::create_dir_all(dir)?;
        let path = item.cache(dir);
        report(0, item.size);
        let mut response = self.send(
            self.http
                .get(self.endpoint(&item.id)?)
                .query(&[("alt", "media")])
                .timeout(Duration::from_secs(600)),
        )?;
        let size = response.content_length().unwrap_or(item.size);
        if item.size != 0 && size != item.size {
            return Err("File changed on Drive. Sync and try again.".into());
        }
        let tmp = path.with_extension(format!("{}.partial", std::process::id()));
        let result = (|| -> Result<()> {
            let mut file = fs::File::create(&tmp)?;
            let mut buf = [0; 65536];
            let mut done = 0;
            loop {
                if cancel.load(Ordering::Relaxed) {
                    return Err("Download cancelled.".into());
                }
                let n = response.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                done += n as u64;
                if size != 0 && done > size {
                    return Err("File changed on Drive. Sync and try again.".into());
                }
                file.write_all(&buf[..n])?;
                report(done, size);
            }
            if done == 0 || (size != 0 && done != size) {
                return Err("Incomplete download. Please retry.".into());
            }
            file.sync_all()?;
            drop(file);
            fs::rename(&tmp, &path)?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        result?;
        Ok(path)
    }
}
fn checked(response: Response) -> Result<Response> {
    if response.status().is_success() {
        return Ok(response);
    }
    let code = response.status();
    let raw = response.json::<Value>().unwrap_or_default();
    let message = raw["error"]["message"].as_str().unwrap_or("Please retry.");
    Err(format!("Google Drive {code}. {message}").into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader},
        net::TcpListener,
        thread,
    };
    #[test]
    fn android_keys() {
        assert_eq!(
            key("College", "Lecture.sdocx").unwrap(),
            "ZG0SuzuREpV0Q5nFgCBxX34FmP9wZZbuRNhMMdAE6Mk"
        );
        assert!(key("bad/folder", "fake.pdf").is_err());
        assert!(key("", "test.exe").is_err());
        assert!(Item::parse(&json!({"id":"ignored","name":"other.pdf"})).is_none());
    }
    #[test]
    fn download_locations() -> Result<()> {
        let temp = std::env::temp_dir().join(format!("snote-location-{}", std::process::id()));
        let root = temp.join("settings");
        let account = root.join("account");
        let custom = temp.join("Offline notes");
        fs::create_dir_all(&custom)?;
        let mut prefs = Downloads::default();
        prefs.change(&root, Some(custom.clone()))?;
        let mut prefs = Downloads::load(&root);
        assert_eq!(prefs.dirs(&account)[0], custom.join("account"));
        assert!(prefs.change(&root, Some(temp.join("missing"))).is_err());
        assert_eq!(prefs.current.as_ref(), Some(&custom));
        let note = Item {
            name: "test.pdf".into(),
            size: 3,
            ..Item::default()
        };
        let custom_file = note.cache(&custom.join("account"));
        fs::create_dir_all(custom.join("account"))?;
        fs::write(&custom_file, b"pdf")?;
        prefs.change(&root, None)?;
        let dirs = Downloads::load(&root).dirs(&account);
        assert_eq!(dirs[0], account);
        assert_eq!(note.existing(&dirs), Some(custom_file.clone()));
        assert!(
            note.existing(&prefs.dirs(&root.join("different")))
                .is_none()
        );
        let edited = Item { name: "sample.sdocx".into(), size: 4, ..Item::default() };
        let downloaded = edited.cache(&custom.join("account"));
        fs::write(&downloaded,b"locally edited")?;
        assert!(edited.existing(&dirs).is_none());
        let marker = downloaded.with_extension("sdocx.edited");
        fs::write(&marker, b"")?;
        assert_eq!(edited.existing(&dirs),Some(downloaded.clone()));
        fs::remove_file(marker)?;
        fs::remove_file(downloaded)?;
        fs::remove_file(custom_file)?;
        fs::remove_file(root.join("downloads.json"))?;
        for path in [custom.join("account"), custom, root, temp] {
            fs::remove_dir(path)?;
        }
        Ok(())
    }
    #[test]
    fn simulated_drive() -> Result<()> {
        simulate_transfer(6)
    }
    #[test]
    #[ignore = "uses 258 MiB of temporary disk space"]
    fn large_drive_transfer() -> Result<()> {
        simulate_transfer(129 * 1024 * 1024)
    }
    fn simulate_transfer(transfer_size: u64) -> Result<()> {
        let server = TcpListener::bind("127.0.0.1:0")?;
        let base = format!("http://{}", server.local_addr()?);
        let root = std::env::temp_dir().join(format!(
            "native-test-{}-{}",
            std::process::id(),
            server.local_addr()?.port()
        ));
        let mut drive = Drive::new(root.clone())?;
        drive.http = Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(60))
            .build()?;
        drive.api = base.clone();
        drive.upload_url = format!("{base}/upload");
        drive.session = Session::mock();
        drive.dir = root.join("mock");
        let note = json!({"name":"test.pdf","id":"note","version":"1","size":transfer_size.to_string(),"parents":["root"],"appProperties":{"notesReaderKey":key("","test.pdf")?}});
        let folder = json!({"id":"dir","name":"College","mimeType":FOLDER,"appProperties":{"notesReaderSectionId":digest("College")}});
        let empty = json!({"files":[]}).to_string();
        let existing = json!({"files":[{"id":"root"}]}).to_string();
        let sequence = vec![
            (
                "GET /files?",
                json!({"files":[folder],"nextPageToken":"second"}).to_string(),
            ),
            ("GET /files?", json!({"files":[note]}).to_string()),
            ("GET /files/note?", String::from("abcdef")),
            ("GET /files?", empty.clone()),
            ("GET /files?", existing.clone()),
            ("POST /upload?", String::new()),
            ("PUT /session", String::from("{}")),
            ("GET /files?", empty.clone()),
            ("GET /files?", existing.clone()),
            ("GET /files?", json!({"files":[{"id":"dir"}]}).to_string()),
            ("PATCH /files/note?", String::from("{}")),
            ("PATCH /files/note ", String::from("{}")),
            ("GET /files?", existing.clone()),
            ("GET /files?", empty.clone()),
            ("POST /files?", json!({"id":"newfolder"}).to_string()),
            ("GET /files/note?", String::from("abc")),
            ("GET /files/note?", String::from("abcdef")),
        ];
        let handle = thread::spawn(move || {
            for (n, (expected, body)) in sequence.into_iter().enumerate() {
                let (mut stream, _) = server.accept().unwrap();
                let mut request = BufReader::new(&stream);
                let mut head = String::new();
                while !head.ends_with("\r\n\r\n") {
                    assert!(request.read_line(&mut head).unwrap() > 0);
                }
                assert!(head.starts_with(expected), "Request {n}: {head}");
                assert!(
                    head.to_lowercase()
                        .contains("authorization: bearer mock-token")
                );
                let length = head
                    .to_lowercase()
                    .lines()
                    .find_map(|s| {
                        s.strip_prefix("content-length: ")
                            .and_then(|v| v.parse::<usize>().ok())
                    })
                    .unwrap_or(0);
                if n == 2 && transfer_size > 6 {
                    write!(stream,"HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {transfer_size}\r\n\r\n").unwrap();
                    std::io::copy(&mut std::io::repeat(42).take(transfer_size), &mut stream)
                        .unwrap();
                    continue;
                }
                if n == 6 && transfer_size > 6 {
                    assert_eq!(length as u64, transfer_size);
                    assert_eq!(
                        std::io::copy(&mut request.take(transfer_size), &mut std::io::sink())
                            .unwrap(),
                        transfer_size
                    );
                    write!(
                        stream,
                        "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: 2\r\n\r\n{{}}"
                    )
                    .unwrap();
                    continue;
                }
                let mut bytes = vec![0; length];
                request.read_exact(&mut bytes).unwrap();
                if n == 1 {
                    assert!(head.contains("pageToken=second"))
                }
                if n == 5 {
                    assert_eq!(
                        serde_json::from_slice::<Value>(&bytes).unwrap()["parents"][0],
                        "root"
                    )
                }
                if n == 6 {
                    assert_eq!(bytes, b"abcdef")
                }
                if n == 10 {
                    assert!(head.contains("addParents=dir") && head.contains("removeParents=root"));
                    assert_eq!(
                        serde_json::from_slice::<Value>(&bytes).unwrap()["appProperties"]["notesReaderKey"],
                        key("College", "renamed.pdf").unwrap()
                    );
                }
                if n == 11 {
                    assert_eq!(
                        serde_json::from_slice::<Value>(&bytes).unwrap()["trashed"],
                        true
                    )
                }
                let extra = if n == 5 {
                    format!("Location: {base}/session\r\n")
                } else {
                    String::new()
                };
                write!(stream,"HTTP/1.1 200 OK\r\nConnection: close\r\n{extra}Content-Length: {}\r\n\r\n{body}",body.len()).unwrap();
            }
        });
        drive.sync()?;
        assert_eq!(drive.items.len(), 2);
        assert!(drive.items[0].is_folder);
        let mut item = drive.items[1].clone();
        let cancel = AtomicBool::new(false);
        let custom = root.join("Custom offline files");
        fs::create_dir(&custom)?;
        drive.set_downloads(Some(custom.clone()))?;
        let mut progress = vec![];
        let cached = drive.download(&item, &cancel, |a, b| progress.push((a, b)))?;
        assert_eq!(cached, item.cache(&custom.join("mock")));
        assert!(drive.dir.join("library.json").is_file());
        assert!(!custom.join("mock/library.json").exists());
        drive.set_downloads(None)?;
        assert_eq!(progress.last(), Some(&(transfer_size, transfer_size)));
        assert_eq!(
            drive.download(&item, &cancel, |_, _| panic!("cached file fetched again"))?,
            cached
        );
        let upload = root.join("upload.pdf");
        fs::copy(&cached, &upload)?;
        drive.upload(&upload, "", None)?;
        drive.edit(&item, "renamed.pdf", "College")?;
        drive.trash(&item)?;
        assert_eq!(drive.ensure_folder("Other")?, "newfolder");
        item.size = 6;
        item.version = "2".into();
        assert!(drive.download(&item, &cancel, |_, _| {}).is_err());
        assert!(!item.cached(&drive.dir));
        cancel.store(true, Ordering::Relaxed);
        assert!(drive.download(&item, &cancel, |_, _| {}).is_err());
        assert!(!item.cached(&drive.dir));
        handle.join().unwrap();
        assert_eq!(fs::metadata(&cached)?.len(), transfer_size);
        if transfer_size == 6 {
            assert_eq!(fs::read(&cached)?, b"abcdef");
        }
        for f in [cached, upload, drive.dir.join("library.json")] {
            fs::remove_file(f)?
        }
        fs::remove_file(root.join("downloads.json"))?;
        fs::remove_dir(custom.join("mock"))?;
        fs::remove_dir(custom)?;
        fs::remove_dir(drive.dir)?;
        fs::remove_dir(root)?;
        Ok(())
    }
}
