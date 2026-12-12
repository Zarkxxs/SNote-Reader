use serde_json::{Value, json};
use std::{env, fs, path::PathBuf};

fn embed_icon() {
    println!("cargo:rerun-if-changed=../branding/desktop.ico");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let source = out.join("desktop.rc");
    fs::write(&source, "1 ICON \"../branding/desktop.ico\"\n").unwrap();
    let msvc = env::var("CARGO_CFG_TARGET_ENV").unwrap() == "msvc";
    let resource = out.join(if msvc { "desktop.res" } else { "desktop.o" });
    let mut cmd = if msvc {
        let mut rc = std::process::Command::new("rc.exe");
        rc.arg("/nologo").arg("/fo").arg(&resource).arg(&source);
        rc
    } else {
        let mut rc =
            std::process::Command::new(env::var_os("WINDRES").unwrap_or_else(|| "windres".into()));
        rc.arg("-i")
            .arg(&source)
            .args(["-O", "coff", "-o"])
            .arg(&resource);
        rc
    };
    assert!(
        cmd.status()
            .expect("Run Windows resource compiler")
            .success(),
        "Could not embed the desktop icon"
    );
    println!(
        "cargo:rustc-link-arg-bin=snote-native={}",
        resource.display()
    );
}

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_icon();
    }
    println!("cargo:rerun-if-env-changed=SNOTE_DESKTOP_CLIENT");
    let mut config = Value::Null;
    if let Some(path) = env::var_os("SNOTE_DESKTOP_CLIENT") {
        let source = PathBuf::from(path);
        println!("cargo:rerun-if-changed={}", source.display());
        let text = fs::read_to_string(source).expect("Read Desktop OAuth client");
        let data: Value =
            serde_json::from_str(text.trim_start_matches('\u{feff}')).expect("Desktop OAuth JSON");
        let app = &data["installed"];
        assert!(
            app["client_id"]
                .as_str()
                .is_some_and(|s| s.ends_with(".apps.googleusercontent.com"))
                && app["client_secret"].as_str().is_some_and(|s| !s.is_empty())
                && app["token_uri"] == "https://oauth2.googleapis.com/token",
            "Expected a Google Desktop client"
        );
        // Include only the two installed-app fields. Never copy a token or an account.
        config = json!({"installed":{"client_id":app["client_id"],"client_secret":app["client_secret"]}});
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("client.json");
    fs::write(out, config.to_string()).expect("Write client configuration");
}
