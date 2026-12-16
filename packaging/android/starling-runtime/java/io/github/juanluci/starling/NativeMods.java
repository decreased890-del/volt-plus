package io.github.juanluci.starling;

import android.content.Context;
import android.content.pm.PackageManager;
import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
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
    /** Bundled unmodified Starling v0.9.1 arm64 entry library used when Compile v2 mods are on. */
    static final String STOCK_LIBRARY = "libsunrise_stock.so";
    /** Pinned Starling v0.9.1 commit matching the bundled stock runtime and Compile v2 store. */
    static final String STOCK_BUILD_COMMIT = "8eb271b31629aa7941618596b70ca93fc576fcb5";
    private static final String NATIVE_LIBS = "native-libs";
    private static final String NATIVE_LIBS_RECORD = "native-mods.json";
    /** Kept under `files/native/` so stock `native_libs_follow()` renames do not erase it. */
    private static final String STOCK_APK = "stock-apk";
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
                    + "Starling started without it.");
            return null;
        }
        write(starts, Integer.toString(count + 1));
        return library;
    }

    /** The bundled stock v0.9.1 dynamic entry library, or null on ABIs that do not ship it. */
    static File stockLibrary(Context context) {
        String libDir = context.getApplicationInfo().nativeLibraryDir;
        if (libDir == null || libDir.isEmpty()) {
            return null;
        }
        File library = new File(libDir, STOCK_LIBRARY);
        return library.isFile() ? library : null;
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
     * The bundled stock v0.9.1 runtime when active Compile v2 mods are staged for this exact APK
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
        if (!hasActiveStoreLibs(context, null)) {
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
        new File(dir, "current").delete();
        new File(dir, "starts").delete();
        new File(dir, "notice").delete();
    }

    private static void setAsideStock(Context context, String notice) {
        new File(new File(context.getFilesDir(), NATIVE_LIBS), NATIVE_LIBS_RECORD).delete();
        File dir = dir(context);
        new File(dir, STOCK_APK).delete();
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
                + "), so Starling started without it.");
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
