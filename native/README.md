# SNote Reader Native for Windows x64

Run SNoteReader.exe on Windows 10 or 11. Choose **Open file** or press Ctrl+O to open an SDOCX export or a PDF. You can also pass a file path as the first command-line argument. No Python, browser engine or separate Rust installation is needed to run the EXE.

[See desktop screenshots](../README.md#screenshots)

## Reading

- Select **Page** for one page at a time or **Continuous** to scroll vertically. Drag the page or scroll with your mouse.
- Enter a page number and press Enter. Left/Right and Page Up/Page Down turn pages. Home and End go to the first and last page.
- Use + and - to zoom from 30% to 400%. Click the percentage or press 0 to fit the width.
- Click **Save page** or press Ctrl+D to bookmark a page. Click **Saved** to remove the bookmark. Open **Bookmarks** in the sidebar to jump to saved pages. Select **Delete** and then **Confirm** to remove a bookmark without navigating away. Choose **Rename**, type a name, then press Enter or **Save**. Escape or **Cancel** discards edits. **Reset name** restores the page-number label. Earlier numeric bookmarks are preserved.
- Use the menu button at the top left or Ctrl+B to collapse or expand the sidebar. Click either icon in the collapsed sidebar to open that section. Your expanded or collapsed setting is remembered.
- Choose the moon for dark mode or the sun for light mode. For SDOCX files, click **Original** to cycle through light, dark and original page colors.
- The reader stores page numbers, bookmarks and preferences in %LOCALAPPDATA%\SNoteNative\reading.json. Local history follows the file path. Drive history follows the account and file ID across moves and renames.

## Google Drive

If your release includes Drive configuration, sign in directly. For a build without a bundled client, supply a Desktop OAuth JSON before connecting. Local reading works without Google sign-in.

1. Choose **Google Drive â†’ Connect Google Drive**. Sign in through your browser with the Google account used in the Android companion. Return to SNote Reader after approving access.
2. The reader loads your SNote Reader library at startup. Choose **Sync** to refresh it manually. The app uses the drive.file permission and filters for notes managed by the companion. It does not mirror your entire Drive.
3. Click a note to download and open it. Watch the progress bar and byte count or choose **Cancel**. Files marked **Offline copy** can open without a connection. A newer version needs to be downloaded again.
4. Choose **Import files** and select PDF or SDOCX files with Ctrl-click or Shift-click. Review the batch and select **Existing folder** or **New folder**. The current folder is preselected. To leave files unfiled, select **My library (unfiled)**. Choose **Import** or **Create and import**. Select No on a replacement prompt to skip that file. After a successful import the reader displays the destination. The library root shows folders with file counts and unfiled notes. Open a folder to see its files. Search at the root to find notes across folders, or search inside a folder to narrow the results. Root uploads are unfiled.
5. The three-dot menu lets you rename, move or trash a note. Enter an existing or new folder name to move, or leave it blank for the root. Move all notes out before renaming or trashing a folder.

Windows protects the saved refresh token for the current user. **Sign out** removes this sign-in but leaves the local files on this PC. Close the app before clearing cached files in %LOCALAPPDATA%\SNoteNative\Drive. Cached documents are ordinary files and should be kept private. To change accounts, sign out and connect again.

## Scope

The reader does not edit the document contents. Upload, rename, move and trash affect the shared Drive library. Open Ink in an SDOCX note to adjust handwriting width or select an original color and a replacement. Swap exchanges two displayed colors. These view changes reset when opening a file. The Windows and Linux readers have no fixed file-size cap for local files or Google Drive transfers. Large documents still require sufficient memory and disk space. Drive quotas and network timeouts can affect transfers. Unsupported Samsung-specific content may be omitted. Keep your source files. Password-protected PDFs require an unlocked copy.

Slint uses its Windows graphics backend to display cached pages. To explicitly choose software rendering, set SLINT_BACKEND=winit-software before launching. SDOCX layout and page generation use the native Rust sdocx SDK and resvg. PDF pages use Windows.Data.Pdf. Rendering runs on a worker thread. The reader limits bitmap resolution on very large pages.

## Building and testing

The source expects the sdocx 1.2.1 checkout at ../../sdocx-sdocx-wasm-v1.2.1 relative to this native folder. The project uses the Rust SDK in crates/sdocx. Upstream source is at https://github.com/twangodev/sdocx. The SDK license is GPL-3.0. The local Windows build used Rust 1.100.1 on x86_64-pc-windows-gnu and MinGW-w64.

To build a shareable EXE with Google sign-in, set SNOTE_DESKTOP_CLIENT to the absolute path of the projectâ€™s downloaded Google Desktop OAuth JSON before compiling. The build includes only the installed-app client ID and client secret. Desktop client configuration is recoverable from the binary. Never put personal tokens or account data in the distribution. For public builds, leave that variable unset and configure SNOTE_CLIENT_FILE at runtime.

From the native directory, run:

    cargo build --locked --release
    cargo test --locked --release --bin snote-native
    cargo run --locked --release --example render_check -- path/to/note.sdocx path/to/sample.pdf

The check example exercises two 11-page test fixtures in SDOCX and PDF order. It uses an isolated temporary directory. With SLINT_BACKEND=winit-software it also writes PNG previews there.

    cargo run --locked --release --example check -- path/to/note.sdocx path/to/sample.pdf

## Download location

Open **Settings** in the top bar and click **Choose folder** under Google Drive downloads. Choose a private, writable folder. The setting applies to future downloads on this device and persists after a restart. Each account has its own subfolder. Use **Use default** to return to the original location.

Existing files remain in place and are still available while their folders are accessible. Sign-in data, the library index and bookmarks stay in the app data directory. If you disconnect a storage device, reconnect it or choose a different download location before downloading more notes.
