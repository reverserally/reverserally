package com.reverserally.aispike;

import android.app.NativeActivity;
import android.content.ClipData;
import android.content.Intent;
import android.database.Cursor;
import android.net.Uri;
import android.provider.OpenableColumns;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.ArrayList;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** The system document picker owns browsing and URI grants. Rust owns admission. */
public final class AssetActivity extends NativeActivity {
    private static final int PICK_ASSETS = 4121;
    private static final int MAX_FILES = 1000;
    private static final long MAX_BYTES = 256L * 1024 * 1024;
    private String importResult;
    private File importStage;
    private boolean importing;
    private String textResult;

    public void beginTextEdit(String title, String value, int limit, boolean numeric) {
        runOnUiThread(() -> {
            android.widget.EditText input = new android.widget.EditText(this);
            input.setSingleLine(true);
            if (numeric) {
                input.setInputType(android.text.InputType.TYPE_CLASS_NUMBER);
            }
            input.setFilters(new android.text.InputFilter[] {new android.text.InputFilter.LengthFilter(limit)});
            input.setText(value);
            input.selectAll();
            android.app.AlertDialog dialog = new android.app.AlertDialog.Builder(this)
                .setTitle(title).setView(input)
                .setPositiveButton("Done", (d, which) -> finishText(input.getText().toString()))
                .setNegativeButton("Cancel", (d, which) -> finishText(null))
                .setOnCancelListener(d -> finishText(null)).create();
            dialog.getWindow().setSoftInputMode(android.view.WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_VISIBLE);
            dialog.show();
            input.requestFocus();
        });
    }

    private synchronized void finishText(String value) {
        JSONObject result = new JSONObject();
        try { result.put("value", value == null ? JSONObject.NULL : value); }
        catch (JSONException error) { throw new IllegalStateException(error); }
        textResult = result.toString();
    }

    public synchronized String takeTextEdit() {
        String result = textResult;
        textResult = null;
        return result;
    }

    public String externalFilesDir() {
        File dir = getExternalFilesDir(null);
        return dir != null ? dir.getAbsolutePath() : null;
    }

    public String launchArgsJson() {
        Intent intent = getIntent();
        return intent != null ? intent.getStringExtra("rr_launch_args") : null;
    }


    // Called on Bevy's thread. Only launching the picker touches the UI thread.
    public synchronized void beginAssetImport() {
        if (importing) {
            throw new IllegalStateException("An asset import is already open");
        }
        importing = true;
        importResult = null;
        runOnUiThread(() -> {
            try {
                Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
                intent.addCategory(Intent.CATEGORY_OPENABLE);
                // GeneRally files have no registered MIME type. Filter in Rust.
                intent.setType("*/*");
                intent.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
                startActivityForResult(intent, PICK_ASSETS);
            } catch (Exception error) {
                fail(error);
            }
        });
    }

    @Override
    protected void onActivityResult(int request, int result, Intent intent) {
        super.onActivityResult(request, result, intent);
        if (request != PICK_ASSETS) {
            return;
        }
        synchronized (this) {
            // A result restored after process death has no live Rust request.
            if (!importing) {
                return;
            }
        }
        if (result != RESULT_OK || intent == null) {
            complete("{\"cancelled\":true}");
            return;
        }
        ArrayList<Uri> uris = new ArrayList<>();
        ClipData clips = intent.getClipData();
        if (clips != null) {
            if (clips.getItemCount() > MAX_FILES) {
                fail(new IOException("Select at most " + MAX_FILES + " files"));
                return;
            }
            for (int i = 0; i < clips.getItemCount(); i++) {
                uris.add(clips.getItemAt(i).getUri());
            }
        } else if (intent.getData() != null) {
            uris.add(intent.getData());
        }
        new Thread(() -> copyDocuments(uris), "asset-documents").start();
    }

    private void copyDocuments(ArrayList<Uri> uris) {
        try {
            if (uris.isEmpty()) {
                throw new IOException("No files were selected");
            }
            File stage = File.createTempFile("asset-import-", "", getCacheDir());
            if (!stage.delete() || !stage.mkdir()) {
                throw new IOException("Cannot create private import directory");
            }
            synchronized (this) {
                importStage = stage;
            }
            JSONArray files = new JSONArray();
            long total = 0;
            byte[] buffer = new byte[64 * 1024];
            for (Uri uri : uris) {
                String name = documentName(uri);
                if (name.length() > 1024) {
                    throw new IOException("Document filename is too long");
                }
                File file = new File(stage, Integer.toString(files.length()));
                try (InputStream input = getContentResolver().openInputStream(uri);
                     FileOutputStream output = new FileOutputStream(file)) {
                    if (input == null) {
                        throw new IOException("Cannot read " + name);
                    }
                    int count;
                    while ((count = input.read(buffer)) != -1) {
                        total += count;
                        if (total > MAX_BYTES) {
                            throw new IOException("Selected files exceed 256 MiB");
                        }
                        output.write(buffer, 0, count);
                    }
                }
                JSONObject source = new JSONObject();
                source.put("name", name);
                source.put("path", file.getAbsolutePath());
                files.put(source);
            }
            JSONObject result = new JSONObject();
            result.put("files", files);
            complete(result.toString());
        } catch (Exception error) {
            fail(error);
        }
    }

    private String documentName(Uri uri) throws IOException {
        try (Cursor cursor = getContentResolver().query(
                uri, new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (cursor != null && cursor.moveToFirst() && !cursor.isNull(0)) {
                return cursor.getString(0);
            }
        }
        throw new IOException("The document provider did not supply a filename");
    }

    private synchronized void complete(String result) {
        importResult = result;
    }

    private void fail(Exception error) {
        JSONObject result = new JSONObject();
        try {
            result.put("error", error.toString());
        } catch (JSONException impossible) {
            throw new AssertionError(impossible);
        }
        complete(result.toString());
    }

    public synchronized String takeAssetImport() {
        String result = importResult;
        importResult = null;
        return result;
    }

    // Rust calls this only after its worker has closed all selected documents.
    public synchronized void finishAssetImport() {
        if (importStage != null) {
            File[] files = importStage.listFiles();
            if (files != null) {
                for (File file : files) {
                    file.delete();
                }
            }
            importStage.delete();
            importStage = null;
        }
        importResult = null;
        importing = false;
    }
}
