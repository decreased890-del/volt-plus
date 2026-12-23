package io.github.juanluci.starling;

import android.content.Context;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.os.CancellationSignal;
import android.os.Handler;
import android.os.Looper;
import android.os.ParcelFileDescriptor;
import android.provider.DocumentsContract;
import android.provider.DocumentsContract.Document;
import android.provider.DocumentsContract.Root;
import android.provider.DocumentsProvider;
import android.webkit.MimeTypeMap;
import java.io.File;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/**
 * Each Volt version's game folder as a place in Android's Files app and the system's file pickers: browse, open,
 * copy in and out, rename, delete. GameFolder holds the paths and the file operations; this is the
 * part that speaks to Android. MANAGE_DOCUMENTS in the manifest lets only the system bind it; an
 * app reaches a file or folder only after the player picks it there. Adapted from Horizon Android's
 * SunriseDocumentsProvider (THIRD_PARTY_NOTICES.md).
 */
public final class GameFolderProvider extends DocumentsProvider {
    private static final String[] ROOT_COLUMNS = {
        Root.COLUMN_ROOT_ID, Root.COLUMN_DOCUMENT_ID, Root.COLUMN_TITLE, Root.COLUMN_FLAGS,
        Root.COLUMN_ICON, Root.COLUMN_MIME_TYPES, Root.COLUMN_AVAILABLE_BYTES
    };
    private static final String[] DOCUMENT_COLUMNS = {
        Document.COLUMN_DOCUMENT_ID, Document.COLUMN_DISPLAY_NAME, Document.COLUMN_MIME_TYPE,
        Document.COLUMN_FLAGS, Document.COLUMN_SIZE, Document.COLUMN_LAST_MODIFIED
    };

    @Override
    public boolean onCreate() {
        return true;
    }

    /** The old Volt's folder, a place of its own beside this build's (GameFolder.ROOT). */
    private static final String LEGACY = "volt-1.1.4";

    private static boolean legacy(String id) {
        return LEGACY.equals(id) || (id != null && id.startsWith(LEGACY + "/"));
    }

    /** A document's id as its GameFolder has it, which knows one root only. */
    private static String inner(String id) {
        return legacy(id) ? GameFolder.ROOT + id.substring(LEGACY.length()) : id;
    }

    /** An id of the folder `like` is in, as the system knows it. */
    private static String outer(String like, String inner) {
        return legacy(like) ? LEGACY + inner.substring(GameFolder.ROOT.length()) : inner;
    }

    /** Looked up on each call: the player can allow shared storage while this process lives. */
    private GameFolder folder(String id) {
        Context context = getContext();
        return legacy(id) ? StarlingActivity.legacyDocuments(context)
                : StarlingActivity.playerDocuments(context);
    }

    /** One version's folder can't move a document into the other's by itself: refused here, the
     * Files app copies it as it does between any two places. */
    private static void sameFolder(String a, String b) throws FileNotFoundException {
        if (legacy(a) != legacy(b)) {
            throw new FileNotFoundException(a + " and " + b + " are in different game folders");
        }
    }

    /** The manifest's authority, which follows the package: Starling and its Preview side by side. */
    private String authority() {
        return getContext().getPackageName() + ".documents";
    }

    /** The app's name, as the phone lists it, and the version whose folder it is. */
    private String title(String id) {
        Context context = getContext();
        return context.getApplicationInfo().loadLabel(context.getPackageManager())
                + (legacy(id) ? " 1.1.4" : " 1.2.3");
    }

    private void changed(String folderId) {
        getContext().getContentResolver().notifyChange(
                DocumentsContract.buildChildDocumentsUri(authority(), folderId), null);
    }

    private static FileNotFoundException failed(IOException e) {
        if (e instanceof FileNotFoundException) {
            return (FileNotFoundException) e;
        }
        return new FileNotFoundException(e.toString());
    }

    @Override
    public Cursor queryRoots(String[] projection) throws FileNotFoundException {
        MatrixCursor cursor = new MatrixCursor(projection == null ? ROOT_COLUMNS : projection);
        for (String id : new String[] {GameFolder.ROOT, LEGACY}) {
            MatrixCursor.RowBuilder row = cursor.newRow();
            row.add(Root.COLUMN_ROOT_ID, id);
            row.add(Root.COLUMN_DOCUMENT_ID, id);
            row.add(Root.COLUMN_TITLE, title(id));
            // SUPPORTS_CREATE: without it the system does not offer this place to copy to.
            row.add(Root.COLUMN_FLAGS,
                    Root.FLAG_LOCAL_ONLY | Root.FLAG_SUPPORTS_CREATE | Root.FLAG_SUPPORTS_IS_CHILD);
            row.add(Root.COLUMN_ICON, getContext().getApplicationInfo().icon);
            row.add(Root.COLUMN_MIME_TYPES, "*/*");
            row.add(Root.COLUMN_AVAILABLE_BYTES,
                    folder(id).file(GameFolder.ROOT).getUsableSpace());
        }
        return cursor;
    }

    @Override
    public Cursor queryDocument(String id, String[] projection) throws FileNotFoundException {
        MatrixCursor cursor = new MatrixCursor(projection == null ? DOCUMENT_COLUMNS : projection);
        addRow(cursor, folder(id), id);
        return cursor;
    }

    @Override
    public Cursor queryChildDocuments(String id, String[] projection, String sortOrder)
            throws FileNotFoundException {
        MatrixCursor cursor = new MatrixCursor(projection == null ? DOCUMENT_COLUMNS : projection);
        GameFolder folder = folder(id);
        try {
            for (String child : folder.children(inner(id))) {
                try {
                    addRow(cursor, folder, outer(id, child));
                } catch (FileNotFoundException e) {
                    // Gone since the listing.
                }
            }
        } catch (IOException e) {
            throw failed(e);
        }
        cursor.setNotificationUri(getContext().getContentResolver(),
                DocumentsContract.buildChildDocumentsUri(authority(), id));
        return cursor;
    }

    private void addRow(MatrixCursor cursor, GameFolder folder, String id)
            throws FileNotFoundException {
        String inner = inner(id);
        File file = folder.file(inner);
        boolean directory = file.isDirectory();
        if (!directory && !file.isFile()) {
            throw new FileNotFoundException(id);
        }
        int flags = directory
                ? (folder.takesNew(inner) ? Document.FLAG_DIR_SUPPORTS_CREATE : 0)
                : Document.FLAG_SUPPORTS_WRITE;
        if (!folder.fixed(inner)) {
            flags |= Document.FLAG_SUPPORTS_DELETE
                    | Document.FLAG_SUPPORTS_RENAME
                    | Document.FLAG_SUPPORTS_COPY
                    | Document.FLAG_SUPPORTS_MOVE;
        }
        MatrixCursor.RowBuilder row = cursor.newRow();
        row.add(Document.COLUMN_DOCUMENT_ID, id);
        row.add(Document.COLUMN_DISPLAY_NAME, GameFolder.ROOT.equals(inner) ? title(id) : file.getName());
        row.add(Document.COLUMN_MIME_TYPE, directory ? Document.MIME_TYPE_DIR : mimeType(file.getName()));
        row.add(Document.COLUMN_FLAGS, flags);
        row.add(Document.COLUMN_SIZE, directory ? null : Long.valueOf(file.length()));
        row.add(Document.COLUMN_LAST_MODIFIED, file.lastModified());
    }

    /** By extension: the game's own kinds, then what Android knows. */
    private static String mimeType(String name) {
        int dot = name.lastIndexOf('.');
        String extension = dot < 0 ? "" : name.substring(dot + 1).toLowerCase(Locale.ROOT);
        switch (extension) {
            case "zip":
            case "smod":
            case "sshader":
                return "application/zip";
            case "json":
                return "application/json";
            case "txt":
            case "toml":
            case "mcmeta":
            case "log":
            case "wgsl":
            case "glsl":
            case "fsh":
            case "vsh":
                return "text/plain";
            case "mp3":
                return "audio/mpeg";
            case "ogg":
                return "audio/ogg";
            case "opus":
                return "audio/opus";
            case "m4a":
                return "audio/mp4";
            case "wav":
                return "audio/wav";
            case "flac":
                return "audio/flac";
            case "aac":
                return "audio/aac";
            case "aiff":
                return "audio/aiff";
            default:
                String known = MimeTypeMap.getSingleton().getMimeTypeFromExtension(extension);
                return known != null ? known : "application/octet-stream";
        }
    }

    @Override
    public boolean isChildDocument(String parent, String child) {
        return legacy(parent) == legacy(child)
                && folder(parent).isChild(inner(parent), inner(child));
    }

    /** Lets the Files app show the way down to a document opened by its link. */
    @Override
    public DocumentsContract.Path findDocumentPath(String parent, String child)
            throws FileNotFoundException {
        if (parent != null) {
            sameFolder(parent, child);
        }
        List<String> ids = new ArrayList<>();
        for (String id : folder(child).path(parent == null ? null : inner(parent), inner(child))) {
            ids.add(outer(child, id));
        }
        String root = legacy(child) ? LEGACY : GameFolder.ROOT;
        return new DocumentsContract.Path(parent == null ? root : null, ids);
    }

    @Override
    public ParcelFileDescriptor openDocument(final String id, String mode, CancellationSignal signal)
            throws FileNotFoundException {
        if (signal != null) {
            signal.throwIfCanceled();
        }
        File file = folder(id).file(inner(id));
        // Before opening: a write mode would make a file that is not there.
        if (!file.isFile()) {
            throw new FileNotFoundException(id);
        }
        int flags = ParcelFileDescriptor.parseMode(mode);
        if (mode.indexOf('w') < 0) {
            return ParcelFileDescriptor.open(file, flags);
        }
        // When the copying app closes it the listing updates, with the file's new size.
        try {
            return ParcelFileDescriptor.open(file, flags, new Handler(Looper.getMainLooper()),
                    new ParcelFileDescriptor.OnCloseListener() {
                        @Override
                        public void onClose(IOException e) {
                            changed(GameFolder.parent(id));
                        }
                    });
        } catch (IOException e) {
            throw failed(e);
        }
    }

    private static String audioExtensionForMime(String mimeType) {
        if (mimeType == null) {
            return null;
        }
        String lower = mimeType.toLowerCase(Locale.ROOT);
        if (!lower.startsWith("audio/")) {
            return null;
        }
        switch (lower) {
            case "audio/mpeg":
            case "audio/mp3":
                return ".mp3";
            case "audio/ogg":
                return ".ogg";
            case "audio/opus":
                return ".opus";
            case "audio/mp4":
            case "audio/m4a":
            case "audio/x-m4a":
                return ".m4a";
            case "audio/wav":
            case "audio/x-wav":
            case "audio/wave":
                return ".wav";
            case "audio/flac":
            case "audio/x-flac":
                return ".flac";
            case "audio/aac":
            case "audio/aacp":
                return ".aac";
            case "audio/aiff":
            case "audio/x-aiff":
                return ".aiff";
            default:
                String ext = MimeTypeMap.getSingleton().getExtensionFromMimeType(lower);
                return (ext != null && !ext.isEmpty()) ? "." + ext.toLowerCase(Locale.ROOT) : null;
        }
    }

    @Override
    public String createDocument(String parent, String mimeType, String name)
            throws FileNotFoundException {
        try {
            boolean isFolder = Document.MIME_TYPE_DIR.equals(mimeType);
            String finalName = name;
            if (!isFolder && finalName != null && finalName.indexOf('.') < 0) {
                String ext = audioExtensionForMime(mimeType);
                if (ext != null) {
                    finalName = finalName + ext;
                }
            }
            String id = outer(parent, folder(parent).create(inner(parent), finalName, isFolder));
            changed(parent);
            return id;
        } catch (IOException e) {
            throw failed(e);
        }
    }

    @Override
    public String copyDocument(String sourceDocumentId, String targetParentDocumentId)
            throws FileNotFoundException {
        try {
            sameFolder(sourceDocumentId, targetParentDocumentId);
            String copied = outer(sourceDocumentId, folder(sourceDocumentId).copy(
                    inner(sourceDocumentId), inner(targetParentDocumentId)));
            changed(targetParentDocumentId);
            return copied;
        } catch (IOException e) {
            throw failed(e);
        }
    }

    @Override
    public String moveDocument(
            String sourceDocumentId, String sourceParentDocumentId, String targetParentDocumentId)
            throws FileNotFoundException {
        try {
            if (sourceDocumentId == null || sourceDocumentId.indexOf('/') < 0) {
                throw new FileNotFoundException("Cannot move " + sourceDocumentId);
            }
            String oldParent = sourceParentDocumentId != null
                    ? sourceParentDocumentId
                    : GameFolder.parent(sourceDocumentId);
            sameFolder(sourceDocumentId, targetParentDocumentId);
            String moved = outer(sourceDocumentId, folder(sourceDocumentId).move(
                    inner(sourceDocumentId), inner(sourceParentDocumentId),
                    inner(targetParentDocumentId)));
            changed(oldParent);
            if (!oldParent.equals(targetParentDocumentId)) {
                changed(targetParentDocumentId);
            }
            return moved;
        } catch (IOException e) {
            throw failed(e);
        }
    }

    @Override
    public void removeDocument(String documentId, String parentDocumentId)
            throws FileNotFoundException {
        try {
            if (documentId == null || documentId.indexOf('/') < 0) {
                throw new FileNotFoundException("Cannot remove " + documentId);
            }
            String actualParent = GameFolder.parent(documentId);
            if (parentDocumentId != null && !parentDocumentId.equals(actualParent)) {
                throw new FileNotFoundException(documentId + " is not in " + parentDocumentId);
            }
            folder(documentId).delete(inner(documentId));
            changed(actualParent);
        } catch (IOException e) {
            throw failed(e);
        }
    }

    @Override
    public String renameDocument(String id, String name) throws FileNotFoundException {
        try {
            String renamed = outer(id, folder(id).rename(inner(id), name));
            changed(GameFolder.parent(id));
            return renamed;
        } catch (IOException e) {
            throw failed(e);
        }
    }

    @Override
    public void deleteDocument(String id) throws FileNotFoundException {
        try {
            folder(id).delete(inner(id));
            changed(GameFolder.parent(id));
        } catch (IOException e) {
            throw failed(e);
        }
    }
}
