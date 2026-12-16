package dev.horizon.android;

import io.github.juanluci.starling.VoltMusicPlayer;
import java.io.File;

/**
 * Launcher facade delegating to the shared {@link VoltMusicPlayer} in {@code :starling-runtime}
 * so the dashboard and the in-game {@code Music's} tab share one playback implementation.
 */
final class MusicPlayer {
    private static final MusicPlayer INSTANCE = new MusicPlayer();
    static MusicPlayer get() { return INSTANCE; }
    private MusicPlayer() {}

    void setCacheDir(File dir) { VoltMusicPlayer.get().setCacheDir(dir); }
    void playQueue(String[] ids, String[] urls, String[] fallbacks, String[] titles,
            String[] artists, long[] durationsMs, int startIndex, String playlistName) {
        VoltMusicPlayer.get().playQueue(ids, urls, fallbacks, titles, artists, durationsMs, startIndex, playlistName);
    }
    void togglePause() { VoltMusicPlayer.get().togglePause(); }
    void next() { VoltMusicPlayer.get().next(); }
    void prev() { VoltMusicPlayer.get().prev(); }
    void seekByMs(long deltaMs) { VoltMusicPlayer.get().seekByMs(deltaMs); }
    void seekToMs(long posMs) { VoltMusicPlayer.get().seekToMs(posMs); }
    void setVolume(float vol) { VoltMusicPlayer.get().setVolume(vol); }
    void setMuted(boolean m) { VoltMusicPlayer.get().setMuted(m); }
    void stop() { VoltMusicPlayer.get().stop(); }
    void onAppPause() { VoltMusicPlayer.get().onAppPause(); }
    void onAppResume() { VoltMusicPlayer.get().onAppResume(); }
    String snapshot() { return VoltMusicPlayer.get().snapshot(); }
}
