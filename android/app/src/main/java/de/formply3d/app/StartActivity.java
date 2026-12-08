package de.formply3d.app;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Intent;
import android.os.Bundle;

import java.io.File;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;

/**
 * The launcher: starts MainActivity, after showing what made the last run stop (crash.txt, which
 * the app writes when it fails) so it can be copied into a bug report.
 */
public class StartActivity extends Activity {
    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        File crash = new File(getFilesDir(), "crash.txt");
        String text;
        try {
            text = crash.exists() ? new String(Files.readAllBytes(crash.toPath()), StandardCharsets.UTF_8) : null;
        } catch (Exception e) {
            text = null;
        }
        crash.delete();
        if (text == null) {
            start();
            return;
        }
        final String report = text;
        new AlertDialog.Builder(this)
            .setTitle("FormPly3D wurde beendet")
            .setMessage(report)
            .setCancelable(false)
            .setPositiveButton("Kopieren und starten", (d, w) -> {
                ClipboardManager clip = getSystemService(ClipboardManager.class);
                clip.setPrimaryClip(ClipData.newPlainText("FormPly3D", report));
                start();
            })
            .setNegativeButton("Starten", (d, w) -> start())
            .show();
    }

    private void start() {
        startActivity(new Intent(this, MainActivity.class));
        finish();
    }
}
