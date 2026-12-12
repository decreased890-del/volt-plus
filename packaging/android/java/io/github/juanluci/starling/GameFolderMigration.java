package io.github.juanluci.starling;

import android.app.Activity;
import android.app.AlertDialog;
import android.app.ProgressDialog;
import android.content.Context;
import android.content.pm.PackageInfo;
import android.widget.Toast;
import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.StandardCopyOption;

/**
 * The standalone Rust game folder inside Volt Plus's private files. Keeping it separate from the
 * launcher's files gives the Files provider a complete, game-only tree and lets Clear storage reset
 * the game without exposing accounts, native builds, or caches.
 *
 * <p>On the first run after this layout is introduced, the player can copy the old game files into
 * Rust or start with a clean folder. The legacy source is preserved after a migration; choosing a
 * fresh start deletes only known game files, never launcher/account data.
 */
public final class GameFolderMigration {
    private static final String FOLDER = "Rust";
    private static final String PREFS = "rust-game-folder";
    private static final String HANDLED = "legacy-game-folder-handled";

    /** Starling-style root directories, plus Volt Plus's compatible Sunrise folders. */
    private static final String[] DIRECTORIES = {
        "assets", "backups", "config", "controls", "datapacks", "downloads",
        "game-wardrobe", "horizon-mods", "horizon-native-mods", "nemesis-mods", "profiles",
        "resourcepacks", "saves", "screenshots", "shaderpacks", "skins", "sunrise-mods",
        "sunrise-native-mods", "logs",
        "crash-reports"
    };

    private static final String[] FILES = {
        "options.txt", "servers.dat", "servers.dat_old", "sunrise-mods.txt",
        "horizon-mods.txt",
        "sunrise-graphics.txt", "sunrise-extras.txt", "sunrise-controller.txt",
        "sunrise-player.txt", "sunrise.txt", "sunrise-touch.json", "sunrise-keypad.json",
        "sunrise-appearance.json", "sunrise-skins.json", "sunrise-profiles.json",
        "horizon-touch.json", "horizon-keypad.json", "horizon-graphics.txt",
        "horizon-extras.txt", "horizon-controller.txt", "horizon-player.txt",
        "horizon-appearance.json", "horizon-skins.json", "touch-layout.json"
    };

    private GameFolderMigration() {}

    /** The isolated game root. Creating it does not touch the old game folder. */
    static File root(Context context) {
        File root = new File(context.getFilesDir(), FOLDER);
        if (!root.isDirectory() && !root.mkdirs()) {
            throw new IllegalStateException("Could not create the Rust game folder");
        }
        ensureLayout(root);
        return root;
    }

    /** A label distinct from the official Starling provider in Android's Files navigation. */
    static String title(Context context) {
        return "Rust (" + context.getApplicationInfo()
                .loadLabel(context.getPackageManager()).toString() + ")";
    }

    private static void ensureLayout(File root) {
        for (String name : DIRECTORIES) {
            new File(root, name).mkdirs();
        }
    }

    /** Offer the migration once the old layout is present; otherwise continue without a dialog. */
    public static void offer(Activity activity, Runnable continueToLauncher) {
        if (activity.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getBoolean(HANDLED, false)
                || !hasLegacyData(activity.getFilesDir())) {
            continueToLauncher.run();
            return;
        }

        String version = versionName(activity);
        new AlertDialog.Builder(activity, android.R.style.Theme_DeviceDefault_Dialog_Alert)
                .setTitle("Choose where to keep your game files")
                .setMessage("Volt Plus now uses its own Rust folder. Migrate copies your existing "
                        + "worlds, settings, and packs there and keeps the old copy as a backup. "
                        + "Start fresh deletes the old game files; launcher accounts and app "
                        + "downloads are kept.")
                .setPositiveButton("Migrate game files", (dialog, which) ->
                        migrateAsync(activity, version, continueToLauncher))
                .setNegativeButton("Start fresh", (dialog, which) ->
                        startFreshAsync(activity, continueToLauncher))
                .setCancelable(false)
                .show();
    }

    private static String versionName(Context context) {
        try {
            PackageInfo info = context.getPackageManager().getPackageInfo(context.getPackageName(), 0);
            return info.versionName == null ? "unknown" : info.versionName;
        } catch (Exception error) {
            return "unknown";
        }
    }

    private static boolean hasLegacyData(File oldRoot) {
        for (String name : DIRECTORIES) {
            File entry = new File(oldRoot, name);
            if (entry.isDirectory() && containsFile(entry)) {
                return true;
            }
        }
        for (String name : FILES) {
            if (new File(oldRoot, name).isFile()) {
                return true;
            }
        }
        return false;
    }

    private static boolean containsFile(File file) {
        if (Files.isSymbolicLink(file.toPath())) {
            return false;
        }
        if (file.isFile()) {
            return true;
        }
        File[] children = file.listFiles();
        if (children != null) {
            for (File child : children) {
                if (containsFile(child)) {
                    return true;
                }
            }
        }
        return false;
    }

    private static void startFreshAsync(Activity activity, Runnable continueToLauncher) {
        ProgressDialog progress = new ProgressDialog(activity);
        progress.setMessage("Preparing an empty Rust folder…");
        progress.setIndeterminate(true);
        progress.setCancelable(false);
        progress.show();
        new Thread(() -> {
            Exception failure = null;
            try {
                deleteGameData(activity.getFilesDir());
                File rust = root(activity);
                deleteGameData(rust);
                ensureLayout(rust);
                markHandled(activity);
            } catch (Exception error) {
                failure = error;
            }
            Exception result = failure;
            activity.runOnUiThread(() -> {
                progress.dismiss();
                if (result != null) {
                    Toast.makeText(activity, "Could not clear all old game files: "
                            + result.getMessage(), Toast.LENGTH_LONG).show();
                }
                continueToLauncher.run();
            });
        }, "rust-game-folder-reset").start();
    }

    private static void migrateAsync(Activity activity, String version, Runnable continueToLauncher) {
        ProgressDialog progress = new ProgressDialog(activity);
        progress.setMessage("Copying game files to Rust…");
        progress.setIndeterminate(true);
        progress.setCancelable(false);
        progress.show();
        Thread worker = new Thread(() -> {
            Exception failure = null;
            try {
                File source = activity.getFilesDir();
                File destination = root(activity);
                for (String name : DIRECTORIES) {
                    File entry = new File(source, name);
                    if (entry.exists()) {
                        copy(entry, new File(destination, name));
                    }
                }
                for (String name : FILES) {
                    File entry = new File(source, name);
                    if (entry.isFile()) {
                        copy(entry, new File(destination, name));
                    }
                }
                ensureLayout(destination);
                activity.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
                        .edit().putBoolean(HANDLED, true).putString("source-version", version).apply();
            } catch (Exception error) {
                failure = error;
            }
            Exception result = failure;
            activity.runOnUiThread(() -> {
                progress.dismiss();
                if (result != null) {
                    new AlertDialog.Builder(activity, android.R.style.Theme_DeviceDefault_Dialog_Alert)
                            .setTitle("Migration could not finish")
                            .setMessage("Your original files were kept. You can try again next time.\n\n"
                                    + result.getMessage())
                            .setPositiveButton("Continue", (dialog, which) -> continueToLauncher.run())
                            .show();
                } else {
                    continueToLauncher.run();
                }
            });
        }, "rust-game-folder-migration");
        worker.start();
    }

    private static void markHandled(Context context) {
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
                .edit().putBoolean(HANDLED, true).putString("source-version", versionName(context)).apply();
    }

    /** Copy without following links and without replacing any already-migrated target file. */
    private static void copy(File source, File destination) throws IOException {
        if (Files.isSymbolicLink(source.toPath())) {
            return;
        }
        if (source.isDirectory()) {
            if (destination.exists() && !destination.isDirectory()) {
                return;
            }
            if (!destination.isDirectory() && !destination.mkdirs()) {
                throw new IOException("Could not create " + destination.getName());
            }
            File[] children = source.listFiles();
            if (children == null) {
                throw new IOException("Could not read " + source.getName());
            }
            for (File child : children) {
                copy(child, new File(destination, child.getName()));
            }
        } else if (source.isFile() && !destination.exists()) {
            File parent = destination.getParentFile();
            if (parent != null && !parent.isDirectory() && !parent.mkdirs()) {
                throw new IOException("Could not create " + parent.getName());
            }
            try {
                Files.copy(source.toPath(), destination.toPath(), StandardCopyOption.COPY_ATTRIBUTES);
            } catch (IOException error) {
                Files.deleteIfExists(destination.toPath());
                throw error;
            }
        }
    }

    private static void deleteGameData(File root) throws IOException {
        for (String name : DIRECTORIES) {
            delete(new File(root, name));
        }
        for (String name : FILES) {
            delete(new File(root, name));
        }
    }

    private static void delete(File file) throws IOException {
        if (!Files.exists(file.toPath(), LinkOption.NOFOLLOW_LINKS)) {
            return;
        }
        if (Files.isSymbolicLink(file.toPath()) || file.isFile()) {
            Files.delete(file.toPath());
            return;
        }
        File[] children = file.listFiles();
        if (children == null) {
            throw new IOException("Could not read " + file.getName());
        }
        for (File child : children) {
            delete(child);
        }
        Files.delete(file.toPath());
    }
}
