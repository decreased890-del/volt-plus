package dev.horizon.android;

import android.app.Activity;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.PackageInstaller;
import android.net.Uri;
import android.os.Build;
import android.provider.Settings;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;

/**
 * Play's hand-off to the game that ships <em>inside</em> this APK.
 *
 * <p>Starling — called <b>rust</b> everywhere the player sees it — is packed into this app's
 * assets by {@code tools/android_build.py}, so nobody installs a second app: the first Play takes
 * the APK out of the assets, installs it through Android's own installer (which asks the player
 * once, because Android never lets one app install another silently), and the game is started
 * from that moment on. Only its game activity is started, never Starling's launcher.
 *
 * <p>The codes this returns are what the launcher's status line says; see
 * {@code crates/horizon-client/src/android/starling_game.rs}.
 */
public final class InstallGame {

    /** The game started (or was already in front: it is singleTask, so it comes up either way). */
    public static final int STARTED = 0;
    /** Android's installer is on screen waiting for the player's one confirmation. */
    public static final int INSTALLING = 1;
    /** Something stopped the install; the message is in {@link #lastError()}. */
    public static final int FAILED = 2;
    /** This build carries no game: the engine built into the app plays instead. */
    public static final int MISSING = 3;
    /** The player must allow "install unknown apps" for this app; that screen was opened. */
    public static final int PERMISSION = 4;

    /** The game's APK inside our assets, and the file it is unpacked to before installing. */
    private static final String ASSET = "rust.apk";

    /** The installs to look for, newest first: the Preview, the release, a dev build. */
    private static final String[] PACKAGES = {
        "io.github.juanluci.starling.preview",
        "io.github.juanluci.starling",
        "io.github.juanluci.starling.dev",
    };

    /** Where the game is in every one of them: the class is the same whatever the app id is. */
    private static final String GAME_ACTIVITY = "io.github.juanluci.starling.GameActivity";

    /** Our own broadcast: the installer's answer, so the game can start by itself afterwards. */
    private static final String ACTION_RESULT = "dev.horizon.android.RUST_INSTALLED";

    private static String lastError = "";
    private static boolean listening = false;

    private InstallGame() {}

    public static String lastError() {
        return lastError;
    }

    /** Which of the installs is on this phone, or {@code null}. */
    public static String installedPackage(Context context) {
        for (String packageName : PACKAGES) {
            if (context.getPackageManager().getLaunchIntentForPackage(packageName) != null) {
                return packageName;
            }
        }
        return null;
    }

    /**
     * What Play does: start the game if it is installed, and otherwise unpack the APK that came
     * with this app and hand it to Android's installer.
     */
    public static int play(Activity activity) {
        lastError = "";
        String packageName = installedPackage(activity);
        if (packageName != null) {
            return start(activity, packageName) ? STARTED : FAILED;
        }
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O
                    && !activity.getPackageManager().canRequestPackageInstalls()) {
                // Android only installs a package for an app the player allowed it for. The
                // switch is one screen and comes straight back here.
                try {
                    Intent settings = new Intent(
                            Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                            Uri.parse("package:" + activity.getPackageName()));
                    settings.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                    activity.startActivity(settings);
                } catch (RuntimeException ignored) {
                    // A phone without that screen just gets the failure below.
                }
                lastError = "allow installs for this app";
                return PERMISSION;
            }
            File apk = unpack(activity);
            if (apk == null) {
                return MISSING;
            }
            install(activity, apk);
            return INSTALLING;
        } catch (Exception error) {
            lastError = error.getClass().getSimpleName() + ": " + error.getMessage();
            return FAILED;
        }
    }

    /** Opens the game itself — never its launcher's screens. */
    private static boolean start(Activity activity, String packageName) {
        Intent game = new Intent();
        game.setClassName(packageName, GAME_ACTIVITY);
        game.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        try {
            activity.startActivity(game);
            // Behind the game, the way tapping an icon leaves the home screen.
            activity.moveTaskToBack(true);
            return true;
        } catch (RuntimeException error) {
            // An install whose game activity is not called that — an older Starling — still
            // hands straight over to its game when its own entry is opened, so that is the
            // fallback rather than an error the player can do nothing about.
            lastError = String.valueOf(error.getMessage());
        }
        Intent entry = activity.getPackageManager().getLaunchIntentForPackage(packageName);
        if (entry == null) {
            lastError = "the game's entry is not there (" + lastError + ")";
            return false;
        }
        entry.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        try {
            activity.startActivity(entry);
            activity.moveTaskToBack(true);
            return true;
        } catch (RuntimeException error) {
            lastError = error.getClass().getSimpleName() + ": " + error.getMessage();
            return false;
        }
    }

    /** The game's APK out of our assets, once per version of this app. */
    private static File unpack(Activity activity) throws Exception {
        long version = 0;
        try {
            version = activity.getPackageManager()
                    .getPackageInfo(activity.getPackageName(), 0).versionCode;
        } catch (Exception ignored) {
            // A version-less cache file: the copy below still replaces a partial one.
        }
        File apk = new File(activity.getFilesDir(), "rust-" + version + ".apk");
        if (apk.isFile() && apk.length() > 0) {
            return apk;
        }
        try (InputStream in = activity.getAssets().open(ASSET)) {
            File partial = new File(apk.getPath() + ".part");
            try (OutputStream out = new FileOutputStream(partial)) {
                byte[] buffer = new byte[1 << 16];
                int read;
                while ((read = in.read(buffer)) > 0) {
                    out.write(buffer, 0, read);
                }
            }
            if (!partial.renameTo(apk)) {
                throw new Exception("could not keep the unpacked game");
            }
        } catch (java.io.FileNotFoundException missing) {
            // A build without the bundle: nothing to install, and the app plays its own engine.
            return null;
        }
        return apk;
    }

    /** Android's installer, asked to install the unpacked APK; the player confirms once. */
    private static void install(Activity activity, File apk) throws Exception {
        PackageInstaller installer = activity.getPackageManager().getPackageInstaller();
        PackageInstaller.SessionParams params =
                new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL);
        int session = installer.createSession(params);
        Intent result = new Intent(ACTION_RESULT).setPackage(activity.getPackageName());
        int flags = PendingIntent.FLAG_UPDATE_CURRENT;
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            flags |= PendingIntent.FLAG_MUTABLE;
        }
        PendingIntent answer = PendingIntent.getBroadcast(activity, session, result, flags);
        try (PackageInstaller.Session open = installer.openSession(session)) {
            try (InputStream in = new FileInputStream(apk);
                    OutputStream out = open.openWrite("rust.apk", 0, apk.length())) {
                byte[] buffer = new byte[1 << 16];
                int read;
                while ((read = in.read(buffer)) > 0) {
                    out.write(buffer, 0, read);
                }
                open.fsync(out);
            }
            listen(activity);
            open.commit(answer.getIntentSender());
        }
    }

    /**
     * The installer's answer arrives while the player is still in Android's installer: the game
     * starts by itself then, so the second tap is never needed. If this process has gone in the
     * meantime the next Play finds the package installed and starts it.
     */
    private static void listen(Activity activity) {
        if (listening) {
            return;
        }
        listening = true;
        BroadcastReceiver answer = new BroadcastReceiver() {
            @Override
            public void onReceive(Context context, Intent intent) {
                int status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, Integer.MIN_VALUE);
                if (status != PackageInstaller.STATUS_SUCCESS) {
                    lastError = String.valueOf(
                            intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE));
                    return;
                }
                String packageName = installedPackage(context);
                if (packageName != null && activity != null) {
                    start(activity, packageName);
                }
            }
        };
        IntentFilter filter = new IntentFilter(ACTION_RESULT);
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            activity.registerReceiver(answer, filter, Context.RECEIVER_NOT_EXPORTED);
        } else {
            activity.registerReceiver(answer, filter);
        }
    }
}
