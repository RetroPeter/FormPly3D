package de.formply3d.app;

import android.app.NativeActivity;
import android.content.ContentValues;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ActivityInfo;
import android.content.res.Configuration;
import android.database.Cursor;
import android.net.Uri;
import android.os.Bundle;
import android.os.Environment;
import android.os.Process;
import android.os.SystemClock;
import android.provider.MediaStore;
import android.provider.OpenableColumns;
import android.util.Log;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.inputmethod.InputMethodManager;
import android.webkit.MimeTypeMap;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;

/**
 * FormPly3D runs in this activity (libformply3d_android.so, apps/formply3d-android). What the
 * app needs of Android beyond the window comes from here: the document picker to bring files in
 * and to save exports somewhere, the keyboard, the system's light or dark look, and a full screen.
 */
public class MainActivity extends NativeActivity {
    static {
        System.loadLibrary("formply3d_android");
    }

    private static final int PICK = 1;
    private static final int EXPORT = 2;

    /** The export waiting for the picker to say where it goes. */
    private File exporting;

    private static native void nativePicked(String path);
    private static native void nativeExported(String name);
    private static native void nativePhotoSaved(boolean saved);
    private static native void nativeKeyboard(float heightDp);
    private static native void nativeDark(boolean dark);
    private static native void nativeLaunch(long ms);

    @Override
    protected void onCreate(Bundle state) {
        // for the start's times in the app: what passed before its own code runs
        nativeLaunch(SystemClock.elapsedRealtime() - Process.getStartElapsedRealtime());
        // a phone shows the layout across; a tablet turns freely
        if (getResources().getConfiguration().smallestScreenWidthDp < 600) {
            setRequestedOrientation(ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE);
        }
        super.onCreate(state);
        View decor = getWindow().getDecorView();
        decor.setOnApplyWindowInsetsListener((v, insets) -> {
            float density = getResources().getDisplayMetrics().density;
            nativeKeyboard(insets.getInsets(WindowInsets.Type.ime()).bottom / density);
            return v.onApplyWindowInsets(insets);
        });
        tellLook(getResources().getConfiguration());
    }

    /** The system switched between light and dark (the manifest keeps the activity for it). */
    @Override
    public void onConfigurationChanged(Configuration config) {
        super.onConfigurationChanged(config);
        tellLook(config);
    }

    /** Tells the app whether the system's look is dark: its setting "System" follows it. */
    private static void tellLook(Configuration config) {
        nativeDark((config.uiMode & Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES);
    }

    @Override
    public void onWindowFocusChanged(boolean focus) {
        super.onWindowFocusChanged(focus);
        if (focus) {
            fullScreen();
        }
    }

    /** The status and navigation bars hide; a swipe from the edge brings them back for a while. */
    private void fullScreen() {
        WindowInsetsController c = getWindow().getInsetsController();
        if (c != null) {
            c.hide(WindowInsets.Type.systemBars());
            c.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
        }
    }

    /** From the app: the keyboard up (a text field wants typing) or down. */
    public void showKeyboard(boolean show) {
        runOnUiThread(() -> {
            InputMethodManager imm = (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
            View decor = getWindow().getDecorView();
            if (show) {
                decor.requestFocus();
                imm.showSoftInput(decor, 0);
            } else {
                imm.hideSoftInputFromWindow(decor.getWindowToken(), 0);
            }
        });
    }

    /** From the app: choose a file to open; the copy comes back through nativePicked. */
    public void pickFile() {
        runOnUiThread(() -> {
            Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT);
            i.addCategory(Intent.CATEGORY_OPENABLE);
            i.setType("*/*");
            startActivityForResult(i, PICK);
        });
    }

    /** From the app: choose a picture (the photos or the files offer theirs); as pickFile. */
    public void pickPicture() {
        runOnUiThread(() -> {
            Intent i = new Intent(Intent.ACTION_GET_CONTENT);
            i.addCategory(Intent.CATEGORY_OPENABLE);
            i.setType("image/*");
            startActivityForResult(Intent.createChooser(i, null), PICK);
        });
    }

    /** From the app: save a copy of the file at `path` where the user says; nativeExported answers. */
    public void exportFile(String path) {
        runOnUiThread(() -> {
            exporting = new File(path);
            String ext = MimeTypeMap.getFileExtensionFromUrl(exporting.getName());
            String mime = MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext);
            Intent i = new Intent(Intent.ACTION_CREATE_DOCUMENT);
            i.addCategory(Intent.CATEGORY_OPENABLE);
            i.setType(mime != null ? mime : "application/octet-stream");
            i.putExtra(Intent.EXTRA_TITLE, exporting.getName());
            startActivityForResult(i, EXPORT);
        });
    }

    /** From the app: put the picture at `path` into the gallery (Pictures/FormPly3D); nativePhotoSaved answers. */
    public void savePhoto(String path) {
        new Thread(() -> {
            boolean saved = false;
            Uri uri = null;
            try {
                File file = new File(path);
                ContentValues values = new ContentValues();
                values.put(MediaStore.Images.Media.DISPLAY_NAME, file.getName());
                values.put(MediaStore.Images.Media.MIME_TYPE, "image/png");
                values.put(MediaStore.Images.Media.RELATIVE_PATH, Environment.DIRECTORY_PICTURES + "/FormPly3D");
                uri = getContentResolver().insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values);
                saved = uri != null && copyOut(file, uri) != null;
            } catch (Exception e) {
                Log.e("FormPly3D", "Foto nicht gespeichert", e);
            }
            // a row was created but nothing written: remove the empty gallery entry
            if (uri != null && !saved) {
                try { getContentResolver().delete(uri, null, null); } catch (Exception ignored) {}
            }
            nativePhotoSaved(saved);
        }).start();
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        Uri uri = (result == RESULT_OK && data != null) ? data.getData() : null;
        // copying can take a while (a large model): not on the window's thread
        if (request == PICK) {
            new Thread(() -> nativePicked(uri == null ? null : copyIn(uri))).start();
        } else if (request == EXPORT) {
            File file = exporting;
            exporting = null;
            new Thread(() -> nativeExported(uri == null || file == null ? null : copyOut(file, uri))).start();
        }
    }

    /** The picked document as a file in the cache (its own name), or null. */
    private String copyIn(Uri uri) {
        try {
            File dir = new File(getCacheDir(), "Import");
            dir.mkdirs();
            File out = new File(dir, displayName(uri));
            try (InputStream in = getContentResolver().openInputStream(uri); OutputStream o = new FileOutputStream(out)) {
                copy(in, o);
            }
            return out.getAbsolutePath();
        } catch (Exception e) {
            Log.e("FormPly3D", "Datei nicht übernommen", e);
            return null;
        }
    }

    /** Writes `file` to the document the picker made; its name, or null. */
    private String copyOut(File file, Uri uri) {
        try (InputStream in = new FileInputStream(file); OutputStream o = getContentResolver().openOutputStream(uri, "wt")) {
            copy(in, o);
            return displayName(uri);
        } catch (Exception e) {
            Log.e("FormPly3D", "Export nicht abgelegt", e);
            return null;
        }
    }

    private String displayName(Uri uri) {
        try (Cursor c = getContentResolver().query(uri, new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (c != null && c.moveToFirst()) {
                String name = c.getString(0);
                if (name != null && !name.isEmpty()) {
                    return new File(name).getName();
                }
            }
        }
        return "Datei";
    }

    private static void copy(InputStream in, OutputStream out) throws java.io.IOException {
        byte[] buf = new byte[256 * 1024];
        int n;
        while ((n = in.read(buf)) > 0) {
            out.write(buf, 0, n);
        }
    }
}
