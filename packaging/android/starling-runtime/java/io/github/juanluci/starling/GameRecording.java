package io.github.juanluci.starling;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.media.MediaCodec;
import android.media.MediaCodecInfo;
import android.media.MediaCodecList;
import android.media.MediaFormat;
import android.media.MediaMuxer;
import android.media.MediaScannerConnection;
import android.os.Build;
import android.util.DisplayMetrics;
import android.view.Surface;
import java.io.File;
import java.nio.ByteBuffer;
import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.Locale;

/**
 * Hardware-accelerated, zero-readback gameplay recorder backed by {@link MediaCodec} (H.264
 * surface input) and {@link MediaMuxer}. The renderer blits each frame directly into {@link
 * #surface()} on the GPU — either after the full HUD ("Record with controls") or right before the
 * touch-control batch ("Record without control", keeping controls visible and usable on screen).
 *
 * <p>Recordings are written directly into the player's {@code recordings} directory. No floating
 * Java button or {@code MediaProjection} prompt is required; the in-game Volt overlay owns the UI.
 */
final class GameRecording {
    static final int REQUEST = 4207;
    private static final String MIME = MediaFormat.MIMETYPE_VIDEO_AVC;
    private static final String PREFS = "volt-recording";

    private static MediaCodec codec;
    private static MediaMuxer muxer;
    private static Surface inputSurface;
    private static Thread drainThread;
    private static File outputFile;
    private static Context appContext;
    private static int trackIndex = -1;
    private static boolean muxerStarted;
    private static volatile boolean active;
    private static volatile boolean stopping;
    private static volatile boolean includeControls = true;
    private static volatile int activeWidth;
    private static volatile int activeHeight;
    private static volatile int activeFps;
    private static volatile int wantedQuality = 720;
    private static volatile int wantedFps = 60;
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
    }

    /** Kept for Activity.onActivityResult compatibility when legacy service consent fires. */
    void result(int code, Intent consent) {
        if (code != Activity.RESULT_OK || consent == null) {
            return;
        }
        Intent start = new Intent(activity, GameRecordingService.class)
                .putExtra("consent", consent)
                .putExtra("width", activeWidth > 0 ? activeWidth : 1280)
                .putExtra("height", activeHeight > 0 ? activeHeight : 720)
                .putExtra("fps", activeFps > 0 ? activeFps : 60);
        if (Build.VERSION.SDK_INT >= 26) {
            activity.startForegroundService(start);
        } else {
            activity.startService(start);
        }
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

    static synchronized String start(Activity activity, int quality, int fps, boolean withControls) {
        if (active) {
            return "ok;" + activeWidth + "x" + activeHeight + ";" + activeFps;
        }
        wantedQuality = sanitizeQuality(quality);
        wantedFps = sanitizeFps(fps);
        includeControls = withControls;
        activity.getSharedPreferences(PREFS, 0)
                .edit()
                .putInt("quality", wantedQuality)
                .putInt("fps", wantedFps)
                .putBoolean("with_controls", includeControls)
                .apply();

        DisplayMetrics metrics = new DisplayMetrics();
        activity.getWindowManager().getDefaultDisplay().getRealMetrics(metrics);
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

        File dir = recordingsDir(activity);
        if (!dir.isDirectory() && !dir.mkdirs()) {
            lastPhase = "error";
            lastMessage = "Could not create recordings folder";
            return "error;" + lastMessage;
        }
        String stamp = new SimpleDateFormat("yyyyMMdd-HHmmss", Locale.US).format(new Date());
        String modeTag = withControls ? "hud" : "clean";
        File file = new File(dir, "volt-" + stamp + "-" + choice.height + "p" + choice.fps + "-" + modeTag + ".mp4");

        MediaCodec enc = null;
        Surface surf = null;
        MediaMuxer mux = null;
        try {
            MediaFormat fmt = MediaFormat.createVideoFormat(MIME, choice.width, choice.height);
            fmt.setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatSurface);
            fmt.setInteger(MediaFormat.KEY_BIT_RATE, chooseBitrate(choice.width, choice.height, choice.fps));
            fmt.setInteger(MediaFormat.KEY_FRAME_RATE, choice.fps);
            fmt.setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 2);
            fmt.setInteger(MediaFormat.KEY_PRIORITY, 0); // realtime
            if (Build.VERSION.SDK_INT >= 29) {
                fmt.setInteger(MediaFormat.KEY_BITRATE_MODE, MediaCodecInfo.EncoderCapabilities.BITRATE_MODE_VBR);
            }
            enc = choice.name != null
                    ? MediaCodec.createByCodecName(choice.name)
                    : MediaCodec.createEncoderByType(MIME);
            enc.configure(fmt, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE);
            surf = enc.createInputSurface();
            mux = new MediaMuxer(file.getAbsolutePath(), MediaMuxer.OutputFormat.MUXER_OUTPUT_MPEG_4);
            enc.start();
        } catch (Throwable error) {
            closeQuietly(enc, surf, mux);
            if (file.exists()) {
                file.delete();
            }
            lastPhase = "error";
            lastMessage = shorter(error);
            return "error;" + lastMessage;
        }

        codec = enc;
        inputSurface = surf;
        muxer = mux;
        outputFile = file;
        appContext = activity.getApplicationContext();
        trackIndex = -1;
        muxerStarted = false;
        activeWidth = choice.width;
        activeHeight = choice.height;
        activeFps = choice.fps;
        encodedFrames = 0L;
        startedAtMs = System.currentTimeMillis();
        stopping = false;
        active = true;
        lastPhase = "recording";
        lastMessage = choice.width + "x" + choice.height + " @" + choice.fps
                + (withControls ? " (with controls)" : " (no controls)");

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
        synchronized (GameRecording.class) {
            if (!active) {
                return lastPhase + ";" + lastMessage;
            }
            stopping = true;
            enc = codec;
            worker = drainThread;
            drainThread = null;
        }
        if (enc != null) {
            try {
                enc.signalEndOfInputStream();
            } catch (Throwable ignored) {
            }
        }
        if (worker != null && worker != Thread.currentThread()) {
            try {
                worker.join(2500);
            } catch (InterruptedException ignored) {
                Thread.currentThread().interrupt();
            }
        }
        File saved;
        boolean ok;
        synchronized (GameRecording.class) {
            closeQuietly(codec, inputSurface, muxerStarted ? muxer : null);
            if (muxer != null && !muxerStarted) {
                try {
                    muxer.release();
                } catch (Throwable ignored) {
                }
            }
            saved = outputFile;
            ok = saved != null && saved.isFile() && saved.length() > 0 && encodedFrames > 0;
            if (!ok && saved != null && saved.exists()) {
                saved.delete();
            }
            codec = null;
            inputSurface = null;
            muxer = null;
            outputFile = null;
            trackIndex = -1;
            muxerStarted = false;
            active = false;
            stopping = false;
            if (ok) {
                lastPhase = "saved";
                lastMessage = "recordings/" + saved.getName();
            } else if (!"error".equals(lastPhase)) {
                lastPhase = "idle";
                lastMessage = "No frames captured";
            }
        }
        if (ok && appContext != null && saved != null) {
            try {
                MediaScannerConnection.scanFile(
                        appContext, new String[]{saved.getAbsolutePath()}, new String[]{"video/mp4"}, null);
            } catch (Throwable ignored) {
            }
        }
        return lastPhase + ";" + lastMessage;
    }

    static String status() {
        if (active && !stopping) {
            long elapsed = Math.max(0L, System.currentTimeMillis() - startedAtMs);
            return "recording;" + elapsed + ";" + activeWidth + "x" + activeHeight + ";"
                    + activeFps + ";" + (includeControls ? "1" : "0");
        }
        return lastPhase + ";" + lastMessage;
    }

    static String prefs() {
        return wantedQuality + ";" + wantedFps + ";" + (includeControls ? "1" : "0");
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
                    break;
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
                    // Scale down proportionally to fit the encoder's upper bounds.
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
        // Balanced high-motion H.264 bitrate (bits per pixel * fps), capped cleanly for mobile I/O.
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
            try {
                enc.stop();
            } catch (Throwable ignored) {
            }
            try {
                enc.release();
            } catch (Throwable ignored) {
            }
        }
        if (surf != null) {
            try {
                surf.release();
            } catch (Throwable ignored) {
            }
        }
        if (mux != null) {
            try {
                mux.stop();
            } catch (Throwable ignored) {
            }
            try {
                mux.release();
            } catch (Throwable ignored) {
            }
        }
    }
}
