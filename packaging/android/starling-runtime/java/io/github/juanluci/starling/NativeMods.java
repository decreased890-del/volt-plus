package io.github.juanluci.starling;

import android.content.Context;
import android.content.pm.PackageManager;
import java.io.File;
import java.io.IOException;
import java.io.RandomAccessFile;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeSet;
import java.util.regex.Pattern;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * The game with native mods (game/native_builds.rs): a build of this version's game library with
 * the player's native mods compiled in, downloaded to files/native/KEY/ and chosen by
 * files/native/current. StarlingActivity loads it in place of the APK's own library. A build is
 * only loaded by the install of the APK it was made under (its `apk` file, `stamp`): after any
 * install, even of the same version, it waits for its rebuild. One that stopped twice before its
 * first frame is set aside, with a notice the game shows.
 */
final class NativeMods {
    private NativeMods() {}

    static final String LIBRARY = "libsunrise_android.so";
    /** Bundled patched Volt arm64 entry library (loaded via the thin `libsunrise_android.so` trampoline). */
    static final String VOLT_LIBRARY = "libsunrise_volt.so";
    /** Bundled unmodified Starling v0.9.3 arm64 entry library used when opted-in mixin mods are on. */
    static final String STOCK_LIBRARY = "libsunrise_stock.so";
    /** Pinned Starling v0.9.3 commit matching the bundled stock runtime and Compile v2 store. */
    static final String STOCK_BUILD_COMMIT = "e8f7d1528fd3384287110e52b62f770e0bae0df6";
    private static final String STOCK_MOD_HOST_PREFIX = "libsunrise_mod_host";
    private static final String NATIVE_LIBS = "native-libs";
    private static final String NATIVE_LIBS_RECORD = "native-mods.json";
    /** Kept under `files/native/` so stock `native_libs_follow()` renames do not erase it. */
    private static final String STOCK_APK = "stock-apk";
    /** Explicit user opt-in marker (`<stamp>:<sorted,mixin,ids>`) for booting `libsunrise_stock.so`. */
    private static final String COMPAT_OPT_IN = "compat-opt-in";
    /** Beside a build's library: the `stamp` of the install it was made under (native_builds.rs). */
    private static final String APK = "apk";
    /** Starts that ended before the first frame, after which the build is set aside. */
    private static final int TRIES = 2;
    private static final Pattern BUILD_SERVER_ADDRESS = Pattern.compile(
            "https://[a-z0-9]([a-z0-9.-]{0,251}[a-z0-9])?(:[0-9]{1,5})?/?", Pattern.CASE_INSENSITIVE);

    private static File dir(Context context) {
        return new File(context.getFilesDir(), "native");
    }

    /**
     * The chosen build's library for this `version` (the APK's versionName), or null to play the
     * APK's own; counts the start, which `started` ends.
     */
    static File chosen(Context context, String version) {
        File dir = dir(context);
        String key = read(new File(dir, "current"));
        if (key == null || key.isEmpty() || key.contains("/") || key.startsWith(".")) {
            return null;
        }
        File build = new File(dir, key);
        File library = new File(build, LIBRARY);
        if (!library.isFile() || version == null || !version.equals(read(new File(build, "for")))) {
            return null;
        }
        // Every test build of a version has the same versionName and versionCode: a build made
        // under another install has another commit's code, and the game says it is out of date.
        String stamp = stamp(context);
        if (stamp == null || !stamp.equals(read(new File(build, APK)))) {
            return null;
        }
        File starts = new File(dir, "starts");
        int count = 0;
        try {
            count = Integer.parseInt(String.valueOf(read(starts)));
        } catch (NumberFormatException e) {
            // None counted.
        }
        if (count >= TRIES) {
            setAside(dir, "The build with native mods closed twice before it showed, so "
                    + "Rust started without it.");
            return null;
        }
        write(starts, Integer.toString(count + 1));
        return library;
    }

    /** The bundled patched Volt dynamic entry library on hybrid arm64 builds, or null otherwise. */
    static File voltLibrary(Context context) {
        String libDir = context.getApplicationInfo().nativeLibraryDir;
        if (libDir == null || libDir.isEmpty()) {
            return null;
        }
        File library = new File(libDir, VOLT_LIBRARY);
        return library.isFile() ? library : null;
    }

    /** The bundled stock v0.9.3 dynamic entry library, or null on ABIs that do not ship it. */
    static File stockLibrary(Context context) {
        String libDir = context.getApplicationInfo().nativeLibraryDir;
        if (libDir == null || libDir.isEmpty()) {
            return null;
        }
        File library = new File(libDir, STOCK_LIBRARY);
        return library.isFile() ? library : null;
    }

    /** Reads `DT_NEEDED` shared-library names from a little-endian ELF64 shared object. */
    static List<String> readElf64Needed(File file) {
        if (file == null || !file.isFile()) {
            return Collections.emptyList();
        }
        try (RandomAccessFile raf = new RandomAccessFile(file, "r")) {
            long fileLen = raf.length();
            if (fileLen < 64) {
                return Collections.emptyList();
            }
            byte[] ehdr = new byte[64];
            raf.readFully(ehdr);
            if (ehdr[0] != 0x7f || ehdr[1] != 'E' || ehdr[2] != 'L' || ehdr[3] != 'F'
                    || ehdr[4] != 2 || ehdr[5] != 1) {
                return Collections.emptyList();
            }
            ByteBuffer eb = ByteBuffer.wrap(ehdr).order(ByteOrder.LITTLE_ENDIAN);
            long phoff = eb.getLong(32);
            int phentsize = eb.getShort(54) & 0xffff;
            int phnum = eb.getShort(56) & 0xffff;
            if (phentsize < 56 || phnum <= 0 || phnum > 256 || phoff < 0) {
                return Collections.emptyList();
            }
            long phTotal = (long) phentsize * phnum;
            if (phTotal > 1024 * 1024 || phoff > fileLen - phTotal) {
                return Collections.emptyList();
            }
            byte[] phdrs = new byte[(int) phTotal];
            raf.seek(phoff);
            raf.readFully(phdrs);
            ByteBuffer pb = ByteBuffer.wrap(phdrs).order(ByteOrder.LITTLE_ENDIAN);
            long[] loadOff = new long[phnum];
            long[] loadVa = new long[phnum];
            long[] loadSz = new long[phnum];
            int loadCount = 0;
            long dynOff = -1;
            long dynSz = 0;
            for (int i = 0; i < phnum; i++) {
                int base = i * phentsize;
                int pType = pb.getInt(base);
                long pOffset = pb.getLong(base + 8);
                long pVaddr = pb.getLong(base + 16);
                long pFilesz = pb.getLong(base + 32);
                if (pType == 1 && pOffset >= 0 && pVaddr >= 0 && pFilesz >= 0) {
                    loadOff[loadCount] = pOffset;
                    loadVa[loadCount] = pVaddr;
                    loadSz[loadCount] = pFilesz;
                    loadCount++;
                } else if (pType == 2 && pOffset >= 0 && pFilesz >= 0) {
                    dynOff = pOffset;
                    dynSz = pFilesz;
                }
            }
            if (dynOff < 0 || dynSz < 16 || dynSz > 1024 * 1024 || dynOff > fileLen - dynSz) {
                return Collections.emptyList();
            }
            byte[] dynBuf = new byte[(int) dynSz];
            raf.seek(dynOff);
            raf.readFully(dynBuf);
            ByteBuffer db = ByteBuffer.wrap(dynBuf).order(ByteOrder.LITTLE_ENDIAN);
            List<Long> neededOffsets = new ArrayList<>();
            long strtabVa = -1;
            long strtabSz = -1;
            for (int pos = 0; pos + 16 <= dynBuf.length; pos += 16) {
                long tag = db.getLong(pos);
                long val = db.getLong(pos + 8);
                if (tag == 0) {
                    break;
                } else if (tag == 1 && val >= 0) {
                    neededOffsets.add(val);
                } else if (tag == 5 && val >= 0) {
                    strtabVa = val;
                } else if (tag == 10 && val >= 0) {
                    strtabSz = val;
                }
            }
            if (strtabVa < 0 || neededOffsets.isEmpty()) {
                return Collections.emptyList();
            }
            long strOff = -1;
            long maxLen = 0;
            for (int i = 0; i < loadCount; i++) {
                long delta = strtabVa - loadVa[i];
                if (delta >= 0 && delta < loadSz[i]) {
                    strOff = loadOff[i] + delta;
                    maxLen = Math.min(loadSz[i] - delta, fileLen - strOff);
                    break;
                }
            }
            if (strOff < 0 || maxLen <= 0) {
                return Collections.emptyList();
            }
            long readLen = strtabSz > 0 ? Math.min(strtabSz, maxLen) : maxLen;
            readLen = Math.min(readLen, 8 * 1024 * 1024);
            byte[] strtab = new byte[(int) readLen];
            raf.seek(strOff);
            raf.readFully(strtab);
            List<String> needed = new ArrayList<>(neededOffsets.size());
            for (long off : neededOffsets) {
                if (off < 0 || off >= strtab.length) {
                    continue;
                }
                int start = (int) off;
                int end = start;
                while (end < strtab.length && strtab[end] != 0) {
                    end++;
                }
                needed.add(new String(strtab, start, end - start, StandardCharsets.UTF_8));
            }
            return needed;
        } catch (IOException | RuntimeException e) {
            return Collections.emptyList();
        }
    }

    /** Whether `soFile` links against `libsunrise_mod_host*` (a mixin mod needing the stock host). */
    static boolean needsStockModHost(File soFile) {
        for (String name : readElf64Needed(soFile)) {
            int slash = Math.max(name.lastIndexOf('/'), name.lastIndexOf('\\'));
            String base = slash >= 0 ? name.substring(slash + 1) : name;
            if (base.startsWith(STOCK_MOD_HOST_PREFIX)) {
                return true;
            }
        }
        return false;
    }

    /**
     * Sorted IDs of currently active staged Compile v2 mods whose `.so` links against the stock
     * `libsunrise_mod_host*` library (mixin mods). API-only mods return an empty list so Volt boots
     * its own patched runtime directly.
     */
    static List<String> activeMixinMods(Context context, String playerFolder) {
        if (stockLibrary(context) == null || !hasActiveStoreLibs(context, playerFolder)) {
            return Collections.emptyList();
        }
        File folder = new File(context.getFilesDir(), NATIVE_LIBS);
        String recordText = read(new File(folder, NATIVE_LIBS_RECORD));
        String aboutText = read(new File(folder, "build.json"));
        if (recordText == null || aboutText == null) {
            return Collections.emptyList();
        }
        String resolved = (playerFolder != null && !playerFolder.isEmpty())
                ? playerFolder
                : StarlingActivity.playerFolder(context);
        File playerDir = (resolved != null && !resolved.isEmpty())
                ? new File(resolved)
                : context.getFilesDir();
        File modsFile = new File(playerDir, "volt-mods.txt");
        if (!modsFile.isFile()) {
            modsFile = new File(playerDir, "sunrise-mods.txt");
        }
        Set<String> disabled = readDisabledMods(modsFile);
        TreeSet<String> mixins = new TreeSet<>();
        try {
            JSONArray libraries = new JSONObject(recordText).optJSONArray("libraries");
            if (libraries == null) {
                return Collections.emptyList();
            }
            for (int i = 0; i < libraries.length(); i++) {
                JSONObject entry = libraries.optJSONObject(i);
                if (entry == null) {
                    continue;
                }
                String fileName = entry.optString("file").trim();
                if (fileName.isEmpty() || fileName.contains("/") || fileName.contains("\\")
                        || fileName.startsWith(".")) {
                    continue;
                }
                String modId = entry.optString("mod").trim();
                if (modId.isEmpty()) {
                    modId = entry.optString("id").trim();
                }
                if (!modId.isEmpty() && disabled.contains(modId)) {
                    continue;
                }
                File soFile = new File(folder, fileName);
                if (soFile.isFile() && needsStockModHost(soFile)) {
                    mixins.add(modId.isEmpty() ? fileName : modId);
                }
            }
        } catch (JSONException e) {
            return Collections.emptyList();
        }
        return new ArrayList<>(mixins);
    }

    private static String compatOptInValue(String stamp, List<String> mixins) {
        return stamp + ":" + String.join(",", mixins);
    }

    /** Whether the user explicitly opted into the stock base runtime for this exact install & mixin set. */
    static boolean isCompatOptedIn(Context context, List<String> mixins) {
        if (mixins == null || mixins.isEmpty()) {
            return false;
        }
        String stamp = stamp(context);
        if (stamp == null) {
            return false;
        }
        return compatOptInValue(stamp, mixins).equals(read(new File(dir(context), COMPAT_OPT_IN)));
    }

    /** Records explicit opt-in to the stock base runtime for the currently active mixin mods. */
    static boolean setCompatOptIn(Context context, String playerFolder) {
        List<String> mixins = activeMixinMods(context, playerFolder);
        String stamp = stamp(context);
        if (mixins.isEmpty() || stamp == null) {
            clearCompatOptIn(context);
            return false;
        }
        File dir = dir(context);
        write(new File(dir, COMPAT_OPT_IN), compatOptInValue(stamp, mixins));
        new File(dir, "starts").delete();
        return true;
    }

    /** Clears base-runtime opt-in (and any v1 whole-game choice) while keeping API-only mods staged. */
    static void clearCompatOptIn(Context context) {
        File dir = dir(context);
        new File(dir, COMPAT_OPT_IN).delete();
        new File(dir, "current").delete();
        new File(dir, "starts").delete();
    }

    /** Whether the next launch for `playerFolder` will run stock v0.9.3 (only after explicit opt-in). */
    static boolean isStockRuntimePending(Context context, String playerFolder) {
        if (voltLibrary(context) == null) {
            return hasActiveStoreLibs(context, playerFolder);
        }
        List<String> mixins = activeMixinMods(context, playerFolder);
        return !mixins.isEmpty() && isCompatOptedIn(context, mixins);
    }

    /** Comma-separated active mixin mod IDs waiting for explicit base-runtime opt-in, or empty. */
    static String pendingMixinOptInLabel(Context context, String playerFolder) {
        List<String> mixins = activeMixinMods(context, playerFolder);
        if (mixins.isEmpty() || isCompatOptedIn(context, mixins)) {
            return "";
        }
        return String.join(", ", mixins);
    }

    /** Whether Compile v2 `files/native-libs/` holds at least one mod for `STOCK_BUILD_COMMIT`. */
    static boolean hasActiveStoreLibs(Context context) {
        return hasActiveStoreLibs(context, null);
    }

    /**
     * Whether Compile v2 `files/native-libs/` holds at least one staged library compiled under this
     * exact APK install for `STOCK_BUILD_COMMIT` AND still installed and enabled in `playerFolder`.
     */
    static boolean hasActiveStoreLibs(Context context, String playerFolder) {
        File folder = new File(context.getFilesDir(), NATIVE_LIBS);
        String recordText = read(new File(folder, NATIVE_LIBS_RECORD));
        String aboutText = read(new File(folder, "build.json"));
        if (recordText == null || aboutText == null) {
            return false;
        }
        String stamp = stamp(context);
        if (stamp == null || !stamp.equals(read(new File(dir(context), STOCK_APK)))) {
            return false;
        }
        try {
            JSONObject about = new JSONObject(aboutText);
            if (!STOCK_BUILD_COMMIT.equals(about.optString("build"))) {
                return false;
            }
            JSONArray libraries = new JSONObject(recordText).optJSONArray("libraries");
            if (libraries == null || libraries.length() == 0) {
                return false;
            }
            boolean hasLibraryFile = false;
            for (int i = 0; i < libraries.length(); i++) {
                JSONObject entry = libraries.optJSONObject(i);
                String fileName = entry == null ? "" : entry.optString("file").trim();
                if (!fileName.isEmpty()
                        && !fileName.contains("/")
                        && !fileName.contains("\\")
                        && !fileName.startsWith(".")
                        && new File(folder, fileName).isFile()) {
                    hasLibraryFile = true;
                    break;
                }
            }
            if (!hasLibraryFile) {
                return false;
            }
            String resolved = (playerFolder != null && !playerFolder.isEmpty())
                    ? playerFolder
                    : StarlingActivity.playerFolder(context);
            File playerDir = (resolved != null && !resolved.isEmpty())
                    ? new File(resolved)
                    : context.getFilesDir();
            if (!hasInstalledNativeModFiles(new File(playerDir, "sunrise-native-mods"))
                    && !hasInstalledNativeModFiles(new File(playerDir, "volt-native-mods"))) {
                return false;
            }
            JSONArray mods = about.optJSONArray("mods");
            if (mods != null && mods.length() > 0) {
                File modsFile = new File(playerDir, "volt-mods.txt");
                if (!modsFile.isFile()) {
                    modsFile = new File(playerDir, "sunrise-mods.txt");
                }
                Set<String> disabled = readDisabledMods(modsFile);
                boolean anyEnabled = false;
                for (int i = 0; i < mods.length(); i++) {
                    JSONObject mod = mods.optJSONObject(i);
                    String id = mod == null ? "" : mod.optString("id").trim();
                    if (!id.isEmpty() && !disabled.contains(id)) {
                        anyEnabled = true;
                        break;
                    }
                }
                if (!anyEnabled) {
                    return false;
                }
            }
            return true;
        } catch (JSONException e) {
            return false;
        }
    }

    private static boolean hasInstalledNativeModFiles(File nativeDir) {
        if (!nativeDir.isDirectory()) {
            return false;
        }
        File[] files = nativeDir.listFiles();
        if (files == null) {
            return false;
        }
        for (File file : files) {
            String name = file.getName();
            if (file.isFile() && (name.endsWith(".smod") || name.endsWith(".hnmod"))) {
                return true;
            }
        }
        return false;
    }

    private static Set<String> readDisabledMods(File modsFile) {
        Set<String> disabled = new HashSet<>();
        String text = read(modsFile);
        if (text == null) {
            return disabled;
        }
        for (String line : text.split("\n")) {
            int sep = line.indexOf(':');
            if (sep <= 0) {
                continue;
            }
            String key = line.substring(0, sep).trim();
            String value = line.substring(sep + 1).trim();
            if ("false".equals(value) && key.startsWith("mod.") && key.length() > 4) {
                disabled.add(key.substring(4));
            }
        }
        return disabled;
    }

    /**
     * The bundled stock v0.9.3 runtime when active Compile v2 mods are staged for this exact APK
     * install and active profile, else null so the patched Volt UI library runs. Stale staged
     * records left over from a previous APK install are paused automatically so updates never drop
     * silently into base Starling. Shares the `starts` crash-loop guard with `chosen`.
     */
    static File chosenStock(Context context) {
        File library = stockLibrary(context);
        if (library == null) {
            return null;
        }
        File folder = new File(context.getFilesDir(), NATIVE_LIBS);
        if (!new File(folder, NATIVE_LIBS_RECORD).isFile()) {
            return null;
        }
        String stamp = stamp(context);
        if (stamp == null || !stamp.equals(read(new File(dir(context), STOCK_APK)))) {
            setAsideStock(context, "Volt updated, so native mods were paused to load Volt UI. "
                    + "Open Mods to enable them again.");
            return null;
        }
        if (voltLibrary(context) != null) {
            List<String> mixins = activeMixinMods(context, null);
            if (mixins.isEmpty() || !isCompatOptedIn(context, mixins)) {
                return null;
            }
        } else if (!hasActiveStoreLibs(context, null)) {
            return null;
        }
        File dir = dir(context);
        File starts = new File(dir, "starts");
        int count = 0;
        try {
            count = Integer.parseInt(String.valueOf(read(starts)));
        } catch (NumberFormatException e) {
            // None counted.
        }
        if (count >= TRIES) {
            setAsideStock(context, "The build with native mods closed twice before it showed, so "
                    + "Volt started without them.");
            return null;
        }
        write(starts, Integer.toString(count + 1));
        return library;
    }

    /** The bundled stock runtime could not be loaded: clear the staged record and note why. */
    static void failedStock(Context context, String why) {
        setAsideStock(context, "The native-mod runtime could not be loaded (" + why
                + "), so Volt started without native mods.");
    }

    /** Pause any staged native-mod build or Compile v2 store libs so the next start uses Volt UI. */
    static void clearStock(Context context) {
        new File(new File(context.getFilesDir(), NATIVE_LIBS), NATIVE_LIBS_RECORD).delete();
        File dir = dir(context);
        new File(dir, STOCK_APK).delete();
        new File(dir, COMPAT_OPT_IN).delete();
        new File(dir, "current").delete();
        new File(dir, "starts").delete();
        new File(dir, "notice").delete();
    }

    private static void setAsideStock(Context context, String notice) {
        new File(new File(context.getFilesDir(), NATIVE_LIBS), NATIVE_LIBS_RECORD).delete();
        File dir = dir(context);
        new File(dir, STOCK_APK).delete();
        new File(dir, COMPAT_OPT_IN).delete();
        new File(dir, "starts").delete();
        write(new File(dir, "notice"), notice);
    }

    /**
     * This install of the APK: when Android installed or last updated it, which changes with every
     * APK put on the phone. The game writes it beside each build it downloads (STARLING_APK).
     */
    static String stamp(Context context) {
        try {
            return Long.toString(context.getPackageManager()
                    .getPackageInfo(context.getPackageName(), 0).lastUpdateTime);
        } catch (PackageManager.NameNotFoundException e) {
            return null;
        }
    }

    /** The game showed its first frame: the build started. */
    static void started(Context context) {
        new File(dir(context), "starts").delete();
    }

    /**
     * What the build at `library` says its mods need of Android, each with the mods that need it,
     * in build.json's order ({"microphone": ["voicechat"]}): native_build.sh finds it in their
     * source (native_mod_permissions.py); none from a build made before it did, or unreadable.
     */
    static Map<String, List<String>> permissions(File library) {
        Map<String, List<String>> wanted = new LinkedHashMap<>();
        String text = read(new File(library.getParentFile(), "build.json"));
        if (text == null) {
            return wanted;
        }
        try {
            JSONArray mods = new JSONObject(text).optJSONArray("mods");
            for (int i = 0; mods != null && i < mods.length(); i++) {
                JSONObject mod = mods.optJSONObject(i);
                JSONArray needs = mod == null ? null : mod.optJSONArray("permissions");
                for (int j = 0; needs != null && j < needs.length(); j++) {
                    String permission = needs.optString(j);
                    if (!wanted.containsKey(permission)) {
                        wanted.put(permission, new ArrayList<String>());
                    }
                    wanted.get(permission).add(mod.optString("id"));
                }
            }
        } catch (JSONException e) {
            // A damaged build.json asks for nothing.
        }
        return wanted;
    }

    /** Whether the player said Not now to the build's mods' permissions: not asked again for it. */
    static boolean permissionsDeclined(File library) {
        return new File(library.getParentFile(), "permissions-declined").exists();
    }

    static void declinePermissions(File library) {
        write(new File(library.getParentFile(), "permissions-declined"), "");
    }

    /** The build could not be loaded: set aside, saying why. */
    static void failed(Context context, String why) {
        setAside(dir(context), "The build with native mods could not be loaded (" + why
                + "), so Rust started without it.");
    }

    /**
     * Whether `text` is a build server's address, as game/native_builds.rs takes one: HTTPS to a
     * host, maybe with a port, and nothing else.
     */
    static boolean isBuildServer(String text) {
        return BUILD_SERVER_ADDRESS.matcher(text.trim()).matches();
    }

    /** Native mods compile on the build server at `address`, or on Starling's with null. */
    static void chooseBuildServer(Context context, String address) {
        File file = new File(dir(context), "build-server");
        if (address == null) {
            file.delete();
        } else {
            write(file, address.trim());
        }
    }

    private static void setAside(File dir, String notice) {
        new File(dir, "current").delete();
        new File(dir, "starts").delete();
        write(new File(dir, "notice"), notice);
    }

    /** A small text file's trimmed contents, null when it cannot be read. */
    private static String read(File file) {
        try {
            return new String(Files.readAllBytes(file.toPath()), StandardCharsets.UTF_8).trim();
        } catch (IOException e) {
            return null;
        }
    }

    private static void write(File file, String text) {
        try {
            file.getParentFile().mkdirs();
            Files.write(file.toPath(), text.getBytes(StandardCharsets.UTF_8));
        } catch (IOException e) {
            // Best effort: the count or notice is lost.
        }
    }
}
