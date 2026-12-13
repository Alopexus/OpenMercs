package com.openmercs.review.gl1;

import android.content.ContentResolver;
import android.database.Cursor;
import android.net.Uri;
import android.provider.DocumentsContract;
import android.provider.DocumentsContract.Document;
import java.io.*;
import java.util.*;

final class Documents {
    private final ContentResolver resolver;
    private final Uri tree;

    Documents(ContentResolver resolver, Uri tree) throws IOException {
        if (!"content".equals(tree.getScheme())) throw new IOException("Choose an Android document");
        this.resolver = resolver;
        this.tree = tree;
    }

    InputStream open(Uri uri) throws IOException {
        InputStream in = resolver.openInputStream(uri);
        if (in == null) throw new IOException("Cannot open file");
        return in;
    }

    void copy(Media media) throws IOException {
        visit(DocumentsContract.getTreeDocumentId(tree), "", media, null);
    }

    Map<String,Media.Source> release() throws IOException {
        Map<String,Media.Source> parts = new HashMap<>();
        visit(DocumentsContract.getTreeDocumentId(tree), "", null, parts);
        return parts;
    }

    private void visit(String id, String prefix, Media media, Map<String,Media.Source> release)
            throws IOException {
        Uri children = DocumentsContract.buildChildDocumentsUriUsingTree(tree, id);
        String[] columns = {Document.COLUMN_DOCUMENT_ID, Document.COLUMN_DISPLAY_NAME,
                            Document.COLUMN_MIME_TYPE, Document.COLUMN_SIZE};
        try (Cursor c = resolver.query(children, columns, null, null, null)) {
            if (c == null || c.getExtras().getBoolean(DocumentsContract.EXTRA_LOADING))
                throw new IOException("Folder unavailable or still loading");
            while (c.moveToNext()) {
                String key = c.getString(0), name = c.getString(1);
                Media.segment(name);
                boolean directory = Document.MIME_TYPE_DIR.equals(c.getString(2));
                Uri file = DocumentsContract.buildDocumentUriUsingTree(tree, key);
                if (release != null) {
                    if (!directory && (release.size() >= 256 || release.put(name, () -> open(file)) != null))
                        throw new IOException("Too many or duplicate update files");
                    continue;
                }
                File dest = media.destination(prefix + name);
                if (directory) {
                    visit(key, prefix + name + "/", media, null);
                } else {
                    try (InputStream in = open(file)) {
                        media.copy(dest, in, c.isNull(3) ? -1 : c.getLong(3), -1, 256*Media.MIB);
                    }
                }
            }
        }
    }
}
