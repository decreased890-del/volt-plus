package io.github.juanluci.starling;

import java.io.File;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.FileVisitResult;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.nio.file.SimpleFileVisitor;
import java.nio.file.StandardCopyOption;
import java.nio.file.attribute.BasicFileAttributes;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashSet;
import java.util.List;
import java.util.Set;

/**
 * The game folder as documents, which GameFolderProvider shows to Android's Files app. A document's
 * id is "starling" for the folder and "starling/<path>" for what is in it, so an id still works
 * after the folder moves to shared storage. Nothing here touches Android:
 * tests/test_android_game_folder.py runs it on a computer.
 *
 * <p>In shared storage the whole folder is the player's. In the app's own files it sits beside
 * their sign-ins, native builds and caches, so only PLAYER_FILES and LOGS show there, and those
 * names stay as they are.
 */
final class GameFolder {
    static final String ROOT = "starling";

    /** android.rs PLAYER_FILES (plus Volt-named Starling reference parity entries). Private
     * account/session/token files are intentionally excluded from DocumentsProvider export. */
    private static final List<String> PLAYER_FILES = Arrays.asList(
            "assets",
            "backups",
            "config",
            "controls",
            "datapacks",
            "downloads",
            "game-wardrobe",
            "horizon-mods",
            "horizon-native-mods",
            "mod-browser",
            "musics",
            "profiles",
            "recording",
            "recordings",
            "replays",
            "resourcepacks",
            "saves",
            "screenshots",
            "shaderpacks",
            "skins",
            "sunrise-mods",
            "sunrise-native-mods",
            "volt-mods",
            "volt-native-mods",
            ".mod-browser",
            ".mod-browser.json",
            ".mod-browser-cache.json",
            ".starling-visuals",
            "android-launcher.json",
            "command_history.txt",
            "horizon-controller.txt",
            "horizon-extras.txt",
            "horizon-graphics.txt",
            "horizon-keypad.json",
            "horizon-mods.txt",
            "horizon-player.txt",
            "horizon-touch.json",
            "mod-browser.json",
            "options.txt",
            "servers.dat",
            "servers.dat_old",
            "starling-servers.json",
            "sunrise-controller.txt",
            "sunrise-extras.txt",
            "sunrise-graphics.txt",
            "sunrise-keypad.json",
            "sunrise-mods.txt",
            "sunrise-player.txt",
            "sunrise-skins.json",
            "sunrise-touch.json",
            "sunrise.txt",
            "touch-layout.json",
            "usercache.json",
            "volt-appearance.json",
            "volt-bluemap.txt",
            "volt-capes.json",
            "volt-client-mods.json",
            "volt-controller.txt",
            "volt-extras.txt",
            "volt-graphics.txt",
            "volt-keypad.json",
            "volt-mods.txt",
            "volt-player.txt",
            "volt-servers.json",
            "volt-skins.json",
            "volt-touch.json",
            "volt-wardrobe.json",
            "volt.txt");

    /** Shown in the app's own files but never moved: what players need for a bug report. */
    private static final List<String> LOGS = Arrays.asList("logs", "crash-reports");

    /** Made when the app's own files are listed: nothing can be added at their top. */
    private static final String[] FOLDERS = {
            "assets",
            "backups",
            "config",
            "controls",
            "crash-reports",
            "datapacks",
            "downloads",
            "game-wardrobe",
            "logs",
            "mod-browser",
            "musics",
            "profiles",
            "recording",
            "recordings",
            "replays",
            "resourcepacks",
            "saves",
            "screenshots",
            "shaderpacks",
            "skins",
            "volt-mods",
            "volt-native-mods"
    };

    /** How many taken names a new document tries before it gives up. */
    private static final int NAME_TRIES = 1000;

    private final File root;
    private final boolean ownFiles;
    /** Optional app-private shared musics directory so starling/musics always maps to the same
     * folder scanned by the Music's tab, even when the active profile lives in shared storage. */
    private final File sharedMusics;

    GameFolder(File root, boolean ownFiles) {
        this(root, ownFiles, null);
    }

    private GameFolder(File root, boolean ownFiles, File sharedMusics) {
        this.root = root;
        this.ownFiles = ownFiles;
        this.sharedMusics = sharedMusics;
    }

    /** Returns a copy whose {@code starling/musics} subtree resolves to {@code musicsDir}. */
    GameFolder withSharedMusics(File musicsDir) {
        return new GameFolder(root, ownFiles, musicsDir);
    }

    private File musicsRoot() {
        return sharedMusics != null ? sharedMusics : new File(root, "musics");
    }

    /** Consolidates legacy {@code sunrise-*}/{@code horizon-*}/{@code starling-*} player files
     * into their canonical {@code volt-*} names (newest timestamp wins). When the unmodified stock
     * Starling v0.9.3 runtime is about to run ({@code keepStockSunrise}), keeps the primary
     * {@code sunrise-*}/{@code starling-*} mirror synced so stock reads the latest edits; otherwise
     * removes superseded duplicates once the {@code volt-*} copy is safely written. */
    static void migrateLegacyNames(File dir, boolean keepStockSunrise) {
        if (dir == null || !dir.isDirectory()) return;
        String[][] groups = {
            {"volt-touch.json", "sunrise-touch.json", "horizon-touch.json"},
            {"volt-graphics.txt", "sunrise-graphics.txt", "horizon-graphics.txt"},
            {"volt-extras.txt", "sunrise-extras.txt", "horizon-extras.txt"},
            {"volt-controller.txt", "sunrise-controller.txt", "horizon-controller.txt"},
            {"volt-keypad.json", "sunrise-keypad.json", "horizon-keypad.json"},
            {"volt-mods.txt", "sunrise-mods.txt", "horizon-mods.txt"},
            {"volt-player.txt", "sunrise-player.txt", "horizon-player.txt"},
            {"volt-skins.json", "sunrise-skins.json"},
            {"volt-appearance.json", "sunrise-appearance.json", "horizon-appearance.json"},
            {"volt-servers.json", "starling-servers.json"},
            {"volt-bluemap.txt", "sunrise-bluemap.txt"},
            {"volt.txt", "sunrise.txt"},
        };
        for (String[] g : groups) {
            File canonical = new File(dir, g[0]);
            File newest = canonical.isFile() ? canonical : null;
            long newestMtime = newest != null ? newest.lastModified() : Long.MIN_VALUE;
            for (int i = 1; i < g.length; i++) {
                File cand = new File(dir, g[i]);
                if (!cand.isFile() || cand.length() == 0) continue;
                long mt = cand.lastModified();
                if (newest == null || mt > newestMtime) {
                    newest = cand;
                    newestMtime = mt;
                }
            }
            if (newest == null) continue;
            if (!newest.equals(canonical)) {
                if (!copyAtomic(newest, canonical)) continue;
            }
            if (!canonical.isFile()) continue;
            if (keepStockSunrise && g.length > 1) {
                copyAtomic(canonical, new File(dir, g[1]));
            } else {
                for (int i = 1; i < g.length; i++) {
                    File legacy = new File(dir, g[i]);
                    if (legacy.isFile()) legacy.delete();
                }
            }
        }
        // Remove empty legacy mod folders (ignoring .nomedia) so only volt-mods/volt-native-mods remain.
        for (String oldDir : new String[]{"horizon-mods", "horizon-native-mods", "sunrise-mods", "sunrise-native-mods"}) {
            if (keepStockSunrise && oldDir.startsWith("sunrise-")) continue;
            File d = new File(dir, oldDir);
            if (!d.isDirectory()) continue;
            String[] children = d.list();
            if (children == null) continue;
            boolean empty = children.length == 0
                    || (children.length == 1 && ".nomedia".equals(children[0]));
            if (empty) {
                if (children.length == 1) new File(d, ".nomedia").delete();
                d.delete();
            }
        }
    }

    private static boolean copyAtomic(File src, File dst) {
        try {
            File part = new File(dst.getParentFile(), dst.getName() + ".volt.part");
            Files.copy(src.toPath(), part.toPath(), java.nio.file.StandardCopyOption.REPLACE_EXISTING);
            if (!part.renameTo(dst)) {
                Files.copy(part.toPath(), dst.toPath(), java.nio.file.StandardCopyOption.REPLACE_EXISTING);
                part.delete();
            }
            return true;
        } catch (IOException ignored) {
            return false;
        }
    }

    /** The folder itself (DiagnosticsActivity's graphics API choice writes its settings file). */
    File root() {
        return root;
    }

    /**
     * The folder the game uses, as android.rs game_folder chooses it: `shared` (null when not
     * allowed), once the game has made it and moved the player's files there at a start, else
     * the app's own files. This never makes the shared folder: the game renames an older Sunrise
     * folder to it only when it is missing.
     */
    static GameFolder choose(File own, String shared) {
        if (shared != null) {
            File folder = new File(shared);
            boolean moved = new File(folder, "options.txt").exists()
                    || !new File(own, "options.txt").exists();
            if (folder.isDirectory() && moved) {
                return new GameFolder(folder, false);
            }
        }
        return new GameFolder(own, true);
    }

    /** Whether a file or folder may have this name: one part of a path, inside its folder. */
    private static boolean validName(String name) {
        return !name.isEmpty() && !".".equals(name) && !"..".equals(name)
                && name.indexOf('/') < 0 && name.indexOf('\\') < 0 && name.indexOf('\0') < 0
                && name.getBytes(StandardCharsets.UTF_8).length <= 255;
    }

    /** The file of a document, which may not exist. Each part is checked: no way out, no links. */
    File file(String id) throws FileNotFoundException {
        if (!ROOT.equals(id) && !id.startsWith(ROOT + "/")) {
            throw new FileNotFoundException("Not in the game folder: " + id);
        }
        File file = root;
        refuseLink(file, id);
        if (ROOT.equals(id)) {
            return file;
        }
        String[] names = id.substring(ROOT.length() + 1).split("/", -1);
        boolean appearanceImages = "skins".equals(names[0])
                || ("game-wardrobe".equals(names[0])
                    && (names.length == 1 || "images".equals(names[1])));
        if (ownFiles && !PLAYER_FILES.contains(names[0]) && !LOGS.contains(names[0])
                && !appearanceImages) {
            throw new FileNotFoundException("Not in the game folder: " + id);
        }
        int start = 0;
        if (sharedMusics != null && "musics".equals(names[0])) {
            file = sharedMusics;
            refuseLink(file, id);
            start = 1;
        }
        for (int i = start; i < names.length; i++) {
            String name = names[i];
            if (!validName(name)) {
                throw new FileNotFoundException("Not in the game folder: " + id);
            }
            file = new File(file, name);
            refuseLink(file, id);
        }
        return file;
    }

    private static void refuseLink(File file, String id) throws FileNotFoundException {
        if (Files.isSymbolicLink(file.toPath())) {
            throw new FileNotFoundException("Not in the game folder: " + id);
        }
    }

    /**
     * The id of `target`, a path in this game folder, when the Files app may show it; else null.
     * Compared without links on the way (/sdcard, /data/data), so either spelling of a path works.
     */
    String idOf(File target) {
        String top;
        String path;
        try {
            top = root.getCanonicalPath();
            path = target.getCanonicalPath();
        } catch (IOException e) {
            return null;
        }
        String id = null;
        if (sharedMusics != null) {
            try {
                String mtop = sharedMusics.getCanonicalPath();
                if (path.equals(mtop) || path.startsWith(mtop + File.separator)) {
                    id = ROOT + "/musics"
                            + path.substring(mtop.length()).replace(File.separatorChar, '/');
                }
            } catch (IOException ignored) {
                // Fall through to root check.
            }
        }
        if (id == null) {
            if (!path.equals(top) && !path.startsWith(top + File.separator)) {
                return null;
            }
            id = ROOT + path.substring(top.length()).replace(File.separatorChar, '/');
        }
        try {
            file(id);
            return id;
        } catch (FileNotFoundException e) {
            return null;
        }
    }

    /** The folder a document is in. */
    static String parent(String id) {
        return id.substring(0, id.lastIndexOf('/'));
    }

    /** The documents in a folder, without links, special files and what is not the player's. */
    List<String> children(String id) throws IOException {
        File folder = file(id);
        if (ROOT.equals(id)) {
            if (ownFiles) {
                for (String name : FOLDERS) {
                    if ("musics".equals(name)) {
                        File m = musicsRoot();
                        m.mkdirs();
                        new File(m, "downloaded").mkdirs();
                    } else {
                        new File(root, name).mkdirs();
                    }
                }
            } else {
                File m = musicsRoot();
                m.mkdirs();
                new File(m, "downloaded").mkdirs();
            }
        }
        String[] names = folder.list();
        if (names == null) {
            throw new FileNotFoundException(id);
        }
        List<String> children = new ArrayList<>();
        Set<String> seen = new HashSet<>();
        for (String name : names) {
            if (!seen.add(name)) {
                continue;
            }
            String child = id + "/" + name;
            try {
                File file = file(child);
                if (file.isDirectory() || file.isFile()) {
                    children.add(child);
                }
            } catch (FileNotFoundException e) {
                // Not shown.
            }
        }
        if (ROOT.equals(id) && sharedMusics != null && !seen.contains("musics")) {
            String child = ROOT + "/musics";
            try {
                File file = file(child);
                if (file.isDirectory()) {
                    children.add(child);
                }
            } catch (FileNotFoundException ignored) {
                // Not shown.
            }
        }
        return children;
    }

    /** Whether a document keeps its name and place: the folder, and the app's own files' top. */
    boolean fixed(String id) {
        return ROOT.equals(id) || (ownFiles && id.indexOf('/') == id.lastIndexOf('/'));
    }

    /** Whether new documents may go in this folder. */
    boolean takesNew(String id) {
        return !(ownFiles && ROOT.equals(id));
    }

    private static String pickFreeName(File directory, String name) throws IOException {
        int dot = name.lastIndexOf('.');
        String stem = dot > 0 ? name.substring(0, dot) : name;
        String extension = dot > 0 ? name.substring(dot) : "";
        for (int i = 0; i < NAME_TRIES; i++) {
            String free = i == 0 ? name : stem + " (" + i + ")" + extension;
            if (!validName(free)) {
                break;
            }
            File candidate = new File(directory, free);
            if (!Files.exists(candidate.toPath(), LinkOption.NOFOLLOW_LINKS)) {
                return free;
            }
        }
        throw new IOException("No free name for " + name);
    }

    /** A new file or folder, " (1)" added when the name is taken; its id. */
    String create(String parent, String name, boolean folder) throws IOException {
        if (ROOT.equals(parent) && folder && name != null && "musics".equalsIgnoreCase(name.trim())) {
            File m = musicsRoot();
            refuseLink(m, ROOT + "/musics");
            m.mkdirs();
            new File(m, "downloaded").mkdirs();
            return ROOT + "/musics";
        }
        File directory = file(parent);
        if (!takesNew(parent) || name == null || !validName(name) || !directory.isDirectory()) {
            throw new IOException("Cannot make " + name + " in " + parent);
        }
        int dot = name.lastIndexOf('.');
        String stem = dot > 0 ? name.substring(0, dot) : name;
        String extension = dot > 0 ? name.substring(dot) : "";
        for (int i = 0; i < NAME_TRIES; i++) {
            String free = i == 0 ? name : stem + " (" + i + ")" + extension;
            if (!validName(free)) {
                break;
            }
            File file = new File(directory, free);
            if (folder ? file.mkdir() : file.createNewFile()) {
                return parent + "/" + free;
            }
            if (!Files.exists(file.toPath(), LinkOption.NOFOLLOW_LINKS)) {
                throw new IOException("Cannot make " + name + " in " + parent);
            }
        }
        throw new IOException("No free name for " + name + " in " + parent);
    }

    private static void ensureNotSelfOrDescendant(String sourceId, String targetParentId,
            File source, File targetDir) throws IOException {
        if (sourceId.equals(targetParentId) || targetParentId.startsWith(sourceId + "/")) {
            throw new IOException("Cannot copy or move a folder into itself: " + sourceId);
        }
        if (source.isDirectory()) {
            String srcCanon = source.getCanonicalPath();
            String dstCanon = targetDir.getCanonicalPath();
            if (dstCanon.equals(srcCanon) || dstCanon.startsWith(srcCanon + File.separator)) {
                throw new IOException("Cannot copy or move a folder into itself: " + sourceId);
            }
        }
    }

    private static void copyTreeVerified(final Path source, final Path target) throws IOException {
        try {
            if (!Files.isDirectory(source, LinkOption.NOFOLLOW_LINKS)) {
                long expected = Files.size(source);
                Files.copy(source, target, LinkOption.NOFOLLOW_LINKS);
                if (Files.size(target) != expected) {
                    throw new IOException("Copied size mismatch for " + source);
                }
                return;
            }
            Files.walkFileTree(source, new SimpleFileVisitor<Path>() {
                @Override
                public FileVisitResult preVisitDirectory(Path dir, BasicFileAttributes attrs)
                        throws IOException {
                    if (Files.isSymbolicLink(dir)) {
                        throw new IOException("Refusing symlink during copy: " + dir);
                    }
                    Path dest = target.resolve(source.relativize(dir));
                    Files.createDirectory(dest);
                    return FileVisitResult.CONTINUE;
                }

                @Override
                public FileVisitResult visitFile(Path file, BasicFileAttributes attrs)
                        throws IOException {
                    if (Files.isSymbolicLink(file)) {
                        throw new IOException("Refusing symlink during copy: " + file);
                    }
                    long expected = Files.size(file);
                    Path dest = target.resolve(source.relativize(file));
                    Files.copy(file, dest, LinkOption.NOFOLLOW_LINKS);
                    if (Files.size(dest) != expected) {
                        throw new IOException("Copied size mismatch for " + file);
                    }
                    return FileVisitResult.CONTINUE;
                }
            });
        } catch (IOException e) {
            if (!(e instanceof java.nio.file.FileAlreadyExistsException)) {
                try {
                    if (Files.exists(target, LinkOption.NOFOLLOW_LINKS)) {
                        deletePath(target);
                    }
                } catch (IOException ignored) {
                    // Best-effort cleanup of partial destination.
                }
            }
            throw e;
        }
    }

    /** Copies a document into `targetParentId` without overwriting an existing entry. */
    String copy(String sourceId, String targetParentId) throws IOException {
        if (ROOT.equals(sourceId) || !takesNew(targetParentId)) {
            throw new IOException("Cannot copy " + sourceId + " to " + targetParentId);
        }
        File source = file(sourceId);
        if (!source.isFile() && !source.isDirectory()) {
            throw new FileNotFoundException(sourceId);
        }
        File targetDir = file(targetParentId);
        if (!targetDir.isDirectory()) {
            throw new FileNotFoundException(targetParentId);
        }
        ensureNotSelfOrDescendant(sourceId, targetParentId, source, targetDir);
        String free = pickFreeName(targetDir, source.getName());
        String destId = targetParentId + "/" + free;
        File dest = file(destId);
        copyTreeVerified(source.toPath(), dest.toPath());
        return destId;
    }

    /** Moves a document into `targetParentId` without overwriting; verifies cross-FS copies
     * before removing the source so files are never lost. */
    String move(String sourceId, String sourceParentId, String targetParentId) throws IOException {
        if (fixed(sourceId) || !takesNew(targetParentId)) {
            throw new IOException("Cannot move " + sourceId + " to " + targetParentId);
        }
        String actualParent = parent(sourceId);
        if (sourceParentId != null && !sourceParentId.equals(actualParent)) {
            throw new FileNotFoundException(sourceId + " is not in " + sourceParentId);
        }
        File source = file(sourceId);
        if (!source.isFile() && !source.isDirectory()) {
            throw new FileNotFoundException(sourceId);
        }
        if (actualParent.equals(targetParentId)) {
            return sourceId;
        }
        File targetDir = file(targetParentId);
        if (!targetDir.isDirectory()) {
            throw new FileNotFoundException(targetParentId);
        }
        ensureNotSelfOrDescendant(sourceId, targetParentId, source, targetDir);
        String free = pickFreeName(targetDir, source.getName());
        String destId = targetParentId + "/" + free;
        File dest = file(destId);
        try {
            Files.move(source.toPath(), dest.toPath(), StandardCopyOption.ATOMIC_MOVE);
            return destId;
        } catch (IOException atomicFailed) {
            try {
                Files.move(source.toPath(), dest.toPath());
                return destId;
            } catch (IOException moveFailed) {
                copyTreeVerified(source.toPath(), dest.toPath());
                deletePath(source.toPath());
                return destId;
            }
        }
    }

    /** A new name in the same folder, never over another document; the new id. */
    String rename(String id, String name) throws IOException {
        if (fixed(id) || !validName(name)) {
            throw new IOException("Cannot rename " + id + " to " + name);
        }
        String renamed = parent(id) + "/" + name;
        // Without REPLACE_EXISTING this fails on a taken name, and moves a link rather than its target.
        Files.move(file(id).toPath(), file(renamed).toPath());
        return renamed;
    }

    /** A file, or a folder with all it holds; a link inside goes, not what it points to. */
    void delete(String id) throws IOException {
        if (fixed(id)) {
            throw new IOException("Cannot delete " + id);
        }
        deletePath(file(id).toPath());
    }

    private static void deletePath(Path target) throws IOException {
        Files.walkFileTree(target, new SimpleFileVisitor<Path>() {
            @Override
            public FileVisitResult visitFile(Path file, BasicFileAttributes attributes)
                    throws IOException {
                Files.delete(file);
                return FileVisitResult.CONTINUE;
            }

            @Override
            public FileVisitResult postVisitDirectory(Path folder, IOException failed)
                    throws IOException {
                if (failed != null) {
                    throw failed;
                }
                Files.delete(folder);
                return FileVisitResult.CONTINUE;
            }
        });
    }

    boolean isChild(String parent, String child) {
        try {
            file(parent);
            file(child);
            return child.startsWith(parent + "/");
        } catch (FileNotFoundException e) {
            return false;
        }
    }

    /** The ids from `top` (null: the game folder) down to `id`, both included. */
    List<String> path(String top, String id) throws FileNotFoundException {
        String from = top == null ? ROOT : top;
        file(id);
        if (!from.equals(id) && !isChild(from, id)) {
            throw new FileNotFoundException(id + " is not in " + from);
        }
        List<String> ids = new ArrayList<>();
        ids.add(from);
        int at = from.length();
        while (at < id.length()) {
            int next = id.indexOf('/', at + 1);
            at = next < 0 ? id.length() : next;
            ids.add(id.substring(0, at));
        }
        return ids;
    }
}
