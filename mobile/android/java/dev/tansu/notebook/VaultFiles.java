package dev.tansu.notebook;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;
import android.webkit.MimeTypeMap;
import java.io.File;
import java.io.FileNotFoundException;

/** Gives another app read access to a vault file the user chose to open there. */
public final class VaultFiles extends ContentProvider {
    static Uri address(String rel) {
        return new Uri.Builder().scheme("content").authority("dev.tansu.notebook.files").path(rel).build();
    }

    private File find(Uri uri) {
        String rel = uri.getPath();
        if (rel == null || !Core.open(getContext())) return null;
        String path = Core.text(Core.path(Core.bytes(rel.replaceFirst("^/", ""))));
        return path == null ? null : new File(path);
    }

    @Override
    public boolean onCreate() {
        return true;
    }

    @Override
    public ParcelFileDescriptor openFile(Uri uri, String mode) throws FileNotFoundException {
        File f = find(uri);
        if (f == null || !"r".equals(mode)) throw new FileNotFoundException();
        return ParcelFileDescriptor.open(f, ParcelFileDescriptor.MODE_READ_ONLY);
    }

    @Override
    public String getType(Uri uri) {
        String name = String.valueOf(uri.getLastPathSegment());
        String ext = name.substring(name.lastIndexOf('.') + 1).toLowerCase(java.util.Locale.ROOT);
        String type = MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext);
        return type == null ? "application/octet-stream" : type;
    }

    /** Viewers ask for the name and size. */
    @Override
    public Cursor query(Uri uri, String[] columns, String where, String[] args, String order) {
        File f = find(uri);
        MatrixCursor out = new MatrixCursor(new String[] {OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE});
        if (f != null) out.addRow(new Object[] {f.getName(), f.length()});
        return out;
    }

    @Override
    public Uri insert(Uri uri, ContentValues values) {
        throw new UnsupportedOperationException();
    }

    @Override
    public int delete(Uri uri, String where, String[] args) {
        throw new UnsupportedOperationException();
    }

    @Override
    public int update(Uri uri, ContentValues values, String where, String[] args) {
        throw new UnsupportedOperationException();
    }
}
