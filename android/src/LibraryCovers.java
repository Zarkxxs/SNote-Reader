package local.snotes.companion;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Color;
import android.graphics.pdf.PdfRenderer;
import android.net.Uri;
import android.os.Handler;
import android.os.Looper;
import android.util.Base64;
import android.webkit.*;
import java.io.*;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/** Renders one visible cover at a time, with a private temporary file for remote notes. */
final class LibraryCovers {
    private final Context context;
    private final Handler main = new Handler(Looper.getMainLooper());
    private final ExecutorService io = Executors.newSingleThreadExecutor();
    private WebView web;
    private long job;
    private boolean closed;
    interface Done { void finish(boolean saved); }

    LibraryCovers(Context context) { this.context = context; }

    void load(SyncStore store, String key, File local, File output, Done done) {
        long id = ++job;
        io.execute(() -> {
            File temporary = null;
            try {
                File source = local;
                if (source == null) {
                    temporary = File.createTempFile("note-cover-", ".tmp", context.getCacheDir());
                    store.download(key, temporary);
                    source = temporary;
                }
                if (Cloud.filename(key).toLowerCase(java.util.Locale.ROOT).endsWith(".pdf")) {
                    try (PdfRenderer pdf = PdfPages.open(source); PdfRenderer.Page page = pdf.openPage(0)) {
                        float scale = Math.min(360f / page.getWidth(), 540f / page.getHeight());
                        Bitmap bitmap = Bitmap.createBitmap(Math.max(1, Math.round(page.getWidth()*scale)),
                                Math.max(1, Math.round(page.getHeight()*scale)), Bitmap.Config.ARGB_8888);
                        try (FileOutputStream out = new FileOutputStream(output)) {
                            bitmap.eraseColor(Color.WHITE);
                            page.render(bitmap, null, null, PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY);
                            if (!bitmap.compress(Bitmap.CompressFormat.JPEG, 84, out)) throw new IOException("Cover failed");
                        } finally { bitmap.recycle(); }
                    }
                    if (temporary != null) temporary.delete();
                    main.post(() -> finish(id, output, true, done));
                } else if(NativeReader.cover(source,output)){
                    if(temporary!=null)temporary.delete();
                    main.post(()->finish(id,output,true,done));
                } else {
                    File file = source, owned = temporary;
                    main.post(() -> render(id, file, owned, output, done));
                }
            } catch (Exception failure) {
                if (temporary != null) temporary.delete();
                main.post(() -> finish(id, output, false, done));
            }
        });
    }

    private void render(long id, File file, File owned, File output, Done done) {
        if (closed || id != job) {
            if (owned != null) owned.delete();
            output.delete();
            return;
        }
        web = new WebView(context);
        web.getSettings().setJavaScriptEnabled(true);
        web.getSettings().setAllowFileAccess(false);
        web.getSettings().setAllowContentAccess(false);
        Runnable timeout = () -> {
            if (owned != null) owned.delete();
            finish(id, output, false, done);
        };
        main.postDelayed(timeout, 45000);
        web.addJavascriptInterface(new Object() {
            @JavascriptInterface public void save(String data) {
                boolean ok = false;
                if (data != null && data.startsWith("data:image/jpeg;base64,") && data.length() < 400000) {
                    try (OutputStream stream = new FileOutputStream(output)) {
                        stream.write(Base64.decode(data.substring(23), Base64.DEFAULT));
                        ok = true;
                    } catch (Exception ignored) { }
                }
                boolean saved = ok;
                main.post(() -> {
                    main.removeCallbacks(timeout);
                    if (owned != null) owned.delete();
                    finish(id, output, saved, done);
                });
            }
        }, "NotePreview");
        web.setWebViewClient(new WebViewClient() {
            @Override public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest req) { return true; }
            @Override public WebResourceResponse shouldInterceptRequest(WebView view, WebResourceRequest req) {
                Uri url = req.getUrl();
                String path = url.getPath();
                try {
                    if ("https".equals(url.getScheme()) && "notes-reader.invalid".equals(url.getHost()) && path != null) {
                        if (path.equals("/note.sdocx")) return new WebResourceResponse("application/octet-stream", null, new FileInputStream(file));
                        String mime;
                        switch (path) {
                            case "/cover.html": mime = "text/html"; break;
                            case "/cover.js": case "/sdocx.js": mime = "text/javascript"; break;
                            case "/sdocx_bg.wasm": mime = "application/wasm"; break;
                            default: throw new IOException();
                        }
                        return new WebResourceResponse(mime, null, context.getAssets().open("reader" + path));
                    }
                } catch (IOException ignored) { }
                return new WebResourceResponse("text/plain", "utf-8", new ByteArrayInputStream(new byte[0]));
            }
        });
        web.loadUrl("https://notes-reader.invalid/cover.html");
    }

    private void finish(long id, File output, boolean saved, Done done) {
        if (id != job || closed) { output.delete(); return; }
        job++;
        if (web != null) { web.destroy(); web = null; }
        done.finish(saved);
    }

    void close() {
        closed = true;
        if (web != null) { web.destroy(); web = null; }
        io.shutdownNow();
    }
}
