use crate::engine::Result;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use reqwest::blocking::Client;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
#[cfg(windows)]
use std::ptr::{null, null_mut};
use std::{
    fs,
    io::{Read, Write},
    net::TcpListener,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use url::Url;
#[cfg(windows)]
use windows_sys::Win32::{
    Foundation::LocalFree,
    Security::Cryptography::{CRYPT_INTEGER_BLOB, CryptProtectData, CryptUnprotectData},
    UI::Shell::ShellExecuteW,
};

pub const SCOPE: &str = "https://www.googleapis.com/auth/drive.file";
const TOKEN: &str = "https://oauth2.googleapis.com/token";
pub fn digest(bytes: impl AsRef<[u8]>) -> String {
    B64.encode(Sha256::digest(bytes))
}
fn nonce() -> Result<String> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|_| "System random generator unavailable")?;
    Ok(B64.encode(bytes))
}
#[cfg(windows)]
fn crypt(input: &[u8], protect: bool) -> Result<Vec<u8>> {
    let src = CRYPT_INTEGER_BLOB {
        cbData: input.len().try_into()?,
        pbData: input.as_ptr().cast_mut(),
    };
    let mut dst = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: null_mut(),
    };
    // DPAPI owns the result buffer. Copy it before releasing it with LocalFree.
    unsafe {
        let ok = if protect {
            CryptProtectData(&src, null(), null(), null(), null(), 1, &mut dst)
        } else {
            CryptUnprotectData(&src, null_mut(), null(), null(), null(), 1, &mut dst)
        };
        if ok == 0 {
            return Err("Cannot read or protect sign-in. Reconnect Google Drive.".into());
        }
        let value = std::slice::from_raw_parts(dst.pbData, dst.cbData as usize).to_vec();
        LocalFree(dst.pbData.cast());
        Ok(value)
    }
}
pub fn save(path: &Path, data: &[u8]) -> Result<()> {
    fs::create_dir_all(path.parent().ok_or("Missing storage path")?)?;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, data)?;
    fs::rename(&tmp, path)?;
    Ok(())
}
fn callback(line: &str, state: &str) -> Option<std::result::Result<String, &'static str>> {
    let path = line.strip_prefix("GET ")?.split_whitespace().next()?;
    if !path.starts_with("/?") {
        return None;
    }
    let u = Url::parse(&format!("http://127.0.0.1{path}")).ok()?;
    let param = |key: &str| {
        u.query_pairs()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.into_owned())
    };
    if param("state")?.as_str() != state {
        return None;
    }
    Some(
        param("code")
            .filter(|s| !s.is_empty())
            .ok_or("Google sign-in was declined."),
    )
}
fn authorize(client: &str, cancel: &AtomicBool) -> Result<(String, String, String)> {
    let server = TcpListener::bind("127.0.0.1:0")?;
    server.set_nonblocking(true)?;
    let redirect = format!("http://{}/", server.local_addr()?);
    let state = nonce()?;
    let verifier = nonce()?;
    let mut url = Url::parse("https://accounts.google.com/o/oauth2/v2/auth")?;
    url.query_pairs_mut().extend_pairs([
        ("client_id", client),
        ("response_type", "code"),
        ("scope", SCOPE),
        ("state", &state),
        ("redirect_uri", &redirect),
        ("code_challenge", &digest(&verifier)),
        ("code_challenge_method", "S256"),
        ("access_type", "offline"),
        ("prompt", "consent select_account"),
    ]);
    #[cfg(target_os = "linux")]
    {
        let mut opener = std::process::Command::new("xdg-open")
            .arg(url.as_str())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|_| "Install xdg-utils to open your browser.")?;
        std::thread::spawn(move || {
            let _ = opener.wait();
        });
    }
    #[cfg(windows)]
    {
        let wide: Vec<_> = url.as_str().encode_utf16().chain([0]).collect();
        if unsafe { ShellExecuteW(null_mut(), null(), wide.as_ptr(), null(), null(), 1) } as isize
            <= 32
        {
            return Err("Could not open your default browser.".into());
        }
    }
    let deadline = Instant::now() + Duration::from_secs(180);
    while Instant::now() < deadline {
        if cancel.load(Ordering::Relaxed) {
            return Err("Sign-in cancelled.".into());
        }
        let mut stream = match server.accept() {
            Ok((stream, _)) => stream,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(80));
                continue;
            }
            Err(e) => return Err(e.into()),
        };
        stream.set_read_timeout(Some(Duration::from_secs(2)))?;
        let mut buf = [0; 8192];
        let mut n = 0;
        while n < buf.len() && !buf[..n].contains(&b'\n') {
            match stream.read(&mut buf[n..]) {
                Ok(0) | Err(_) => break,
                Ok(k) => n += k,
            }
        }
        let result = callback(&String::from_utf8_lossy(&buf[..n]), &state);
        let msg = match &result {
            Some(Ok(_)) => "Return to SNote Reader to finish connecting.",
            Some(Err(_)) => "Sign-in cancelled.",
            None => "Invalid sign-in request.",
        };
        let _ = write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nCache-Control: no-store\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",
            msg.len(),
            msg
        );
        if let Some(code) = result {
            return Ok((code?, verifier, redirect));
        }
    }
    Err("Sign-in timed out. Please reconnect.".into())
}

#[derive(Default)]
pub struct Session {
    pub account: String,
    pub email: String,
    pub access: String,
    refresh: String,
    deadline: Option<Instant>,
}
impl Session {
    pub fn load(root: &Path) -> Result<Self> {
        let marker = fs::read(root.join("session.bin"))?;
        #[cfg(windows)]
        let data = crypt(&marker, false)?;
        #[cfg(target_os = "linux")]
        let data = secret("lookup", std::str::from_utf8(&marker)?, None)?;
        let v: Value = serde_json::from_slice(&data)?;
        Ok(Self {
            account: field(&v, "account")?,
            email: field(&v, "email")?,
            refresh: field(&v, "refresh")?,
            ..Self::default()
        })
    }
    pub fn store(&self, root: &Path) -> Result<()> {
        let data = json!({"account":self.account,"email":self.email,"refresh":self.refresh});
        #[cfg(target_os = "linux")]
        {
            let path = root.join("session.bin");
            let previous = fs::read_to_string(&path).ok();
            let id = nonce()?;
            secret("store", &id, Some(&serde_json::to_vec(&data)?))?;
            if let Err(e) = save(&path, id.as_bytes()) {
                let _ = secret("clear", &id, None);
                return Err(e);
            }
            if let Some(old) = previous {
                let _ = secret("clear", &old, None);
            }
            Ok(())
        }
        #[cfg(windows)]
        save(
            &root.join("session.bin"),
            &crypt(&serde_json::to_vec(&data)?, true)?,
        )
    }
    pub fn forget(root: &Path) -> Result<()> {
        let path = root.join("session.bin");
        if path.exists() {
            #[cfg(target_os = "linux")]
            secret("clear", &fs::read_to_string(&path)?, None)?;
            fs::remove_file(path)?;
        }
        Ok(())
    }
    pub fn expired(&self) -> bool {
        self.deadline.is_none_or(|t| Instant::now() >= t)
    }
    pub fn exchange(&mut self, http: &Client, login: bool, cancel: &AtomicBool) -> Result<()> {
        let cfg = client_file()?;
        let client = field(&cfg["installed"], "client_id")?;
        let secret = field(&cfg["installed"], "client_secret")?;
        let mut form = vec![("client_id", client.clone()), ("client_secret", secret)];
        if login {
            let (code, verifier, redirect) = authorize(&client, cancel)?;
            form.extend([
                ("code", code),
                ("code_verifier", verifier),
                ("redirect_uri", redirect),
                ("grant_type", "authorization_code".into()),
            ]);
        } else {
            form.extend([
                ("refresh_token", self.refresh.clone()),
                ("grant_type", "refresh_token".into()),
            ]);
        }
        let res = http.post(TOKEN).form(&form).send()?;
        if !res.status().is_success() {
            return Err("Sign-in expired or rejected. Reconnect Google Drive.".into());
        }
        let v: Value = res.json()?;
        self.access = field(&v, "access_token")?;
        if let Ok(r) = field(&v, "refresh_token") {
            self.refresh = r;
        }
        if self.refresh.is_empty() {
            return Err("Google did not return a refresh token. Reconnect.".into());
        }
        self.deadline = Some(
            Instant::now()
                + Duration::from_secs(v["expires_in"].as_u64().unwrap_or(3600).saturating_sub(60)),
        );
        Ok(())
    }
    #[cfg(test)]
    pub fn mock() -> Self {
        Self {
            account: "mock".into(),
            email: "example@example.test".into(),
            access: "mock-token".into(),
            refresh: "test".into(),
            deadline: Some(Instant::now() + Duration::from_secs(300)),
        }
    }
}
fn client_file() -> Result<Value> {
    let bundled = include_str!(concat!(env!("OUT_DIR"), "/client.json"));
    if bundled != "null" {
        return Ok(serde_json::from_str(bundled)?);
    }
    let path: PathBuf = if let Some(path) = std::env::var_os("SNOTE_CLIENT_FILE") {
        path.into()
    } else {
        crate::state::data_home()
            .map(|base| base.join("SNoteNative").join("client.json"))
            .filter(|file| file.is_file())
            .unwrap_or(std::env::current_exe()?.with_file_name("client.json"))
    };
    let raw = fs::read_to_string(path)
        .map_err(|_| "Missing client.json. Set SNOTE_CLIENT_FILE to your Desktop OAuth JSON.")?;
    let v: Value = serde_json::from_str(raw.trim_start_matches('\u{feff}'))?;
    if !field(&v["installed"], "client_id")?.ends_with(".apps.googleusercontent.com") {
        return Err("A Desktop OAuth client is required.".into());
    }
    Ok(v)
}
pub fn field(v: &Value, k: &str) -> Result<String> {
    Ok(v[k]
        .as_str()
        .filter(|x| !x.is_empty())
        .ok_or_else(|| format!("Missing {k} in Google response or configuration"))?
        .into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn login_callback() {
        assert_eq!(
            callback("GET /?state=abc&code=a%2Fb HTTP/1.1", "abc"),
            Some(Ok("a/b".into()))
        );
        assert!(callback("GET /?state=X&code=secret HTTP/1.1", "abc").is_none());
        assert!(
            callback("GET /?state=abc&error=access_denied HTTP/1.1", "abc")
                .unwrap()
                .is_err()
        );
    }
    #[cfg_attr(target_os = "linux", ignore = "requires unlocked Secret Service")]
    #[test]
    fn restart_protected_session() {
        let path = std::env::temp_dir().join(format!(
            "snote-auth-{}-{}",
            std::process::id(),
            nonce().unwrap()
        ));
        let session = Session::mock();
        session.store(&path).unwrap();
        let restored = Session::load(&path).unwrap();
        assert!(restored.access.is_empty() && restored.expired());
        assert_eq!(restored.refresh, session.refresh);
        assert_eq!(restored.account, session.account);
        Session::forget(&path).unwrap();
        fs::remove_dir(path).unwrap();
    }
    #[cfg(windows)]
    #[test]
    fn protected_token() {
        let encrypted = crypt(b"mock refresh token", true).unwrap();
        assert_ne!(encrypted, b"mock refresh token");
        assert_eq!(crypt(&encrypted, false).unwrap(), b"mock refresh token");
    }
}

#[cfg(target_os = "linux")]
fn secret(action: &str, id: &str, input: Option<&[u8]>) -> Result<Vec<u8>> {
    use std::process::{Command, Stdio};
    if id.len() != 43
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err("Invalid session identifier".into());
    }
    let mut cmd = Command::new("secret-tool");
    cmd.arg(action);
    if input.is_some() {
        cmd.arg("--label=SNote Reader Google Drive");
    }
    let mut child = cmd
        .args(["application", "snote-reader", "session", id])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Install libsecret-tools to save your Drive sign-in.")?;
    if let Some(data) = input {
        child
            .stdin
            .take()
            .ok_or("Keyring unavailable")?
            .write_all(data)?;
    }
    let out = child.wait_with_output()?;
    if !out.status.success() {
        return Err("Unlock your desktop keyring and try again.".into());
    }
    Ok(out.stdout)
}
