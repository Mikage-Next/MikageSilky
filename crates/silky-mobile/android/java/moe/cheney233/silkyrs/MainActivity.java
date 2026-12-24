package moe.cheney233.silkyrs;

import android.app.Activity;
import android.app.AlertDialog;
import android.app.NativeActivity;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.DialogInterface;
import android.content.Intent;
import android.content.pm.ActivityInfo;
import android.content.res.Configuration;
import android.database.Cursor;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.ParcelFileDescriptor;
import android.provider.DocumentsContract;
import android.provider.DocumentsContract.Document;
import android.provider.OpenableColumns;
import android.text.InputType;
import android.view.DisplayCutout;
import android.view.KeyEvent;
import android.view.View;
import android.view.Window;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.TextView;

import java.io.IOException;
import java.util.ArrayDeque;
import java.util.HashSet;
import java.util.Locale;

/**
 * The parts of the system that native code cannot reach by itself. The public
 * methods are called from native threads, so anything touching views goes
 * through the UI thread and anything read back is volatile or synchronized.
 */
public class MainActivity extends NativeActivity {
    private static final int PICK_FILE = 1;
    private static final int PICK_FOLDER = 2;

    /** Left, top, right, bottom; replaced whole, never changed in place. */
    private volatile int[] cutout = new int[4];

    // UI thread only.
    private Boolean game;
    private AlertDialog dialog;

    // Guarded by this.
    private Uri pickedUri;
    private boolean pickedTree;
    private String answer;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        Window window = getWindow();
        if (Build.VERSION.SDK_INT >= 28) {
            WindowManager.LayoutParams attrs = window.getAttributes();
            attrs.layoutInDisplayCutoutMode = Build.VERSION.SDK_INT >= 30
                    ? WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS
                    : WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
            window.setAttributes(attrs);
        }
        window.getDecorView().setOnApplyWindowInsetsListener(new View.OnApplyWindowInsetsListener() {
            @Override
            public WindowInsets onApplyWindowInsets(View view, WindowInsets insets) {
                keepCutout(insets);
                return view.onApplyWindowInsets(insets);
            }
        });
        hideBars();
    }

    @Override
    public void onWindowFocusChanged(boolean focus) {
        super.onWindowFocusChanged(focus);
        if (focus) {
            hideBars();
        }
    }

    @Override
    protected void onDestroy() {
        if (dialog != null) {
            dialog.dismiss();
        }
        super.onDestroy();
    }

    private void keepCutout(WindowInsets insets) {
        if (Build.VERSION.SDK_INT < 28) {
            return;
        }
        DisplayCutout c = insets.getDisplayCutout();
        cutout = c == null
                ? new int[4]
                : new int[] {c.getSafeInsetLeft(), c.getSafeInsetTop(),
                        c.getSafeInsetRight(), c.getSafeInsetBottom()};
    }

    @SuppressWarnings("deprecation")
    private void hideBars() {
        Window window = getWindow();
        View decor = window.getDecorView();
        if (Build.VERSION.SDK_INT >= 30) {
            window.setDecorFitsSystemWindows(false);
            WindowInsetsController c = window.getInsetsController();
            if (c != null) {
                c.setSystemBarsBehavior(
                        WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
                c.hide(WindowInsets.Type.systemBars());
            }
        } else {
            decor.setSystemUiVisibility(View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                    | View.SYSTEM_UI_FLAG_FULLSCREEN
                    | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                    | View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                    | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                    | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION);
        }
    }

    public void setGame(final boolean on) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (game != null && game == on) {
                    return;
                }
                game = on;
                if (on) {
                    setRequestedOrientation(ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE);
                    getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                } else {
                    boolean tablet =
                            getResources().getConfiguration().smallestScreenWidthDp >= 600;
                    setRequestedOrientation(tablet
                            ? ActivityInfo.SCREEN_ORIENTATION_FULL_USER
                            : ActivityInfo.SCREEN_ORIENTATION_PORTRAIT);
                    getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                }
            }
        });
    }

    public int[] insets() {
        return cutout.clone();
    }

    public int cutoutRight() {
        int[] c = cutout;
        int way = getResources().getConfiguration().orientation;
        if (way != Configuration.ORIENTATION_LANDSCAPE || c[0] == c[2]) {
            return -1;
        }
        return c[2] > c[0] ? 1 : 0;
    }

    public void pick(final boolean folder) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                Intent intent;
                if (folder) {
                    intent = new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE);
                } else {
                    intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
                    intent.setType("*/*");
                    intent.addCategory(Intent.CATEGORY_OPENABLE);
                }
                try {
                    startActivityForResult(intent, folder ? PICK_FOLDER : PICK_FILE);
                } catch (ActivityNotFoundException e) {
                    android.util.Log.w("silky", "no file picker", e);
                }
            }
        });
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        if (result != Activity.RESULT_OK || data == null || data.getData() == null) {
            return;
        }
        if (request == PICK_FILE || request == PICK_FOLDER) {
            synchronized (this) {
                pickedUri = data.getData();
                pickedTree = request == PICK_FOLDER;
            }
        }
    }

    public String picked() {
        Uri uri;
        boolean tree;
        synchronized (this) {
            uri = pickedUri;
            tree = pickedTree;
            pickedUri = null;
        }
        if (uri == null) {
            return null;
        }
        String name = null;
        try {
            Uri doc = tree
                    ? DocumentsContract.buildDocumentUriUsingTree(
                            uri, DocumentsContract.getTreeDocumentId(uri))
                    : uri;
            try (Cursor c = getContentResolver().query(
                    doc, new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null)) {
                if (c != null && c.moveToFirst()) {
                    name = c.getString(0);
                }
            }
        } catch (RuntimeException e) {
            // The provider's failure; the listing will report it properly.
            android.util.Log.w("silky", "no name for " + uri, e);
        }
        if (name == null) {
            name = uri.getLastPathSegment();
        }
        if (name == null) {
            name = "game";
        }
        return (tree ? "T" : "F") + '\n' + name.replace('\n', ' ') + '\n' + uri;
    }

    public String list(String uri, boolean tree) throws IOException {
        try {
            StringBuilder out = new StringBuilder();
            if (tree) {
                listTree(Uri.parse(uri), out);
            } else {
                listFile(Uri.parse(uri), out);
            }
            return out.toString();
        } catch (RuntimeException e) {
            // Providers report refusals as all sorts of unchecked exceptions.
            throw new IOException(e.getMessage() != null ? e.getMessage() : e.toString(), e);
        }
    }

    private void listFile(Uri uri, StringBuilder out) throws IOException {
        String name = null;
        long size = -1;
        String[] columns = {OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE};
        try (Cursor c = getContentResolver().query(uri, columns, null, null, null)) {
            if (c == null || !c.moveToFirst()) {
                throw new IOException("the file cannot be read");
            }
            name = c.getString(0);
            if (!c.isNull(1)) {
                size = c.getLong(1);
            }
        }
        if (size < 0) {
            size = statSize(uri);
        }
        // The caller names a single file itself, so this one only has to be a line.
        name = name == null ? "file" : name.replace('\n', ' ').replace('\t', ' ');
        out.append(size).append('\t').append(uri).append('\t').append(name).append('\n');
    }

    private long statSize(Uri uri) throws IOException {
        try (ParcelFileDescriptor fd = getContentResolver().openFileDescriptor(uri, "r")) {
            return fd == null ? 0 : Math.max(0, fd.getStatSize());
        }
    }

    private void listTree(Uri tree, StringBuilder out) throws IOException {
        String[] columns = {Document.COLUMN_DOCUMENT_ID, Document.COLUMN_DISPLAY_NAME,
                Document.COLUMN_MIME_TYPE, Document.COLUMN_SIZE};
        // Pairs of document id and the path under the picked folder.
        ArrayDeque<String[]> folders = new ArrayDeque<>();
        HashSet<String> seen = new HashSet<>();
        String root = DocumentsContract.getTreeDocumentId(tree);
        folders.add(new String[] {root, ""});
        seen.add(root);
        while (!folders.isEmpty()) {
            String[] folder = folders.remove();
            Uri children = DocumentsContract.buildChildDocumentsUriUsingTree(tree, folder[0]);
            try (Cursor c = getContentResolver().query(children, columns, null, null, null)) {
                if (c == null) {
                    throw new IOException("the folder cannot be read");
                }
                while (c.moveToNext()) {
                    String id = c.getString(0);
                    String name = c.getString(1);
                    if (id == null || name == null || name.isEmpty() || name.startsWith(".")
                            || name.indexOf('\n') >= 0 || name.indexOf('\t') >= 0
                            || name.indexOf('/') >= 0) {
                        continue;
                    }
                    String path = folder[1] + name;
                    if (Document.MIME_TYPE_DIR.equals(c.getString(2))) {
                        // A provider may link a folder back into itself.
                        if (seen.add(id)) {
                            folders.add(new String[] {id, path + "/"});
                        }
                    } else {
                        Uri file = DocumentsContract.buildDocumentUriUsingTree(tree, id);
                        long size = c.isNull(3) ? statSize(file) : c.getLong(3);
                        out.append(Math.max(0, size)).append('\t').append(file)
                                .append('\t').append(path).append('\n');
                    }
                }
            }
        }
    }

    public int openFd(String uri) throws IOException {
        ParcelFileDescriptor fd = getContentResolver().openFileDescriptor(Uri.parse(uri), "r");
        if (fd == null) {
            throw new IOException("the file cannot be opened");
        }
        return fd.detachFd();
    }

    public void askText(final String title, final String initial, final String ok,
            final String cancel) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (dialog == null && !isFinishing()) {
                    showText(title, initial, ok, cancel);
                }
            }
        });
    }

    private void showText(String title, String initial, String ok, String cancel) {
        AlertDialog.Builder builder = new AlertDialog.Builder(
                this, android.R.style.Theme_DeviceDefault_Dialog_Alert);
        final EditText edit = new EditText(builder.getContext());
        edit.setInputType(InputType.TYPE_CLASS_TEXT);
        edit.setSingleLine(true);
        edit.setText(initial);
        edit.selectAll();
        // Without this a phone on its side gives the whole screen to the keyboard.
        edit.setImeOptions(EditorInfo.IME_ACTION_DONE | EditorInfo.IME_FLAG_NO_EXTRACT_UI);
        FrameLayout box = new FrameLayout(builder.getContext());
        int pad = Math.round(20 * getResources().getDisplayMetrics().density);
        box.setPadding(pad, 0, pad, 0);
        box.addView(edit);

        final boolean[] answered = {false};
        builder.setTitle(title).setView(box)
                .setPositiveButton(ok, new DialogInterface.OnClickListener() {
                    @Override
                    public void onClick(DialogInterface d, int which) {
                        answered[0] = true;
                        answer("T" + edit.getText());
                    }
                })
                .setNegativeButton(cancel, null);
        final AlertDialog made = builder.create();
        made.setOnDismissListener(new DialogInterface.OnDismissListener() {
            @Override
            public void onDismiss(DialogInterface d) {
                if (!answered[0]) {
                    answer("C");
                }
                dialog = null;
            }
        });
        edit.setOnEditorActionListener(new TextView.OnEditorActionListener() {
            @Override
            public boolean onEditorAction(TextView v, int action, KeyEvent key) {
                boolean enter = key != null && key.getKeyCode() == KeyEvent.KEYCODE_ENTER
                        && key.getAction() == KeyEvent.ACTION_DOWN;
                if (action != EditorInfo.IME_ACTION_DONE && !enter) {
                    return false;
                }
                if (!answered[0]) {
                    answered[0] = true;
                    answer("T" + edit.getText());
                    made.dismiss();
                }
                return true;
            }
        });
        made.getWindow().setSoftInputMode(
                WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_VISIBLE);
        dialog = made;
        made.show();
        edit.requestFocus();
    }

    private synchronized void answer(String text) {
        answer = text;
    }

    public synchronized String typed() {
        String a = answer;
        answer = null;
        return a;
    }

    public void copyText(final String text) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                ClipboardManager clipboard =
                        (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
                if (clipboard != null) {
                    clipboard.setPrimaryClip(ClipData.newPlainText("Silky Player", text));
                }
            }
        });
    }

    public String language() {
        return Locale.getDefault().toLanguageTag();
    }
}
