# SNote Reader

Open Samsung Notes exports (`.sdocx`) and PDFs on Windows, Linux and Android. Read local files on desktop or share exported notes from Android into a Google Drive library. The two desktop apps share one Rust renderer and Slint interface.

This is an independent reader for exported files. It does not connect to Samsung Cloud. Keep your originals, since Samsung-specific content can render differently.

## Screenshots

The same handwritten SDOCX page before and after previewing ink adjustments in reading mode. The original file stays unchanged.

| Original ink at 100% width | Green ink at 175% width |
| --- | --- |
| [![Original blue handwriting and process timeline](docs/screenshots/ink-original.png)](docs/screenshots/ink-original.png) | [![The same handwriting in thicker green ink](docs/screenshots/ink-adjusted.png)](docs/screenshots/ink-adjusted.png) |

## Downloads

### Choose a desktop edition

**Drive-free by default**

Download the Windows EXE or Linux AppImage below to read local files immediately. No Google account is required. You can enable sync later with [your own OAuth client](#google-drive-setup).

**With Google Drive**

The Drive-enabled links point to the latest published release, which can be older than the builds on the main branch. **Both Linux AppImages are untested on Linux.** Choose **Google Drive → Connect Google Drive** and sign in with your Google account. No client JSON or Google Cloud project is needed.

| Platform | Drive-free by default | With Google Drive |
| --- | --- | --- |
| Windows 10 or 11 x64 | [Windows EXE](https://github.com/Zarkxxs/SNote-Reader/raw/main/downloads/SNoteReader-Windows-x64.exe) | [With-Drive EXE](https://github.com/Zarkxxs/SNote-Reader/releases/latest/download/SNoteReader-Windows-x64-With-Drive.exe) |
| Linux x86-64 with glibc and X11 or Wayland | [Linux AppImage](https://github.com/Zarkxxs/SNote-Reader/raw/main/downloads/SNoteReader-Linux-x86_64.AppImage) | [With-Drive AppImage](https://github.com/Zarkxxs/SNote-Reader/releases/latest/download/SNoteReader-Linux-x86_64-With-Drive.AppImage) |

### Android

[Download the Android APK](https://github.com/Zarkxxs/SNote-Reader/raw/main/downloads/SNoteReader-Android.apk) for ARM64 devices running Android 7 or newer. This debug build uses its existing Google registration. Drive sign-in requires Google Play services.

[SHA-256 checksums](downloads/SHA256SUMS) cover the three files in this repository's `downloads/` folder. Check the [release checksums](https://github.com/Zarkxxs/SNote-Reader/releases/latest/download/SHA256SUMS.txt) for all five release downloads.

### Appearance

In **Settings**, choose **System**, **Light** or **Dark** and select a purple, blue, teal, green, orange or rose accent. In the desktop reader, the three-dot menu lets you change the app theme and SDOCX page color independently. Choose **System** to follow your device. Appearance stays on this device and leaves page colors and ink unchanged.

### First run

**Windows** — Run the EXE and choose **Open file** or press Ctrl+O. You can also pass a document path as the first argument.

**Linux** — From your download directory, run

```sh
chmod +x SNoteReader-Linux-x86_64.AppImage
./SNoteReader-Linux-x86_64.AppImage
```

If FUSE is unavailable, add `--appimage-extract-and-run`. For graphics issues try `SLINT_BACKEND=winit-software ./SNoteReader-Linux-x86_64.AppImage`. The file picker needs a desktop portal. PDFs use Poppler. Drive uses the default browser and an unlocked Secret Service keyring. Install the helpers on Debian or Ubuntu with

```sh
sudo apt install poppler-utils libsecret-tools xdg-utils
```

**Android** — Install a trusted copy of the APK. In Samsung Notes select one or more notes, choose **Share → Samsung Notes file**, then choose **SNote Reader**. Pick an existing folder, create one or leave the notes unfiled. Keep the app open during transfers. Builds signed with different keys cannot update one another in place. Back up local files before changing builds.

## Reading and organizing

- The desktop library combines up to 48 recently opened local file paths with your Drive listing. Local paths stay in the device's reading preferences. First-page previews are generated on demand for local and downloaded files. Opening a cloud-only note downloads it.
- Use **Recent** for previously opened notes or **Bookmarks** for notes with saved pages. Use **Google Drive** for folder management, moves and syncing. **Resume reading** takes you back to the open note.
- In the desktop reader, open **…** to switch between **Single page** and **Continuous**. Enter a page number, use the arrow keys or press Home or End. Zoom from 30% to 400%. Press 0 to fit the width.
- The bookmark icon or Ctrl+D toggles a bookmark. Open **…** next to a saved page in the sidebar to rename or delete it. Choose **Delete** then **Confirm** to remove one without leaving the current page. Ctrl+B collapses or expands it. Reading position and bookmarks stay on the device.
- Open the **sliders** icon on an SDOCX note. Adjust width from 50% to 250%. Select an original swatch and a replacement, or select **Swap** to exchange colors. **Restore** resets one color and **Reset all** restores all ink settings. In reading mode changes are previews. In Edit mode, width and color changes autosave to the document. Width applies to handwriting across all pages. The slider returns to 100% when you reopen the file because the saved thickness is now the baseline. On Android, use **Stroke width > All handwriting > Apply** while editing. Images and PDFs are unaffected.
- Android offers grid and list views, folder filtering, search, covers, pinch zoom and vertical reading.
- Windows and Linux have no fixed file-size cap for local files or Google Drive transfers. Available memory, disk space, Drive quotas and transfer timeouts still matter. Android imports and transfers retain a 128 MiB per-file limit. Use unlocked copies of PDFs.

### Managing notes

Open the note menu in the library and choose **Rename** or **Delete**. The desktop app keeps the extension when you rename a file. Deleting a local desktop note moves it to **SNote Trash** beside the original. Choose **Undo** to restore the last deletion. Open **Trash** in the sidebar and select a note to restore it or confirm permanent deletion. To include older deletions, choose **Find trash folder** and select the existing **SNote Trash** directory. Restoring keeps any newer file with the same name. These operations require a filesystem that supports hard links.

Drive actions affect the synced library. On Android, the sidebar Trash keeps local copies and downloaded files you delete. Restoring them creates a local note. Use Google Drive Trash to recover the synced version. The desktop Trash section lists local notes only.

### Editing SDOCX files (experimental)

Notes open in reading mode. Select the pen icon to edit the opened local file directly. Changes save automatically on this device. To leave the file untouched, choose **More > Edit a copy** before writing. Downloaded files are edited locally. A new Drive revision may appear as a separate download on desktop. For read-only files, pending uploads and legacy handwriting layers, the editor automatically works on a separate copy when possible. Editing a download does not update Drive or the Samsung Notes library on another device. Copies use names such as `Lecture modified.sdocx` and `Lecture modified (2).sdocx`. Original edits keep a timestamped backup. Android keeps downloaded notes and copies in app storage. To take a copy into Samsung Notes, finish editing and use **More > Export SDOCX**.

- The pen adds handwriting. Choose a color and a stroke sample to change the pen. Android has a pan tool for scrolling and zooming while editing.
- The eraser removes entire strokes, including compatible existing handwriting. Undo restores one gesture.
- Trace a loop fully around strokes with the lasso. Dashed borders show which strokes are selected and disappear when you switch tools. Choose a color to recolor them or the trash icon to remove them.
- Choose the picture icon, pick an image and tap a page to place it. On desktop, drag to set the width. After placing an image, drag it to move it within the page. Choose **Edit images** and select an outlined image, including after reopening the file. Drag inside to move it, drag a corner to resize it proportionally, or choose the trash icon to delete it. **Undo** reverses each action while editing. Only rectangular images inserted by SNote Reader are supported.
- On desktop, Replace and Swap in the ink panel preview colors while reading. Editing includes those color replacements in the SDOCX. Page appearance stays local. Ink width changes made in Edit mode are saved to the note.

Changes save automatically on this device. Use the check mark to finish. Drive uploads of edits are not supported. Keep independent copies of important files, especially before clearing app data. The experimental writer supports single-layer SDK 4000 pages and checks the output before replacing the file. Unsupported layouts, grouped objects or failed integrity checks can prevent saving. Undo an unsupported change and check the save status. Samsung Notes can display images above pen marks.

## Google Drive setup

Drive uses the `drive.file` scope and lists app-managed files. It does not mirror all of My Drive or automatically export from Samsung Notes.

### Do I need a Google Cloud project?

| Build | What to do |
| --- | --- |
| Desktop release marked **With-Drive** | Choose **Google Drive → Connect Google Drive**, sign into your own account in the browser and approve access. You do not need a client JSON. |
| Windows EXE or Linux AppImage from this repository's `downloads/` folder | Local reading works immediately. For Drive, supply a Desktop OAuth client at runtime as described below. No rebuild is needed. |
| Android APK from this repository | Choose **Account → Connect Google Drive**. The APK uses its registered package and signing certificate. |

Google may restrict sign-in to approved test users while a project is in testing. Choose **Sync** on desktop or **Sync now** on Android to refresh your library after connecting.

<details>
<summary>Developer setup and custom OAuth clients</summary>

1. Create or select a project in [Google Cloud Console](https://console.cloud.google.com/). Enable the Google Drive API. Configure Google Auth Platform branding, audience and the `https://www.googleapis.com/auth/drive.file` scope. If the project is in testing, add your test accounts.
2. For desktop, create a **Desktop app** OAuth client. Save its JSON outside this checkout. Set `SNOTE_CLIENT_FILE` to its absolute path before starting the app, or save it as `client.json` in the platform data directory below.
3. For a self-built Android APK, register an **Android** OAuth client for `local.snotes.companion` and the SHA-1 of your signing certificate. Run `keytool -list -v -keystore android/build/debug.keystore -alias androiddebugkey` after building. Keep the keystore private and back it up outside the build directory.
4. For a shared development library, register both clients in the same Google Cloud project, build Android with your registered key and sign into the same account. A separate project may see a different library. The downloadable APK uses its existing registration and may be restricted to approved accounts.

For a Drive-enabled desktop release, set `SNOTE_DESKTOP_CLIENT` to the absolute path of your Desktop app JSON before compiling. Use the same Google Cloud project as your Android registration for a shared library. The build embeds the Desktop client ID and client secret. These values can be extracted from the executable. [Google's desktop OAuth guidance](https://developers.google.com/identity/protocols/oauth2/native-app) treats desktop apps as public clients. The reader uses PKCE and each user authorizes their own account. Keep the JSON, user tokens and signing keys out of Git. Label release downloads clearly so users know whether Drive is included.

For a desktop build without an embedded client, use one of these runtime examples. An embedded client takes precedence.

PowerShell example from the repository root

```powershell
$env:SNOTE_CLIENT_FILE = "$HOME\private\snote-client.json"
.\downloads\SNoteReader-Windows-x64.exe
```

Linux example

```sh
SNOTE_CLIENT_FILE="$HOME/private/snote-client.json" ./downloads/SNoteReader-Linux-x86_64.AppImage
```

</details>

### Using the library

The library root shows folders with file counts and unfiled notes. Open a folder to see its files, then use **Back** to return. Search from the root to find notes across folders. Inside a folder, search is limited to that folder.

**Import files** accepts multiple PDFs and notes. Select a destination once for the batch. Review replacement prompts before overwriting files. Rename, move and trash actions affect Drive. Downloads show progress. Signing out leaves cached files on disk.

### Change the download location

On Windows or Linux open **Settings** in the top bar. Under **Google Drive downloads**, click **Choose folder** and select a private, writable folder. The app remembers this choice on this device. New offline copies go into separate account subfolders with generated filenames. Click **Use default** to return to the original download location.

Changing folders leaves existing files in place. The reader checks earlier locations for offline copies, so keep those folders accessible. Moving or deleting a cached file may require downloading it again. Sign-in data, bookmarks and the library index stay in the app data directory. The default download location is the `Drive` subfolder of that directory.

| Platform | Local data directory | Saved sign-in |
| --- | --- | --- |
| Windows | `%LOCALAPPDATA%\SNoteNative` | Windows DPAPI |
| Linux | `$XDG_DATA_HOME/SNoteNative` or `$HOME/.local/share/SNoteNative` | Desktop Secret Service |

Keep credentials and cached documents private. Leave `SNOTE_DESKTOP_CLIENT` unset for binaries committed to the repository.

## Build from source

### Windows and Linux

Use current stable Rust and Cargo. The renderer requires Rust 1.92 or later. Windows builds need a resource compiler for the app icon. Use MinGW-w64 with windres on PATH for GNU, or a Visual Studio Developer shell with the Windows SDK and rc.exe for MSVC. On Linux install a C compiler, pkg-config and the desktop helpers listed above.

Clone the project and renderer into the same parent directory. The renderer directory name matches the path dependency in `native/Cargo.toml`.

```sh
git clone https://github.com/Zarkxxs/SNote-Reader.git
git clone --depth 1 --branch sdocx-wasm-v1.2.1 https://github.com/twangodev/sdocx.git sdocx-sdocx-wasm-v1.2.1
git -C sdocx-sdocx-wasm-v1.2.1 rev-parse HEAD
cd SNote-Reader
cargo build --locked --release --manifest-path native/Cargo.toml
```

Expected SDK commit `c2acf1e5bdf4e9fc60b84130733538602c4c6e1e`. Find the executable at `native/target/release/snote-native` with `.exe` on Windows unless `CARGO_TARGET_DIR` overrides the output path.

For a Linux x86-64 package, obtain a verified `runtime-x86_64` from the [AppImage type 2 runtime project](https://github.com/AppImage/type2-runtime/releases). Run the package script from the repository root. Python is only needed for packaging.

```sh
python3 native/appimage.py native/target/release/snote-native runtime-x86_64 SNoteReader.AppImage
```

### Android

Use Bash, JDK 17+, Android SDK platform 37 and build tools, Gradle 9.5, Node.js with npm, tar and unzip. Set `ANDROID_HOME` to the SDK directory and put Gradle on PATH or set `GRADLE_BIN` to its executable.

```sh
cd android
bash build.sh
```

The ARM64 build uses the same sibling sdocx 1.2.1 checkout as desktop, Rust with `rustup target add aarch64-linux-android`, and NDK r27c. Set `ANDROID_NDK_HOME` if the NDK is outside `$ANDROID_HOME/ndk/27.2.12479018`. Run the script with `SNOTE_CLASSIC_ONLY=1` for a portable WebView-only build without Rust or the NDK.

In the native SDOCX reader, swipe vertically, pinch to zoom or double-tap to switch between fit width and 200%. Tap the page counter to reset zoom. In **Single page**, each sheet starts centered and fits the available space. Swipe left or right to turn pages. When zoomed, pan to the edge before swiping to the next page. Open the three-dot menu for zoom, layout, page color, ink width or the classic viewer. Apply saves layout, color and ink width locally for all notes. Zoom resets each time you open a note. These preferences do not change the original file or sync to Drive. Native settings are saved separately from the classic viewer. PDFs still use the existing viewer.

The script fetches `@twango/sdocx@1.2.1` and verifies the npm package checksum before extraction. Set `SDOCX_WASM_DIR` to a directory containing `sdocx.js` and `sdocx_bg.wasm` to use your own build. The script generates a local debug key if needed, checks the APK signature and writes `android/build/NotesReaderCloud.apk`.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for the code map, verification commands, manual tests and pull request guidance. [Windows reader details](native/README.md) and [Linux packaging notes](native/LINUX.md) cover platform-specific behavior.

## Credits

The native Rust reader and Android WebAssembly viewer use [twangodev/sdocx](https://github.com/twangodev/sdocx) 1.2.1. See the [SDK license](SDOCX-LICENSE.txt). The desktop interface uses [Slint](https://slint.dev/) and the renderer uses [resvg](https://github.com/linebender/resvg). Samsung Notes and Google Drive are products of their respective owners.
