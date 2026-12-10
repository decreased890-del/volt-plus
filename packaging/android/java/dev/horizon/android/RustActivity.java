package dev.horizon.android;

import android.app.Activity;
import android.app.AlertDialog;
import android.app.NativeActivity;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.Service;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.DialogInterface;
import android.content.Intent;
import android.content.pm.ActivityInfo;
import android.content.pm.PackageManager;
import android.content.pm.ServiceInfo;
import android.content.res.Configuration;
import android.database.Cursor;
import android.graphics.Color;
import android.graphics.Point;
import android.graphics.Rect;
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
import android.os.IBinder;
import android.os.VibrationEffect;
import android.os.Vibrator;
import android.os.VibratorManager;
import android.provider.DocumentsContract;
import android.provider.OpenableColumns;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.system.ErrnoException;
import android.system.Os;
import android.text.Editable;
import android.text.InputFilter;
import android.text.InputType;
import android.text.Selection;
import android.text.SpannableStringBuilder;
import android.text.Spanned;
import android.text.TextWatcher;
import android.text.style.ForegroundColorSpan;
import android.text.style.RelativeSizeSpan;
import android.text.style.StyleSpan;
import android.view.DisplayCutout;
import android.view.Gravity;
import android.view.InputDevice;
import android.view.KeyEvent;
import android.view.OrientationEventListener;
import android.view.View;
import android.view.ViewGroup;
import android.view.ViewTreeObserver;
import android.view.Window;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;
import android.view.WindowMetrics;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputConnectionWrapper;
import android.view.inputmethod.InputMethodManager;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.TextView;
import android.widget.Toast;
import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.InetAddress;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.security.Key;
import java.security.KeyStore;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.regex.Pattern;
import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

/**
 * NativeActivity host for the bundled prebuilt `rust` game engine (`libsunrise_android.so`),
 * bridged via `librust_bridge.so` in an isolated `:rust` child process so Volt Plus (`HorizonActivity`)
 * can launch directly into gameplay and cleanly reclaim focus when the game exits.
 */
public final class RustActivity extends NativeActivity {
    public static final String EXTRA_STORAGE_FOLDER = "dev.horizon.android.RUST_STORAGE_FOLDER";
    private static final String EXTRA_RESTART_PID = "dev.horizon.android.RUST_RESTART_PID";
    private static final String EXTRA_RESTART_MESSAGE = "dev.horizon.android.RUST_RESTART_MESSAGE";

    private static final int PICK_FILE = 1;
    private static final int PICK_DOCUMENT = 4101;
    private static final String SECRET_KEY = "volt-rust-account";

    private static native void onStorage(String folder);
    private static native void onImeHeight(int pixels);
    private static native void onSafeInsets(int left, int top, int right, int bottom);
    private static native void onPointerCaptureLost();
    private native void nativeDocumentResult(int request, int result, String uri);
    static native String makeReport(String privateFolder, String gameFolder, boolean export)
            throws java.io.IOException;

    private DisplayPreferences displayPreferences;
    private ClipboardManager clipboard;
    private TextMirror mirror;
    private SensorManager sensors;
    private final float[] gyroTurned = new float[2];
    private long gyroLast;
    private boolean pointerWanted;
    private volatile boolean drawn;
    private boolean loaded;

    private final SensorEventListener gyroListener = new SensorEventListener() {
        @Override
        public void onSensorChanged(SensorEvent event) {
            long last = gyroLast;
            gyroLast = event.timestamp;
            float seconds = (event.timestamp - last) * 1e-9f;
            if (last == 0 || seconds <= 0 || seconds > 0.1f) {
                return;
            }
            synchronized (gyroTurned) {
                gyroTurned[0] += event.values[0] * seconds;
                gyroTurned[1] += event.values[1] * seconds;
            }
        }

        @Override
        public void onAccuracyChanged(Sensor sensor, int accuracy) {}
    };

    private void loadEngine() {
        if (loaded) {
            return;
        }
        loaded = true;
        try {
            Os.setenv("RUST_MIN_STACK",
                    android.os.Process.is64Bit() ? "16777216" : "8388608", false);
        } catch (ErrnoException ignored) {
        }
        try {
            String stamp = Long.toString(
                    getPackageManager().getPackageInfo(getPackageName(), 0).lastUpdateTime);
            Os.setenv("STARLING_APK", stamp, true);
        } catch (Exception ignored) {
        }
        System.loadLibrary("sunrise_android");
        System.loadLibrary("rust_bridge");
    }

    private String resolveStorageFolder() {
        Intent intent = getIntent();
        if (intent != null) {
            String explicit = intent.getStringExtra(EXTRA_STORAGE_FOLDER);
            if (explicit != null && !explicit.trim().isEmpty()) {
                return explicit.trim();
            }
        }
        return getFilesDir().getPath();
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        loadEngine();
        onStorage(resolveStorageFolder());
        super.onCreate(savedInstanceState);
        displayPreferences = new DisplayPreferences(this);
        clipboard = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);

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
            decor.setOnApplyWindowInsetsListener(new View.OnApplyWindowInsetsListener() {
                @Override
                public WindowInsets onApplyWindowInsets(View view, WindowInsets insets) {
                    view.post(new Runnable() {
                        @Override
                        public void run() {
                            displayPreferences.layout();
                        }
                    });
                    if (Build.VERSION.SDK_INT >= 30) {
                        onImeHeight(insets.getInsets(WindowInsets.Type.ime()).bottom);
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

    void reportCutout(int left, int top, int right, int bottom) {
        try {
            onSafeInsets(left, top, right, bottom);
        } catch (UnsatisfiedLinkError ignored) {
        }
    }

    public void setDisplayPreferences(
            final int cutout,
            final int orientations,
            final int rotation,
            final int width,
            final int height) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (displayPreferences != null) {
                    displayPreferences.set(cutout, orientations, rotation, width, height);
                }
            }
        });
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (displayPreferences != null) {
            displayPreferences.listen(true);
            displayPreferences.layout();
        }
    }

    @Override
    protected void onPause() {
        if (displayPreferences != null) {
            displayPreferences.listen(false);
        }
        super.onPause();
    }

    @Override
    public void onConfigurationChanged(Configuration configuration) {
        super.onConfigurationChanged(configuration);
        getWindow().getDecorView().post(new Runnable() {
            @Override
            public void run() {
                if (displayPreferences != null) {
                    displayPreferences.layout();
                }
            }
        });
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (hasFocus) {
            hideSystemBars();
        }
    }

    @Override
    protected void onDestroy() {
        WorkService.clearAll(this);
        android.os.Process.killProcess(android.os.Process.myPid());
        super.onDestroy();
    }

    public void firstFrame() {
        showFirstFrame();
    }

    private void showFirstFrame() {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                drawn = true;
                getWindow().getDecorView().invalidate();
            }
        });
    }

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
        if (!hasCapture && pointerWanted) {
            pointerWanted = false;
            onPointerCaptureLost();
        }
    }

    public int padVendor(int deviceId) {
        InputDevice device = InputDevice.getDevice(deviceId);
        return device == null ? 0 : device.getVendorId();
    }

    public String padName(int deviceId) {
        InputDevice device = InputDevice.getDevice(deviceId);
        return device == null ? null : device.getName();
    }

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
            motor.vibrate(
                    VibrationEffect.createOneShot(millis, VibrationEffect.DEFAULT_AMPLITUDE));
        }
    }

    public void hideKeyboard() {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                InputMethodManager keyboard =
                        (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
                if (keyboard != null) {
                    keyboard.hideSoftInputFromWindow(
                            getWindow().getDecorView().getWindowToken(), 0);
                }
            }
        });
    }

    public void showTextMirror(
            final String text,
            final int cursor,
            final int anchor,
            final int maxLength,
            final int flags,
            final int generation) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (mirror == null) {
                    mirror = new TextMirror(RustActivity.this);
                    addContentView(mirror, new ViewGroup.LayoutParams(1, 1));
                }
                mirror.show(text, cursor, anchor, maxLength, flags, generation);
            }
        });
    }

    public void updateTextMirror(
            final String text,
            final int cursor,
            final int anchor,
            final int maxLength,
            final int flags,
            final int generation) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (mirror != null) {
                    mirror.update(text, cursor, anchor, maxLength, flags, generation);
                }
            }
        });
    }

    public void hideTextMirror() {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (mirror != null) {
                    mirror.hide();
                    View game = getWindow().getDecorView();
                    game.setFocusableInTouchMode(true);
                    game.requestFocus();
                }
            }
        });
    }

    public boolean pickFile() {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
                intent.addCategory(Intent.CATEGORY_OPENABLE);
                intent.setType("*/*");
                try {
                    startActivityForResult(intent, PICK_FILE);
                } catch (ActivityNotFoundException ignored) {
                }
            }
        });
        return true;
    }

    public void pickDocument() {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
                intent.addCategory(Intent.CATEGORY_OPENABLE);
                intent.setType("*/*");
                try {
                    startActivityForResult(intent, PICK_DOCUMENT);
                } catch (ActivityNotFoundException ignored) {
                }
            }
        });
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode == PICK_FILE && resultCode == RESULT_OK && data != null
                && data.getData() != null) {
            receiveIntoInbox(this, data.getData());
        } else if (requestCode == PICK_DOCUMENT) {
            nativeDocumentResult(
                    requestCode,
                    resultCode,
                    data == null || data.getData() == null ? null : data.getData().toString());
        }
    }

    private static void receiveIntoInbox(final Activity activity, final Uri file) {
        final File inbox = new File(activity.getFilesDir(), "import-inbox");
        final String name = displayName(activity, file);
        new Thread(new Runnable() {
            @Override
            public void run() {
                inbox.mkdirs();
                File part = new File(inbox, name + ".part");
                try (InputStream in = activity.getContentResolver().openInputStream(file);
                        OutputStream out = new FileOutputStream(part)) {
                    if (in == null) {
                        throw new java.io.IOException("empty input stream");
                    }
                    byte[] buffer = new byte[1 << 16];
                    for (int n; (n = in.read(buffer)) > 0; ) {
                        out.write(buffer, 0, n);
                    }
                } catch (Exception error) {
                    part.delete();
                    android.util.Log.w("VoltRust", "Could not import " + name, error);
                }
                if (part.exists() && !part.renameTo(new File(inbox, name))) {
                    part.delete();
                }
            }
        }, "rust-import").start();
    }

    private static String displayName(Context context, Uri file) {
        String name = null;
        try (Cursor cursor = context.getContentResolver().query(
                file, new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (cursor != null && cursor.moveToFirst()) {
                name = cursor.getString(0);
            }
        } catch (Exception ignored) {
        }
        if (name == null) {
            name = file.getLastPathSegment();
        }
        if (name == null || name.isEmpty()) {
            name = "imported";
        }
        name = name.replaceAll("[/\\\\:*?\"<>|]", "_");
        return name.endsWith(".part") ? name + "_" : name;
    }

    public boolean fileAccessAllowed() {
        return true;
    }

    public boolean sunriseAndroidInstalled() {
        return false;
    }

    public boolean importFromSunriseAndroid() {
        return false;
    }

    public void openFileAccessSettings() {}

    public boolean openFolder(String path) {
        if (path == null || path.isEmpty()) {
            return false;
        }
        Uri root = DocumentsContract.buildDocumentUri(
                getPackageName() + ".documents", "horizon");
        String[] packages = {"com.google.android.documentsui", "com.android.documentsui", null};
        for (String app : packages) {
            Intent intent = new Intent(Intent.ACTION_VIEW);
            intent.setDataAndType(root, DocumentsContract.Document.MIME_TYPE_DIR);
            intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_GRANT_READ_URI_PERMISSION);
            if (app != null) {
                intent.setPackage(app);
            }
            try {
                startActivity(intent);
                return true;
            } catch (ActivityNotFoundException | SecurityException ignored) {
            }
        }
        return false;
    }

    public void restart() {
        restart(null);
    }

    public void restart(String message) {
        File openMarker = new File(getFilesDir(), "launcher-open");
        if (openMarker.exists()) {
            openMarker.delete();
            Intent back = new Intent(this, HorizonActivity.class);
            back.addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP | Intent.FLAG_ACTIVITY_SINGLE_TOP);
            try {
                startActivity(back);
            } catch (Throwable ignored) {
            }
            runOnUiThread(new Runnable() {
                @Override
                public void run() {
                    finish();
                    overridePendingTransition(0, 0);
                }
            });
            return;
        }
        Intent bounce = new Intent(this, RestartRelayActivity.class);
        bounce.putExtra(EXTRA_RESTART_PID, android.os.Process.myPid());
        bounce.putExtra(EXTRA_STORAGE_FOLDER, resolveStorageFolder());
        if (message != null && !message.isEmpty()) {
            bounce.putExtra(EXTRA_RESTART_MESSAGE, message);
        }
        bounce.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        try {
            startActivity(bounce);
        } catch (Throwable ignored) {
        }
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                finish();
                overridePendingTransition(0, 0);
            }
        });
    }

    public void keepWorking(String reason, String line, boolean on) {
        WorkService.hold(this, reason, line, on);
    }

    public boolean openLink(String url) {
        if (url == null || !url.startsWith("https://")) {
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
        clipboard.setPrimaryClip(ClipData.newPlainText("rust", text));
        return true;
    }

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

    public String versionName() {
        return "0.9.1";
    }

    /**
     * Standalone self-update APKs are disabled inside Volt Plus: Volt Plus owns updates and
     * never requests package-install permissions.
     */
    public boolean releaseBuild() {
        return false;
    }

    public boolean installUpdate(String name) {
        return false;
    }

    public void openDiagnostics() {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                Toast.makeText(
                        RustActivity.this,
                        "Open Volt Plus Settings > Diagnostics to export reports.",
                        Toast.LENGTH_LONG).show();
            }
        });
    }

    public void shareDiagnostic(String name) {}

    public void askBuildServer(final String current) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                showBuildServerDialog(current);
            }
        });
    }

    private void showBuildServerDialog(String current) {
        final Pattern serverPattern = Pattern.compile(
                "https://[a-z0-9]([a-z0-9.-]{0,251}[a-z0-9])?(:[0-9]{1,5})?/?",
                Pattern.CASE_INSENSITIVE);
        final EditText address = new EditText(this);
        address.setSingleLine(true);
        address.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        address.setHint("https://example.com");
        address.setText(current);
        float dp = getResources().getDisplayMetrics().density;
        GradientDrawable box = new GradientDrawable();
        box.setColor(0xFF1E2127);
        box.setCornerRadius(8 * dp);
        box.setStroke(Math.round(dp), 0xFF8B7CF6);
        address.setBackground(box);
        address.setTextColor(0xFFFFFFFF);
        address.setHintTextColor(0xFF8A8F98);
        address.setPadding(
                Math.round(12 * dp), Math.round(10 * dp),
                Math.round(12 * dp), Math.round(10 * dp));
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
        message.append("\n\nThe game another server sends back runs with full access, including "
                + "your worlds and your signed-in account. Only use a server you run yourself or "
                + "fully trust.");

        new AlertDialog.Builder(this, android.R.style.Theme_DeviceDefault_Dialog_Alert)
                .setTitle("Build server")
                .setMessage(message)
                .setView(frame)
                .setPositiveButton("Use this server", new DialogInterface.OnClickListener() {
                    @Override
                    public void onClick(DialogInterface dialog, int which) {
                        String typed = address.getText().toString().trim();
                        if (serverPattern.matcher(typed).matches()) {
                            writeBuildServer(typed);
                        } else {
                            Toast.makeText(
                                    RustActivity.this,
                                    "That is not an https:// address. Nothing changed.",
                                    Toast.LENGTH_LONG).show();
                        }
                    }
                })
                .setNeutralButton("Reset default", new DialogInterface.OnClickListener() {
                    @Override
                    public void onClick(DialogInterface dialog, int which) {
                        writeBuildServer(null);
                    }
                })
                .setNegativeButton("Cancel", null)
                .show();
    }

    private void writeBuildServer(String url) {
        File dir = new File(getFilesDir(), "native");
        File file = new File(dir, "server");
        if (url == null || url.isEmpty()) {
            file.delete();
            return;
        }
        try {
            dir.mkdirs();
            Files.write(file.toPath(), url.getBytes(StandardCharsets.UTF_8));
        } catch (Exception ignored) {
        }
    }

    private static SecretKey secretKey() throws Exception {
        KeyStore store = KeyStore.getInstance("AndroidKeyStore");
        store.load(null);
        Key key = store.getKey(SECRET_KEY, null);
        if (key instanceof SecretKey) {
            return (SecretKey) key;
        }
        KeyGenerator generator =
                KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore");
        generator.init(new KeyGenParameterSpec.Builder(
                SECRET_KEY,
                KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build());
        return generator.generateKey();
    }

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

    /**
     * Seals `secretJson` under `SECRET_KEY` and writes it to `files/accounts/secrets/<key>.sealed`
     * so the bundled `rust` engine can renew and inspect the active account seamlessly.
     */
    public static boolean writeRustSealedSecret(Context context, String key, String secretJson) {
        if (context == null || key == null || key.isEmpty() || secretJson == null) {
            return false;
        }
        for (int i = 0; i < key.length(); i++) {
            char c = key.charAt(i);
            if (!((c >= '0' && c <= '9') || (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z'))) {
                return false;
            }
        }
        try {
            Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
            cipher.init(Cipher.ENCRYPT_MODE, secretKey());
            byte[] iv = cipher.getIV();
            byte[] sealed = cipher.doFinal(secretJson.getBytes(StandardCharsets.UTF_8));
            byte[] out = new byte[1 + iv.length + sealed.length];
            out[0] = (byte) iv.length;
            System.arraycopy(iv, 0, out, 1, iv.length);
            System.arraycopy(sealed, 0, out, 1 + iv.length, sealed.length);
            File dir = new File(new File(context.getFilesDir(), "accounts"), "secrets");
            dir.mkdirs();
            File target = new File(dir, key + ".sealed");
            File part = new File(dir, key + ".sealed.part");
            Files.write(part.toPath(), out);
            return part.renameTo(target);
        } catch (Exception e) {
            return false;
        }
    }

    public byte[] openSecret(byte[] sealed) {
        try {
            int ivLength = sealed[0] & 0xFF;
            Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
            cipher.init(
                    Cipher.DECRYPT_MODE,
                    secretKey(),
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

    /**
     * Hidden EditText mirror behind the on-screen keyboard so suggestions, swipe typing,
     * clipboard paste and editor actions forward cleanly to the `rust` text field.
     */
    static final class TextMirror extends EditText {
        static final int SUGGEST = 1;
        static final int MULTILINE = 2;
        static final int PASSWORD = 4;

        private static native void onMirrorEdit(
                String text, int cursor, int anchor, int generation);
        private static native void onMirrorAction();
        private static native void onMirrorKey(int keyCode);

        private final InputMethodManager keyboard;
        private int flags = -1;
        private int maxLength;
        private int generation;
        private boolean muted;
        private boolean reportPosted;
        private boolean ready;
        private int showTries;

        private final Runnable report = new Runnable() {
            @Override
            public void run() {
                reportPosted = false;
                report();
            }
        };

        private final Runnable showKeyboard = new Runnable() {
            @Override
            public void run() {
                if (hasFocus() && !keyboard.showSoftInput(TextMirror.this, 0) && ++showTries < 10) {
                    postDelayed(this, 50);
                }
            }
        };

        TextMirror(Context context) {
            super(context);
            keyboard = (InputMethodManager) context.getSystemService(Context.INPUT_METHOD_SERVICE);
            setBackground(null);
            setTextColor(Color.TRANSPARENT);
            setHighlightColor(Color.TRANSPARENT);
            setCursorVisible(false);
            setFocusable(false);
            setFocusableInTouchMode(false);
            setFilters(new InputFilter[] {new Limit()});
            addTextChangedListener(new TextWatcher() {
                @Override
                public void beforeTextChanged(CharSequence s, int start, int count, int after) {}

                @Override
                public void onTextChanged(CharSequence s, int start, int before, int count) {}

                @Override
                public void afterTextChanged(Editable s) {
                    changed();
                }
            });
            setOnEditorActionListener(new TextView.OnEditorActionListener() {
                @Override
                public boolean onEditorAction(TextView view, int action, KeyEvent event) {
                    if (event != null) {
                        return false;
                    }
                    flush();
                    onMirrorAction();
                    return true;
                }
            });
            ready = true;
        }

        void show(String text, int cursor, int anchor, int maxLength, int flags, int generation) {
            setFocusable(true);
            setFocusableInTouchMode(true);
            update(text, cursor, anchor, maxLength, flags, generation);
            requestFocus();
            removeCallbacks(showKeyboard);
            showTries = 0;
            showKeyboard.run();
        }

        void update(String text, int cursor, int anchor, int maxLength, int flags, int generation) {
            flush();
            this.generation = generation;
            this.maxLength = maxLength;
            boolean restart;
            muted = true;
            try {
                Editable editable = getText();
                boolean same = editable.toString().equals(text);
                if (!same) {
                    BaseInputConnection.removeComposingSpans(editable);
                    editable.replace(0, editable.length(), text);
                }
                if (cursor >= 0) {
                    Selection.setSelection(editable, index(text, anchor), index(text, cursor));
                }
                restart = !setKind(flags) && !same;
            } finally {
                muted = false;
            }
            if (restart && keyboard != null) {
                keyboard.restartInput(this);
            }
        }

        void hide() {
            flush();
            removeCallbacks(showKeyboard);
            if (hasFocus() && keyboard != null) {
                keyboard.hideSoftInputFromWindow(getWindowToken(), 0);
            }
            setFocusable(false);
            setFocusableInTouchMode(false);
        }

        private static int index(String text, int points) {
            int count = text.codePointCount(0, text.length());
            return text.offsetByCodePoints(0, Math.max(0, Math.min(points, count)));
        }

        private boolean setKind(int flags) {
            if (flags == this.flags) {
                return false;
            }
            this.flags = flags;
            int type = InputType.TYPE_CLASS_TEXT;
            if ((flags & PASSWORD) != 0) {
                type |= InputType.TYPE_TEXT_VARIATION_PASSWORD;
            }
            type |= (flags & SUGGEST) != 0
                    ? InputType.TYPE_TEXT_FLAG_AUTO_CORRECT | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
                    : InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS;
            if ((flags & MULTILINE) != 0) {
                type |= InputType.TYPE_TEXT_FLAG_MULTI_LINE;
            }
            int options = EditorInfo.IME_FLAG_NO_EXTRACT_UI | EditorInfo.IME_FLAG_NO_FULLSCREEN;
            if ((flags & PASSWORD) != 0) {
                options |= EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING;
            }
            options |= (flags & MULTILINE) != 0 ? EditorInfo.IME_FLAG_NO_ENTER_ACTION : flags >>> 8;
            setImeOptions(options);
            int start = getSelectionStart();
            int end = getSelectionEnd();
            setInputType(type);
            int length = getText().length();
            Selection.setSelection(
                    getText(),
                    Math.max(0, Math.min(start, length)),
                    Math.max(0, Math.min(end, length)));
            return true;
        }

        @Override
        protected void onSelectionChanged(int start, int end) {
            super.onSelectionChanged(start, end);
            changed();
        }

        private void changed() {
            if (!ready || muted || reportPosted) {
                return;
            }
            reportPosted = true;
            post(report);
        }

        private void flush() {
            if (reportPosted) {
                removeCallbacks(report);
                reportPosted = false;
                report();
            }
        }

        private void report() {
            String text = getText().toString();
            int length = text.length();
            int anchor = Math.max(0, Math.min(getSelectionStart(), length));
            int cursor = Math.max(0, Math.min(getSelectionEnd(), length));
            onMirrorEdit(
                    text,
                    text.codePointCount(0, cursor),
                    text.codePointCount(0, anchor),
                    generation);
        }

        @Override
        public InputConnection onCreateInputConnection(EditorInfo info) {
            InputConnection connection = super.onCreateInputConnection(info);
            if (connection == null) {
                return null;
            }
            return new InputConnectionWrapper(connection, true) {
                @Override
                public boolean sendKeyEvent(KeyEvent event) {
                    return key(event);
                }
            };
        }

        private boolean key(KeyEvent event) {
            boolean down = event.getAction() == KeyEvent.ACTION_DOWN;
            int code = event.getKeyCode();
            boolean game;
            switch (code) {
                case KeyEvent.KEYCODE_ENTER:
                case KeyEvent.KEYCODE_NUMPAD_ENTER:
                    if ((flags & MULTILINE) == 0) {
                        if (down) {
                            flush();
                            onMirrorAction();
                        }
                        return true;
                    }
                    game = false;
                    break;
                case KeyEvent.KEYCODE_DEL:
                    game = getSelectionStart() == getSelectionEnd() && getSelectionEnd() <= 0;
                    break;
                case KeyEvent.KEYCODE_DPAD_UP:
                case KeyEvent.KEYCODE_DPAD_DOWN:
                case KeyEvent.KEYCODE_PAGE_UP:
                case KeyEvent.KEYCODE_PAGE_DOWN:
                case KeyEvent.KEYCODE_TAB:
                case KeyEvent.KEYCODE_ESCAPE:
                    game = true;
                    break;
                default:
                    game = false;
                    break;
            }
            if (game) {
                if (down) {
                    flush();
                    onMirrorKey(code);
                }
                return true;
            }
            dispatchKeyEvent(event);
            return true;
        }

        private final class Limit implements InputFilter {
            @Override
            public CharSequence filter(
                    CharSequence source,
                    int start,
                    int end,
                    Spanned dest,
                    int dstart,
                    int dend) {
                if (muted || maxLength <= 0) {
                    return null;
                }
                int kept = Character.codePointCount(dest, 0, dest.length())
                        - Character.codePointCount(dest, dstart, dend);
                int room = maxLength - kept;
                if (Character.codePointCount(source, start, end) <= room) {
                    return null;
                }
                if (room <= 0) {
                    return "";
                }
                return source.subSequence(
                        start, Character.offsetByCodePoints(source, start, room));
            }
        }
    }

    /** Applies the game's display cutout, orientation and aspect preferences on the UI thread. */
    @SuppressWarnings("deprecation")
    static final class DisplayPreferences {
        private final RustActivity activity;
        private final OrientationEventListener sensor;
        private final int defaultGravity;
        private int cutout, orientations, rotation, aspectWidth, aspectHeight;
        private int sensorSide = -1;
        private boolean resumed;
        private boolean naturalLandscape;
        private boolean reverseDefaultRotation;
        private int lastDisplayRotation = -1;
        private DisplayCutout api28Cutout;

        DisplayPreferences(RustActivity activity) {
            this.activity = activity;
            defaultGravity = activity.getWindow().getAttributes().gravity;
            sensor = new OrientationEventListener(activity) {
                @Override
                public void onOrientationChanged(int degrees) {
                    if (degrees == ORIENTATION_UNKNOWN || rotation != 1) {
                        return;
                    }
                    if (sensorSide >= 0
                            && Math.abs((degrees - sensorSide * 90 + 540) % 360 - 180) < 60) {
                        return;
                    }
                    int side = ((degrees + 45) / 90) % 4;
                    boolean landscape = naturalLandscape != (side % 2 != 0);
                    if (orientations != 2 && landscape != (orientations == 0)) {
                        return;
                    }
                    sensorSide = side;
                    boolean reversed = side == 2
                            || (side % 2 != 0
                                    && ((side == 3) == naturalLandscape)
                                            != reverseDefaultRotation);
                    request(fixed(landscape, !reversed));
                }
            };
        }

        void set(int cutout, int orientations, int rotation, int width, int height) {
            boolean rotationChanged =
                    this.orientations != orientations || this.rotation != rotation;
            this.cutout = cutout;
            this.orientations = orientations;
            this.rotation = rotation;
            aspectWidth = width;
            aspectHeight = height;
            if (rotationChanged) {
                applyRotation();
            }
            layout();
        }

        private void applyRotation() {
            boolean currentLandscape = activity.getResources().getConfiguration().orientation
                    == Configuration.ORIENTATION_LANDSCAPE;
            boolean sideways =
                    (activity.getWindowManager().getDefaultDisplay().getRotation() & 1) != 0;
            naturalLandscape = currentLandscape != sideways;
            int direction = activity.getResources().getIdentifier(
                    "config_reverseDefaultRotation", "bool", "android");
            reverseDefaultRotation = direction != 0 && activity.getResources().getBoolean(direction);
            boolean landscape = orientations == 2 ? currentLandscape : orientations == 0;
            if (rotation == 0) {
                request(orientations == 2 ? ActivityInfo.SCREEN_ORIENTATION_FULL_SENSOR
                        : landscape ? ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
                        : ActivityInfo.SCREEN_ORIENTATION_SENSOR_PORTRAIT);
            } else {
                request(fixed(landscape, rotation == 1 || rotation == 3));
            }
            sensorSide = -1;
            listen(resumed);
        }

        private static int fixed(boolean landscape, boolean reverse) {
            if (landscape) {
                return reverse ? ActivityInfo.SCREEN_ORIENTATION_REVERSE_LANDSCAPE
                        : ActivityInfo.SCREEN_ORIENTATION_LANDSCAPE;
            }
            return reverse ? ActivityInfo.SCREEN_ORIENTATION_REVERSE_PORTRAIT
                    : ActivityInfo.SCREEN_ORIENTATION_PORTRAIT;
        }

        private void request(int mode) {
            if (activity.getRequestedOrientation() != mode) {
                activity.setRequestedOrientation(mode);
            }
        }

        void listen(boolean active) {
            resumed = active;
            if (active && rotation == 1 && sensor.canDetectOrientation()) {
                sensor.enable();
            } else {
                sensor.disable();
            }
        }

        void layout() {
            Window window = activity.getWindow();
            WindowManager.LayoutParams attrs = window.getAttributes();
            Rect frame;
            DisplayCutout notch = null;
            if (Build.VERSION.SDK_INT >= 30) {
                WindowMetrics metrics = activity.getWindowManager().getCurrentWindowMetrics();
                frame = metrics.getBounds();
                notch = metrics.getWindowInsets().getDisplayCutout();
            } else {
                Point size = new Point();
                activity.getWindowManager().getDefaultDisplay().getRealSize(size);
                frame = new Rect(0, 0, size.x, size.y);
                if (Build.VERSION.SDK_INT >= 29) {
                    notch = activity.getWindowManager().getDefaultDisplay().getCutout();
                } else if (Build.VERSION.SDK_INT == 28) {
                    int displayRotation =
                            activity.getWindowManager().getDefaultDisplay().getRotation();
                    if (lastDisplayRotation != displayRotation) {
                        lastDisplayRotation = displayRotation;
                        api28Cutout = null;
                    }
                    WindowInsets insets = window.getDecorView().getRootWindowInsets();
                    if (insets != null
                            && attrs.width == WindowManager.LayoutParams.MATCH_PARENT
                            && attrs.height == WindowManager.LayoutParams.MATCH_PARENT) {
                        api28Cutout = insets.getDisplayCutout();
                    }
                    notch = api28Cutout;
                }
            }
            int[] safe = notch == null ? new int[4] : new int[] {
                notch.getSafeInsetLeft(), notch.getSafeInsetTop(),
                notch.getSafeInsetRight(), notch.getSafeInsetBottom()
            };
            int width = frame.width(), height = frame.height();
            if (width <= 0 || height <= 0) {
                return;
            }
            Rect area = new Rect(0, 0, width, height);
            if (cutout == 1 && safe[0] + safe[2] < width && safe[1] + safe[3] < height) {
                area.set(safe[0], safe[1], width - safe[2], height - safe[3]);
            }
            if (aspectWidth > 0 && aspectHeight > 0) {
                boolean portrait = height > width;
                int a = portrait ? aspectHeight : aspectWidth;
                int b = portrait ? aspectWidth : aspectHeight;
                int fittedWidth = Math.max(1, Math.min(area.width(), area.height() * a / b));
                int fittedHeight = Math.max(1, Math.min(area.height(), area.width() * b / a));
                int left = area.left + (area.width() - fittedWidth) / 2;
                int top = area.top + (area.height() - fittedHeight) / 2;
                area.set(left, top, left + fittedWidth, top + fittedHeight);
            }
            boolean full = area.width() == width && area.height() == height;
            int gravity = full ? defaultGravity : Gravity.TOP | Gravity.LEFT;
            int windowWidth = full ? WindowManager.LayoutParams.MATCH_PARENT : area.width();
            int windowHeight = full ? WindowManager.LayoutParams.MATCH_PARENT : area.height();
            if (attrs.width != windowWidth
                    || attrs.height != windowHeight
                    || attrs.gravity != gravity
                    || attrs.x != area.left
                    || attrs.y != area.top) {
                attrs.width = windowWidth;
                attrs.height = windowHeight;
                attrs.gravity = gravity;
                attrs.x = area.left;
                attrs.y = area.top;
                attrs.dimAmount = full ? 0f : 1f;
                if (full) {
                    attrs.flags &= ~WindowManager.LayoutParams.FLAG_DIM_BEHIND;
                } else {
                    attrs.flags |= WindowManager.LayoutParams.FLAG_DIM_BEHIND;
                }
                window.setAttributes(attrs);
            }
            activity.reportCutout(
                    Math.max(0, safe[0] - area.left),
                    Math.max(0, safe[1] - area.top),
                    Math.max(0, safe[2] - (width - area.right)),
                    Math.max(0, safe[3] - (height - area.bottom)));
        }
    }

    /**
     * Lightweight relay activity in Volt Plus's main process: waits for the exiting `:rust`
     * process to terminate when the game asks to restart itself (e.g. after switching mods),
     * then launches a fresh `RustActivity` instance.
     */
    public static final class RestartRelayActivity extends Activity {
        @Override
        protected void onCreate(Bundle savedInstanceState) {
            super.onCreate(savedInstanceState);
            getWindow().getDecorView().setBackgroundColor(0xFF000000);
            Intent intent = getIntent();
            final int afterPid = intent == null ? 0 : intent.getIntExtra(EXTRA_RESTART_PID, 0);
            final String folder =
                    intent == null ? null : intent.getStringExtra(EXTRA_STORAGE_FOLDER);
            new Thread(new Runnable() {
                @Override
                public void run() {
                    if (afterPid > 0) {
                        for (int i = 0; i < 100 && new File("/proc/" + afterPid).exists(); i++) {
                            try {
                                Thread.sleep(50);
                            } catch (InterruptedException ignored) {
                                break;
                            }
                        }
                    }
                    runOnUiThread(new Runnable() {
                        @Override
                        public void run() {
                            Intent next = new Intent(RestartRelayActivity.this, RustActivity.class);
                            if (folder != null && !folder.isEmpty()) {
                                next.putExtra(EXTRA_STORAGE_FOLDER, folder);
                            }
                            startActivity(next);
                            finish();
                            overridePendingTransition(0, 0);
                        }
                    });
                }
            }, "rust-restart-relay").start();
        }
    }

    /**
     * Keeps the `:rust` process alive in the foreground while downloading official files or
     * completing external browser sign-in.
     */
    public static final class WorkService extends Service {
        private static final String CHANNEL = "volt_rust_work";
        private static final int NOTIFICATION = 42;
        private static final Map<String, String> REASONS = new LinkedHashMap<>();

        static void hold(Context context, String reason, String line, boolean on) {
            boolean running;
            synchronized (REASONS) {
                if (on) {
                    REASONS.remove(reason);
                    REASONS.put(reason, line);
                } else {
                    REASONS.remove(reason);
                }
                running = !REASONS.isEmpty();
            }
            Intent intent = new Intent(context, WorkService.class);
            try {
                if (running) {
                    if (Build.VERSION.SDK_INT >= 26) {
                        context.startForegroundService(intent);
                    } else {
                        context.startService(intent);
                    }
                } else {
                    context.startService(intent);
                }
            } catch (RuntimeException ignored) {
            }
        }

        static void clearAll(Context context) {
            synchronized (REASONS) {
                REASONS.clear();
            }
            try {
                context.stopService(new Intent(context, WorkService.class));
            } catch (RuntimeException ignored) {
            }
        }

        private static String currentLine() {
            synchronized (REASONS) {
                String last = "rust is preparing game files";
                for (String line : REASONS.values()) {
                    if (line != null && !line.isEmpty()) {
                        last = line;
                    }
                }
                return last;
            }
        }

        @Override
        public int onStartCommand(Intent intent, int flags, int startId) {
            Notification.Builder builder;
            if (Build.VERSION.SDK_INT >= 26) {
                NotificationManager manager =
                        (NotificationManager) getSystemService(Context.NOTIFICATION_SERVICE);
                if (manager != null) {
                    manager.createNotificationChannel(new NotificationChannel(
                            CHANNEL, "rust background work", NotificationManager.IMPORTANCE_LOW));
                }
                builder = new Notification.Builder(this, CHANNEL);
            } else {
                builder = new Notification.Builder(this);
            }
            Notification notification = builder
                    .setSmallIcon(getApplicationInfo().icon)
                    .setContentTitle("Volt Plus · rust")
                    .setContentText(currentLine())
                    .setOngoing(true)
                    .build();
            try {
                if (Build.VERSION.SDK_INT >= 29) {
                    startForeground(
                            NOTIFICATION,
                            notification,
                            ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC);
                } else {
                    startForeground(NOTIFICATION, notification);
                }
            } catch (RuntimeException e) {
                stopSelf();
                return START_NOT_STICKY;
            }
            synchronized (REASONS) {
                if (REASONS.isEmpty()) {
                    stopForeground(true);
                    stopSelfResult(startId);
                }
            }
            return START_NOT_STICKY;
        }

        @Override
        public IBinder onBind(Intent intent) {
            return null;
        }
    }
}
