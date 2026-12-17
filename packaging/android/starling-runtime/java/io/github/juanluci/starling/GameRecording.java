package io.github.juanluci.starling;

import android.Manifest;
import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.media.AudioAttributes;
import android.media.AudioFormat;
import android.media.AudioPlaybackCaptureConfiguration;
import android.media.AudioRecord;
import android.media.MediaCodec;
import android.media.MediaCodecInfo;
import android.media.MediaCodecList;
import android.media.MediaExtractor;
import android.media.MediaFormat;
import android.media.MediaMuxer;
import android.media.MediaRecorder;
import android.media.MediaScannerConnection;
import android.media.projection.MediaProjection;
import android.media.projection.MediaProjectionManager;
import android.os.Build;
import android.util.DisplayMetrics;
import android.view.Surface;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.lang.ref.WeakReference;
import java.nio.ByteBuffer;
import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.Locale;

/**
 * Hardware-accelerated, zero-readback gameplay recorder backed by {@link MediaCodec} (H.264
 * surface input) and {@link MediaMuxer}, with optional AAC audio capture:
 *
 * <ul>
 *   <li>{@link #AUDIO_NONE} (0): silent video, no runtime permission or capture prompt required.
 *   <li>{@link #AUDIO_GAME} (1): internal game audio via {@link AudioPlaybackCaptureConfiguration}
 *       (Android 10+ with {@code RECORD_AUDIO} and {@code MediaProjection} consent).
 *   <li>{@link #AUDIO_MIC_AND_GAME} (2): microphone mixed with internal game audio (or microphone
 *       alone on Android 8-9 where playback capture is unavailable).
 * </ul>
 *
 * <p>Video frames are always blitted directly from the renderer into {@link #surface()} on the GPU,
 * so both With Controls and Without Controls (Clean) work identically across every audio mode.
 */
final class GameRecording {
    static final int REQUEST = 4207;
    static final int REQUEST_AUDIO = 4208;

    static final int AUDIO_NONE = 0;
    static final int AUDIO_GAME = 1;
    static final int AUDIO_MIC_AND_GAME = 2;

    private static final String MIME = MediaFormat.MIMETYPE_VIDEO_AVC;
    private static final String AUDIO_MIME = MediaFormat.MIMETYPE_AUDIO_AAC;
    private static final int AUDIO_SAMPLE_RATE = 44_100;
    private static final int AUDIO_CHANNELS = 1;
    private static final int AUDIO_BITRATE = 128_000;
    private static final String PREFS = "volt-recording";

    private static MediaCodec codec;
    private static MediaMuxer muxer;
    private static Surface inputSurface;
    private static Thread drainThread;
    private static File finalOutputFile;
    private static File videoFile;
    private static AudioCapture audioCapture;
    private static Context appContext;
    private static WeakReference<Activity> pendingActivity = new WeakReference<>(null);
    private static int trackIndex = -1;
    private static boolean muxerStarted;
    private static boolean usingAudioService;
    private static volatile boolean active;
    private static volatile boolean pending;
    private static volatile boolean stopping;
    private static volatile long stopRequestedAtMs;
    private static volatile boolean includeControls = true;
    private static volatile int activeWidth;
    private static volatile int activeHeight;
    private static volatile int activeFps;
    private static volatile int activeAudioMode = AUDIO_NONE;
    private static volatile int wantedQuality = 720;
    private static volatile int wantedFps = 60;
    private static volatile int wantedAudioMode = AUDIO_NONE;
    private static volatile long startedAtMs;
    private static volatile long encodedFrames;
    private static volatile String lastPhase = "idle";
    private static volatile String lastMessage = "";

    private final Activity activity;

    GameRecording(Activity activity) {
        this.activity = activity;
        SharedPreferences prefs = activity.getSharedPreferences(PREFS, 0);
        wantedQuality = sanitizeQuality(prefs.getInt("quality", 720));
        wantedFps = sanitizeFps(prefs.getInt("fps", 60));
        includeControls = prefs.getBoolean("with_controls", false);
        wantedAudioMode = sanitizeAudioMode(prefs.getInt("audio_mode", AUDIO_NONE));
    }

    static boolean isPending() {
        return pending;
    }

    static int sanitizeAudioMode(int mode) {
        if (mode == AUDIO_GAME || mode == AUDIO_MIC_AND_GAME) {
            return mode;
        }
        return AUDIO_NONE;
    }

    static int sanitizeQuality(int q) {
        switch (q) {
            case 480:
            case 720:
            case 1080:
            case 1440:
                return q;
            default:
                return 720;
        }
    }

    static int sanitizeFps(int f) {
        switch (f) {
            case 30:
            case 60:
            case 90:
            case 120:
            case 144:
                return f;
            default:
                return 60;
        }
    }

    static File recordingsDir(Context context) {
        String selected = StarlingActivity.playerFolder(context);
        File base = selected != null ? new File(selected) : context.getFilesDir();
        File dir = new File(base, "recordings");
        if (!dir.isDirectory()) {
            dir.mkdirs();
        }
        return dir;
    }

    static synchronized Surface surface() {
        return active && !stopping ? inputSurface : null;
    }

    static boolean isActive() {
        return active && !stopping;
    }

    static boolean withControls() {
        return includeControls;
    }

    static int width() {
        return activeWidth;
    }

    static int height() {
        return activeHeight;
    }

    static int fps() {
        return activeFps;
    }

    static String start(Activity activity, int quality, int fps, boolean withControls) {
        return start(activity, quality, fps, withControls, AUDIO_NONE);
    }

    static synchronized String start(
            Activity activity, int quality, int fps, boolean withControls, int audioMode) {
        if (active) {
            return "ok;" + activeWidth + "x" + activeHeight + ";" + activeFps;
        }
        if (pending) {
            return "pending;Waiting for recording permission...";
        }
        wantedQuality = sanitizeQuality(quality);
        wantedFps = sanitizeFps(fps);
        includeControls = withControls;
        wantedAudioMode = sanitizeAudioMode(audioMode);
        activity.getSharedPreferences(PREFS, 0)
                .edit()
                .putInt("quality", wantedQuality)
                .putInt("fps", wantedFps)
                .putBoolean("with_controls", includeControls)
                .putInt("audio_mode", wantedAudioMode)
                .apply();

        if (wantedAudioMode == AUDIO_NONE) {
            return beginEncoderLocked(activity, activity.getApplicationContext(), null, AUDIO_NONE);
        }
        if (wantedAudioMode == AUDIO_GAME && Build.VERSION.SDK_INT < 29) {
            lastPhase = "error";
            lastMessage = "In-game audio capture requires Android 10 or newer";
            return "error;" + lastMessage;
        }

        pendingActivity = new WeakReference<>(activity);
        appContext = activity.getApplicationContext();
        pending = true;
        lastPhase = "pending";
        if (activity.checkSelfPermission(Manifest.permission.RECORD_AUDIO)
                != PackageManager.PERMISSION_GRANTED) {
            lastMessage = "Allow microphone/audio permission to start recording";
            final Activity act = activity;
            act.runOnUiThread(() -> {
                try {
                    act.requestPermissions(new String[]{Manifest.permission.RECORD_AUDIO}, REQUEST_AUDIO);
                } catch (Throwable error) {
                    onAudioServiceFailed("Permission request failed: " + shorter(error));
                }
            });
            return "pending;" + lastMessage;
        }

        return continueAfterAudioPermissionLocked(activity);
    }

    void onPermissionResult(int[] grantResults) {
        synchronized (GameRecording.class) {
            if (!pending) {
                return;
            }
            boolean granted = grantResults != null
                    && grantResults.length > 0
                    && grantResults[0] == PackageManager.PERMISSION_GRANTED;
            if (!granted) {
                pending = false;
                lastPhase = "error";
                lastMessage = "Audio permission denied";
                return;
            }
            Activity act = pendingActivity.get();
            if (act == null || act.isFinishing()) {
                act = this.activity;
            }
            continueAfterAudioPermissionLocked(act);
        }
    }

    private static String continueAfterAudioPermissionLocked(Activity act) {
        if (Build.VERSION.SDK_INT >= 29
                && (wantedAudioMode == AUDIO_GAME || wantedAudioMode == AUDIO_MIC_AND_GAME)) {
            MediaProjectionManager mgr = act.getSystemService(MediaProjectionManager.class);
            if (mgr != null) {
                lastMessage = "Confirm audio capture prompt to start recording";
                final Activity target = act;
                target.runOnUiThread(() -> {
                    try {
                        target.startActivityForResult(mgr.createScreenCaptureIntent(), REQUEST);
                    } catch (Throwable error) {
                        onAudioServiceFailed("Capture prompt failed: " + shorter(error));
                    }
                });
                return "pending;" + lastMessage;
            }
        }
        // Android 8-9 Mic + audio fallback: start foreground service with mic only (no projection).
        startAudioService(act, null, wantedAudioMode);
        lastMessage = "Starting audio recorder...";
        return "pending;" + lastMessage;
    }

    void result(int code, Intent consent) {
        synchronized (GameRecording.class) {
            if (!pending) {
                return;
            }
            if (code != Activity.RESULT_OK || consent == null) {
                pending = false;
                lastPhase = "error";
                lastMessage = "Audio capture permission cancelled";
                return;
            }
            Activity act = pendingActivity.get();
            if (act == null || act.isFinishing()) {
                act = this.activity;
            }
            startAudioService(act, consent, wantedAudioMode);
            lastMessage = "Starting audio capture service...";
        }
    }

    private static void startAudioService(Activity act, Intent consent, int audioMode) {
        Intent start = new Intent(act, GameRecordingService.class)
                .putExtra(GameRecordingService.EXTRA_AUDIO_ONLY, true)
                .putExtra(GameRecordingService.EXTRA_AUDIO_MODE, audioMode);
        if (consent != null) {
            start.putExtra("consent", consent);
        }
        usingAudioService = true;
        try {
            if (Build.VERSION.SDK_INT >= 26) {
                act.startForegroundService(start);
            } else {
                act.startService(start);
            }
        } catch (Throwable error) {
            usingAudioService = false;
            onAudioServiceFailed("Could not start audio service: " + shorter(error));
        }
    }

    static synchronized void onAudioServiceReady(
            Context serviceCtx, MediaProjection projection, int audioMode) {
        if (!pending) {
            if (projection != null) {
                try {
                    projection.stop();
                } catch (Throwable ignored) {
                }
            }
            GameRecordingService.finishNow();
            serviceCtx.stopService(new Intent(serviceCtx, GameRecordingService.class));
            return;
        }
        pending = false;
        Activity act = pendingActivity.get();
        String res = beginEncoderLocked(act, serviceCtx.getApplicationContext(), projection, audioMode);
        if (!res.startsWith("ok;")) {
            usingAudioService = false;
            GameRecordingService.finishNow();
            serviceCtx.stopService(new Intent(serviceCtx, GameRecordingService.class));
        }
    }

    static synchronized void onAudioServiceFailed(String message) {
        pending = false;
        usingAudioService = false;
        if (!active) {
            lastPhase = "error";
            lastMessage = message != null && !message.isEmpty() ? message : "Audio capture failed";
        }
    }

    private static String beginEncoderLocked(
            Activity activity, Context ctx, MediaProjection projection, int audioMode) {
        pending = false;
        DisplayMetrics metrics = new DisplayMetrics();
        if (activity != null) {
            activity.getWindowManager().getDefaultDisplay().getRealMetrics(metrics);
        } else {
            DisplayMetrics dm = ctx.getResources().getDisplayMetrics();
            metrics.widthPixels = dm.widthPixels;
            metrics.heightPixels = dm.heightPixels;
        }
        int dispW = Math.max(2, metrics.widthPixels);
        int dispH = Math.max(2, metrics.heightPixels);
        int targetH;
        int targetW;
        if (dispW >= dispH) {
            targetH = wantedQuality;
            targetW = (int) Math.round((double) wantedQuality * dispW / dispH);
        } else {
            targetW = wantedQuality;
            targetH = (int) Math.round((double) wantedQuality * dispH / dispW);
        }
        targetW = align16(targetW);
        targetH = align16(targetH);

        EncoderChoice choice = chooseEncoder(targetW, targetH, wantedFps);
        if (choice == null) {
            lastPhase = "error";
            lastMessage = "No hardware H.264 encoder fits " + targetW + "x" + targetH + " @" + wantedFps;
            return "error;" + lastMessage;
        }

        File dir = recordingsDir(ctx);
        if (!dir.isDirectory() && !dir.mkdirs()) {
            lastPhase = "error";
            lastMessage = "Could not create recordings folder";
            return "error;" + lastMessage;
        }
        String stamp = new SimpleDateFormat("yyyyMMdd-HHmmss", Locale.US).format(new Date());
        String modeTag = includeControls ? "hud" : "clean";
        String audioTag = audioMode == AUDIO_GAME
                ? "-game"
                : audioMode == AUDIO_MIC_AND_GAME ? "-micaudio" : "";
        File out = new File(dir, "volt-" + stamp + "-" + choice.height + "p" + choice.fps
                + "-" + modeTag + audioTag + ".mp4");
        File vid = audioMode == AUDIO_NONE
                ? out
                : new File(ctx.getCacheDir(), "volt-rec-video-" + stamp + ".mp4");

        MediaCodec enc = null;
        Surface surf = null;
        MediaMuxer mux = null;
        AudioCapture cap = null;
        try {
            MediaFormat fmt = MediaFormat.createVideoFormat(MIME, choice.width, choice.height);
            fmt.setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatSurface);
            fmt.setInteger(MediaFormat.KEY_BIT_RATE, chooseBitrate(choice.width, choice.height, choice.fps));
            fmt.setInteger(MediaFormat.KEY_FRAME_RATE, choice.fps);
            fmt.setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 2);
            fmt.setInteger(MediaFormat.KEY_PRIORITY, 0);
            if (Build.VERSION.SDK_INT >= 29) {
                fmt.setInteger(MediaFormat.KEY_BITRATE_MODE, MediaCodecInfo.EncoderCapabilities.BITRATE_MODE_VBR);
            }
            enc = choice.name != null
                    ? MediaCodec.createByCodecName(choice.name)
                    : MediaCodec.createEncoderByType(MIME);
            if (Build.VERSION.SDK_INT >= 29) {
                fmt.setInteger(MediaFormat.KEY_MAX_B_FRAMES, 0);
            }
            try {
                enc.configure(fmt, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE);
            } catch (Throwable configErr) {
                if (Build.VERSION.SDK_INT >= 29 && fmt.containsKey(MediaFormat.KEY_MAX_B_FRAMES)) {
                    fmt.removeKey(MediaFormat.KEY_MAX_B_FRAMES);
                    enc.reset();
                    enc.configure(fmt, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE);
                } else {
                    throw configErr;
                }
            }
            surf = enc.createInputSurface();
            mux = new MediaMuxer(vid.getAbsolutePath(), MediaMuxer.OutputFormat.MUXER_OUTPUT_MPEG_4);
            enc.start();

            if (audioMode != AUDIO_NONE) {
                File audioTmp = new File(ctx.getCacheDir(), "volt-rec-audio-" + stamp + ".mp4");
                cap = new AudioCapture(audioTmp, projection, audioMode);
                cap.start();
            }
        } catch (Throwable error) {
            if (cap != null) {
                cap.stopAndWait();
                deleteQuietly(cap.file);
            }
            closeQuietly(enc, surf, mux);
            deleteQuietly(vid);
            lastPhase = "error";
            lastMessage = shorter(error);
            return "error;" + lastMessage;
        }

        codec = enc;
        inputSurface = surf;
        muxer = mux;
        finalOutputFile = out;
        videoFile = vid;
        audioCapture = cap;
        appContext = ctx;
        trackIndex = -1;
        muxerStarted = false;
        activeWidth = choice.width;
        activeHeight = choice.height;
        activeFps = choice.fps;
        activeAudioMode = audioMode;
        encodedFrames = 0L;
        startedAtMs = System.currentTimeMillis();
        stopping = false;
        active = true;
        lastPhase = "recording";
        lastMessage = choice.width + "x" + choice.height + " @" + choice.fps
                + (includeControls ? " (with controls)" : " (no controls)");

        Thread worker = new Thread(GameRecording::drainLoop, "Volt-Recorder");
        worker.setPriority(Thread.NORM_PRIORITY + 1);
        worker.setDaemon(true);
        drainThread = worker;
        worker.start();
        return "ok;" + activeWidth + "x" + activeHeight + ";" + activeFps;
    }

    static void stopNow() {
        stop();
    }

    static String stop() {
        MediaCodec enc;
        Thread worker;
        AudioCapture cap;
        boolean stopService;
        Context ctx;
        synchronized (GameRecording.class) {
            if (!active) {
                pending = false;
                return lastPhase + ";" + lastMessage;
            }
            stopping = true;
            stopRequestedAtMs = System.currentTimeMillis();
            enc = codec;
            worker = drainThread;
            drainThread = null;
            cap = audioCapture;
            audioCapture = null;
            stopService = usingAudioService;
            usingAudioService = false;
            ctx = appContext;
        }
        if (enc != null) {
            try {
                enc.signalEndOfInputStream();
            } catch (Throwable ignored) {
            }
        }
        if (cap != null) {
            cap.signalStop();
        }
        if (worker != null && worker != Thread.currentThread()) {
            try {
                worker.join(3500);
            } catch (InterruptedException ignored) {
                Thread.currentThread().interrupt();
            }
        }
        if (cap != null) {
            cap.stopAndWait();
        }
        if (stopService) {
            GameRecordingService.finishNow();
            if (ctx != null) {
                try {
                    ctx.stopService(new Intent(ctx, GameRecordingService.class));
                } catch (Throwable ignored) {
                }
            }
        }

        File vid;
        File out;
        boolean ok;
        synchronized (GameRecording.class) {
            closeQuietly(codec, inputSurface, null);
            boolean muxStopped = false;
            if (muxer != null) {
                if (muxerStarted) {
                    try {
                        muxer.stop();
                        muxStopped = true;
                    } catch (Throwable error) {
                        lastPhase = "error";
                        lastMessage = "Could not finalize video: " + shorter(error);
                    }
                }
                try {
                    muxer.release();
                } catch (Throwable ignored) {
                }
            }
            vid = videoFile;
            out = finalOutputFile;
            ok = muxStopped && vid != null && vid.isFile() && vid.length() > 0 && encodedFrames > 0;
            codec = null;
            inputSurface = null;
            muxer = null;
            videoFile = null;
            finalOutputFile = null;
            trackIndex = -1;
            muxerStarted = false;
            active = false;
            pending = false;
            stopping = false;
        }

        String note = "";
        if (ok && out != null && vid != null && !vid.equals(out)) {
            File aud = cap != null ? cap.file : null;
            boolean merged = false;
            if (aud != null && aud.isFile() && aud.length() > 0 && cap.encodedFrames > 0) {
                try {
                    merged = mergeVideoAndAudio(vid, aud, out);
                    if (merged && cap.fallbackNote != null) {
                        note = " (" + cap.fallbackNote + ")";
                    }
                } catch (Throwable ignored) {
                    merged = false;
                }
            }
            if (!merged) {
                deleteQuietly(out);
                if (!vid.renameTo(out)) {
                    try {
                        copyFile(vid, out);
                    } catch (IOException error) {
                        ok = false;
                        lastPhase = "error";
                        lastMessage = "Could not save video: " + shorter(error);
                    }
                }
                if (ok) {
                    note = cap != null && cap.fallbackNote != null
                            ? " (" + cap.fallbackNote + ")"
                            : " (video only — audio unavailable)";
                }
            }
            deleteQuietly(vid);
            if (aud != null) {
                deleteQuietly(aud);
            }
        } else {
            if (!ok) {
                deleteQuietly(vid);
                deleteQuietly(out);
            }
            if (cap != null) {
                deleteQuietly(cap.file);
            }
        }

        synchronized (GameRecording.class) {
            if (ok && out != null) {
                lastPhase = "saved";
                lastMessage = "recordings/" + out.getName() + note;
            } else if (!"error".equals(lastPhase)) {
                lastPhase = "idle";
                lastMessage = "No frames captured";
            }
        }
        if (ok && ctx != null && out != null) {
            try {
                MediaScannerConnection.scanFile(
                        ctx, new String[]{out.getAbsolutePath()}, new String[]{"video/mp4"}, null);
            } catch (Throwable ignored) {
            }
        }
        return lastPhase + ";" + lastMessage;
    }

    static String status() {
        if (active && !stopping) {
            long elapsed = Math.max(0L, System.currentTimeMillis() - startedAtMs);
            return "recording;" + elapsed + ";" + activeWidth + "x" + activeHeight + ";"
                    + activeFps + ";" + (includeControls ? "1" : "0") + ";" + activeAudioMode;
        }
        if (pending) {
            return "pending;" + lastMessage;
        }
        return lastPhase + ";" + lastMessage;
    }

    static String prefs() {
        return wantedQuality + ";" + wantedFps + ";" + (includeControls ? "1" : "0") + ";" + wantedAudioMode;
    }

    private static void drainLoop() {
        MediaCodec.BufferInfo info = new MediaCodec.BufferInfo();
        long firstPtsUs = Long.MIN_VALUE;
        long lastPtsUs = -1L;
        while (true) {
            MediaCodec enc;
            synchronized (GameRecording.class) {
                enc = codec;
            }
            if (enc == null) {
                break;
            }
            int outIndex;
            try {
                outIndex = enc.dequeueOutputBuffer(info, 25_000L);
            } catch (Throwable error) {
                if (!stopping) {
                    lastPhase = "error";
                    lastMessage = shorter(error);
                }
                break;
            }
            if (outIndex == MediaCodec.INFO_TRY_AGAIN_LATER) {
                if (stopping) {
                    long elapsed = System.currentTimeMillis() - stopRequestedAtMs;
                    if (elapsed >= 1500L) {
                        break;
                    }
                }
                continue;
            }
            if (outIndex == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED) {
                synchronized (GameRecording.class) {
                    if (muxer != null && !muxerStarted) {
                        trackIndex = muxer.addTrack(enc.getOutputFormat());
                        muxer.start();
                        muxerStarted = true;
                    }
                }
                continue;
            }
            if (outIndex < 0) {
                continue;
            }
            try {
                ByteBuffer buf = enc.getOutputBuffer(outIndex);
                boolean config = (info.flags & MediaCodec.BUFFER_FLAG_CODEC_CONFIG) != 0;
                if (!config && buf != null && info.size > 0) {
                    synchronized (GameRecording.class) {
                        if (muxer != null && muxerStarted && trackIndex >= 0) {
                            long pts = info.presentationTimeUs;
                            if (firstPtsUs == Long.MIN_VALUE) {
                                firstPtsUs = pts;
                            }
                            long norm = Math.max(0L, pts - firstPtsUs);
                            if (norm <= lastPtsUs) {
                                norm = lastPtsUs + Math.max(1L, 1_000_000L / Math.max(30, activeFps));
                            }
                            lastPtsUs = norm;
                            info.presentationTimeUs = norm;
                            buf.position(info.offset);
                            buf.limit(info.offset + info.size);
                            muxer.writeSampleData(trackIndex, buf, info);
                            encodedFrames++;
                        }
                    }
                }
            } catch (Throwable error) {
                if (!stopping) {
                    lastPhase = "error";
                    lastMessage = shorter(error);
                }
                break;
            } finally {
                try {
                    enc.releaseOutputBuffer(outIndex, false);
                } catch (Throwable ignored) {
                }
            }
            if ((info.flags & MediaCodec.BUFFER_FLAG_END_OF_STREAM) != 0) {
                break;
            }
        }
    }

    /** Captures internal game audio and/or microphone PCM and encodes it to AAC in a staged MP4. */
    private static final class AudioCapture {
        final File file;
        private final MediaProjection projection;
        private final int mode;
        private AudioRecord gameRecord;
        private AudioRecord micRecord;
        private MediaCodec aac;
        private MediaMuxer aacMuxer;
        private int aacTrack = -1;
        private boolean aacMuxerStarted;
        private Thread thread;
        private volatile boolean stopRequested;
        volatile long encodedFrames;
        volatile String fallbackNote;

        AudioCapture(File file, MediaProjection projection, int mode) {
            this.file = file;
            this.projection = projection;
            this.mode = mode;
        }

        void start() throws IOException {
            int minBuf = AudioRecord.getMinBufferSize(
                    AUDIO_SAMPLE_RATE, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT);
            int bufBytes = Math.max(minBuf * 2, 16_384);

            if ((mode == AUDIO_GAME || mode == AUDIO_MIC_AND_GAME)
                    && projection != null && Build.VERSION.SDK_INT >= 29) {
                try {
                    AudioPlaybackCaptureConfiguration cfg =
                            new AudioPlaybackCaptureConfiguration.Builder(projection)
                                    .addMatchingUsage(AudioAttributes.USAGE_GAME)
                                    .addMatchingUsage(AudioAttributes.USAGE_MEDIA)
                                    .addMatchingUsage(AudioAttributes.USAGE_UNKNOWN)
                                    .build();
                    AudioFormat fmt = new AudioFormat.Builder()
                            .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                            .setSampleRate(AUDIO_SAMPLE_RATE)
                            .setChannelMask(AudioFormat.CHANNEL_IN_MONO)
                            .build();
                    AudioRecord rec = new AudioRecord.Builder()
                            .setAudioFormat(fmt)
                            .setBufferSizeInBytes(bufBytes)
                            .setAudioPlaybackCaptureConfig(cfg)
                            .build();
                    if (rec.getState() == AudioRecord.STATE_INITIALIZED) {
                        gameRecord = rec;
                    } else {
                        rec.release();
                    }
                } catch (Throwable ignored) {
                    gameRecord = null;
                }
            }

            if (mode == AUDIO_MIC_AND_GAME) {
                try {
                    AudioRecord rec = new AudioRecord(
                            MediaRecorder.AudioSource.MIC,
                            AUDIO_SAMPLE_RATE,
                            AudioFormat.CHANNEL_IN_MONO,
                            AudioFormat.ENCODING_PCM_16BIT,
                            bufBytes);
                    if (rec.getState() == AudioRecord.STATE_INITIALIZED) {
                        micRecord = rec;
                    } else {
                        rec.release();
                    }
                } catch (Throwable ignored) {
                    micRecord = null;
                }
            }

            if (mode == AUDIO_MIC_AND_GAME && gameRecord == null && micRecord != null) {
                fallbackNote = "mic only";
            } else if (mode == AUDIO_MIC_AND_GAME && gameRecord != null && micRecord == null) {
                fallbackNote = "game audio only";
            } else if (gameRecord == null && micRecord == null) {
                fallbackNote = "video only — audio unavailable";
                return;
            }

            MediaFormat aacFmt = MediaFormat.createAudioFormat(
                    AUDIO_MIME, AUDIO_SAMPLE_RATE, AUDIO_CHANNELS);
            aacFmt.setInteger(MediaFormat.KEY_AAC_PROFILE, MediaCodecInfo.CodecProfileLevel.AACObjectLC);
            aacFmt.setInteger(MediaFormat.KEY_BIT_RATE, AUDIO_BITRATE);
            aacFmt.setInteger(MediaFormat.KEY_MAX_INPUT_SIZE, 16_384);
            aac = MediaCodec.createEncoderByType(AUDIO_MIME);
            aac.configure(aacFmt, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE);
            aacMuxer = new MediaMuxer(file.getAbsolutePath(), MediaMuxer.OutputFormat.MUXER_OUTPUT_MPEG_4);
            aac.start();

            if (gameRecord != null) {
                gameRecord.startRecording();
            }
            if (micRecord != null) {
                micRecord.startRecording();
            }
            thread = new Thread(this::pump, "Volt-Audio-Recorder");
            thread.setDaemon(true);
            thread.start();
        }

        void signalStop() {
            stopRequested = true;
            if (micRecord != null) {
                try {
                    micRecord.stop();
                } catch (Throwable ignored) {
                }
            }
            if (gameRecord != null) {
                try {
                    gameRecord.stop();
                } catch (Throwable ignored) {
                }
            }
        }

        void stopAndWait() {
            signalStop();
            Thread t = thread;
            thread = null;
            if (t != null && t != Thread.currentThread()) {
                try {
                    t.join(2000);
                } catch (InterruptedException ignored) {
                    Thread.currentThread().interrupt();
                }
            }
            if (micRecord != null) {
                try {
                    micRecord.release();
                } catch (Throwable ignored) {
                }
                micRecord = null;
            }
            if (gameRecord != null) {
                try {
                    gameRecord.release();
                } catch (Throwable ignored) {
                }
                gameRecord = null;
            }
            closeQuietly(aac, null, null);
            boolean aacMuxStopped = false;
            if (aacMuxer != null) {
                if (aacMuxerStarted) {
                    try {
                        aacMuxer.stop();
                        aacMuxStopped = true;
                    } catch (Throwable ignored) {
                    }
                }
                try {
                    aacMuxer.release();
                } catch (Throwable ignored) {
                }
            }
            if (!aacMuxStopped) {
                encodedFrames = 0;
            }
            aac = null;
            aacMuxer = null;
        }

        private void pump() {
            final int frameSamples = 2048;
            short[] primary = new short[frameSamples];
            short[] secondary = new short[frameSamples];
            byte[] pcm = new byte[frameSamples * 2];
            MediaCodec.BufferInfo info = new MediaCodec.BufferInfo();
            long totalSamples = 0L;
            try {
                while (!stopRequested) {
                    int n;
                    if (micRecord != null && gameRecord != null) {
                        // Drive cadence from the mic (always steady); poll playback non-blocking
                        // so silent game passages never stall the capture loop.
                        n = micRecord.read(primary, 0, frameSamples);
                        if (n <= 0) continue;
                        int gn = gameRecord.read(secondary, 0, n, AudioRecord.READ_NON_BLOCKING);
                        for (int i = 0; i < n; i++) {
                            int mixed = primary[i] + (i < gn ? secondary[i] : 0);
                            if (mixed > 32767) mixed = 32767;
                            else if (mixed < -32768) mixed = -32768;
                            primary[i] = (short) mixed;
                        }
                    } else if (gameRecord != null) {
                        n = gameRecord.read(primary, 0, frameSamples);
                        if (n <= 0) continue;
                    } else if (micRecord != null) {
                        n = micRecord.read(primary, 0, frameSamples);
                        if (n <= 0) continue;
                    } else {
                        break;
                    }
                    int bytes = n * 2;
                    for (int i = 0; i < n; i++) {
                        pcm[i * 2] = (byte) (primary[i] & 0xFF);
                        pcm[i * 2 + 1] = (byte) ((primary[i] >> 8) & 0xFF);
                    }
                    long ptsUs = (totalSamples * 1_000_000L) / AUDIO_SAMPLE_RATE;
                    totalSamples += n;
                    int inIdx = aac.dequeueInputBuffer(10_000L);
                    if (inIdx >= 0) {
                        ByteBuffer inBuf = aac.getInputBuffer(inIdx);
                        if (inBuf != null) {
                            inBuf.clear();
                            int count = Math.min(bytes, inBuf.remaining());
                            inBuf.put(pcm, 0, count);
                            aac.queueInputBuffer(inIdx, 0, count, ptsUs, 0);
                        }
                    }
                    drainAac(info, false);
                }
                int inIdx = aac.dequeueInputBuffer(10_000L);
                if (inIdx >= 0) {
                    long ptsUs = (totalSamples * 1_000_000L) / AUDIO_SAMPLE_RATE;
                    aac.queueInputBuffer(inIdx, 0, 0, ptsUs, MediaCodec.BUFFER_FLAG_END_OF_STREAM);
                }
                drainAac(info, true);
            } catch (Throwable ignored) {
            }
        }

        private void drainAac(MediaCodec.BufferInfo info, boolean eos) {
            long timeout = eos ? 10_000L : 0L;
            int eosMisses = 0;
            while (true) {
                int outIdx = aac.dequeueOutputBuffer(info, timeout);
                if (outIdx == MediaCodec.INFO_TRY_AGAIN_LATER) {
                    if (!eos || ++eosMisses >= 20) break;
                    continue;
                }
                eosMisses = 0;
                if (outIdx == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED) {
                    if (!aacMuxerStarted && aacMuxer != null) {
                        aacTrack = aacMuxer.addTrack(aac.getOutputFormat());
                        aacMuxer.start();
                        aacMuxerStarted = true;
                    }
                    continue;
                }
                if (outIdx < 0) break;
                try {
                    ByteBuffer buf = aac.getOutputBuffer(outIdx);
                    boolean cfg = (info.flags & MediaCodec.BUFFER_FLAG_CODEC_CONFIG) != 0;
                    if (!cfg && buf != null && info.size > 0 && aacMuxerStarted && aacTrack >= 0) {
                        buf.position(info.offset);
                        buf.limit(info.offset + info.size);
                        aacMuxer.writeSampleData(aacTrack, buf, info);
                        encodedFrames++;
                    }
                } finally {
                    aac.releaseOutputBuffer(outIdx, false);
                }
                if ((info.flags & MediaCodec.BUFFER_FLAG_END_OF_STREAM) != 0) {
                    break;
                }
            }
        }
    }

    private static boolean mergeVideoAndAudio(File video, File audio, File out) throws IOException {
        MediaExtractor vEx = new MediaExtractor();
        MediaExtractor aEx = new MediaExtractor();
        MediaMuxer mux = null;
        boolean muxStarted = false;
        try {
            vEx.setDataSource(video.getAbsolutePath());
            aEx.setDataSource(audio.getAbsolutePath());
            int vSrc = findTrack(vEx, "video/");
            int aSrc = findTrack(aEx, "audio/");
            if (vSrc < 0 || aSrc < 0) {
                return false;
            }
            vEx.selectTrack(vSrc);
            aEx.selectTrack(aSrc);
            mux = new MediaMuxer(out.getAbsolutePath(), MediaMuxer.OutputFormat.MUXER_OUTPUT_MPEG_4);
            int vDst = mux.addTrack(vEx.getTrackFormat(vSrc));
            int aDst = mux.addTrack(aEx.getTrackFormat(aSrc));
            mux.start();
            muxStarted = true;
            ByteBuffer buf = ByteBuffer.allocateDirect(1024 * 1024);
            MediaCodec.BufferInfo info = new MediaCodec.BufferInfo();
            long lastVideoPts = -1L;
            long lastAudioPts = -1L;
            long maxVideoPtsUs = 0L;
            long videoFrames = 0L;
            boolean vDone = false;
            boolean aDone = false;
            while (!vDone || !aDone) {
                long vPts = vDone ? Long.MAX_VALUE : vEx.getSampleTime();
                if (!vDone && vPts < 0L) {
                    vDone = true;
                    vPts = Long.MAX_VALUE;
                }
                long aPts = aDone ? Long.MAX_VALUE : aEx.getSampleTime();
                if (!aDone && aPts < 0L) {
                    aDone = true;
                    aPts = Long.MAX_VALUE;
                }
                if (vDone && (aDone || (maxVideoPtsUs > 0L && aPts > maxVideoPtsUs + 250_000L))) {
                    break;
                }
                boolean takeVideo = !vDone && (aDone || vPts <= aPts);
                MediaExtractor src = takeVideo ? vEx : aEx;
                int dst = takeVideo ? vDst : aDst;
                int size;
                while (true) {
                    buf.clear();
                    try {
                        size = src.readSampleData(buf, 0);
                        break;
                    } catch (IllegalArgumentException tooSmall) {
                        if (buf.capacity() >= 16 * 1024 * 1024) {
                            throw tooSmall;
                        }
                        buf = ByteBuffer.allocateDirect(buf.capacity() * 2);
                    }
                }
                if (size < 0) {
                    if (takeVideo) vDone = true; else aDone = true;
                    continue;
                }
                long pts = Math.max(0L, takeVideo ? vPts : aPts);
                if (takeVideo) {
                    if (pts <= lastVideoPts) pts = lastVideoPts + 1L;
                    lastVideoPts = pts;
                    if (pts > maxVideoPtsUs) maxVideoPtsUs = pts;
                    videoFrames++;
                } else {
                    if (pts <= lastAudioPts) pts = lastAudioPts + 1L;
                    lastAudioPts = pts;
                }
                info.offset = 0;
                info.size = size;
                info.presentationTimeUs = pts;
                info.flags = (src.getSampleFlags() & MediaExtractor.SAMPLE_FLAG_SYNC) != 0
                        ? MediaCodec.BUFFER_FLAG_KEY_FRAME
                        : 0;
                mux.writeSampleData(dst, buf, info);
                src.advance();
            }
            if (videoFrames == 0L) {
                return false;
            }
            mux.stop();
            muxStarted = false;
            return out.isFile() && out.length() > 0;
        } finally {
            try { vEx.release(); } catch (Throwable ignored) {}
            try { aEx.release(); } catch (Throwable ignored) {}
            if (mux != null) {
                if (muxStarted) {
                    try { mux.stop(); } catch (Throwable ignored) {}
                }
                try { mux.release(); } catch (Throwable ignored) {}
            }
        }
    }

    private static int findTrack(MediaExtractor ex, String prefix) {
        int count = ex.getTrackCount();
        for (int i = 0; i < count; i++) {
            String mime = ex.getTrackFormat(i).getString(MediaFormat.KEY_MIME);
            if (mime != null && mime.startsWith(prefix)) {
                return i;
            }
        }
        return -1;
    }

    private static long copyTrack(
            MediaExtractor ex, MediaMuxer mux, int dst, ByteBuffer buf,
            MediaCodec.BufferInfo info, long limitUs) {
        long lastPts = 0L;
        while (true) {
            buf.clear();
            int size = ex.readSampleData(buf, 0);
            if (size < 0) break;
            long pts = ex.getSampleTime();
            if (pts > limitUs) break;
            if (pts < lastPts) pts = lastPts;
            lastPts = pts;
            info.offset = 0;
            info.size = size;
            info.presentationTimeUs = pts;
            info.flags = (ex.getSampleFlags() & MediaExtractor.SAMPLE_FLAG_SYNC) != 0
                    ? MediaCodec.BUFFER_FLAG_KEY_FRAME
                    : 0;
            mux.writeSampleData(dst, buf, info);
            ex.advance();
        }
        return lastPts;
    }

    private static void copyFile(File src, File dst) throws IOException {
        try (FileInputStream in = new FileInputStream(src);
                FileOutputStream out = new FileOutputStream(dst)) {
            byte[] buf = new byte[64 * 1024];
            int n;
            while ((n = in.read(buf)) > 0) {
                out.write(buf, 0, n);
            }
        }
    }

    private static void deleteQuietly(File f) {
        if (f != null && f.exists()) {
            f.delete();
        }
    }

    private static final class EncoderChoice {
        final String name;
        final int width;
        final int height;
        final int fps;

        EncoderChoice(String name, int width, int height, int fps) {
            this.name = name;
            this.width = width;
            this.height = height;
            this.fps = fps;
        }
    }

    private static EncoderChoice chooseEncoder(int wantW, int wantH, int wantFps) {
        MediaCodecInfo[] infos = new MediaCodecList(MediaCodecList.REGULAR_CODECS).getCodecInfos();
        EncoderChoice fallback = null;
        for (int pass = 0; pass < 2; pass++) {
            boolean hardwareOnly = pass == 0;
            for (MediaCodecInfo info : infos) {
                if (!info.isEncoder()) {
                    continue;
                }
                boolean isHw = Build.VERSION.SDK_INT >= 29
                        ? info.isHardwareAccelerated()
                        : !(info.getName().startsWith("OMX.google.")
                            || info.getName().startsWith("c2.android."));
                if (hardwareOnly != isHw) {
                    continue;
                }
                MediaCodecInfo.CodecCapabilities caps;
                try {
                    caps = info.getCapabilitiesForType(MIME);
                } catch (IllegalArgumentException ignored) {
                    continue;
                }
                MediaCodecInfo.VideoCapabilities vc = caps.getVideoCapabilities();
                if (vc == null) {
                    continue;
                }
                int w = align16(clamp(wantW, vc.getSupportedWidths().getLower(), vc.getSupportedWidths().getUpper()));
                int h = align16(clamp(wantH, vc.getSupportedHeights().getLower(), vc.getSupportedHeights().getUpper()));
                if (!vc.isSizeSupported(w, h)) {
                    double scale = Math.min(
                            (double) vc.getSupportedWidths().getUpper() / wantW,
                            (double) vc.getSupportedHeights().getUpper() / wantH);
                    scale = Math.min(scale, 1.0);
                    w = align16(Math.max(vc.getSupportedWidths().getLower(), (int) Math.floor(wantW * scale)));
                    h = align16(Math.max(vc.getSupportedHeights().getLower(), (int) Math.floor(wantH * scale)));
                }
                if (!vc.isSizeSupported(w, h)) {
                    continue;
                }
                int f = wantFps;
                try {
                    double maxRate = vc.getSupportedFrameRatesFor(w, h).getUpper();
                    if (f > maxRate) {
                        f = Math.max(30, (int) Math.floor(maxRate));
                    }
                } catch (IllegalArgumentException ignored) {
                }
                EncoderChoice candidate = new EncoderChoice(info.getName(), w, h, f);
                if (w == wantW && h == wantH && f == wantFps) {
                    return candidate;
                }
                if (fallback == null) {
                    fallback = candidate;
                }
            }
            if (fallback != null) {
                return fallback;
            }
        }
        return null;
    }

    private static int chooseBitrate(int w, int h, int fps) {
        long bits = Math.round((double) w * h * Math.min(fps, 144) * 0.14);
        long minBits = 2_500_000L;
        long maxBits = 55_000_000L;
        return (int) Math.max(minBits, Math.min(maxBits, bits));
    }

    private static int align16(int v) {
        return Math.max(16, (v + 7) / 16 * 16);
    }

    private static int clamp(int v, int lo, int hi) {
        return Math.max(lo, Math.min(hi, v));
    }

    private static String shorter(Throwable t) {
        String msg = t.getMessage();
        if (msg == null || msg.trim().isEmpty()) {
            return t.getClass().getSimpleName();
        }
        return msg.length() > 120 ? msg.substring(0, 120) : msg;
    }

    private static void closeQuietly(MediaCodec enc, Surface surf, MediaMuxer mux) {
        if (enc != null) {
            try { enc.stop(); } catch (Throwable ignored) {}
            try { enc.release(); } catch (Throwable ignored) {}
        }
        if (surf != null) {
            try { surf.release(); } catch (Throwable ignored) {}
        }
        if (mux != null) {
            try { mux.stop(); } catch (Throwable ignored) {}
            try { mux.release(); } catch (Throwable ignored) {}
        }
    }
}
