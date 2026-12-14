package io.github.juanluci.starling;

import android.app.*;
import android.content.*;
import android.content.pm.ServiceInfo;
import android.hardware.display.DisplayManager;
import android.hardware.display.VirtualDisplay;
import android.media.*;
import android.media.projection.*;
import android.net.Uri;
import android.os.*;
import android.provider.MediaStore;
import android.widget.Toast;
import java.io.File;

/** Consent-based, silent, hardware-encoded display capture. Not a Vulkan render tap. */
public final class GameRecordingService extends Service {
    private MediaProjection projection;
    private VirtualDisplay display;
    private MediaRecorder recorder;
    private ParcelFileDescriptor output;
    private Uri uri;
    private File legacy;
    private boolean started;
    private static GameRecordingService instance;
    static volatile boolean active;
    static void finishNow() { if (instance != null) instance.finishRecording(); }
    static final String STOP = "io.github.juanluci.starling.STOP_RECORDING";

    @Override public IBinder onBind(Intent intent) { return null; }

    @Override public int onStartCommand(Intent intent, int flags, int startId) {
        if (intent == null || STOP.equals(intent.getAction())) { stopSelf(); return START_NOT_STICKY; }
        if (active) return START_NOT_STICKY;
        instance = this;
        NotificationManager notifications = getSystemService(NotificationManager.class);
        notifications.createNotificationChannel(new NotificationChannel("recording", "Game recording", NotificationManager.IMPORTANCE_LOW));
        Intent stop = new Intent(this, GameRecordingService.class).setAction(STOP);
        PendingIntent action = PendingIntent.getService(this, 0, stop, PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
        Notification notification = new Notification.Builder(this, "recording")
                .setSmallIcon(android.R.drawable.presence_video_online).setContentTitle("Recording game screen")
                .setContentText("Silent video • on-screen controls included").setOngoing(true)
                .addAction(new Notification.Action.Builder(null, "Stop", action).build()).build();
        if (Build.VERSION.SDK_INT >= 29) startForeground(41, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION);
        else startForeground(41, notification);
        try {
            int width = intent.getIntExtra("width", 1280), height = intent.getIntExtra("height", 720);
            int fps = intent.getIntExtra("fps", 30);
            if (!supported(width, height, fps)) throw new IllegalArgumentException("This device cannot encode that resolution/FPS. Choose a lower setting.");
            Intent consent = intent.getParcelableExtra("consent");
            if (consent == null) throw new IllegalArgumentException("Screen capture consent missing");
            projection = getSystemService(MediaProjectionManager.class).getMediaProjection(Activity.RESULT_OK, consent);
            projection.registerCallback(new MediaProjection.Callback() {
                @Override public void onStop() { stopSelf(); }
            }, new Handler(getMainLooper()));
            recorder = new MediaRecorder();
            recorder.setVideoSource(MediaRecorder.VideoSource.SURFACE);
            recorder.setOutputFormat(MediaRecorder.OutputFormat.MPEG_4);
            String name = "Volt-" + System.currentTimeMillis() + ".mp4";
            if (Build.VERSION.SDK_INT >= 29) {
                ContentValues values = new ContentValues();
                values.put(MediaStore.Video.Media.DISPLAY_NAME, name);
                values.put(MediaStore.Video.Media.MIME_TYPE, "video/mp4");
                values.put(MediaStore.Video.Media.RELATIVE_PATH, "Movies/Volt Plus");
                values.put(MediaStore.Video.Media.IS_PENDING, 1);
                uri = getContentResolver().insert(MediaStore.Video.Media.EXTERNAL_CONTENT_URI, values);
                if (uri == null) throw new java.io.IOException("Cannot create recording");
                output = getContentResolver().openFileDescriptor(uri, "w");
                if (output == null) throw new java.io.IOException("Cannot open recording");
                recorder.setOutputFile(output.getFileDescriptor());
            } else {
                File dir = getExternalFilesDir(Environment.DIRECTORY_MOVIES);
                if (dir == null) throw new java.io.IOException("Movie storage unavailable");
                legacy = new File(dir, name); recorder.setOutputFile(legacy.getPath());
            }
            recorder.setVideoEncoder(MediaRecorder.VideoEncoder.H264);
            recorder.setVideoSize(width, height); recorder.setVideoFrameRate(fps);
            recorder.setVideoEncodingBitRate((int)Math.min(80000000L, (long)width * height * fps / 5));
            recorder.setOnErrorListener((r, what, extra) -> stopSelf());
            recorder.prepare();
            display = projection.createVirtualDisplay("Volt recording", width, height,
                    getResources().getDisplayMetrics().densityDpi, DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR,
                    recorder.getSurface(), null, null);
            recorder.start(); started = true; active = true;
            Toast.makeText(this, "Recording started (controls included)", Toast.LENGTH_SHORT).show();
        } catch (Exception error) {
            Toast.makeText(this, "Recording failed: " + error.getMessage(), Toast.LENGTH_LONG).show();
            stopSelf();
        }
        return START_NOT_STICKY;
    }

    static boolean supported(int width, int height, int fps) {
        if (width < 2 || width > 4096 || height < 2 || height > 4096 || fps < 30 || fps > 144) return false;
        for (MediaCodecInfo codec : new MediaCodecList(MediaCodecList.REGULAR_CODECS).getCodecInfos()) {
            if (!codec.isEncoder()) continue;
            if (Build.VERSION.SDK_INT >= 29 ? !codec.isHardwareAccelerated()
                    : codec.getName().startsWith("OMX.google.") || codec.getName().startsWith("c2.android.")) continue;
            try {
                MediaCodecInfo.CodecCapabilities caps = codec.getCapabilitiesForType("video/avc");
                if (caps.isFormatSupported(MediaFormat.createVideoFormat("video/avc", width, height))
                        && caps.getVideoCapabilities().areSizeAndRateSupported(width, height, fps)) return true;
            } catch (IllegalArgumentException ignored) { }
        }
        return false;
    }

    private void finishRecording() {
        instance = null;
        active = false;
        boolean valid = false;
        if (recorder != null) {
            if (started) { try { recorder.stop(); valid = true; } catch (RuntimeException ignored) { } }
            recorder.release(); recorder = null;
        }
        if (display != null) { display.release(); display = null; }
        if (projection != null) { projection.stop(); projection = null; }
        if (output != null) { try { output.close(); } catch (java.io.IOException ignored) { } }
        if (uri != null) {
            if (valid && Build.VERSION.SDK_INT >= 29) {
                ContentValues values = new ContentValues(); values.put(MediaStore.Video.Media.IS_PENDING, 0);
                getContentResolver().update(uri, values, null, null);
            } else if (!valid) getContentResolver().delete(uri, null, null);
        }
        if (legacy != null && !valid) legacy.delete();
        if (valid) Toast.makeText(this, Build.VERSION.SDK_INT >= 29 ? "Saved to Movies/Volt Plus" : "Saved in app Movies folder", Toast.LENGTH_LONG).show();
        uri = null; legacy = null; output = null; started = false;
        stopForeground(true);
    }
    @Override public void onDestroy() { finishRecording(); super.onDestroy(); }
}
