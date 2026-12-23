package io.github.juanluci.starling;

import android.Manifest;
import android.app.AlertDialog;
import android.app.NativeActivity;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.DialogInterface;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.hardware.Sensor;
import android.hardware.SensorEvent;
import android.hardware.SensorEventListener;
import android.hardware.SensorManager;
import android.net.ConnectivityManager;
import android.net.LinkProperties;
import android.net.Network;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.CombinedVibration;
import android.os.Environment;
import android.os.VibrationEffect;
import android.os.Vibrator;
import android.os.VibratorManager;
import android.provider.DocumentsContract;
import android.text.InputType;
import android.text.SpannableStringBuilder;
import android.text.Spanned;
import android.text.style.ForegroundColorSpan;
import android.text.style.RelativeSizeSpan;
import android.text.style.StyleSpan;
import android.view.InputDevice;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.ViewTreeObserver;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.view.WindowManager;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.Toast;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.system.ErrnoException;
import android.system.Os;
import java.io.File;
import java.net.InetAddress;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.security.Key;
import java.security.KeyStore;
import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

/**
 * The game runs in libsunrise_android (NativeActivity); this only does what the NDK cannot:
 * tells the game where its folder is (Starling in shared storage once the player allows it), hides the
 * system bars, keeps the screen on while the game is in front, tells the game how tall the
 * on-screen keyboard is (it no longer shrinks the window since edge-to-edge) and where the
 * camera cutout reaches into the window, and ends the process with the activity, since the
 * game's event loop cannot start twice in one process.
 * The game calls the public methods from its own thread (android_lib.rs): the file manager, the
 * file picker, the clipboard, the keyboard's editor (TextMirror), the browser, the keystore, the
 * mouse's capture and the controllers' makers and motors.
 */
public class StarlingActivity extends NativeActivity {
    /** Game directory selected by the Volt Plus launcher for this profile. */
    public static final String EXTRA_GAME_FOLDER = "dev.horizon.android.GAME_FOLDER";
    private static final String LAUNCHER_OPEN_MARKER = "launcher-open";
    private static final String LAUNCHER_PLAY_MARKER = "launcher-play";
    private static final String HOST_LAUNCHER_ACTIVITY = "dev.horizon.android.HorizonActivity";

    private GameRecording gameRecording;
    private DisplayPreferences displayPreferences;
    private static final int PICK_FILE = 1;
    /** Horizon Android's folder picked: its worlds and packs come over (SunriseImport). */
    private static final int PICK_SUNRISE = 2;
    /** Android's answer to the permissions the running build's mods need. */
    private static final int MOD_PERMISSIONS = 3;
    /** The launcher's file picker (Horizon Android's): its answer goes to nativeDocumentResult. */
    private static final int PICK_DOCUMENT = 4101;
    /** In-game Music's tab file picker for adding local songs directly into musics/. */
    private static final int PICK_MUSIC = 4104;
    private volatile String pendingMusicPlaylist;

    /** The build with native mods this game runs (loadGame), or null for the APK's own. */
    private File modBuild;
    /** True when loadGame() booted the bundled unmodified Starling v0.9.3 runtime for mods. */
    private boolean stockRuntimeActive;

    /** The build with native mods loaded in place of the APK's library (android_lib.rs). */
    private static final String GAME_LIBRARY = "STARLING_GAME_LIBRARY";
    /** The patched Volt entry library dispatched by the thin `libsunrise_android.so` trampoline. */
    private static final String ENTRY_LIBRARY = "VOLT_ENTRY_LIBRARY";
    /** Whether the bundled stock v0.9.3 dynamic runtime is available for Compile v2 native mods. */
    private static final String STOCK_RUNTIME = "VOLT_STOCK_RUNTIME";
    /** Set while handing `starling_on_create` over to the bundled stock runtime (cleared inside). */
    private static final String STOCK_RUNTIME_ACTIVE = "VOLT_STOCK_RUNTIME_ACTIVE";
    /** This install of the APK (NativeMods.stamp), for game/native_builds.rs. */
    private static final String APK_STAMP = "STARLING_APK";

    /**
     * Loads the game library with this class loader, so the native methods resolve: a build with
     * native mods when one is chosen (NativeMods), else the APK's own. NativeActivity then loads
     * the APK's library, whose entry point (starling_on_create, android_lib.rs) hands over to the
     * build named by GAME_LIBRARY, the very library loaded here.
     */
    private void loadGame() {
        // The game's thread (android_main, which android-activity starts with std's default 2 MiB
        // stack) builds the game and the world renderer in frames of about a megabyte each since
        // Sunrise of 2026-11, past that stack's end. Rust's threads take this size unless they ask
        // for one, and std reads it once, at the first thread: before the library is loaded. As
        // Linux gives a desktop game's main thread; the player's own setting is kept.
        try {
            Os.setenv("RUST_MIN_STACK",
                    android.os.Process.is64Bit() ? "16777216" : "8388608", false);
        } catch (ErrnoException e) {
            // std's default then.
        }
        String stamp = NativeMods.stamp(this);
        if (stamp != null) {
            try {
                // The game writes it beside the builds it downloads, and tells an old build by it.
                Os.setenv(APK_STAMP, stamp, true);
            } catch (ErrnoException e) {
                // The game then marks no build as made for this install: none loads.
            }
        }
        stockRuntimeActive = false;
        try {
            Os.unsetenv(GAME_LIBRARY);
            Os.unsetenv(ENTRY_LIBRARY);
            Os.unsetenv(STOCK_RUNTIME_ACTIVE);
            Os.setenv(STOCK_RUNTIME, NativeMods.stockLibrary(this) != null ? "1" : "0", true);
        } catch (ErrnoException e) {
            // Leave stock runtime unset; native_builds falls back cleanly.
        }
        File build = NativeMods.chosen(this, versionName());
        if (build != null) {
            try {
                Os.setenv(GAME_LIBRARY, build.getPath(), true);
                System.load(build.getPath());
                modBuild = build;
                return;
            } catch (UnsatisfiedLinkError | ErrnoException e) {
                try {
                    Os.unsetenv(GAME_LIBRARY);
                } catch (ErrnoException ignored) {
                    // Nothing was set.
                }
                NativeMods.failed(this, e.getMessage());
            }
        }
        File stock = NativeMods.chosenStock(this);
        if (stock != null) {
            try {
                Os.setenv(GAME_LIBRARY, stock.getPath(), true);
                Os.setenv(STOCK_RUNTIME_ACTIVE, "1", true);
                System.load(stock.getPath());
                // Do not point `modBuild` at read-only `nativeLibraryDir`.
                modBuild = null;
                stockRuntimeActive = true;
                return;
            } catch (UnsatisfiedLinkError | ErrnoException e) {
                try {
                    Os.unsetenv(GAME_LIBRARY);
                    Os.unsetenv(STOCK_RUNTIME_ACTIVE);
                } catch (ErrnoException ignored) {
                    // Nothing was set.
                }
                NativeMods.failedStock(this, e.getMessage());
            }
        }
        File volt = NativeMods.voltLibrary(this);
        if (volt != null) {
            try {
                // Keep STARLING_GAME_LIBRARY unset so native_builds.rs::running() stays None.
                Os.setenv(ENTRY_LIBRARY, volt.getPath(), true);
                System.load(volt.getPath());
                return;
            } catch (ErrnoException e) {
                throw new UnsatisfiedLinkError("VOLT_ENTRY_LIBRARY: " + e.getMessage());
            }
        }
        System.loadLibrary("sunrise_android");
    }

    /** The keyboard's height in window pixels, 0 when it is hidden (android_lib.rs). */
    private static native void onImeHeight(int pixels);

    /** How far the camera cutout reaches into the window from each edge, in window pixels;
     *  all 0 without one, and before Android 9 (android_lib.rs). */
    private static native void onSafeInsets(int left, int top, int right, int bottom);

    /** The game folder in shared storage, or null to keep it in the app's own files. */
    private static native void onStorage(String folder);

    /** Android took back the pointer the game had captured (android_lib.rs). */
    private static native void onPointerCaptureLost();

    /** The launcher's picker answered: its request, its result code and the document (android_lib.rs). */
    private native void nativeDocumentResult(int request, int result, String uri);

    /** The game holds the pointer (capturePointer); on the UI thread only. */
    private boolean pointerWanted;

    private ClipboardManager clipboard;

    /** The game has drawn: the window may show (firstFrame). */
    private volatile boolean drawn;

    /** Shared storage's Starling folder when the player allowed the app to use it, else null:
     *  StarlingDev for Starling Dev (build_apk.py --dev) and StarlingPreview for Starling Preview
     *  (--preview), which keep out of the release's. */
    public static String sharedFolder(Context context) {
        boolean allowed = Build.VERSION.SDK_INT >= 30
                ? Environment.isExternalStorageManager()
                : context.checkSelfPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE)
                        == PackageManager.PERMISSION_GRANTED;
        String id = context.getPackageName();
        String name = id.endsWith(".dev") ? "StarlingDev"
                : id.endsWith(".preview") ? "StarlingPreview" : "Starling";
        return allowed
                ? new File(Environment.getExternalStorageDirectory(), name).getPath()
                : null;
    }

    /** Whether the next launch for `playerDir` would use the stock base v0.9.3 runtime. */
    public static boolean isStockRuntimePending(Context context, String playerDir) {
        return NativeMods.stockLibrary(context) != null
                && NativeMods.isStockRuntimePending(context, playerDir);
    }

    /** Returns the next launch to Volt UI while keeping API-only mods staged on hybrid arm64. */
    public static void clearStockRuntime(Context context) {
        if (NativeMods.voltLibrary(context) != null) {
            NativeMods.clearCompatOptIn(context);
        } else {
            NativeMods.clearStock(context);
        }
    }

    /** Comma-separated active mixin mod IDs paused in Volt UI until the user opts into stock v0.9.3. */
    public static String pendingMixinMods(Context context, String playerDir) {
        if (NativeMods.voltLibrary(context) == null || NativeMods.stockLibrary(context) == null) {
            return "";
        }
        return NativeMods.pendingMixinOptInLabel(context, playerDir);
    }

    /** Records explicit opt-in to the bundled base v0.9.3 runtime for active mixin mods. */
    public static boolean enableCompatRuntime(Context context, String playerDir) {
        if (NativeMods.stockLibrary(context) == null) {
            return false;
        }
        return NativeMods.setCompatOptIn(context, playerDir);
    }

    /** Worlds/packs path shared by Open Folder and the Files document provider.
     * Runtime resources/accounts remain in the separate private bootstrap home. */
    static String playerFolder(Context context) {
        try {
            File marker = new File(context.getFilesDir(), ".volt-player-folder");
            if (marker.length() > 0 && marker.length() <= 8192) {
                String selected = new String(java.nio.file.Files.readAllBytes(marker.toPath()),
                        java.nio.charset.StandardCharsets.UTF_8);
                File folder = new File(selected);
                if (folder.isAbsolute() && folder.isDirectory()) return folder.getCanonicalPath();
            }
        } catch (java.io.IOException ignored) {
            // Old installations without a selected profile retain their normal fallback.
        }
        return sharedFolder(context);
    }

    static GameFolder playerDocuments(Context context) {
        String selected = playerFolder(context);
        // A profile can contain short-lived session files. Only player files may be
        // exported by the DocumentsProvider, even when the folder is in shared storage.
        GameFolder folder = selected != null
                ? new GameFolder(new File(selected), true)
                : new GameFolder(context.getFilesDir(), true);
        return folder.withSharedMusics(new File(context.getFilesDir(), "musics"));
    }

    /** The old Volt's (1.1.4) game folder, beside this build's: the same place as
     * catalog.rs legacy_root, whether shared storage is allowed or not. */
    static GameFolder legacyDocuments(Context context) {
        String shared = sharedFolder(context);
        String current = shared != null ? shared : context.getFilesDir().getAbsolutePath();
        File folder = new File(current + "Legacy");
        if (!folder.isDirectory() && !folder.mkdirs()) {
            folder = new File(context.getFilesDir(), "volt-legacy");
            folder.mkdirs();
        }
        return new GameFolder(folder, true)
                .withSharedMusics(new File(context.getFilesDir(), "musics"));
    }

    static String bootstrapFolder(Context context, String requested) {
        return requested != null && !requested.isEmpty()
                ? requested
                : context.getFilesDir().getAbsolutePath();
    }

    /** Returns true and removes the marker when Starling asked to return to its launcher UI. */
    static boolean consumeLauncherOpen(Context context) {
        File marker = new File(context.getFilesDir(), LAUNCHER_OPEN_MARKER);
        if (!marker.isFile()) return false;
        marker.delete();
        return true;
    }

    /** Ensures Starling's ha_launcher::start() enters Start::Game directly instead of its own
     * dashboard by clearing any stale launcher-open marker and creating launcher-play. */
    static void prepareDirectGameLaunch(Context context) {
        File filesDir = context.getFilesDir();
        if (!filesDir.isDirectory()) filesDir.mkdirs();
        new File(filesDir, LAUNCHER_OPEN_MARKER).delete();
        File play = new File(filesDir, LAUNCHER_PLAY_MARKER);
        if (!play.isFile()) {
            try {
                play.createNewFile();
            } catch (java.io.IOException ignored) {
                // android-launcher.json open_directly remains as fallback.
            }
        }
    }

    /** Builds a GameActivity intent anchored to the private bootstrap folder with direct-play
     * markers prepared so restarts, retries, and file-open entries bypass Starling's dashboard. */
    static Intent directGameIntent(Context context, String requested) {
        prepareDirectGameLaunch(context);
        Intent game = new Intent(context, GameActivity.class);
        game.putExtra(EXTRA_GAME_FOLDER, bootstrapFolder(context, requested));
        game.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        return game;
    }

    /** Routes Starling's in-game "Launcher" restart back to Volt Plus's HorizonActivity. */
    static boolean openHostLauncher(Context context) {
        try {
            Intent launcher = new Intent();
            launcher.setClassName(context.getPackageName(), HOST_LAUNCHER_ACTIVITY);
            launcher.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TOP);
            context.startActivity(launcher);
            return true;
        } catch (ActivityNotFoundException | SecurityException e) {
            return false;
        }
    }

    /** The private bootstrap folder for this launch; defaults to getFilesDir() instead of shared
     * storage so startup markers and resources remain anchored here while --game-dir and
     * .volt-player-folder direct player files to the selected profile. */
    private String gameFolder() {
        Intent intent = getIntent();
        return bootstrapFolder(this, intent != null ? intent.getStringExtra(EXTRA_GAME_FOLDER) : null);
    }

    public void openDiagnostics() {
        runOnUiThread(new Runnable() {
            @Override public void run() { startActivity(new Intent(StarlingActivity.this, DiagnosticsActivity.class)); }
        });
    }

    /** Only the explicitly exported diagnostic ZIP is shared; no app data directory grant. */
    public void shareDiagnostic(final String name) {
        if (!name.matches("starling-diagnostics-[0-9]+\\.zip")) return;
        runOnUiThread(new Runnable() {
            @Override public void run() {
                Uri uri = Uri.parse("content://" + getPackageName() + ".updates/diagnostics/" + name);
                Intent send = new Intent(Intent.ACTION_SEND).setType("application/zip");
                send.putExtra(Intent.EXTRA_STREAM, uri);
                send.setClipData(ClipData.newRawUri("diagnostic report", uri));
                send.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
                try { startActivity(Intent.createChooser(send, null)); }
                catch (ActivityNotFoundException e) { android.util.Log.w("starling", "No report sharing activity", e); }
            }
        });
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        prepareDirectGameLaunch(this);
        StartupRecovery.begin(this);
        loadGame();
        String playerDir = playerFolder(this);
        if (playerDir != null && !playerDir.isEmpty()) {
            GameFolder.migrateLegacyNames(new File(playerDir), stockRuntimeActive);
        }
        // Before super.onCreate starts the game's thread, which reads it first thing.
        onStorage(gameFolder());
        super.onCreate(savedInstanceState);
        if (stockRuntimeActive) {
            Toast.makeText(
                    this,
                    "Running base Rust v0.9.3 for active native mods. Disable them or tap Return to Volt UI in the launcher.",
                    Toast.LENGTH_LONG).show();
        } else {
            String skippedMixins = pendingMixinMods(this, playerFolder(this));
            if (!skippedMixins.isEmpty()) {
                Toast.makeText(
                        this,
                        "Skipped mixin mod(s) to keep Volt UI: " + skippedMixins
                                + ". Enable the base runtime in Mods or the launcher to run them.",
                        Toast.LENGTH_LONG).show();
            }
        }
        displayPreferences = new DisplayPreferences(this);
        gameRecording = new GameRecording(this);
        // Made here, on the UI thread: the game reads and writes it from its own.
        clipboard = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
        // As games do: watching, a controller or a benchmark can go minutes without a touch.
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        // A NativeActivity's window counts as drawn at once, so the system's starting window (the
        // app icon) went and the screen behind showed until the game's first frame: the window
        // is held back until the game says it has drawn, or ten seconds at most.
        final View decor = getWindow().getDecorView();
        decor.getViewTreeObserver().addOnPreDrawListener(new ViewTreeObserver.OnPreDrawListener() {
            @Override
            public boolean onPreDraw() {
                if (!drawn) {
                    return false;
                }
                decor.getViewTreeObserver().removeOnPreDrawListener(this);
                return true;
            }
        });
        decor.postDelayed(new Runnable() {
            @Override
            public void run() {
                showFirstFrame();
            }
        }, 10000);
        if (Build.VERSION.SDK_INT >= 28) {
            WindowManager.LayoutParams attributes = getWindow().getAttributes();
            attributes.layoutInDisplayCutoutMode =
                    WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
            getWindow().setAttributes(attributes);
        }
        if (Build.VERSION.SDK_INT >= 28) {
            getWindow().getDecorView().setOnApplyWindowInsetsListener(
                    new View.OnApplyWindowInsetsListener() {
                        @Override
                        public WindowInsets onApplyWindowInsets(View view, WindowInsets insets) {
                            view.post(() -> displayPreferences.layout());
                            if (Build.VERSION.SDK_INT >= 30) {
                                onImeHeight(insets.getInsets(WindowInsets.Type.ime()).bottom);
                                // The keyboard brings the navigation bar back, and it stayed
                                // after the keyboard went: home sat beside the chat's keys.
                                if (insets.isVisible(WindowInsets.Type.navigationBars())
                                        || insets.isVisible(WindowInsets.Type.statusBars())) {
                                    view.post(new Runnable() {
                                        @Override
                                        public void run() {
                                            hideSystemBars();
                                        }
                                    });
                                }
                            }
                            return view.onApplyWindowInsets(insets);
                        }
                    });
        }
        hideSystemBars();
    }

    /**
     * Tells the game where the camera cutout reaches into the window (in landscape, along the
     * short edge it sits on), so the touch controls and the chat keep clear of it (#166).
     */
    void reportCutout(int left, int top, int right, int bottom) {
        try {
            onSafeInsets(left, top, right, bottom);
        } catch (UnsatisfiedLinkError e) {
            // A build of the game from before the insets: it draws as it always did.
        }
    }

    public void setDisplayPreferences(int cutout, int orientations, int rotation, int width, int height) {
        runOnUiThread(() -> displayPreferences.set(cutout, orientations, rotation, width, height));
    }

    @Override
    protected void onResume() {
        super.onResume();
        displayPreferences.listen(true);
        displayPreferences.layout();
        VoltMusicPlayer.get().onAppResume();
    }

    @Override
    protected void onPause() {
        displayPreferences.listen(false);
        VoltMusicPlayer.get().onAppPause();
        super.onPause();
    }

    @Override
    public void onConfigurationChanged(android.content.res.Configuration configuration) {
        super.onConfigurationChanged(configuration);
        getWindow().getDecorView().post(() -> displayPreferences.layout());
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (hasFocus) {
            hideSystemBars();
        }
    }

    /**
     * Capture the mouse for the game's mouse look, or let it go (the game's MouseHandler.grabMouse
     * and releaseMouse): captured, its pointer hides and its moves come to the game as relative
     * motion, through NativeActivity's input queue like every other event.
     */
    public void capturePointer(final boolean capture) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                pointerWanted = capture;
                View decor = getWindow().getDecorView();
                if (capture) {
                    decor.requestPointerCapture();
                } else {
                    decor.releasePointerCapture();
                }
            }
        });
    }

    @Override
    public void onPointerCaptureChanged(boolean hasCapture) {
        super.onPointerCaptureChanged(hasCapture);
        // Lost while the game holds it (the window's focus went): the game lets go too.
        if (!hasCapture && pointerWanted) {
            pointerWanted = false;
            onPointerCaptureLost();
        }
    }

    /** A controller's maker (its USB vendor id), for the game's button pictures; 0 unknown. */
    public int padVendor(int deviceId) {
        InputDevice device = InputDevice.getDevice(deviceId);
        return device == null ? 0 : device.getVendorId();
    }

    /** A controller's name, for the game's log; null once it is gone. */
    public String padName(int deviceId) {
        InputDevice device = InputDevice.getDevice(deviceId);
        return device == null ? null : device.getName();
    }

    /**
     * Vibrate a controller for `millis` ms, its heavy motor at `strong` and its light one at
     * `weak` (0 to 255, 0 still): each of its motors from Android 12, before that its one
     * vibrator at the stronger. A pad without motors stays still.
     */
    @SuppressWarnings("deprecation")
    public void vibratePad(int deviceId, int millis, int strong, int weak) {
        InputDevice device = InputDevice.getDevice(deviceId);
        if (device == null || millis <= 0) {
            return;
        }
        if (Build.VERSION.SDK_INT >= 31) {
            VibratorManager motors = device.getVibratorManager();
            int[] ids = motors.getVibratorIds();
            CombinedVibration.ParallelCombination all = CombinedVibration.startParallel();
            boolean any = false;
            for (int i = 0; i < ids.length; i++) {
                // A pad's first motor is its heavy one (the evdev rumble's strong magnitude).
                int level = Math.min(i == 0 ? strong : weak, 255);
                if (level > 0) {
                    all.addVibrator(ids[i], VibrationEffect.createOneShot(millis, level));
                    any = true;
                }
            }
            if (any) {
                motors.vibrate(all.combine());
            }
            return;
        }
        Vibrator motor = device.getVibrator();
        int level = Math.min(Math.max(strong, weak), 255);
        if (motor.hasVibrator() && level > 0) {
            motor.vibrate(VibrationEffect.createOneShot(millis, level));
        }
    }

    /** The sensors, for the gyroscope the touch controls can aim with. */
    private SensorManager sensors;
    /** What the gyroscope turned since the game last took it: radians about the device's own x
     *  and y (those of its natural portrait). */
    private final float[] gyroTurned = new float[2];
    /** The last gyroscope event's time (ns), 0 before the first one since it started. */
    private long gyroLast;
    private final SensorEventListener gyroListener = new SensorEventListener() {
        @Override
        public void onSensorChanged(SensorEvent event) {
            long last = gyroLast;
            gyroLast = event.timestamp;
            float seconds = (event.timestamp - last) * 1e-9f;
            // The first event, or one after a gap: nothing to integrate over.
            if (last == 0 || seconds <= 0 || seconds > 0.1f) {
                return;
            }
            synchronized (gyroTurned) {
                gyroTurned[0] += event.values[0] * seconds;
                gyroTurned[1] += event.values[1] * seconds;
            }
        }

        @Override
        public void onAccuracyChanged(Sensor sensor, int accuracy) {
        }
    };

    /** Start or stop listening to the gyroscope; false when the phone has none. */
    public boolean gyroscope(boolean on) {
        if (sensors == null) {
            sensors = (SensorManager) getSystemService(Context.SENSOR_SERVICE);
        }
        Sensor gyro = sensors == null ? null : sensors.getDefaultSensor(Sensor.TYPE_GYROSCOPE);
        if (gyro == null) {
            return false;
        }
        if (on) {
            gyroLast = 0;
            // Every 5 ms (200 Hz, the most an app gets without asking for more): a frame at
            // 120 fps still has a turn to take.
            sensors.registerListener(gyroListener, gyro, 5000);
        } else {
            sensors.unregisterListener(gyroListener);
        }
        synchronized (gyroTurned) {
            gyroTurned[0] = 0;
            gyroTurned[1] = 0;
        }
        return true;
    }

    /** What the gyroscope turned since the last call (radians about the device's x and y) and
     *  the display's rotation (Surface.ROTATION_*); it counts again from there. */
    @SuppressWarnings("deprecation")
    public float[] takeGyro() {
        int rotation = getWindowManager().getDefaultDisplay().getRotation();
        synchronized (gyroTurned) {
            float[] taken = {gyroTurned[0], gyroTurned[1], rotation};
            gyroTurned[0] = 0;
            gyroTurned[1] = 0;
            return taken;
        }
    }

    /**
     * Buzz the phone itself for `millis` ms at its default strength: the touch controls'
     * feedback (a block broken, a stack split), as Bedrock's. A phone without a motor stays still;
     * 0 stops a buzz under way (vibration just turned off).
     */
    @SuppressWarnings("deprecation")
    public void vibrate(int millis) {
        Vibrator motor;
        if (Build.VERSION.SDK_INT >= 31) {
            VibratorManager motors =
                (VibratorManager) getSystemService(Context.VIBRATOR_MANAGER_SERVICE);
            motor = motors == null ? null : motors.getDefaultVibrator();
        } else {
            motor = (Vibrator) getSystemService(Context.VIBRATOR_SERVICE);
        }
        if (motor == null || !motor.hasVibrator()) {
            return;
        }
        if (millis <= 0) {
            motor.cancel();
        } else {
            motor.vibrate(VibrationEffect.createOneShot(millis, VibrationEffect.DEFAULT_AMPLITUDE));
        }
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode == GameRecording.REQUEST) {
            if (gameRecording != null) gameRecording.result(resultCode, data);
            return;
        }
        if (requestCode == PICK_FILE && resultCode == RESULT_OK && data != null
                && data.getData() != null) {
            // The game shows the copy arriving in its inbox, then the import.
            LauncherActivity.receive(this, data.getData(), null);
        } else if (requestCode == PICK_SUNRISE && resultCode == RESULT_OK && data != null
                && data.getData() != null) {
            SunriseImport.start(this, data.getData());
        } else if (requestCode == PICK_DOCUMENT) {
            nativeDocumentResult(requestCode, resultCode,
                    data == null || data.getData() == null ? null : data.getData().toString());
        } else if (requestCode == PICK_MUSIC) {
            final String playlist = pendingMusicPlaylist;
            pendingMusicPlaylist = null;
            if (resultCode == RESULT_OK && data != null) {
                importPickedMusic(data, playlist);
            }
        }
    }

    @Override
    public void onRequestPermissionsResult(int requestCode, String[] permissions, int[] grantResults) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults);
        if (requestCode == GameRecording.REQUEST_AUDIO && gameRecording != null) {
            gameRecording.onPermissionResult(grantResults);
        }
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        if (intent != null) setIntent(intent);
    }

    @Override
    protected void onStop() {
        if (!GameRecording.isPending()) {
            GameRecording.stopNow();
            GameRecordingService.finishNow();
            stopService(new Intent(this, GameRecordingService.class));
        }
        super.onStop();
    }

    @Override
    protected void onDestroy() {
        // The world was saved when the game left the screen (game/saving.rs, save_for_background).
        VoltMusicPlayer.get().stop();
        GameRecording.stopNow();
        GameRecordingService.finishNow();
        android.os.Process.killProcess(android.os.Process.myPid());
        super.onDestroy();
    }

    /** JNI entry points invoked by the in-game Volt overlay Record tab. */
    public String startRecording(int quality, int fps, boolean withControls) {
        return GameRecording.start(this, quality, fps, withControls, GameRecording.AUDIO_NONE);
    }

    public String startRecording(int quality, int fps, boolean withControls, int audioMode) {
        return GameRecording.start(this, quality, fps, withControls, audioMode);
    }

    /** JNI entry points invoked by the in-game Volt overlay Music's tab. */
    public void musicPlayQueue(
            String[] ids,
            String[] urls,
            String[] fallbacks,
            String[] titles,
            String[] artists,
            long[] durationsMs,
            int startIndex,
            String playlistName) {
        VoltMusicPlayer.get().setCacheDir(getCacheDir());
        VoltMusicPlayer.get().playQueue(
                ids, urls, fallbacks, titles, artists, durationsMs, startIndex, playlistName);
    }
    public void musicTogglePause() { VoltMusicPlayer.get().togglePause(); }
    public void musicNext() { VoltMusicPlayer.get().next(); }
    public void musicPrev() { VoltMusicPlayer.get().prev(); }
    public void musicSeekBy(long deltaMs) { VoltMusicPlayer.get().seekByMs(deltaMs); }
    public void musicSeekTo(long posMs) { VoltMusicPlayer.get().seekToMs(posMs); }
    public void musicSetVolume(float vol) { VoltMusicPlayer.get().setVolume(vol); }
    public void musicSetMuted(boolean muted) { VoltMusicPlayer.get().setMuted(muted); }
    public void musicStop() { VoltMusicPlayer.get().stop(); }
    public String musicSnapshot() { return VoltMusicPlayer.get().snapshot(); }

    public String stopRecording() {
        return GameRecording.stop();
    }

    public String recordingStatus() {
        return GameRecording.status();
    }

    public String recordingPrefs() {
        return GameRecording.prefs();
    }

    public android.view.Surface recordingSurface() {
        return GameRecording.surface();
    }

    /** Put the on-screen keyboard away, however it was shown. */
    public void hideKeyboard() {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                InputMethodManager keyboard =
                        (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
                if (keyboard != null) {
                    keyboard.hideSoftInputFromWindow(getWindow().getDecorView().getWindowToken(), 0);
                }
            }
        });
    }

    /** The editor behind the keyboard (TextMirror), made the first time the game asks for it. */
    private TextMirror mirror;

    /**
     * The game's text field in the keyboard's editor, which takes the focus and shows the keyboard
     * (game/touch/text_mirror.rs; TextMirror.update says what the numbers are).
     */
    public void showTextMirror(final String text, final int cursor, final int anchor,
            final int maxLength, final int flags, final int generation) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (mirror == null) {
                    mirror = new TextMirror(StarlingActivity.this);
                    addContentView(mirror, new android.view.ViewGroup.LayoutParams(1, 1));
                }
                mirror.show(text, cursor, anchor, maxLength, flags, generation);
            }
        });
    }

    /** The game changed its field itself (Tab, the history, a line sent): the editor follows. */
    public void updateTextMirror(final String text, final int cursor, final int anchor,
            final int maxLength, final int flags, final int generation) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (mirror != null) {
                    mirror.update(text, cursor, anchor, maxLength, flags, generation);
                }
            }
        });
    }

    /** The keyboard and its editor put away. */
    public void hideTextMirror() {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (mirror != null) {
                    mirror.hide();
                    android.view.View game = getWindow().getDecorView();
                    game.setFocusableInTouchMode(true);
                    game.requestFocus();
                }
            }
        });
    }

    /** The game drew its first frame: let the window show. */
    public void firstFrame() {
        StartupRecovery.shown(this);
        showFirstFrame();
    }

    private void showFirstFrame() {
        NativeMods.started(this);
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                drawn = true;
                getWindow().getDecorView().invalidate();
                askModPermissions();
            }
        });
    }

    /** Android's permission for each of build.json's (native_mod_permissions.py), and its words. */
    private static final String[][] MOD_PERMISSION_NAMES = {
        {"microphone", Manifest.permission.RECORD_AUDIO, "the microphone"},
    };

    /** Asked once a run, on the first frame (firstFrame may come twice). */
    private boolean modPermissionsAsked;

    /**
     * The permissions the running build's mods need and do not hold (NativeMods.permissions),
     * asked once the game shows, saying which mod wants what: Continue hands them to Android's own
     * question; Not now leaves them, and this build does not ask again. The mods themselves are as
     * their makers wrote them: a mod that opens the microphone without the permission only gets
     * silence.
     */
    private void askModPermissions() {
        if (modPermissionsAsked || modBuild == null || NativeMods.permissionsDeclined(modBuild)) {
            return;
        }
        modPermissionsAsked = true;
        Map<String, List<String>> wanted = NativeMods.permissions(modBuild);
        final List<String> missing = new ArrayList<>();
        StringBuilder said = new StringBuilder();
        for (String[] known : MOD_PERMISSION_NAMES) {
            List<String> mods = wanted.get(known[0]);
            if (mods == null || checkSelfPermission(known[1]) == PackageManager.PERMISSION_GRANTED) {
                continue;
            }
            missing.add(known[1]);
            if (said.length() > 0) {
                said.append('\n');
            }
            said.append(modNames(mods)).append(mods.size() == 1 ? " wants " : " want ")
                    .append(known[2]).append('.');
        }
        if (missing.isEmpty()) {
            return;
        }
        new AlertDialog.Builder(this, android.R.style.Theme_DeviceDefault_Dialog_Alert)
                .setTitle("A native mod needs a permission")
                .setMessage(said + "\n\nAndroid asks you next. You can change it later in the "
                        + "app's settings.")
                .setPositiveButton("Continue", new DialogInterface.OnClickListener() {
                    @Override
                    public void onClick(DialogInterface dialog, int which) {
                        requestPermissions(missing.toArray(new String[0]), MOD_PERMISSIONS);
                    }
                })
                .setNegativeButton("Not now", new DialogInterface.OnClickListener() {
                    @Override
                    public void onClick(DialogInterface dialog, int which) {
                        NativeMods.declinePermissions(modBuild);
                    }
                })
                .show();
    }

    /**
     * The player's own build server for native mods (game/native_builds.rs): only ever typed here,
     * so no link or file can choose it. The game it sends back runs inside this app, so the warning
     * says that plainly.
     */
    public void askBuildServer(final String current) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                showBuildServerDialog(current);
            }
        });
    }

    private void showBuildServerDialog(String current) {
        final EditText address = new EditText(this);
        address.setSingleLine(true);
        address.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        address.setHint("https://example.com");
        address.setText(current);
        float dp = getResources().getDisplayMetrics().density;
        // The game's own look, not the system's white box; the keyboard leaves the warning in view.
        GradientDrawable box = new GradientDrawable();
        box.setColor(0xFF1E2127);
        box.setCornerRadius(8 * dp);
        box.setStroke(Math.round(dp), 0xFF8B7CF6);
        address.setBackground(box);
        address.setTextColor(0xFFFFFFFF);
        address.setHintTextColor(0xFF8A8F98);
        address.setPadding(Math.round(12 * dp), Math.round(10 * dp), Math.round(12 * dp),
                Math.round(10 * dp));
        address.setImeOptions(EditorInfo.IME_FLAG_NO_EXTRACT_UI | EditorInfo.IME_ACTION_DONE);
        FrameLayout frame = new FrameLayout(this);
        int side = Math.round(20 * dp);
        frame.setPadding(side, 0, side, 0);
        frame.addView(address);

        String warning = "WE TAKE NO RESPONSIBILITY FOR OTHER BUILD SERVERS";
        SpannableStringBuilder message = new SpannableStringBuilder(warning);
        message.setSpan(new ForegroundColorSpan(0xFFFF5252), 0, warning.length(),
                Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
        message.setSpan(new RelativeSizeSpan(1.3f), 0, warning.length(),
                Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
        message.setSpan(new StyleSpan(Typeface.BOLD), 0, warning.length(),
                Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
        message.append("\n\nThe game another server sends back runs inside Rust with full "
                + "access, including your worlds and your signed-in account. Only use a server you "
                + "run yourself or fully trust. Your native mods are the only files sent to it.");

        new AlertDialog.Builder(this, android.R.style.Theme_DeviceDefault_Dialog_Alert)
                .setTitle("Build server")
                .setMessage(message)
                .setView(frame)
                .setPositiveButton("Use this server", new DialogInterface.OnClickListener() {
                    @Override
                    public void onClick(DialogInterface dialog, int which) {
                        String typed = address.getText().toString();
                        if (NativeMods.isBuildServer(typed)) {
                            NativeMods.chooseBuildServer(StarlingActivity.this, typed);
                        } else {
                            Toast.makeText(StarlingActivity.this,
                                    "That is not an https:// address. Nothing changed.",
                                    Toast.LENGTH_LONG).show();
                        }
                    }
                })
                .setNeutralButton("Use Volt's", new DialogInterface.OnClickListener() {
                    @Override
                    public void onClick(DialogInterface dialog, int which) {
                        NativeMods.chooseBuildServer(StarlingActivity.this, null);
                    }
                })
                .setNegativeButton("Cancel", null)
                .show();
    }

    /** Mod ids as the player reads them: "voicechat" is Voicechat, two are "A and B". */
    private static String modNames(List<String> ids) {
        StringBuilder names = new StringBuilder();
        for (int i = 0; i < ids.size(); i++) {
            String id = ids.get(i);
            if (i > 0) {
                names.append(i == ids.size() - 1 ? " and " : ", ");
            }
            names.append(id.isEmpty() ? id : Character.toUpperCase(id.charAt(0)) + id.substring(1));
        }
        return names.toString();
    }

    /** Whether the player allowed the Starling folder (they may have just come back from it). */
    public boolean fileAccessAllowed() {
        return sharedFolder(this) != null;
    }

    /**
     * Android's setting that allows the Starling folder, in a task of its own: home and Starling's
     * icon bring the player back to the game, not to the setting.
     */
    public void openFileAccessSettings() {
        if (Build.VERSION.SDK_INT < 30) {
            runOnUiThread(new Runnable() {
                @Override
                public void run() {
                    requestPermissions(
                            new String[] {Manifest.permission.WRITE_EXTERNAL_STORAGE}, 2);
                }
            });
            return;
        }
        Intent[] settings = {
            new Intent(android.provider.Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION,
                    Uri.parse("package:" + getPackageName())),
            new Intent(android.provider.Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION),
        };
        for (Intent intent : settings) {
            intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            try {
                startActivity(intent);
                return;
            } catch (ActivityNotFoundException e) {
                // The general list, then.
            }
        }
    }

    /**
     * Start the game again in a new process (the game folder is chosen at start): LauncherActivity,
     * in a process of its own, waits for this one to end.
     */
    public void restart() {
        restart(null);
    }

    /**
     * As {@link #restart()}, with what the restart screen says meanwhile (the reason, in the
     * player's language: the world's mods, the launcher, the files moving); null for the default.
     */
    public void restart(String message) {
        GameRecording.stopNow();
        // Clear one-shot quick-play launch arguments so a restart lands cleanly on the title screen.
        String gf = gameFolder();
        for (File dir : new File[] { getFilesDir(), gf != null ? new File(gf) : null }) {
            if (dir == null) {
                continue;
            }
            try {
                File argsFile = new File(dir, "sunrise-args.txt");
                if (argsFile.isFile()) {
                    java.util.List<String> lines = java.nio.file.Files.readAllLines(
                            argsFile.toPath(), java.nio.charset.StandardCharsets.UTF_8);
                    java.util.List<String> kept = new java.util.ArrayList<>();
                    boolean skipNext = false;
                    for (String line : lines) {
                        if (skipNext) {
                            skipNext = false;
                            continue;
                        }
                        if ("--quickPlaySingleplayer".equals(line.trim())) {
                            skipNext = true;
                            continue;
                        }
                        kept.add(line);
                    }
                    java.nio.file.Files.write(
                            argsFile.toPath(), kept, java.nio.charset.StandardCharsets.UTF_8);
                }
            } catch (java.io.IOException ignored) {
            }
        }
        Intent again = new Intent(this, LauncherActivity.class);
        again.putExtra(LauncherActivity.AFTER, android.os.Process.myPid());
        again.putExtra(EXTRA_GAME_FOLDER, gameFolder());
        if (message != null && !message.isEmpty()) {
            again.putExtra(LauncherActivity.MESSAGE, message);
        }
        again.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        startActivity(again);
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                finish();
                // Straight to the launcher's restart screen, no window animation between.
                overridePendingTransition(0, 0);
            }
        });
    }

    /**
     * The launcher's file picker (Horizon Android's): the document chosen goes to the launcher,
     * which reads it through the content resolver and puts it where it belongs.
     */
    public void pickDocument() {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
                intent.addCategory(Intent.CATEGORY_OPENABLE);
                intent.setType("*/*");
                try {
                    startActivityForResult(intent, PICK_DOCUMENT);
                } catch (ActivityNotFoundException e) {
                    nativeDocumentResult(PICK_DOCUMENT, RESULT_CANCELED, null);
                }
            }
        });
    }

    /** Opens Android's file picker (multi-select) to add local songs into the shared musics
     * folder and optionally attach them to {@code playlistName}. */
    public boolean pickMusicFiles(final String playlistName) {
        pendingMusicPlaylist = (playlistName != null && !playlistName.trim().isEmpty())
                ? playlistName.trim()
                : null;
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
                intent.addCategory(Intent.CATEGORY_OPENABLE);
                intent.setType("*/*");
                intent.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
                intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
                try {
                    startActivityForResult(intent, PICK_MUSIC);
                } catch (ActivityNotFoundException e) {
                    pendingMusicPlaylist = null;
                }
            }
        });
        return true;
    }

    private static String sanitizeAudioFilename(String raw) {
        String base = (raw == null || raw.trim().isEmpty()) ? "song.mp3" : raw.trim();
        int slash = Math.max(base.lastIndexOf('/'), base.lastIndexOf('\\'));
        if (slash >= 0) {
            base = base.substring(slash + 1);
        }
        StringBuilder sb = new StringBuilder(base.length());
        for (int i = 0; i < base.length(); i++) {
            char c = base.charAt(i);
            if (c < 0x20 || c == ':' || c == '*' || c == '?' || c == '"'
                    || c == '<' || c == '>' || c == '|' || c == '/' || c == '\\') {
                sb.append('_');
            } else {
                sb.append(c);
            }
        }
        String cleaned = sb.toString().replace("..", "_").trim();
        while (cleaned.startsWith(".")) {
            cleaned = cleaned.substring(1).trim();
        }
        if (cleaned.isEmpty()) {
            cleaned = "song.mp3";
        }
        return cleaned;
    }

    private static boolean isSupportedAudioName(String name) {
        int dot = name.lastIndexOf('.');
        if (dot < 0) return false;
        String ext = name.substring(dot + 1).toLowerCase(java.util.Locale.ROOT);
        switch (ext) {
            case "mp3":
            case "wav":
            case "ogg":
            case "opus":
            case "flac":
            case "aac":
            case "m4a":
            case "aiff":
                return true;
            default:
                return false;
        }
    }

    private void importPickedMusic(Intent data, final String playlistName) {
        final java.util.List<android.net.Uri> uris = new java.util.ArrayList<>();
        android.content.ClipData clip = data.getClipData();
        if (clip != null && clip.getItemCount() > 0) {
            for (int i = 0; i < clip.getItemCount(); i++) {
                android.net.Uri u = clip.getItemAt(i) != null ? clip.getItemAt(i).getUri() : null;
                if (u != null) uris.add(u);
            }
        } else if (data.getData() != null) {
            uris.add(data.getData());
        }
        if (uris.isEmpty()) return;
        final Context appCtx = getApplicationContext();
        Thread t = new Thread(new Runnable() {
            @Override
            public void run() {
                File musicsDir = new File(appCtx.getFilesDir(), "musics");
                musicsDir.mkdirs();
                new File(musicsDir, "downloaded").mkdirs();
                StringBuilder pendingLines = new StringBuilder();
                int imported = 0;
                int skipped = 0;
                final long maxBytes = 256L * 1024L * 1024L;
                byte[] buf = new byte[65536];
                for (android.net.Uri uri : uris) {
                    String display = null;
                    try (android.database.Cursor c = appCtx.getContentResolver().query(
                            uri,
                            new String[] {android.provider.OpenableColumns.DISPLAY_NAME},
                            null, null, null)) {
                        if (c != null && c.moveToFirst() && !c.isNull(0)) {
                            display = c.getString(0);
                        }
                    } catch (Throwable ignored) {
                    }
                    String name = sanitizeAudioFilename(display != null ? display : "song.mp3");
                    if (!isSupportedAudioName(name)) {
                        String mime = null;
                        try {
                            mime = appCtx.getContentResolver().getType(uri);
                        } catch (Throwable ignored) {
                        }
                        if (mime != null && mime.toLowerCase(java.util.Locale.ROOT).startsWith("audio/")
                                && name.indexOf('.') < 0) {
                            String ext = android.webkit.MimeTypeMap.getSingleton()
                                    .getExtensionFromMimeType(mime.toLowerCase(java.util.Locale.ROOT));
                            name = name + "." + (ext != null && !ext.isEmpty() ? ext : "mp3");
                        }
                    }
                    if (!isSupportedAudioName(name)) {
                        skipped++;
                        continue;
                    }
                    File part = new File(musicsDir, ".import-" + System.nanoTime() + ".part");
                    try (java.io.InputStream in = appCtx.getContentResolver().openInputStream(uri);
                         java.io.OutputStream out = new java.io.FileOutputStream(part)) {
                        if (in == null) {
                            skipped++;
                            part.delete();
                            continue;
                        }
                        long total = 0;
                        int n;
                        boolean tooBig = false;
                        while ((n = in.read(buf)) >= 0) {
                            total += n;
                            if (total > maxBytes) {
                                tooBig = true;
                                break;
                            }
                            out.write(buf, 0, n);
                        }
                        out.flush();
                        if (tooBig || total == 0) {
                            skipped++;
                            part.delete();
                            continue;
                        }
                    } catch (Throwable ignored) {
                        skipped++;
                        part.delete();
                        continue;
                    }
                    int dot = name.lastIndexOf('.');
                    String stem = dot > 0 ? name.substring(0, dot) : name;
                    String ext = dot > 0 ? name.substring(dot) : "";
                    File dest = null;
                    for (int i = 0; i < 1000; i++) {
                        File cand = new File(musicsDir, i == 0 ? name : stem + " (" + i + ")" + ext);
                        if (!cand.exists()) {
                            dest = cand;
                            break;
                        }
                    }
                    if (dest == null || !part.renameTo(dest)) {
                        part.delete();
                        skipped++;
                        continue;
                    }
                    imported++;
                    if (playlistName != null) {
                        String cleanPl = playlistName.replace('\t', ' ').replace('\n', ' ').replace('\r', ' ');
                        pendingLines.append(cleanPl).append('\t').append(dest.getAbsolutePath()).append('\n');
                    }
                }
                if (imported > 0) {
                    try {
                        File musicMeta = new File(appCtx.getFilesDir(), "music");
                        musicMeta.mkdirs();
                        File pendingFile = new File(musicMeta, ".pending-playlist-adds");
                        java.nio.file.Files.write(
                                pendingFile.toPath(),
                                pendingLines.toString().getBytes(java.nio.charset.StandardCharsets.UTF_8),
                                java.nio.file.StandardOpenOption.CREATE,
                                java.nio.file.StandardOpenOption.APPEND);
                    } catch (Throwable ignored) {
                    }
                }
                final int ok = imported;
                final int bad = skipped;
                runOnUiThread(new Runnable() {
                    @Override
                    public void run() {
                        String msg;
                        if (ok > 0 && playlistName != null) {
                            msg = "Added " + ok + " song(s) to \"" + playlistName + "\"";
                        } else if (ok > 0) {
                            msg = "Added " + ok + " song(s) to Exported Music's";
                        } else if (bad > 0) {
                            msg = "Choose audio files (.mp3, .ogg, .m4a, .wav, .flac)";
                        } else {
                            return;
                        }
                        android.widget.Toast.makeText(appCtx, msg, android.widget.Toast.LENGTH_SHORT).show();
                    }
                });
            }
        }, "volt-music-import");
        t.setDaemon(true);
        t.start();
    }

    /** The system's file picker; the file chosen goes to the game's import inbox. */
    public boolean pickFile() {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
                intent.addCategory(Intent.CATEGORY_OPENABLE);
                intent.setType("*/*");
                try {
                    startActivityForResult(intent, PICK_FILE);
                } catch (ActivityNotFoundException e) {
                    // No picker: nothing to show.
                }
            }
        });
        return true;
    }

    /** Whether Horizon Android is on the phone, so its worlds can come over (the setup asks). */
    public boolean sunriseAndroidInstalled() {
        return SunriseImport.installed(this);
    }

    /**
     * The system's folder picker on Horizon Android's folder; its worlds and packs go to the
     * game's import inbox (SunriseImport). False when it is not installed or nothing can pick.
     */
    public boolean importFromSunriseAndroid() {
        if (!SunriseImport.installed(this)) {
            return false;
        }
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                try {
                    startActivityForResult(SunriseImport.picker(), PICK_SUNRISE);
                } catch (ActivityNotFoundException e) {
                    // No folder picker: nothing to show.
                }
            }
        });
        return true;
    }

    /**
     * The system's file manager on a folder; false where none can show it. A folder of the game's
     * opens through this app's own provider (GameFolderProvider), which shows it in shared storage
     * and in the app's own files alike, as Horizon Android did. Another one of shared storage opens
     * through the storage's provider. When nothing opens, the player is told where to look.
     */
    public boolean openFolder(String path) {
        File target = new File(path);
        String id = playerDocuments(this).idOf(target);
        if (id != null
                && viewFolder(DocumentsContract.buildDocumentUri(getPackageName() + ".documents", id))) {
            return true;
        }
        String root = Environment.getExternalStorageDirectory().getPath();
        boolean shared = path.startsWith(root + "/");
        if (shared) {
            String relative = path.substring(root.length() + 1);
            Uri folder = DocumentsContract.buildDocumentUri(
                    "com.android.externalstorage.documents", "primary:" + relative);
            if (viewFolder(folder)) {
                return true;
            }
        }
        // A folder the Files app can't show at all (the app's own native mods) is the game's to
        // explain: it offers the Starling folder.
        if (id != null || shared) {
            runOnUiThread(new Runnable() {
                @Override
                public void run() {
                    Toast.makeText(StarlingActivity.this, R.string.open_folder_failed,
                            Toast.LENGTH_LONG).show();
                }
            });
        }
        return false;
    }

    /**
     * A folder document in the system's Files app, which shows any provider's, else in any file
     * manager that takes one. Some phones' own file managers take the intent and show nothing for
     * another app's documents, so the system's goes first.
     */
    private boolean viewFolder(Uri folder) {
        String[] packages = {"com.google.android.documentsui", "com.android.documentsui", null};
        for (String app : packages) {
            Intent intent = new Intent(Intent.ACTION_VIEW);
            intent.setDataAndType(folder, DocumentsContract.Document.MIME_TYPE_DIR);
            intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_GRANT_READ_URI_PERMISSION);
            if (app != null) {
                intent.setPackage(app);
            }
            try {
                startActivity(intent);
                return true;
            } catch (ActivityNotFoundException | SecurityException e) {
                android.util.Log.i("starling", "No folder view in " + app + ": " + e);
            }
        }
        return false;
    }

    /**
     * Keeps the process in the foreground (WorkService) while the game waits for `reason`
     * (the sign-in in the browser, a download), with `line` in its notification; `on` false lets
     * that reason go.
     */
    public void keepWorking(String reason, String line, boolean on) {
        WorkService.hold(this, reason, line, on);
    }

    /** The system's browser on an https:// page (the Microsoft sign-in); false where none can. */
    public boolean openLink(String url) {
        if (!url.startsWith("https://")) {
            return false;
        }
        Intent intent = new Intent(Intent.ACTION_VIEW, Uri.parse(url));
        intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        try {
            startActivity(intent);
            return true;
        } catch (ActivityNotFoundException | SecurityException e) {
            return false;
        }
    }

    /** The active network's DNS servers, for the SRV records that name most big servers
     * (Android has no resolv.conf to read them from); empty when there is no network. */
    public String[] dnsServers() {
        ConnectivityManager connectivity =
                (ConnectivityManager) getSystemService(Context.CONNECTIVITY_SERVICE);
        Network network = connectivity == null ? null : connectivity.getActiveNetwork();
        LinkProperties link = network == null ? null : connectivity.getLinkProperties(network);
        if (link == null) {
            return new String[0];
        }
        List<InetAddress> servers = link.getDnsServers();
        String[] out = new String[servers.size()];
        for (int i = 0; i < out.length; i++) {
            out[i] = servers.get(i).getHostAddress();
        }
        return out;
    }

    /** The clipboard's text, or null when it holds none. */
    public String clipboardText() {
        ClipData clip = clipboard == null ? null : clipboard.getPrimaryClip();
        if (clip == null || clip.getItemCount() == 0) {
            return null;
        }
        CharSequence text = clip.getItemAt(0).coerceToText(this);
        return text == null ? null : text.toString();
    }

    public boolean setClipboardText(String text) {
        if (clipboard == null) {
            return false;
        }
        clipboard.setPrimaryClip(ClipData.newPlainText("Rust", text));
        return true;
    }

    /** The display's fastest refresh rate (Hz), which a game without a frame cap asks for: left
     * to itself, a phone's own policy may hold a game at 60 Hz on a 120 or 144 Hz screen. 0 where
     * Android does not say. */
    @SuppressWarnings("deprecation")
    public float maxRefreshRate() {
        android.view.Display display = Build.VERSION.SDK_INT >= 30
                ? getDisplay()
                : getWindowManager().getDefaultDisplay();
        float best = 0;
        if (display != null) {
            for (android.view.Display.Mode mode : display.getSupportedModes()) {
                best = Math.max(best, mode.getRefreshRate());
            }
        }
        return best;
    }

    /**
     * The display mode of the screen's size whose refresh rate is the slowest at or above `hz`
     * (the fastest when `hz` is 0 or none reaches it), asked of the window. ANativeWindow's frame
     * rate vote alone left a OnePlus (#1346) at 60 Hz with the game drawing 200 frames a second;
     * the window's preferred mode is what such phones follow.
     */
    @SuppressWarnings("deprecation")
    public void preferRefreshRate(final float hz) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                android.view.Display display = Build.VERSION.SDK_INT >= 30
                        ? getDisplay()
                        : getWindowManager().getDefaultDisplay();
                if (display == null || getWindow() == null) {
                    return;
                }
                android.view.Display.Mode current = display.getMode();
                android.view.Display.Mode fastest = null;
                android.view.Display.Mode fitting = null;
                for (android.view.Display.Mode mode : display.getSupportedModes()) {
                    if (mode.getPhysicalWidth() != current.getPhysicalWidth()
                            || mode.getPhysicalHeight() != current.getPhysicalHeight()) {
                        continue;
                    }
                    float rate = mode.getRefreshRate();
                    if (fastest == null || rate > fastest.getRefreshRate()) {
                        fastest = mode;
                    }
                    if (hz > 0 && rate >= hz - 0.5f
                            && (fitting == null || rate < fitting.getRefreshRate())) {
                        fitting = mode;
                    }
                }
                android.view.Display.Mode chosen = fitting != null ? fitting : fastest;
                if (chosen == null) {
                    return;
                }
                android.view.WindowManager.LayoutParams params = getWindow().getAttributes();
                if (params.preferredDisplayModeId != chosen.getModeId()) {
                    params.preferredDisplayModeId = chosen.getModeId();
                    getWindow().setAttributes(params);
                }
            }
        });
    }

    /** This APK's version (versionName), which the update prompt compares with the latest
     * release's; null where Android does not say. */
    public String versionName() {
        try {
            return getPackageManager().getPackageInfo(getPackageName(), 0).versionName;
        } catch (PackageManager.NameNotFoundException e) {
            return null;
        }
    }

    /** Whether this is a release (signed with the release key, not debuggable): only a release
     * can install the next one over itself. */
    public boolean releaseBuild() {
        return (getApplicationInfo().flags & android.content.pm.ApplicationInfo.FLAG_DEBUGGABLE)
                == 0;
    }

    /**
     * Android's package installer on an update the game downloaded to files/updates/: it asks the
     * player to allow installing from Starling the first time, then to update; once installed it
     * offers to open the game again. False where no installer takes it.
     */
    public boolean installUpdate(String name) {
        Intent intent = new Intent(Intent.ACTION_VIEW);
        intent.setDataAndType(UpdateProvider.uri(getPackageName(), name), UpdateProvider.TYPE);
        intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_ACTIVITY_NEW_TASK);
        try {
            startActivity(intent);
            return true;
        } catch (ActivityNotFoundException | SecurityException e) {
            return false;
        }
    }

    /** The Android Keystore key the account's tokens are sealed with; it never leaves the
     * Keystore. */
    private static final String SECRET_KEY = "starling-account";

    private static SecretKey secretKey() throws Exception {
        KeyStore store = KeyStore.getInstance("AndroidKeyStore");
        store.load(null);
        Key key = store.getKey(SECRET_KEY, null);
        if (key instanceof SecretKey) {
            return (SecretKey) key;
        }
        KeyGenerator generator =
                KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore");
        generator.init(new KeyGenParameterSpec.Builder(SECRET_KEY,
                KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build());
        return generator.generateKey();
    }

    /** `data` sealed with the Keystore key (AES-GCM): the IV's length, the IV, then the
     * ciphertext and its tag. Null when the Keystore refused. */
    public byte[] sealSecret(byte[] data) {
        try {
            Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
            cipher.init(Cipher.ENCRYPT_MODE, secretKey());
            byte[] iv = cipher.getIV();
            byte[] sealed = cipher.doFinal(data);
            byte[] out = new byte[1 + iv.length + sealed.length];
            out[0] = (byte) iv.length;
            System.arraycopy(iv, 0, out, 1, iv.length);
            System.arraycopy(sealed, 0, out, 1 + iv.length, sealed.length);
            return out;
        } catch (Exception e) {
            return null;
        }
    }

    /** What sealSecret sealed, or null when it was not sealed here (or was changed). */
    public byte[] openSecret(byte[] sealed) {
        try {
            int ivLength = sealed[0] & 0xFF;
            Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
            cipher.init(Cipher.DECRYPT_MODE, secretKey(),
                    new GCMParameterSpec(128, sealed, 1, ivLength));
            return cipher.doFinal(sealed, 1 + ivLength, sealed.length - 1 - ivLength);
        } catch (Exception e) {
            return null;
        }
    }

    @SuppressWarnings("deprecation")
    private void hideSystemBars() {
        if (Build.VERSION.SDK_INT >= 30) {
            WindowInsetsController controller = getWindow().getInsetsController();
            if (controller != null) {
                controller.hide(WindowInsets.Type.systemBars());
                controller.setSystemBarsBehavior(
                        WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
            }
        } else {
            getWindow().getDecorView().setSystemUiVisibility(
                    View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                            | View.SYSTEM_UI_FLAG_FULLSCREEN
                            | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                            | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                            | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                            | View.SYSTEM_UI_FLAG_LAYOUT_STABLE);
        }
    }
}
