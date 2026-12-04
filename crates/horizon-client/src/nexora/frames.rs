//! Nexora's clips: frame sequences the asset tool bakes from the videos
//! (`tools/nexora_assets.py`), JPEG frames at a steady rate. A worker decodes
//! them a few ahead of the frame being shown; the title draws one a frame
//! through the HUD's video texture ([`crate::nexora::title`]).
use std::path::PathBuf;
use std::sync::{Arc, atomic::{AtomicBool, AtomicU32, Ordering}};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct Clip {
    /// The folder of `NNNNN.jpg` frames.
    pub dir: PathBuf,
    pub fps: f32,
    pub width: u32,
    pub height: u32,
    pub frames: u32,
    /// Starts over at the end.
    pub loop_: bool,
    /// The clip's sound: mono `f32` samples at `audio_rate` hertz.
    pub audio: Option<PathBuf>,
    pub audio_rate: u32,
}

impl Clip {
    /// The clip's length in seconds.
    pub fn duration(&self) -> f32 {
        self.frames as f32 / self.fps.max(1.0)
    }

    /// The frame shown at `t` seconds: the last one past the end, the first
    /// again from there when the clip loops.
    pub fn index_at(&self, t: f32) -> u32 {
        let frames = u64::from(self.frames.max(1));
        let at = (t.max(0.0) * self.fps) as u64;
        if self.loop_ {
            (at % frames) as u32
        } else {
            at.min(frames - 1) as u32
        }
    }

    /// A clip that does not loop, past its last frame.
    pub fn finished(&self, t: f32) -> bool {
        !self.loop_ && t >= self.duration()
    }
}

/// Decoder follows the playback clock instead of decoding every missed frame.
/// This prevents a slow phone from falling permanently behind the audio.
pub struct Player {
    clip: Clip,
    receiver: Receiver<(u32, Vec<u8>)>,
    wanted: Arc<AtomicU32>,
    alive: Arc<AtomicBool>,
    last: Option<Vec<u8>>,
    uploaded_in: u64,
}

/// Counts the renderer rebuilds (`Loading::set_ui`): a clip's last frame goes
/// up again when it changes, as the new renderer has no video texture yet.
static GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The renderer was rebuilt: the next frame of every clip is uploaded, even
/// the one on the GPU.
pub fn reset_upload() {
    GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

fn generation() -> u64 {
    GENERATION.load(std::sync::atomic::Ordering::Relaxed)
}

impl Player {
    /// Starts the clip's decoder.
    pub fn start(clip: Clip) -> Self {
        let (sender, receiver) = mpsc::sync_channel(2);
        let wanted = Arc::new(AtomicU32::new(0));
        let alive = Arc::new(AtomicBool::new(true));
        spawn(&clip, sender, wanted.clone(), alive.clone());
        Self { clip, receiver, wanted, alive, last: None, uploaded_in: 0 }
    }

    pub fn clip(&self) -> &Clip {
        &self.clip
    }

    /// The frame to show at `t` seconds: `Some` when it is one not shown
    /// yet, to upload; `None` keeps the last one on the GPU.
    pub fn frame(&mut self, t: f32) -> Option<Vec<u8>> {
        self.wanted.store(self.clip.index_at(t), Ordering::Relaxed);
        let expected = self.clip.width as usize * self.clip.height as usize * 4;
        let mut newest = None;
        while let Ok((_, rgba)) = self.receiver.try_recv() {
            if rgba.len() == expected { newest = Some(rgba); }
        }
        if let Some(frame) = newest {
            self.last = Some(frame.clone());
            self.uploaded_in = generation();
            Some(frame)
        } else if self.uploaded_in != generation() {
            self.uploaded_in = generation();
            self.last.clone()
        } else {
            None
        }
    }
}

impl Drop for Player {
    fn drop(&mut self) { self.alive.store(false, Ordering::Relaxed); }
}

fn spawn(clip: &Clip, sender: SyncSender<(u32, Vec<u8>)>, wanted: Arc<AtomicU32>, alive: Arc<AtomicBool>) {
    let clip = clip.clone();
    let spawned = std::thread::Builder::new().name("Nexora frames".into()).spawn(move || {
        let mut decoded_index = None;
        while alive.load(Ordering::Relaxed) {
            let index = wanted.load(Ordering::Relaxed);
            if decoded_index == Some(index) {
                std::thread::sleep(Duration::from_millis(4));
                continue;
            }
            let path = clip.dir.join(format!("{:05}.jpg", index + 1));
            let decoded = std::fs::read(&path).ok()
                .and_then(|bytes| image::load_from_memory_with_format(&bytes, image::ImageFormat::Jpeg).ok())
                .map(|image| image.to_rgba8().into_raw());
            decoded_index = Some(index);
            if let Some(rgba) = decoded {
                match sender.try_send((index, rgba)) {
                    Ok(()) => {},
                    Err(TrySendError::Full(_)) => { decoded_index = None; std::thread::sleep(Duration::from_millis(4)); },
                    Err(TrySendError::Disconnected(_)) => break,
                }
            } else {
                log::warn!("Nexora: frame {} is missing or unreadable", path.display());
            }
        }
    });
    if let Err(error) = spawned { log::warn!("Nexora: cannot start the frame decoder: {error}"); }
}
