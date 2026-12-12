# SNote Reader for x86-64 Linux

Make the AppImage executable and start it from your desktop or a terminal.

    chmod +x SNoteReader-Linux-x86_64.AppImage
    ./SNoteReader-Linux-x86_64.AppImage

If FUSE is unavailable, run it with --appimage-extract-and-run.
If GPU rendering fails, try SLINT_BACKEND=winit-software before the command.

Use a desktop with X11 or Wayland and an active file chooser portal.
PDFs use pdfinfo and pdftoppm from Poppler. Drive uses xdg-open for browser
sign-in and secret-tool with an unlocked Secret Service keyring to remember it.
On Ubuntu or Debian the command for these helper programs is

    sudo apt install poppler-utils libsecret-tools xdg-utils

Drive-enabled releases only need browser sign-in. For unconfigured builds, set SNOTE_CLIENT_FILE to your Desktop OAuth JSON. Sign in on Linux to access your app-created library.
The keyring stores the refresh token. Settings, bookmarks and offline copies
are local to this profile in $XDG_DATA_HOME/SNoteNative or ~/.local/share/SNoteNative.
Signing out keeps local downloads. Ink adjustments are temporary.

## Build from the repository root

Use Rust with the sibling sdocx checkout. Leave SNOTE_DESKTOP_CLIENT unset for public builds. Use SNOTE_CLIENT_FILE at runtime.
Supply a verified x86-64 AppImage type 2 runtime as runtime-x86_64.

    cargo build --locked --release --manifest-path native/Cargo.toml
    python3 native/appimage.py native/target/release/snote-native runtime-x86_64 SNoteReader-Linux-x86_64.AppImage
