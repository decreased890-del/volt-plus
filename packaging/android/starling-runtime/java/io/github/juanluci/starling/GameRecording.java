package io.github.juanluci.starling;

import android.app.*;
import android.content.*;
import android.media.projection.MediaProjectionManager;
import android.os.Build;
import android.view.Gravity;
import android.widget.*;

/** Recording controls owned by the activity; capture always requires Android consent. */
final class GameRecording {
    static final int REQUEST = 4207;
    private final Activity activity;
    private int quality = 720, fps = 30, width, height;
    private final TextView button;

    GameRecording(Activity activity) {
        this.activity = activity;
        android.content.SharedPreferences prefs = activity.getSharedPreferences("volt-recording", 0);
        quality = prefs.getInt("quality", 720); fps = prefs.getInt("fps", 30);
        button = new TextView(activity);
        button.setText("Record"); button.setTextColor(0xffffffff); button.setTextSize(13);
        button.setBackgroundColor(0x99303843); button.setGravity(Gravity.CENTER);
        int dp = Math.max(1, Math.round(activity.getResources().getDisplayMetrics().density));
        FrameLayout.LayoutParams params = new FrameLayout.LayoutParams(88 * dp, 36 * dp, Gravity.RIGHT | Gravity.TOP);
        params.topMargin = 58 * dp; params.rightMargin = 8 * dp;
        FrameLayout layer = new FrameLayout(activity); layer.setClickable(false);
        layer.addView(button, params);
        activity.addContentView(layer, new android.view.ViewGroup.LayoutParams(-1, -1));
        button.setOnClickListener(v -> show());
    }

    private void show() {
        if (GameRecordingService.active) {
            new AlertDialog.Builder(activity).setTitle("Recording")
                    .setMessage("Stop and save this video?")
                    .setPositiveButton("Stop recording", (d,w) -> activity.stopService(new Intent(activity, GameRecordingService.class)))
                    .setNegativeButton("Keep recording", null).show();
            return;
        }
        LinearLayout content = new LinearLayout(activity); content.setOrientation(LinearLayout.VERTICAL);
        content.setPadding(32, 12, 32, 12);
        TextView info = new TextView(activity);
        info.setText("Record with controls\nSilent screen capture. Controls remain visible in the video.\n\nControl-free capture is not supported by this renderer yet. FPS depends on the game and device encoder; Vulkan does not guarantee capture FPS.");
        content.addView(info);
        TextView qualityLabel = new TextView(activity); qualityLabel.setText("Quality (video height)"); content.addView(qualityLabel);
        Spinner sizes = spinner(new String[]{"480", "720", "1080", "1440"}, String.valueOf(quality)); content.addView(sizes);
        TextView fpsLabel = new TextView(activity); fpsLabel.setText("FPS target"); content.addView(fpsLabel);
        Spinner rates = spinner(new String[]{"30", "60", "90", "120", "144"}, String.valueOf(fps)); content.addView(rates);
        AlertDialog dialog = new AlertDialog.Builder(activity).setTitle("Record").setView(content)
                .setPositiveButton("Start recording", null).setNegativeButton("Cancel", null).create();
        dialog.setOnShowListener(d -> dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener(v -> {
            quality = Integer.parseInt(sizes.getSelectedItem().toString());
            fps = Integer.parseInt(rates.getSelectedItem().toString());
            android.util.DisplayMetrics metrics = new android.util.DisplayMetrics();
            activity.getWindowManager().getDefaultDisplay().getRealMetrics(metrics);
            // Preserve display aspect ratio, round to the common hardware encoder alignment.
            height = quality; width = ((int)Math.round((double)quality * metrics.widthPixels / metrics.heightPixels) + 15) / 16 * 16;
            if (!GameRecordingService.supported(width, height, fps)) {
                Toast.makeText(activity, "Device encoder does not support that quality/FPS. Choose a lower setting.", Toast.LENGTH_LONG).show(); return;
            }
            activity.getSharedPreferences("volt-recording", 0).edit().putInt("quality", quality).putInt("fps", fps).apply();
            dialog.dismiss();
            MediaProjectionManager manager = activity.getSystemService(MediaProjectionManager.class);
            activity.startActivityForResult(manager.createScreenCaptureIntent(), REQUEST);
        }));
        dialog.show();
    }

    private Spinner spinner(String[] values, String selected) {
        Spinner spinner = new Spinner(activity);
        ArrayAdapter<String> adapter = new ArrayAdapter<>(activity, android.R.layout.simple_spinner_dropdown_item, values);
        spinner.setAdapter(adapter);
        for (int i=0; i<values.length; i++) if (values[i].equals(selected)) spinner.setSelection(i);
        return spinner;
    }

    void result(int code, Intent consent) {
        if (code != Activity.RESULT_OK || consent == null) return;
        Intent start = new Intent(activity, GameRecordingService.class).putExtra("consent", consent)
                .putExtra("width", width).putExtra("height", height).putExtra("fps", fps);
        if (Build.VERSION.SDK_INT >= 26) activity.startForegroundService(start); else activity.startService(start);
    }
}
