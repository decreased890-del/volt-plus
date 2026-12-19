package io.github.juanluci.starling;

import android.app.Activity;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.hardware.display.DisplayManager;
import android.hardware.display.VirtualDisplay;
import android.media.MediaCodecInfo;
import android.media.MediaCodecList;
import android.media.MediaFormat;
import android.media.MediaRecorder;
import android.media.projection.MediaProjection;
import android.media.projection.MediaProjectionManager;
import android.net.Uri;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.ParcelFileDescriptor;
import android.provider.MediaStore;
import android.widget.Toast;
import java.io.File;

/**
 * Foreground service keeping audio-enabled {@link GameRecording} alive and holding the
 * {@link MediaProjection} token required by Android 10+ {@code AudioPlaybackCaptureConfiguration}.
 *
 * <p>In normal Volt recording ({@link #EXTRA_AUDIO_ONLY}), video frames continue to come directly
 * from the renderer's hardware {@code MediaCodec} input surface (preserving both With Controls and
 * Without Controls / Clean modes) while this service owns only the foreground notification and
 * {@link MediaProjection} handle.
 */
public final class GameRecordingService extends Service {
    static final String STOP = "io.github.juanluci.starling.STOP_RECORDING";
    static final String EXTRA_AUDIO_ONLY = "audio_only";
    static final String EXTRA_AUDIO_MODE = "audio_mode";

    private MediaProjection projection;
    private VirtualDisplay display;
    private MediaRecorder recorder;
    private ParcelFileDescriptor output;
    private Uri uri;
    private File legacy;
    private boolean started;
    private boolean audioOnly;
    private static GameRecordingService instance;
    static volatile boolean active;

    static void finishNow() {
        GameRecordingService svc = instance;
        if (svc != null) {
            svc.finishRecording();
        }
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        if (intent == null || STOP.equals(intent.getAction())) {
            if (GameRecording.isActive()) {
                GameRecording.stopNow();
            }
            stopSelf();
            return START_NOT_STICKY;
        }
        if (active) {
            return START_NOT_STICKY;
        }
        instance = this;
        audioOnly = intent.getBooleanExtra(EXTRA_AUDIO_ONLY, false);
        int audioMode = intent.getIntExtra(EXTRA_AUDIO_MODE, GameRecording.AUDIO_NONE);
        Intent consent = intent.getParcelableExtra("consent");
        boolean needsProjection = !audioOnly || (consent != null && Build.VERSION.SDK_INT >= 29);
        boolean needsMic = audioOnly && audioMode == GameRecording.AUDIO_MIC_AND_GAME;

        NotificationManager notifications = getSystemService(NotificationManager.class);
        if (notifications != null) {
            notifications.createNotificationChannel(new NotificationChannel(
                    "recording", "Game recording", NotificationManager.IMPORTANCE_LOW));
        }
        Intent stop = new Intent(this, GameRecordingService.class).setAction(STOP);
        PendingIntent action = PendingIntent.getService(
                this, 0, stop, PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
        String subtitle = audioMode == GameRecording.AUDIO_MIC_AND_GAME
                ? "Recording gameplay with mic + game audio"
                : audioMode == GameRecording.AUDIO_GAME
                        ? "Recording gameplay with in-game audio"
                        : "Silent video • on-screen controls included";
        Notification notification = new Notification.Builder(this, "recording")
                .setSmallIcon(android.R.drawable.presence_video_online)
                .setContentTitle("Volt+ Recording")
                .setContentText(subtitle)
                .setOngoing(true)
                .addAction(new Notification.Action.Builder(null, "Stop", action).build())
                .build();

        try {
            if (Build.VERSION.SDK_INT >= 30) {
                int fgsType = 0;
                if (needsProjection) {
                    fgsType |= ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION;
                }
                if (needsMic) {
                    fgsType |= ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE;
                }
                if (fgsType == 0) {
                    fgsType = ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION;
                }
                startForeground(41, notification, fgsType);
            } else if (Build.VERSION.SDK_INT >= 29) {
                startForeground(41, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION);
            } else {
                startForeground(41, notification);
            }
        } catch (Throwable error) {
            String msg = "Could not start recording service: " + error.getMessage();
            if (audioOnly) {
                GameRecording.onAudioServiceFailed(msg);
            } else {
                Toast.makeText(this, msg, Toast.LENGTH_LONG).show();
            }
            stopSelf();
            return START_NOT_STICKY;
        }

        if (audioOnly) {
            try {
                if (consent != null && Build.VERSION.SDK_INT >= 29) {
                    MediaProjectionManager mgr = getSystemService(MediaProjectionManager.class);
                    if (mgr != null) {
                        projection = mgr.getMediaProjection(Activity.RESULT_OK, consent);
                        if (projection != null) {
                            projection.registerCallback(new MediaProjection.Callback() {
                                @Override
                                public void onStop() {
                                    if (GameRecording.isActive()) {
                                        GameRecording.stopNow();
                                    }
                                    stopSelf();
                                }
                            }, new Handler(getMainLooper()));
                        }
                    }
                }
                active = true;
                GameRecording.onAudioServiceReady(this, projection, audioMode);
            } catch (Throwable error) {
                GameRecording.onAudioServiceFailed(
                        "Audio capture failed: " + error.getMessage());
                stopSelf();
            }
            return START_NOT_STICKY;
        }

        // Legacy VirtualDisplay fallback (unused by Volt's direct GPU surface path).
        try {
            int width = intent.getIntExtra("width", 1280);
            int height = intent.getIntExtra("height", 720);
            int fps = intent.getIntExtra("fps", 30);
            if (!supported(width, height, fps)) {
                throw new IllegalArgumentException(
                        "This device cannot encode that resolution/FPS. Choose a lower setting.");
            }
            if (consent == null) {
                throw new IllegalArgumentException("Screen capture consent missing");
            }
            MediaProjectionManager mgr = getSystemService(MediaProjectionManager.class);
            projection = mgr != null ? mgr.getMediaProjection(Activity.RESULT_OK, consent) : null;
            if (projection == null) {
                throw new IllegalStateException("MediaProjection unavailable");
            }
            projection.registerCallback(new MediaProjection.Callback() {
                @Override
                public void onStop() {
                    stopSelf();
                }
            }, new Handler(getMainLooper()));
            recorder = new MediaRecorder();
            recorder.setVideoSource(MediaRecorder.VideoSource.SURFACE);
            recorder.setOutputFormat(MediaRecorder.OutputFormat.MPEG_4);
            String name = "Volt-" + System.currentTimeMillis() + ".mp4";
            File dir = GameRecording.recordingsDir(this);
            if (!dir.isDirectory() && !dir.mkdirs()) {
                throw new java.io.IOException("Recordings folder unavailable");
            }
            legacy = new File(dir, name);
            recorder.setOutputFile(legacy.getPath());
            recorder.setVideoEncoder(MediaRecorder.VideoEncoder.H264);
            recorder.setVideoSize(width, height);
            recorder.setVideoFrameRate(fps);
            recorder.setVideoEncodingBitRate((int) Math.min(80000000L, (long) width * height * fps / 5));
            recorder.setOnErrorListener((r, what, extra) -> stopSelf());
            recorder.prepare();
            display = projection.createVirtualDisplay(
                    "Volt recording",
                    width,
                    height,
                    getResources().getDisplayMetrics().densityDpi,
                    DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR,
                    recorder.getSurface(),
                    null,
                    null);
            recorder.start();
            started = true;
            active = true;
            Toast.makeText(this, "Recording started (controls included)", Toast.LENGTH_SHORT).show();
        } catch (Exception error) {
            Toast.makeText(this, "Recording failed: " + error.getMessage(), Toast.LENGTH_LONG).show();
            stopSelf();
        }
        return START_NOT_STICKY;
    }

    static boolean supported(int width, int height, int fps) {
        if (width < 2 || width > 4096 || height < 2 || height > 4096 || fps < 30 || fps > 144) {
            return false;
        }
        for (MediaCodecInfo codec : new MediaCodecList(MediaCodecList.REGULAR_CODECS).getCodecInfos()) {
            if (!codec.isEncoder()) continue;
            if (Build.VERSION.SDK_INT >= 29
                    ? !codec.isHardwareAccelerated()
                    : codec.getName().startsWith("OMX.google.")
                            || codec.getName().startsWith("c2.android.")) {
                continue;
            }
            try {
                MediaCodecInfo.CodecCapabilities caps = codec.getCapabilitiesForType("video/avc");
                if (caps.isFormatSupported(MediaFormat.createVideoFormat("video/avc", width, height))
                        && caps.getVideoCapabilities().areSizeAndRateSupported(width, height, fps)) {
                    return true;
                }
            } catch (IllegalArgumentException ignored) {
            }
        }
        return false;
    }

    private void finishRecording() {
        instance = null;
        active = false;
        boolean valid = false;
        if (recorder != null) {
            if (started) {
                try {
                    recorder.stop();
                    valid = true;
                } catch (RuntimeException ignored) {
                }
            }
            recorder.release();
            recorder = null;
        }
        if (display != null) {
            display.release();
            display = null;
        }
        if (projection != null) {
            try {
                projection.stop();
            } catch (Throwable ignored) {
            }
            projection = null;
        }
        if (output != null) {
            try {
                output.close();
            } catch (java.io.IOException ignored) {
            }
            output = null;
        }
        if (!audioOnly) {
            if (uri != null) {
                if (valid && Build.VERSION.SDK_INT >= 29) {
                    android.content.ContentValues values = new android.content.ContentValues();
                    values.put(MediaStore.Video.Media.IS_PENDING, 0);
                    getContentResolver().update(uri, values, null, null);
                } else if (!valid) {
                    getContentResolver().delete(uri, null, null);
                }
            }
            if (legacy != null && !valid) {
                legacy.delete();
            }
            if (valid) {
                Toast.makeText(
                        this,
                        "Saved to recordings/" + (legacy != null ? legacy.getName() : ""),
                        Toast.LENGTH_LONG).show();
            }
        }
        uri = null;
        legacy = null;
        started = false;
        audioOnly = false;
        try {
            stopForeground(true);
        } catch (Throwable ignored) {
        }
    }

    @Override
    public void onDestroy() {
        finishRecording();
        super.onDestroy();
    }
}
