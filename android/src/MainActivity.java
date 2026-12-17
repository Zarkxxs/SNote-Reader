package local.snotes.companion;

import android.app.Activity;
import android.app.AlertDialog;
import android.text.TextWatcher;
import android.text.Editable;
import android.content.ClipData;
import android.content.Intent;
import android.content.SharedPreferences;
import android.database.Cursor;
import android.content.res.ColorStateList;
import android.content.res.Configuration;
import android.graphics.Typeface;
import android.graphics.BitmapFactory;
import android.view.ViewGroup;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.RippleDrawable;
import android.view.View;
import android.text.TextUtils;
import android.net.Uri;
import android.os.Bundle;
import android.provider.OpenableColumns;
import android.text.InputType;
import android.view.Gravity;
import android.webkit.*;
import android.widget.*;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.*;
import java.nio.charset.StandardCharsets;
import java.util.*;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

public final class MainActivity extends Activity {
    private static final boolean SUPABASE_ENABLED = false;
    private static final int PICK_NOTES = 305;
    private boolean dark;
    private TextView libraryTitle, noteCount;
    private android.app.Dialog drawer;

    int paper, ink, muted, surface, chip, accent, onAccent, outline;
    private static final String VIEWER = "https://notes-reader.invalid";
    private final ExecutorService worker = Executors.newSingleThreadExecutor();
    private final ExecutorService coverDecoder = Executors.newSingleThreadExecutor();
    private final android.util.LruCache<String, android.graphics.Bitmap> images =
            new android.util.LruCache<String, android.graphics.Bitmap>(6 * 1024 * 1024) {
                @Override protected int sizeOf(String key, android.graphics.Bitmap image) { return image.getByteCount(); }
            };
    private final ExecutorService readerWorker = Executors.newSingleThreadExecutor();
    private GoogleAuthorization google;
    private LibraryCovers covers;
    private boolean generatingCover;
    private final Set<String> attemptedCovers = new HashSet<>();
    private boolean wide() { return getResources().getConfiguration().screenWidthDp >= 720; }

    private Library library;
    private GridView libraryGrid;
    private ProgressBar syncBar;
    private TextView syncStatus;
    private boolean syncing;
    private String progressText = "";
    private int progressPercent = -1;
    private boolean progressActive;
    private final Set<Uri> pending = new LinkedHashSet<>();
    private final Map<Uri, String> approved = new LinkedHashMap<>();
    private boolean pickingFolder;
    private String folderFilter;
    private String query = "";
    private LinearLayout folderTabs;
    private TextView emptyLibrary;
    private SharedPreferences prefs;
    private LinearLayout root;
    private WebView reader;
    private NativeReader nativeReader;
    private int screen;
    private boolean subpage;

    @Override public void onCreate(Bundle saved) {
        super.onCreate(saved);
        prefs = getSharedPreferences("cloud", MODE_PRIVATE);
        applyColors();
        covers = new LibraryCovers(this);
        google = new GoogleAuthorization(this);
        if (saved != null) google.restoreAccount(saved.getString("pending-google-account"));
        if (saved == null) acceptShare(getIntent());
        home();
    }

    private static final String[] ACCENTS = {"Purple", "Blue", "Teal", "Green", "Orange", "Rose"};
    private static final int[] LIGHT_ACCENTS = {0xff6044cf, 0xff205cc5, 0xff007267, 0xff28733a, 0xffb94220, 0xffb52856};
    private static final int[] DARK_ACCENTS = {0xffb4a4ff, 0xff90baff, 0xff58d6c7, 0xff91d69c, 0xffffad8d, 0xffff9fb9};

    private int accentIndex() {
        int index = prefs.getInt("accent", 4);
        return index >= 0 && index < ACCENTS.length ? index : 4;
    }

    private void applyColors() {
        int theme = prefs.getInt("theme", 0);
        setTheme(theme == 2 || (theme == 0 && (getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK)
                == Configuration.UI_MODE_NIGHT_YES) ? android.R.style.Theme_Material_NoActionBar : R.style.NotesTheme);
        dark = theme == 2 || theme == 0 && (getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK)
                == Configuration.UI_MODE_NIGHT_YES;
        paper = dark ? 0xff101011 : 0xfffafafa;
        ink = dark ? 0xfff5f5f5 : 0xff202021;
        muted = dark ? 0xffaaa9ac : 0xff656569;
        surface = dark ? 0xff232324 : 0xffffffff;
        chip = dark ? 0xff343435 : 0xffefeff0;
        accent = (dark ? DARK_ACCENTS : LIGHT_ACCENTS)[accentIndex()];
        onAccent = dark ? 0xff15151c : 0xffffffff;
        outline = dark ? 0xff424244 : 0xffdedee0;
        getWindow().setStatusBarColor(paper);
        getWindow().setNavigationBarColor(paper);
        getWindow().getDecorView().setSystemUiVisibility(dark ? 0 :
                View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR | View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR);

    }

    @Override protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        acceptShare(intent);
        home();
    }

    private void acceptShare(Intent intent) {
        if (!Intent.ACTION_SEND.equals(intent.getAction()) &&
                !Intent.ACTION_SEND_MULTIPLE.equals(intent.getAction())) return;
        ClipData clips = intent.getClipData();
        if (clips != null) for (int i = 0; i < clips.getItemCount(); i++) add(clips.getItemAt(i).getUri());
        if (Intent.ACTION_SEND_MULTIPLE.equals(intent.getAction())) {
            ArrayList<Uri> uris = intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM);
            if (uris != null) for (Uri uri : uris) add(uri);
        } else {
            add(intent.getParcelableExtra(Intent.EXTRA_STREAM));
        }
    }

    private void add(Uri uri) {
        if (uri != null && "content".equals(uri.getScheme())) pending.add(uri);
    }

    int dp(int value) {
        return Math.round(value * getResources().getDisplayMetrics().density);
    }

    private int layout(String title, boolean nested) {
        closeReader();
        libraryGrid = null;
        subpage = nested;
        root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(paper);
        int width = getResources().getConfiguration().screenWidthDp;
        int inset = wide() ? Math.max(28, (width - (title.equals("Settings") ? 620 : 1240)) / 2) : 16;
        root.setPadding(dp(inset), dp(wide() ? 24 : 12), dp(inset), dp(8));
        root.setFitsSystemWindows(true);
        setContentView(root);
        root.setAlpha(.82f);
        root.animate().alpha(1f).setDuration(140).start();
        TextView heading = text(title, nested ? 26 : 34);
        heading.setTypeface(Typeface.create("sans-serif-medium", Typeface.NORMAL));
        heading.setMaxLines(2);
        heading.setEllipsize(TextUtils.TruncateAt.END);
        heading.setPadding(0, dp(4), 0, dp(14));
        root.addView(heading);
        return ++screen;
    }

    TextView text(String value, int size) {
        TextView view = new TextView(this);
        view.setText(value);
        view.setTextSize(size);
        view.setTextColor(ink);
        return view;
    }

    GradientDrawable background(int color, int radius) {
        GradientDrawable shape = new GradientDrawable();
        shape.setColor(color);
        shape.setCornerRadius(dp(radius));
        return shape;
    }

    Button button(String title, Runnable action) {
        Button view = new Button(this);
        view.setAllCaps(false);
        view.setText(title);
        view.setTextColor(ink);
        view.setTextSize(14);
        view.setTypeface(Typeface.create("sans-serif-medium", Typeface.NORMAL));
        view.setPadding(dp(16), 0, dp(16), 0);
        buttonStyle(view, chip, ink, 24);
        view.setMinHeight(dp(48));
        view.setOnClickListener(v -> action.run());
        return view;
    }

    void buttonStyle(Button button, int fill, int foreground, int radius) {
        button.setTextColor(foreground);
        button.setBackground(new RippleDrawable(ColorStateList.valueOf(dark ? 0x28ffffff : 0x22000000),
                background(fill, radius), null));
    }

    private void addSpaced(LinearLayout target, View view, int width, int bottom) {
        LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(width, -2);
        params.bottomMargin = dp(bottom);
        target.addView(view, params);
    }

    private TextView supporting(String value) {
        TextView view = text(value, 14);
        view.setTextColor(muted);
        view.setPadding(0, dp(6), 0, dp(10));
        return view;
    }

    private EditText field(LinearLayout form, String title, String value, int type) {
        TextView label = text(title, 13);
        label.setTextColor(muted);
        addSpaced(form, label, -1, 5);
        EditText field = new EditText(this);
        field.setId(View.generateViewId());
        label.setLabelFor(field.getId());
        field.setSingleLine();
        field.setText(value);
        field.setTextSize(16);
        field.setTextColor(ink);
        field.setInputType(InputType.TYPE_CLASS_TEXT | type);
        field.setPadding(dp(14), dp(9), dp(14), dp(9));
        field.setMinHeight(dp(54));
        GradientDrawable shape = background(surface, 12);
        shape.setStroke(dp(1), outline);
        field.setBackground(shape);
        addSpaced(form, field, -1, 14);
        return field;
    }

    private void preference(String title, String key, String[] options) {
        int selected = prefs.getInt(key, 0);
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.VERTICAL);
        row.setPadding(dp(20), dp(13), dp(20), dp(13));
        row.setBackground(new RippleDrawable(ColorStateList.valueOf(chip), background(surface, 16), null));
        row.setFocusable(true);
        row.addView(text(title, 17));
        TextView valueLabel = text(options[selected], 14);
        valueLabel.setTextColor(accent);
        row.addView(valueLabel);
        row.setOnClickListener(v ->
                new AlertDialog.Builder(this).setTitle(title).setSingleChoiceItems(options, selected, (dialog, value) -> {
                    prefs.edit().putInt(key, value).apply();
                    dialog.dismiss();
                    applyColors();
                    settings();
                }).setNegativeButton("Cancel", null).show());
        addSpaced(root, row, -1, 3);
    }

    private void accentPicker(ScrollView scroller) {
        int selected = accentIndex();
        int[] colors = dark ? DARK_ACCENTS : LIGHT_ACCENTS;
        LinearLayout group = new LinearLayout(this);
        group.setOrientation(LinearLayout.VERTICAL);
        group.setPadding(dp(12), dp(14), dp(12), dp(8));
        group.setBackground(background(surface, 16));
        TextView title = text("Accent color", 17);
        title.setPadding(dp(8), 0, dp(8), 0);
        group.addView(title);
        TextView value = text(ACCENTS[selected], 14);
        value.setTextColor(accent);
        value.setPadding(dp(8), 0, dp(8), dp(4));
        group.addView(value);
        LinearLayout row = new LinearLayout(this);
        for (int i = 0; i < colors.length; i++) {
            final int choice = i;
            Button swatch = button(i == selected ? "\u2713" : "", () -> {
                if (choice == selected) return;
                prefs.edit().putInt("accent", choice).apply();
                applyColors();
                settings(scroller.getScrollY());
            });
            swatch.setContentDescription(ACCENTS[i]);
            swatch.setSelected(i == selected);
            swatch.setTextSize(19);
            swatch.setTextColor(onAccent);
            swatch.setPadding(0, 0, 0, 0);
            GradientDrawable dot = background(colors[i], 18);
            dot.setSize(dp(32), dp(32));
            android.graphics.drawable.LayerDrawable layer = new android.graphics.drawable.LayerDrawable(
                    new android.graphics.drawable.Drawable[]{dot});
            layer.setLayerGravity(0, Gravity.CENTER);
            layer.setLayerSize(0, dp(32), dp(32));
            swatch.setBackground(new RippleDrawable(ColorStateList.valueOf(chip), layer, null));
            row.addView(swatch, new LinearLayout.LayoutParams(0, dp(48), 1));
        }
        group.addView(row);
        addSpaced(root, group, -1, 3);
    }

    private void settings() { settings(0); }

    private void settings(int scrollY) {
        layout(hasAccount() ? "Settings" : "SNote Reader", true);
        if (hasAccount()) {
            TextView heading = (TextView) root.getChildAt(0);
            root.removeView(heading);
            heading.setPadding(0,0,0,0);
            LinearLayout toolbar = new LinearLayout(this);
            toolbar.setGravity(Gravity.CENTER_VERTICAL);
            toolbar.addView(icon(LibraryIcon.Shape.BACK, "Back to notes", this::home));
            toolbar.addView(heading);
            addSpaced(root, toolbar, -1, 16);
        }
        LinearLayout page = root;
        ScrollView scroller = new ScrollView(this);
        LinearLayout form = new LinearLayout(this);
        form.setOrientation(LinearLayout.VERTICAL);
        page.addView(scroller);
        scroller.addView(form);
        root = form;
        addSpaced(root, supporting(hasAccount() ? "Account" : "Connect Google Drive to read your notes across devices."), -1, 4);
        String account = prefs.getString("google-email", "");
        boolean drive = usingDrive();
        TextView status = text(drive && !account.isEmpty() ? account : "Google Drive", 16);
        status.setPadding(dp(18), dp(15), dp(18), dp(15));
        status.setBackground(background(surface, 20));
        addSpaced(root, status, -1, 14);
        Button connect = button(drive && hasAccount() ? "Change Google account" : "Connect Google Drive", () -> {
            try { google.choose(); }
            catch (Exception ex) { status.setText(message(ex)); }
        });
        buttonStyle(connect, accent, onAccent, 24);
        addSpaced(root, connect, -1, 8);
        if (SUPABASE_ENABLED && !drive && prefs.contains("google-user")) {
            addSpaced(root, button("Open Google Drive library", () -> selectBackend(true)), -1, 8);
        }
        if (SUPABASE_ENABLED && prefs.contains("user")) {
            addSpaced(root, button("Open Supabase library", () -> selectBackend(false)), -1, 8);
            if (drive) addSpaced(root, button("Copy notes from Supabase", this::migrate), -1, 8);
        } else if (SUPABASE_ENABLED) {
            addSpaced(root, button("Use Supabase", this::supabaseSettings), -1, 8);
        }
        addSpaced(root, supporting("Display"), -1, 4);
        preference("Theme", "theme", new String[]{"System", "Light", "Dark"});
        accentPicker(scroller);
        scroller.post(() -> scroller.scrollTo(0, scrollY));
        preference("Library layout", "list-layout", new String[]{"Grid", "Rows"});
    }

    private void resetLibrary() {
        library = null;
        libraryGrid = null;
        folderFilter = null;
        query = "";
    }

    private void selectBackend(boolean drive) {
        if (syncing) {
            Toast.makeText(this, "Wait for the current sync to finish", Toast.LENGTH_SHORT).show();
            return;
        }
        if (!prefs.edit().putBoolean("use-drive", drive).commit()) {
            Toast.makeText(this, "Could not save the account", Toast.LENGTH_SHORT).show();
            return;
        }
        resetLibrary();
        home();
    }

    @Override protected void onSaveInstanceState(Bundle state) {
        super.onSaveInstanceState(state);
        state.putString("pending-google-account", google.pendingAccount());
    }

    @Override protected void onPause(){
        if(nativeReader!=null)nativeReader.flush();
        super.onPause();
    }
    @Override protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if(request==NativeReader.IMAGE){
            if(result==RESULT_OK&&data!=null&&data.getData()!=null&&nativeReader!=null)nativeReader.importImage(data.getData());
            return;
        }
        if (request == NativeReader.SAVE_NOTE) {
            if (result == RESULT_OK && data != null && data.getData() != null && nativeReader != null)
                nativeReader.exportTo(data.getData());
            return;
        }
        if (request == PICK_NOTES) {
            if (result == RESULT_OK && data != null) {
                add(data.getData());
                ClipData clips = data.getClipData();
                if (clips != null) for (int i = 0; i < clips.getItemCount(); i++) add(clips.getItemAt(i).getUri());
                home();
            }
            return;
        }
        if (request != GoogleAuthorization.CHOOSE && request != GoogleAuthorization.CONSENT) return;
        google.handle(request, result, data, (email, token, error) -> {
            if (error != null || email == null) {
                Toast.makeText(this, error == null ? "Select a Google account again" : message(error), Toast.LENGTH_LONG).show();
                return;
            }
            if (syncing) {
                Toast.makeText(this, "Wait for the current sync to finish", Toast.LENGTH_SHORT).show();
                return;
            }
            worker.execute(() -> {
                try {
                    String id = DriveStore.user(token).getString("permissionId");
                    if (id.isEmpty()) throw new IOException("Could not identify the Google Drive account");
                    google.remember(email, token);
                    if (!prefs.edit().putString("google-email", email).putString("google-user", id)
                            .putBoolean("use-drive", true).commit()) throw new IOException("Could not save the account");
                    runOnUiThread(() -> { if (!isDestroyed()) { resetLibrary(); home(); } });
                } catch (Exception ex) {
                    runOnUiThread(() -> { if (!isDestroyed()) Toast.makeText(this, message(ex), Toast.LENGTH_LONG).show(); });
                }
            });
        });
    }

    private void supabaseSettings() {
        int request = layout("Sign in", true);
        ScrollView scroll = new ScrollView(this);
        LinearLayout form = new LinearLayout(this);
        form.setOrientation(LinearLayout.VERTICAL);
        scroll.addView(form);
        root.addView(scroll, new LinearLayout.LayoutParams(-1, 0, 1));
        EditText project = field(form, "Supabase project URL", prefs.getString("project", ""),
                InputType.TYPE_TEXT_VARIATION_URI);
        EditText key = field(form, "Publishable key", prefs.getString("key", ""), InputType.TYPE_TEXT_VARIATION_URI);
        EditText email = field(form, "Email", "", InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS);
        EditText password = field(form, "Password", "", InputType.TYPE_TEXT_VARIATION_PASSWORD);
        TextView status = supporting("");
        Button signIn = button("Sign in", () -> {
            String origin = project.getText().toString().trim().replaceAll("/+$", "");
            String apiKey = key.getText().toString().trim();
            String address = email.getText().toString().trim();
            String secret = password.getText().toString();
            if (!origin.matches("https://[a-z0-9]+\\.supabase\\.co") ||
                    !apiKey.matches("sb_publishable_[A-Za-z0-9_-]+") || address.isEmpty() || secret.isEmpty()) {
                status.setText("Enter the project URL, publishable key, email, and password.");
                return;
            }
            status.setText("Signing in…");
            worker.execute(() -> {
                try {
                    new Cloud(prefs, origin, apiKey).signIn(address, secret);
                    prefs.edit().putBoolean("use-drive", false).apply();
                    runOnUiThread(() -> { if (screen == request) { resetLibrary(); home(); } });
                } catch (Exception ex) {
                    runOnUiThread(() -> { if (screen == request) { status.setText(message(ex)); } });
                }
            });
        });
        buttonStyle(signIn, accent, onAccent, 24);
        addSpaced(form, signIn, -1, 4);
        form.addView(status);
        if (prefs.contains("user")) form.addView(button("Back to notes", this::home));
    }

    private boolean usingDrive() {
        return !SUPABASE_ENABLED || prefs.getBoolean("use-drive", false);
    }

    private boolean hasAccount() {
        return usingDrive() ? prefs.contains("google-user") : prefs.contains("user");
    }

    private SyncStore store() {
        if (!usingDrive()) return new Cloud(prefs);
        String email = prefs.getString("google-email", "");
        return new DriveStore(prefs.getString("google-user", ""), () -> google.accessToken(email));
    }

    private final class Library extends BaseAdapter {
        final SyncStore store;
        final File storage, queue, files, previews;
        final Map<String, String> notes = new LinkedHashMap<>();
        final List<String> keys = new ArrayList<>();

        Library(SyncStore store) throws Exception {
            this.store = store;
            storage = new File(getFilesDir(), store.account());
            queue = directory(storage, "pending");
            files = directory(storage, "downloaded");
            previews = directory(storage, "previews");
        }

        void replace(Map<String, String> entries) {
            notes.clear();
            notes.putAll(entries);
            if (folderFilter != null && !folderFilter.isEmpty() && !folders().contains(folderFilter)) folderFilter = null;
            filter();
            updateFolderTabs();
        }

        Set<String> folders() {
            Set<String> result = new TreeSet<>();
            for (String key : notes.keySet()) {
                String folder = Cloud.folderName(key);
                if (!folder.isEmpty()) result.add(folder);
            }
            return result;
        }

        void filter() {
            keys.clear();
            for (String key : notes.keySet()) {
                if (folderFilter != null && !Cloud.folderName(key).equals(folderFilter)) continue;
                if (!Cloud.title(key).toLowerCase(Locale.ROOT).contains(query)) continue;
                keys.add(key);
            }
            keys.sort((a,b) -> Cloud.title(a).compareToIgnoreCase(Cloud.title(b)));
            if (prefs.getBoolean("reverse-title", false)) Collections.reverse(keys);
            notifyDataSetChanged();
            if (libraryGrid != null && emptyLibrary != null) {
                libraryTitle.setText(folderFilter == null ? "All notes" : folderFilter.isEmpty() ? "Unfiled" : folderFilter);
                noteCount.setText(keys.size() + (keys.size() == 1 ? " note" : " notes"));
                String message = !query.isEmpty() ? "No notes match your search"
                        : folderFilter != null ? "No notes in this folder"
                        : "Share notes from Samsung Notes to start your library";
                emptyLibrary.setText(message);
                emptyLibrary.setVisibility(keys.isEmpty() ? View.VISIBLE : View.GONE);
            }
        }

        @Override public int getCount() { return keys.size(); }
        @Override public String getItem(int position) { return keys.get(position); }
        @Override public long getItemId(int position) { return position; }
        @Override public View getView(int position, View recycled, ViewGroup parent) {
            NoteTile tile = recycled instanceof NoteTile ? (NoteTile) recycled : new NoteTile();
            String key = getItem(position);
            tile.bind(key, new File(previews, key));
            parent.post(MainActivity.this::nextCover);
            return tile;
        }
    }

    private void nextCover() {
        if (generatingCover || syncing || libraryGrid == null || library == null || isDestroyed()) return;
        Library target = library;
        for (int i = libraryGrid.getFirstVisiblePosition(); i <= libraryGrid.getLastVisiblePosition() && i < target.keys.size(); i++) {
            if (i < 0) continue;
            String key = target.getItem(i), revision = target.notes.get(key);
            File staged = new File(target.queue, key), local = new File(target.files, key);
            File image = new File(target.previews, key), stamp = new File(target.previews, key + ".version");
            boolean edited=new File(target.files,key+".edited").isFile();
            String version = staged.exists() ? "pending-" + staged.lastModified() : edited ? "edited-"+local.lastModified() : revision;
            String attempt = target.storage + "/" + key + ":" + version;
            try {
                if (!attemptedCovers.add(attempt)) continue;
                if (image.isFile() && version.equals(readMarker(stamp))) continue;
                File source = staged.isFile() ? staged : local.isFile() &&
                        (edited || revision.isEmpty() || revision.equals(readMarker(new File(target.files, key + ".version")))) ? local : null;
                File temp = File.createTempFile("cover-", ".tmp", target.previews);
                generatingCover = true;
                covers.load(store(), key, source, temp, saved -> {
                    generatingCover = false;
                    try {
                        if (saved && library == target && Objects.equals(revision, target.notes.get(key))) {
                            install(temp, image);
                            try (OutputStream out = new FileOutputStream(stamp)) { out.write(version.getBytes(StandardCharsets.UTF_8)); }
                            target.notifyDataSetChanged();
                        }
                    } catch (IOException ignored) { }
                    finally { temp.delete(); }
                    if (libraryGrid != null) libraryGrid.post(this::nextCover);
                });
                return;
            } catch (IOException ignored) { }
        }
    }

    private void home() {
        if (nativeReader != null && nativeReader.interceptBack()) return;
        if (!hasAccount()) { settings(); return; }
        if (libraryGrid != null) {
            chooseFolder();
            if (!approved.isEmpty()) sync(false);
            return;
        }
        layout("All notes", false);
        root.removeAllViews();
        root.setPadding(0, 0, 0, 0);
        LinearLayout panes = new LinearLayout(this);
        root.addView(panes, new LinearLayout.LayoutParams(-1, -1));
        folderTabs = null;
        if (wide()) panes.addView(navigation(), new LinearLayout.LayoutParams(dp(216), -1));
        LinearLayout content = new LinearLayout(this);
        content.setOrientation(LinearLayout.VERTICAL);
        int gutter = dp(wide() ? 24 : 16);
        content.setPadding(gutter, dp(8), gutter, 0);
        panes.addView(content, new LinearLayout.LayoutParams(0, -1, 1));

        LinearLayout toolbar = new LinearLayout(this);
        toolbar.setGravity(Gravity.CENTER_VERTICAL);
        if (!wide()) toolbar.addView(icon(LibraryIcon.Shape.MENU, "Folders", this::openDrawer));
        libraryTitle = text("All notes", wide() ? 30 : 25);
        libraryTitle.setSingleLine();
        libraryTitle.setEllipsize(TextUtils.TruncateAt.END);
        libraryTitle.setTypeface(Typeface.create("sans-serif-medium", Typeface.NORMAL));
        toolbar.addView(libraryTitle, new LinearLayout.LayoutParams(0, -2, 1));
        EditText search = new EditText(this);
        search.setSingleLine();
        search.setTextColor(ink);
        search.setHintTextColor(muted);
        search.setTextSize(16);
        search.setHint("Search notes");
        search.setText(query);
        search.setPadding(dp(16), 0, dp(16), 0);
        GradientDrawable searchBox=background(surface,9);
        searchBox.setStroke(dp(1),outline);
        search.setBackground(searchBox);
        search.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int start, int count, int after) { }
            @Override public void onTextChanged(CharSequence s, int start, int before, int count) {
                query = s.toString().toLowerCase(Locale.ROOT).trim();
                if (library != null) library.filter();
            }
            @Override public void afterTextChanged(Editable s) { }
        });
        ImageButton layoutToggle=icon(LibraryIcon.Shape.GRID,"Switch library layout",()->{
            int choice=prefs.getInt("list-layout",0)==1?0:1;
            prefs.edit().putInt("list-layout",choice).apply();
            libraryGrid=null;
            home();
        });
        if(prefs.getInt("list-layout",0)==0)
            layoutToggle.setImageDrawable(new LibraryIcon(LibraryIcon.Shape.LIST,ink));
        toolbar.addView(layoutToggle);
        ImageButton options = icon(LibraryIcon.Shape.MORE, "Library options", null);
        options.setOnClickListener(v -> {
            PopupMenu menu = new PopupMenu(this, options);
            menu.getMenu().add("Sync now").setOnMenuItemClickListener(item -> { sync(false); return true; });
            menu.getMenu().add("Settings").setOnMenuItemClickListener(item -> { settings(); return true; });
            menu.show();
        });
        toolbar.addView(options);
        content.addView(toolbar, new LinearLayout.LayoutParams(-1, dp(56)));
        LinearLayout searchRow=new LinearLayout(this);
        searchRow.setGravity(Gravity.CENTER_VERTICAL);
        searchRow.setBackground(searchBox);
        search.setBackground(null);
        search.setPadding(0,0,dp(10),0);
        searchRow.addView(icon(LibraryIcon.Shape.SEARCH,"Search notes",()->{
            search.requestFocus();
            ((android.view.inputmethod.InputMethodManager)getSystemService(INPUT_METHOD_SERVICE))
                    .showSoftInput(search,android.view.inputmethod.InputMethodManager.SHOW_IMPLICIT);
        }));
        searchRow.addView(search,new LinearLayout.LayoutParams(0,-1,1));
        content.addView(searchRow,new LinearLayout.LayoutParams(-1,dp(46)));
        LinearLayout summary = new LinearLayout(this);
        summary.setGravity(Gravity.CENTER_VERTICAL);
        noteCount = text("", 13);
        noteCount.setTextColor(muted);
        summary.addView(noteCount, new LinearLayout.LayoutParams(0, -2, 1));
        Button sort = button("", () -> {});
        sort.setText(prefs.getBoolean("reverse-title", false) ? "Title ↓" : "Title ↑");
        sort.setContentDescription("Reverse title sort order");
        buttonStyle(sort, paper, muted, 16);
        sort.setOnClickListener(v -> {
            boolean reverse = !prefs.getBoolean("reverse-title", false);
            prefs.edit().putBoolean("reverse-title", reverse).apply();
            sort.setText(reverse ? "Title ↓" : "Title ↑");
            if (library != null) library.filter();
        });
        summary.addView(sort);
        content.addView(summary);
        syncStatus = supporting("");
        content.addView(syncStatus);
        syncBar = new ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal);
        syncBar.setProgressTintList(ColorStateList.valueOf(accent));
        content.addView(syncBar, new LinearLayout.LayoutParams(-1, dp(3)));
        FrameLayout body = new FrameLayout(this);
        content.addView(body, new LinearLayout.LayoutParams(-1, 0, 1));
        GridView grid = new GridView(this);
        grid.setNumColumns(prefs.getInt("list-layout", 0) == 1 ? 1 : GridView.AUTO_FIT);
        grid.setColumnWidth(dp(wide() ? 190 : 138));
        grid.setStretchMode(GridView.STRETCH_COLUMN_WIDTH);
        grid.setHorizontalSpacing(dp(16));
        grid.setVerticalSpacing(dp(12));
        grid.setPadding(0, dp(6), 0, dp(84));
        grid.setClipToPadding(false);
        body.addView(grid);
        emptyLibrary = supporting("");
        emptyLibrary.setGravity(Gravity.CENTER);
        emptyLibrary.setVisibility(View.GONE);
        body.addView(emptyLibrary, new FrameLayout.LayoutParams(-1, -2, Gravity.CENTER));
        ImageButton addFiles = icon(LibraryIcon.Shape.ADD, "Import notes or PDFs", () -> {
            Intent pick = new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                    .setType("*/*").putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
            startActivityForResult(pick, PICK_NOTES);
        });
        addFiles.setImageDrawable(new LibraryIcon(LibraryIcon.Shape.ADD, onAccent));
        addFiles.setBackground(new RippleDrawable(ColorStateList.valueOf(0x33ffffff), background(accent, 28), null));
        addFiles.setElevation(dp(4));
        FrameLayout.LayoutParams floating = new FrameLayout.LayoutParams(dp(56), dp(56), Gravity.BOTTOM | Gravity.END);
        floating.bottomMargin = dp(16);
        floating.setMarginEnd(dp(4));
        body.addView(addFiles, floating);
        root.setFocusableInTouchMode(true);
        root.requestFocus();
        libraryGrid = grid;
        grid.setOnItemLongClickListener((parent, tile, position, id) -> {
            ((NoteTile) tile).actions();
            return true;
        });
        grid.setOnItemClickListener((parent, tile, position, id) -> {
            Library current = library;
            String key = current.getItem(position);
            String revision = current.notes.get(key);
            open(store(), current.files, current.queue, key, revision, !revision.isEmpty(), Cloud.title(key));
        });
        if (library != null) {
            grid.setAdapter(library);
            library.filter();
            updateFolderTabs();
            showProgress();
            chooseFolder();
            if (!approved.isEmpty()) sync(false);
            return;
        }
        try {
            library = new Library(store());
            grid.setAdapter(library);
            updateFolderTabs();
            sync(false);
        } catch (Exception ex) { updateProgress(message(ex), -1, false); }
    }

    ImageButton icon(LibraryIcon.Shape shape, String label, Runnable action) {
        ImageButton view = new ImageButton(this);
        view.setContentDescription(label);
        view.setImageDrawable(new LibraryIcon(shape, ink));
        view.setScaleType(ImageView.ScaleType.FIT_CENTER);
        view.setPadding(dp(12), dp(12), dp(12), dp(12));
        view.setBackground(new RippleDrawable(ColorStateList.valueOf(chip), null, background(0xffffffff, 24)));
        view.setLayoutParams(new LinearLayout.LayoutParams(dp(48), dp(48)));
        if (action != null) view.setOnClickListener(v -> action.run());
        return view;
    }

    private LinearLayout navigation() {
        LinearLayout panel = new LinearLayout(this);
        panel.setOrientation(LinearLayout.VERTICAL);
        panel.setBackgroundColor(dark ? surface : 0xfff0f0f1);
        panel.setPadding(dp(12), dp(20), dp(12), dp(12));
        TextView name = text("SNote Reader", 22);
        name.setTypeface(Typeface.DEFAULT_BOLD);
        name.setPadding(dp(12), dp(6), 0, dp(26));
        panel.addView(name);
        ScrollView scroll = new ScrollView(this);
        panel.addView(scroll, new LinearLayout.LayoutParams(-1, 0, 1));
        folderTabs = new LinearLayout(this);
        folderTabs.setOrientation(LinearLayout.VERTICAL);
        scroll.addView(folderTabs);
        Button settings = button("Settings", () -> {
            if (drawer != null) drawer.dismiss();
            settings();
        });
        buttonStyle(settings, android.graphics.Color.TRANSPARENT, ink, 16);
        settings.setGravity(Gravity.START | Gravity.CENTER_VERTICAL);
        panel.addView(settings);
        return panel;
    }

    private void openDrawer() {
        drawer = new android.app.Dialog(this);
        drawer.requestWindowFeature(android.view.Window.FEATURE_NO_TITLE);
        drawer.setContentView(navigation());
        updateFolderTabs();
        android.view.Window window = drawer.getWindow();
        window.setBackgroundDrawableResource(android.R.color.transparent);
        window.setGravity(Gravity.START);
        window.setLayout(Math.min(dp(304), getResources().getDisplayMetrics().widthPixels - dp(48)), -1);
        drawer.setOnDismissListener(d -> { drawer = null; if (!wide()) folderTabs = null; });
        drawer.show();
    }

    private void updateFolderTabs() {
        if (libraryGrid == null || folderTabs == null || library == null) return;
        folderTabs.removeAllViews();
        Map<String,Integer> counts = new TreeMap<>();
        for (String key : library.notes.keySet()) {
            String folder = Cloud.folderName(key);
            counts.put(folder, counts.getOrDefault(folder, 0) + 1);
        }
        folderTab("All notes", null, library.notes.size());
        folderTab("Trash",TRASH_TAB,trashEntries(library).size());
        if (!counts.isEmpty()) {
            TextView label = supporting("Folders");
            label.setPadding(dp(12), dp(22), 0, dp(8));
            folderTabs.addView(label);
            for (Map.Entry<String,Integer> entry : counts.entrySet())
                folderTab(entry.getKey().isEmpty() ? "Unfiled" : entry.getKey(), entry.getKey(), entry.getValue());
        }
    }

    private static final String TRASH_TAB="/trash";
    private List<File> trashEntries(Library lib){
        List<File> notes=new ArrayList<>();
        File[] dirs=new File(lib.storage,"trash").listFiles();
        if(dirs!=null)for(File dir:dirs){
            File[] files=dir.listFiles();
            if(files!=null)for(File file:files)if(file.isFile()&&Cloud.validKey(file.getName()))notes.add(file);
        }
        notes.sort((a,b)->b.getParent().compareTo(a.getParent()));
        return notes;
    }
    private void trashView(Library lib){
        List<File> files=trashEntries(lib);
        AlertDialog.Builder box=new AlertDialog.Builder(this).setTitle("Trash").setNegativeButton("Close",null);
        if(files.isEmpty())box.setMessage("Deleted local notes appear here. Online-only notes use Google Drive Trash.");
        else{
            String[] labels=new String[files.size()];
            for(int i=0;i<files.size();i++)labels[i]=Cloud.notePath(files.get(i).getName());
            box.setItems(labels,(d,i)->{
                File file=files.get(i);
                new AlertDialog.Builder(this).setTitle(labels[i]).setMessage("Restore to this device as a local note?")
                 .setPositiveButton("Restore",(a,w)->trashAction(lib,file,false))
                 .setNegativeButton("Cancel",null).setNeutralButton("Delete permanently",(a,w)->
                   new AlertDialog.Builder(this).setTitle("Permanently delete "+labels[i]+"?")
                    .setMessage("This cannot be undone.").setNegativeButton("Cancel",null)
                    .setPositiveButton("Delete permanently",(b,v)->trashAction(lib,file,true)).show()).show();
            });
        }
        box.show();
    }
    private void trashAction(Library lib,File file,boolean purge){
        if(syncing||library!=lib){Toast.makeText(this,"Wait for sync to finish",Toast.LENGTH_SHORT).show();return;}
        String key=file.getName();
        try{
            if(!file.isFile()||!Cloud.validKey(key)||!new File(lib.storage,"trash").equals(file.getParentFile().getParentFile()))throw new IOException("Trash entry unavailable");
            File inkFile=Handwriting.layer(file);
            if(purge){
                if(inkFile.exists()&&!inkFile.delete()||!file.delete())throw new IOException("Could not delete note");
            }else{
                String dest=key;
                int i=1;
                while(lib.notes.containsKey(dest)||new File(lib.files,dest).exists()||new File(lib.queue,dest).exists()
                        ||new File(lib.files,dest+".copy").exists()||new File(lib.files,dest+".edited").exists()||new File(lib.files,dest+".ink.json").exists()){
                    String name=Cloud.filename(key);
                    dest=Cloud.noteKey(Cloud.folderName(key),Cloud.title(key)+" restored ("+(i++)+")"+name.substring(name.lastIndexOf('.')));
                    if(!Cloud.validKey(dest))throw new IOException("Rename the conflicting note first");
                }
                File target=new File(lib.files,dest),copy=new File(target+".copy"),edited=new File(target+".edited");
                if(!copy.createNewFile())throw new IOException("Name in use");
                if(!edited.createNewFile()){copy.delete();throw new IOException("Name in use");}
                try{
                    if(inkFile.exists()&&!inkFile.renameTo(Handwriting.layer(target)))throw new IOException("Could not restore ink");
                    if(!file.renameTo(target))throw new IOException("Could not restore note");
                }catch(IOException e){
                    Handwriting.layer(target).renameTo(inkFile);copy.delete();edited.delete();throw e;
                }
                Map<String,String> entries=new LinkedHashMap<>(lib.notes);
                entries.put(dest,"");lib.replace(entries);writeCatalog(lib,entries);
            }
            file.getParentFile().delete();
            updateFolderTabs();
            Toast.makeText(this,purge?"Permanently deleted":"Restored to this device",Toast.LENGTH_SHORT).show();
        }catch(IOException e){Toast.makeText(this,e.getMessage(),Toast.LENGTH_LONG).show();}
    }
    private void folderTab(String label, String filter, int count) {
        boolean selected = Objects.equals(folderFilter, filter);
        LinearLayout row = new LinearLayout(this);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setPadding(dp(12), 0, dp(12), 0);
        row.setBackground(new RippleDrawable(ColorStateList.valueOf(chip),
                background(selected ? (dark ? chip : 0xffe1e1e3) : 0x00000000, 18), null));
        ImageView mark = new ImageView(this);
        mark.setImageDrawable(new LibraryIcon(filter == null ? LibraryIcon.Shape.NOTES : TRASH_TAB.equals(filter)?LibraryIcon.Shape.TRASH:LibraryIcon.Shape.FOLDER,
                selected ? accent : muted));
        row.addView(mark, new LinearLayout.LayoutParams(dp(20), dp(20)));
        TextView title = text(label, 15);
        title.setSingleLine();
        title.setEllipsize(TextUtils.TruncateAt.END);
        title.setPadding(dp(12), 0, dp(4), 0);
        row.addView(title, new LinearLayout.LayoutParams(0,-2,1));
        TextView total = text(String.valueOf(count), 13);
        total.setTextColor(muted);
        row.addView(total);
        row.setFocusable(true);
        row.setSelected(selected);
        row.setOnClickListener(v -> {
            if(TRASH_TAB.equals(filter)){if(drawer!=null)drawer.dismiss();trashView(library);return;}
            folderFilter = filter;
            library.filter();
            updateFolderTabs();
            libraryGrid.setSelection(0);
            if (drawer != null) drawer.dismiss();
        });
        folderTabs.addView(row, new LinearLayout.LayoutParams(-1, dp(48)));
    }

    private void chooseFolder() {
        if (pickingFolder || pending.isEmpty() || library == null || libraryGrid == null) return;
        pickingFolder = true;
        Set<Uri> batch = new LinkedHashSet<>(pending);
        List<String> names = new ArrayList<>(library.folders());
        List<String> options = new ArrayList<>();
        options.add("Unfiled");
        options.addAll(names);
        options.add("+ New folder");
        int theme = dark ? android.R.style.Theme_Material_Dialog_Alert : android.R.style.Theme_Material_Light_Dialog_Alert;
        AlertDialog.Builder builder = new AlertDialog.Builder(this, theme);
        LinearLayout contents = new LinearLayout(builder.getContext());
        contents.setOrientation(LinearLayout.VERTICAL);
        contents.setPadding(dp(22), dp(12), dp(22), dp(4));
        Spinner picker = new Spinner(builder.getContext());
        picker.setContentDescription("Destination folder");
        ArrayAdapter<String> adapter = new ArrayAdapter<>(builder.getContext(),
                android.R.layout.simple_spinner_item, options);
        adapter.setDropDownViewResource(android.R.layout.simple_spinner_dropdown_item);
        picker.setAdapter(adapter);
        TextView destinationLabel = new TextView(builder.getContext());
        destinationLabel.setText("Save to folder");
        contents.addView(destinationLabel);
        contents.addView(picker, new LinearLayout.LayoutParams(-1, dp(54)));
        EditText name = new EditText(builder.getContext());
        name.setSingleLine();
        name.setHint("New folder name");
        name.setVisibility(View.GONE);
        contents.addView(name, new LinearLayout.LayoutParams(-1, -2));
        picker.setOnItemSelectedListener(new AdapterView.OnItemSelectedListener() {
            @Override public void onItemSelected(AdapterView<?> parent, View view, int position, long id) {
                name.setVisibility(position == options.size() - 1 ? View.VISIBLE : View.GONE);
            }
            @Override public void onNothingSelected(AdapterView<?> parent) { }
        });
        if (folderFilter != null && names.contains(folderFilter)) picker.setSelection(names.indexOf(folderFilter) + 1);
        AlertDialog dialog = builder.setTitle(batch.size() == 1 ? "Save shared note"
                        : "Save " + batch.size() + " shared notes")
                .setView(contents).setNegativeButton("Cancel", null).setPositiveButton("Save", null).create();
        dialog.setOnDismissListener(ignored -> {
            pending.removeAll(batch);
            pickingFolder = false;
            chooseFolder();
        });
        dialog.show();
        dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener(view -> {
            int position = picker.getSelectedItemPosition();
            String folder = position <= 0 ? "" : position <= names.size() ? names.get(position - 1) : name.getText().toString().trim();
            if (position == options.size() - 1 && !Cloud.validFolder(folder)) {
                name.setError("Enter a short folder name without slashes");
                return;
            }
            for (Uri uri : batch) approved.put(uri, folder);
            folderFilter = null;
            if (library != null) {
                library.filter();
                updateFolderTabs();
            }
            dialog.dismiss();
            sync(false);
        });
    }

    private void migrate() {
        if (syncing) {
            Toast.makeText(this, "Wait for the current sync to finish", Toast.LENGTH_SHORT).show();
            return;
        }
        home();
        sync(true);
    }

    private void sync(boolean migrate) {
        if (syncing || library == null || (migrate && !SUPABASE_ENABLED)) return;
        syncing = true;
        attemptedCovers.clear();
        Library target = library;
        Map<Uri, String> imports = new LinkedHashMap<>(approved);
        approved.clear();
        updateProgress(migrate ? "Checking Supabase notes…" : "Checking for changes…", -1, true);
        worker.execute(() -> {
            String failure = null;
            try {
                Map<String, String> entries = catalog(target);
                publish(target, entries);
                for (Map.Entry<Uri, String> entry : imports.entrySet()) {
                    try { stage(entry.getKey(), entry.getValue(), target.queue); }
                    catch (Exception ex) { if (failure == null) failure = message(ex); }
                }
                if (migrate) {
                    Cloud source = new Cloud(prefs);
                    JSONArray existing = target.store.list();
                    for (int i = 0; i < existing.length(); i++) {
                        JSONObject item = existing.getJSONObject(i);
                        entries.put(item.getString("name"), item.optString("updated_at"));
                    }
                    JSONArray old = source.list();
                    int total = old.length();
                    for (int i = 0; i < total; i++) {
                        String key = old.getJSONObject(i).getString("name");
                        if (!Cloud.validKey(key) || new File(target.queue, key).isFile()) continue;
                        // Existing Drive notes take precedence over the old library.
                        if (entries.containsKey(key) && !entries.get(key).isEmpty()) continue;
                        report("Copying from Supabase · " + (i + 1) + " of " + total, -1);
                        File temp = File.createTempFile("migration-", ".tmp", target.queue);
                        try {
                            source.download(key, temp);
                            install(temp, new File(target.queue, key));
                        } finally { temp.delete(); }
                    }
                }
                entries.putAll(localNotes(target.queue));
                publish(target, entries);
                File[] queued = target.queue.listFiles((dir, name) -> Cloud.validKey(name));
                if (queued != null) for (int i = 0; i < queued.length; i++) {
                    File file = queued[i];
                    String label = "Uploading " + (i + 1) + " of " + queued.length + " · " + Cloud.title(file.getName());
                    report(label, 0);
                    long size = file.length();
                    try {
                        target.store.upload(file.getName(), file, bytes -> report(label, (int) (bytes * 100 / size)));
                        install(file, new File(target.files, file.getName()));
                        new File(target.files, file.getName() + ".version").delete();
                    } catch (Exception ex) {
                        if (failure == null) failure = "Upload pending. " + message(ex);
                        break;
                    }
                }
                report("Refreshing library…", -1);
                JSONArray available = target.store.list();
                Map<String, String> refreshed = new LinkedHashMap<>();
                refreshed.putAll(localNotes(target.queue));
                for (int i = 0; i < available.length(); i++) {
                    JSONObject note = available.getJSONObject(i);
                    String key = note.getString("name");
                    if (Cloud.validKey(key)) refreshed.put(key, note.optString("updated_at"));
                }
                addEdited(target, refreshed);
                for (String cached : localNotes(target.files).keySet()) {
                    if (!refreshed.containsKey(cached)) forget(target, cached);
                }
                writeCatalog(target, refreshed);
                publish(target, refreshed);
            } catch (Exception ex) {
                if (failure == null) failure = message(ex);
            }
            String result = failure;
            runOnUiThread(() -> {
                if (isDestroyed()) return;
                syncing = false;
                updateProgress(result != null ? result : target.notes.isEmpty() ?
                        "" : "Sync complete", -1, false);
                if (library == target) {
                    nextCover();
                    chooseFolder();
                    if (!approved.isEmpty()) sync(false);
                }
            });
        });
    }

    private static void forget(Library lib, String key) {
        for (File dir : new File[]{lib.files, lib.previews}) {
            new File(dir, key).delete();
            new File(dir, key + ".version").delete();
        }
    }

    private void changeNote(Library target, String key, String destination) {
        if (target != library || syncing || !target.notes.containsKey(key) || new File(target.queue, key).exists()) {
            Toast.makeText(this, "Finish syncing the note first", Toast.LENGTH_SHORT).show();
            return;
        }
        if (destination != null && target.notes.containsKey(destination)) {
            Toast.makeText(this, "A note with that name already exists", Toast.LENGTH_SHORT).show();
            return;
        }
        syncing = true;
        updateProgress(destination == null ? "Deleting note…" : "Renaming note…", -1, true);
        Map<String, String> updated = new LinkedHashMap<>(target.notes);
        worker.execute(() -> {
            try {
                boolean local=new File(target.files,key+".copy").isFile();
                String[] suffixes={"",".copy",".edited",".ink.json",".version"};
                if(destination==null){
                    File source=new File(target.files,key);
                    File archived=null;
                    if(source.isFile()){
                        File dir=directory(directory(target.storage,"trash"),System.currentTimeMillis()+"-"+UUID.randomUUID());
                        archived=new File(dir,key);
                        File inkFile=Handwriting.layer(source);
                        if(inkFile.exists()&&!inkFile.renameTo(Handwriting.layer(archived)))throw new IOException("Cannot move handwriting to Trash");
                        if(!source.renameTo(archived)){
                            Handwriting.layer(archived).renameTo(inkFile);throw new IOException("Cannot move note to Trash");
                        }
                    }else if(local)throw new IOException("Local copy missing");
                    try{if(!local)target.store.delete(key);}
                    catch(Exception e){
                        if(archived!=null&&archived.renameTo(source))Handwriting.layer(archived).renameTo(Handwriting.layer(source));
                        throw e;
                    }
                    for(String suffix:suffixes){
                        File f=new File(target.files,key+suffix);
                        if(f.exists()&&!f.delete())throw new IOException("Could not remove local note data");
                    }
                    forget(target,key);
                    updated.remove(key);
                }else{
                    java.util.LinkedHashMap<File,File> moved=new java.util.LinkedHashMap<>();
                    try{
                        for(String suffix:suffixes){
                            File from=new File(target.files,key+suffix),to=new File(target.files,destination+suffix);
                            if(to.exists())throw new IOException("Name already in use");
                            if(!from.exists())continue;
                            if(!from.renameTo(to))throw new IOException("Could not rename local note data");
                            moved.put(from,to);
                        }
                        if(!local)target.store.rename(key,destination);
                    }catch(Exception error){
                        for(Map.Entry<File,File> entry:moved.entrySet()){
                            if(!entry.getValue().renameTo(entry.getKey()))throw new IOException("Rename interrupted. Check both note names.",error);
                        }
                        throw error;
                    }
                    updated.put(destination,updated.remove(key));
                    for(String suffix:new String[]{"",".version"}){
                        File preview=new File(target.previews,key+suffix);
                        if(preview.exists())preview.renameTo(new File(target.previews,destination+suffix));
                    }
                }
                publish(target, updated);
                writeCatalog(target, updated);
                runOnUiThread(() -> { syncing = false; if (!isDestroyed() && target == library) sync(false); });
            } catch (Exception ex) {
                runOnUiThread(() -> {
                    syncing = false;
                    if (!isDestroyed()) { updateProgress(message(ex), -1, false); chooseFolder(); }
                });
            }
        });
    }

    private void publish(Library target, Map<String, String> entries) {
        Map<String, String> copy = new LinkedHashMap<>(entries);
        runOnUiThread(() -> {
            if (library == target && !isDestroyed()) {
                target.replace(copy);
                chooseFolder();
            }
        });
    }

    private void report(String text, int percent) {
        runOnUiThread(() -> { if (!isDestroyed()) updateProgress(text, percent, true); });
    }

    private void updateProgress(String text, int percent, boolean active) {
        progressText = text;
        progressPercent = percent;
        progressActive = active;
        showProgress();
    }

    private void showProgress() {
        if (libraryGrid == null) return;
        syncStatus.setText(progressPercent < 0 ? progressText : progressText + " · " + progressPercent + "%");
        syncStatus.setVisibility(progressText.isEmpty() || "Sync complete".equals(progressText) ? View.GONE : View.VISIBLE);
        syncBar.setVisibility(progressActive ? View.VISIBLE : View.GONE);
        syncBar.setIndeterminate(progressPercent < 0);
        if (progressPercent >= 0) syncBar.setProgress(progressPercent);
    }

    private static void addEdited(Library target,Map<String,String> entries){
        for(String k:localNotes(target.files).keySet())if(new File(target.files,k+".edited").isFile())entries.put(k,"");
    }
    private static Map<String, String> catalog(Library target) {
        Map<String, String> entries = localNotes(target.queue);
        try (InputStream input = new FileInputStream(new File(target.storage, "catalog.json"))) {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            Cloud.copy(input, out, 2L * 1024 * 1024);
            JSONObject data = new JSONObject(new String(out.toByteArray(), StandardCharsets.UTF_8));
            Iterator<String> keys = data.keys();
            while (keys.hasNext()) {
                String key = keys.next();
                if (Cloud.validKey(key)) entries.put(key, data.optString(key));
            }
        } catch (Exception ignored) { entries.putAll(localNotes(target.files)); }
        addEdited(target,entries);
        return entries;
    }

    private static void writeCatalog(Library target, Map<String, String> entries) throws IOException {
        File temp = File.createTempFile("catalog-", ".tmp", target.storage);
        try {
            try (OutputStream output = new FileOutputStream(temp)) {
                output.write(new JSONObject(entries).toString().getBytes(StandardCharsets.UTF_8));
            }
            install(temp, new File(target.storage, "catalog.json"));
        } finally { temp.delete(); }
    }

    private static File directory(File root, String name) throws IOException {
        File dir = new File(root, name);
        if (!dir.mkdirs() && !dir.isDirectory()) throw new IOException("Could not open local storage");
        return dir;
    }

    private static Map<String, String> localNotes(File... folders) {
        Map<String, String> notes = new LinkedHashMap<>();
        for (File folder : folders) {
            String[] names = folder.list();
            if (names != null) for (String key : names) if (Cloud.validKey(key)) notes.put(key, "");
        }
        return notes;
    }

    private void stage(Uri uri, String folder, File queue) throws Exception {
        String name;
        try (Cursor cursor = getContentResolver().query(uri, new String[]{OpenableColumns.DISPLAY_NAME},
                null, null, null)) {
            if (cursor == null || !cursor.moveToFirst()) throw new IOException("Could not read the shared file name");
            name = cursor.getString(0);
        }
        if (name == null || !Cloud.supportedName(name)) {
            throw new IOException("Share a PDF or Samsung Notes file (.sdocx)");
        }
        if (name.contains("/") || name.contains("\\")) throw new IOException("Invalid shared file name");
        String key = Cloud.noteKey(folder, name);
        if (!Cloud.validKey(key)) throw new IOException("The shared file name is too long");
        File temp = File.createTempFile("import-", ".tmp", queue);
        try {
            try (InputStream in = getContentResolver().openInputStream(uri);
                 OutputStream out = new FileOutputStream(temp)) {
                if (in == null) throw new IOException("Could not open the shared file");
                Cloud.copy(in, out, Cloud.LIMIT);
            }
            if (name.toLowerCase(Locale.ROOT).endsWith(".pdf")) {
                try (android.graphics.pdf.PdfRenderer pdf = PdfPages.open(temp)) {
                    if (pdf.getPageCount() < 1) throw new IOException("PDF has no pages");
                }
            } else try (java.util.zip.ZipFile zip = new java.util.zip.ZipFile(temp)) {
                boolean hasPages = false;
                for (Enumeration<? extends java.util.zip.ZipEntry> entries = zip.entries(); entries.hasMoreElements();) {
                    if (entries.nextElement().getName().endsWith(".page")) { hasPages = true; break; }
                }
                if (!hasPages) throw new IOException("The shared file has no Samsung Notes pages");
            }
            install(temp, new File(queue, key));
        } finally { temp.delete(); }
    }

    private void open(SyncStore cloud, File files, File queue, String key, String revision,
                      boolean online, String title) {
        int request = layout(title, true);
        TextView heading = (TextView) root.getChildAt(0);
        root.removeView(heading);
        root.setPadding(0,0,0,0);
        heading.setTextSize(17);
        heading.setPadding(dp(4), 0, dp(6), 0);
        heading.setSingleLine(true);
        LinearLayout toolbar = new LinearLayout(this);
        toolbar.setGravity(Gravity.CENTER_VERTICAL);
        toolbar.addView(icon(LibraryIcon.Shape.BACK, "Back to library", this::home));
        toolbar.addView(heading, new LinearLayout.LayoutParams(0, -2, 1));
        toolbar.setPadding(dp(4),0,dp(4),0);
        root.addView(toolbar,new LinearLayout.LayoutParams(-1,dp(56)));
        View line = new View(this);
        line.setBackgroundColor(outline);
        root.addView(line,new LinearLayout.LayoutParams(-1,1));
        TextView status = supporting("Opening note…");
        root.addView(status);
        ProgressBar loading = new ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal);
        loading.setIndeterminate(true);
        loading.setIndeterminateTintList(ColorStateList.valueOf(accent));
        root.addView(loading, new LinearLayout.LayoutParams(dp(84), dp(4)));
        boolean preferLocal = syncing;
        readerWorker.execute(() -> {
            File local = new File(files, key);
            File staged = new File(queue, key);
            try {
                if (staged.isFile()) local = staged;
                else if (online && !new File(files,key+".edited").isFile() && !revision.isEmpty() && (!preferLocal || !local.isFile())) {
                    File marker = new File(files, key + ".version");
                    if (!local.isFile() || !revision.equals(readMarker(marker))) {
                        File temp = File.createTempFile("download-", ".tmp", files);
                        try {
                            runOnUiThread(() -> {
                                if (screen == request) status.setText("Downloading note…");
                            });
                            cloud.download(key, temp);
                            install(temp, local);
                            try (OutputStream out = new FileOutputStream(marker)) {
                                out.write(revision.getBytes(StandardCharsets.UTF_8));
                            }
                        } catch (Exception ex) {
                            if (!local.isFile()) throw ex;
                            runOnUiThread(() -> { if (screen == request) status.setText("Showing a cached copy"); });
                        } finally { temp.delete(); }
                    }
                }
                if (!local.isFile()) throw new IOException("Connect to the internet to download this note");
                File note = local;
                runOnUiThread(() -> {
                    if (screen != request) return;
                    loading.setVisibility(View.GONE);
                    if (!"Showing a cached copy".contentEquals(status.getText())) status.setVisibility(View.GONE);
                    File promoted = new File(files, key);
                    render(toolbar, note, promoted, Cloud.filename(key).toLowerCase(Locale.ROOT).endsWith(".pdf"));
                });
            } catch (Exception ex) {
                runOnUiThread(() -> { if (screen == request) { loading.setVisibility(View.GONE); status.setText(message(ex)); } });
            }
        });
    }

    private static String readMarker(File marker) throws IOException {
        if (!marker.exists()) return "";
        try (InputStream input = new FileInputStream(marker)) {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            Cloud.copy(input, out, 1024);
            return new String(out.toByteArray(), StandardCharsets.UTF_8);
        }
    }

    private static void install(File source, File target) throws IOException {
        if (!source.renameTo(target)) throw new IOException("Could not save the note");
    }

    private final class NoteTile extends LinearLayout {
        private final ImageView preview;
        private String key, displayedCover;
        private final TextView more;
        private final TextView title;
        private final TextView placeholder;
        private final TextView section;

        NoteTile() {
            super(MainActivity.this);
            boolean row = prefs.getInt("list-layout", 0) == 1;
            setOrientation(row ? HORIZONTAL : VERTICAL);
            setGravity(Gravity.CENTER_VERTICAL);
            setPadding(dp(1), dp(1), dp(1), dp(8));
            GradientDrawable card = MainActivity.this.background(row ? surface : paper, 7);
            setBackground(new RippleDrawable(ColorStateList.valueOf(dark ? 0x28ffffff : 0x22000000), card, null));
            setClipToOutline(true);
            FrameLayout cover = new FrameLayout(MainActivity.this) {
                @Override protected void onMeasure(int width, int height) {
                    if (!row) height = MeasureSpec.makeMeasureSpec((int)(MeasureSpec.getSize(width) * 1.18f), MeasureSpec.EXACTLY);
                    super.onMeasure(width, height);
                }
            };
            GradientDrawable sheet = MainActivity.this.background(surface, 6);
            sheet.setStroke(dp(1), outline);
            cover.setBackground(sheet);
            cover.setClipToOutline(true);
            addView(cover, new LayoutParams(row ? dp(76) : -1, row ? dp(76) : -2));
            preview = new ImageView(MainActivity.this);
            preview.setScaleType(ImageView.ScaleType.CENTER_CROP);
            preview.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
            cover.addView(preview, new FrameLayout.LayoutParams(-1, -1));
            placeholder = text("▤", 33);
            placeholder.setTextColor(muted);
            placeholder.setGravity(Gravity.CENTER);
            placeholder.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
            cover.addView(placeholder, new FrameLayout.LayoutParams(-1, -1));
            title = text("", 15);
            title.setTypeface(Typeface.create("sans-serif-medium", Typeface.NORMAL));
            title.setPadding(dp(1), 0, 0, 0);
            title.setMaxLines(1);
            title.setEllipsize(TextUtils.TruncateAt.END);
            LinearLayout caption = new LinearLayout(MainActivity.this);
            caption.setOrientation(VERTICAL);
            caption.setPadding(dp(row ? 12 : 1), 0, 0, 0);
            addView(caption, row ? new LayoutParams(0, -2, 1) : new LayoutParams(-1, -2));
            LinearLayout line = new LinearLayout(MainActivity.this);
            line.setGravity(Gravity.CENTER_VERTICAL);
            line.addView(title, new LayoutParams(0, -2, 1));
            more = text("⋮", 24);
            more.setGravity(Gravity.CENTER);
            more.setFocusable(false);
            more.setOnClickListener(v -> actions());
            more.setTextColor(muted);
            line.addView(more, new LayoutParams(dp(32), dp(38)));
            caption.addView(line);
            section = text("", 12);
            section.setSingleLine();
            section.setEllipsize(TextUtils.TruncateAt.END);
            section.setTextColor(muted);
            section.setPadding(dp(1), 0, dp(1), 0);
            caption.addView(section, new LayoutParams(-1, -2));
        }

        void actions() {
            Library target = library;
            String selected = key;
            PopupMenu menu = new PopupMenu(MainActivity.this, more);
            menu.getMenu().add("Rename");
            menu.getMenu().add("Delete");
            menu.setOnMenuItemClickListener(item -> {
                if (item.getTitle().equals("Delete")) {
                    new AlertDialog.Builder(MainActivity.this).setTitle("Delete “" + Cloud.title(selected) + "”?")
                            .setMessage(new File(target.files,selected+".copy").isFile()?"Move this local copy and its edits to Trash?":"Move this note to Google Drive Trash on all devices? A downloaded copy will move to local Trash.")
                            .setNegativeButton("Cancel", null).setPositiveButton("Delete",
                                    (d,w) -> changeNote(target, selected, null)).show();
                } else {
                    EditText input = new EditText(MainActivity.this);
                    input.setSingleLine(); input.setText(Cloud.title(selected)); input.selectAll();
                    AlertDialog dialog = new AlertDialog.Builder(MainActivity.this).setTitle("Rename note")
                            .setView(input).setNegativeButton("Cancel", null).setPositiveButton("Save", null).create();
                    dialog.show();
                    dialog.getButton(-1).setOnClickListener(v -> {
                        String name = input.getText().toString().trim();
                        String old = Cloud.filename(selected);
                        String extension=old.substring(old.lastIndexOf('.'));
                        if(name.toLowerCase(java.util.Locale.ROOT).endsWith(extension.toLowerCase(java.util.Locale.ROOT)))name=name.substring(0,name.length()-extension.length()).trim();
                        String next = Cloud.noteKey(Cloud.folderName(selected), name + extension);
                        if (name.isEmpty() || name.contains("/") || !Cloud.validKey(next)) { input.setError("Enter a valid note name"); return; }
                        if (!next.equals(selected) && target.notes.containsKey(next)) { input.setError("Name already in use"); return; }
                        dialog.dismiss();
                        if (!next.equals(selected)) changeNote(target, selected, next);
                    });
                }
                return true;
            });
            menu.show();
        }

        void bind(String key, File thumbnail) {
            this.key = key;
            String name = Cloud.title(key), folder = Cloud.folderName(key);
            more.setContentDescription("Options for " + name);
            title.setText(name);
            String type = Cloud.filename(key).toLowerCase(Locale.ROOT).endsWith(".pdf") ? "PDF" : "Samsung Notes";
            section.setText(folder.isEmpty() ? type : type + "  ·  " + folder);
            long modified = thumbnail.lastModified();
            String identity = thumbnail.getPath() + ":" + modified;
            if (identity.equals(displayedCover)) return;
            displayedCover = identity;
            android.graphics.Bitmap cached = images.get(identity);
            showCover(cached);
            if (modified == 0 || cached != null) return;
            coverDecoder.execute(() -> {
                android.graphics.Bitmap bitmap = BitmapFactory.decodeFile(thumbnail.getPath());
                if (bitmap == null) return;
                images.put(identity, bitmap);
                runOnUiThread(() -> {
                    if (!isDestroyed() && identity.equals(displayedCover)) showCover(bitmap);
                });
            });
        }

        private void showCover(android.graphics.Bitmap bitmap) {
            preview.setImageBitmap(bitmap);
            placeholder.setVisibility(bitmap == null ? View.VISIBLE : View.GONE);
        }
    }

    private void render(LinearLayout toolbar, File note, File promoted, boolean pdf) {
        if (!pdf) {
            try {
                nativeReader = new NativeReader(this, toolbar, prefs, note, promoted, () -> {
                    closeReader();
                    renderClassic(note, promoted, false);
                });
                root.addView(nativeReader, new LinearLayout.LayoutParams(-1, 0, 1));
                return;
            } catch (UnsatisfiedLinkError unavailable) {
                // Builds without a matching native ABI still support the classic viewer.
            }
        }
        renderClassic(note, promoted, pdf);
    }

    private void renderClassic(File note, File promoted, boolean pdf) {
        reader = new WebView(this);
        reader.setBackgroundColor(paper);
        WebSettings settings = reader.getSettings();
        settings.setJavaScriptEnabled(true);
        settings.setDomStorageEnabled(true);
        settings.setAllowFileAccess(false);
        settings.setAllowContentAccess(false);
        settings.setBuiltInZoomControls(true);
        settings.setDisplayZoomControls(false);
        settings.setUseWideViewPort(true);
        reader.setWebViewClient(new WebViewClient() {
            @Override public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) { return true; }

            @Override public WebResourceResponse shouldInterceptRequest(WebView view, WebResourceRequest request) {
                Uri url = request.getUrl();
                if (!"notes-reader.invalid".equals(url.getHost()) || !"https".equals(url.getScheme())
                        || !"GET".equals(request.getMethod())) return missing();
                String path = url.getPath();
                if (path == null) return missing();
                try {
                    if (pdf && (path.equals("/pdf-count") || path.startsWith("/pdf-page/"))) {
                        return PdfPages.response(note.isFile() ? note : promoted, path);
                    }
                    switch (path) {
                        case "/pdf.html": return asset("pdf.html", "text/html");
                        case "/pdf.js": return asset("pdf.js", "text/javascript");
                        case "/index.html": return asset("index.html", "text/html");
                        case "/reader.css": return asset("reader.css", "text/css");
                        case "/pages.js": return asset("pages.js", "text/javascript");
                        case "/page-worker.js": return asset("page-worker.js", "text/javascript");
                        case "/reader.js": return asset("reader.js", "text/javascript");
                        case "/sdocx.js": return asset("sdocx.js", "text/javascript");
                        case "/sdocx_bg.wasm": return asset("sdocx_bg.wasm", "application/wasm");
                        case "/note.sdocx":
                            InputStream input;
                            try { input = new FileInputStream(note); }
                            catch (FileNotFoundException ex) { input = new FileInputStream(promoted); }
                            return new WebResourceResponse("application/octet-stream", null, input);
                        default: return missing();
                    }
                } catch (IOException ex) { return missing(); }
            }
        });
        root.addView(reader, new LinearLayout.LayoutParams(-1, 0, 1));
        reader.loadUrl(VIEWER + (pdf ? "/pdf.html" : "/index.html") + "?appearance=" + (dark ? "dark" : "light"));
    }

    private WebResourceResponse asset(String filename, String mime) throws IOException {
        return new WebResourceResponse(mime, mime.startsWith("text/") ? "utf-8" : null,
                getAssets().open("reader/" + filename));
    }

    private static WebResourceResponse missing() {
        return new WebResourceResponse("text/plain", "utf-8", 404, "Not found",
                Collections.emptyMap(), new ByteArrayInputStream(new byte[0]));
    }

    boolean knownNote(String key){return library!=null&&library.notes.containsKey(key);}
    private void closeReader() {
        if (nativeReader != null) {
            nativeReader.close();
            root.removeView(nativeReader);
            nativeReader = null;
        }
        if (reader == null) return;
        root.removeView(reader);
        reader.destroy();
        reader = null;
    }

    private static String message(Exception ex) {
        return ex.getMessage() == null ? "Could not complete the request" : ex.getMessage();
    }

    @Override public void onBackPressed() {
        if (nativeReader != null && nativeReader.interceptBack()) return;
        if (subpage && hasAccount()) home();
        else super.onBackPressed();
    }

    @Override public void onConfigurationChanged(Configuration config) {
        super.onConfigurationChanged(config);
        if (drawer != null) drawer.dismiss();
        if (libraryGrid != null) {
            int first = libraryGrid.getFirstVisiblePosition();
            libraryGrid = null;
            home();
            libraryGrid.setSelection(first);
        }
    }

    @Override protected void onDestroy() {
        ++screen;
        closeReader();
        covers.close();
        coverDecoder.shutdownNow();
        worker.shutdownNow();
        readerWorker.shutdownNow();
        super.onDestroy();
    }
}
