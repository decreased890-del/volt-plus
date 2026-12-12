//! What the player is doing, for Discord Rich Presence (`horizon_client::discord_presence`).
use super::*;
use horizon_client::discord_presence::{
    self as presence, Dimension, Play, PresenceDetails, ReplayView, Status,
};

/// How often the card is rebuilt when nothing cheap changed (the clock's day, a heart).
const PRESENCE_INTERVAL: std::time::Duration = std::time::Duration::from_secs(5);

/// What the card was last built from, and when: the fields below are compared each frame,
/// so the world lookup and the strings only happen when the card may have changed.
pub(super) struct DiscordPresenceState {
    key: Option<DiscordPresenceKey<'static>>,
    published_at: Option<std::time::Instant>,
}

impl Default for DiscordPresenceState {
    fn default() -> Self {
        Self {
            key: None,
            published_at: None,
        }
    }
}

/// The parts of the card that can be compared without building it.
struct DiscordPresenceKey<'a> {
    enabled: bool,
    title: bool,
    replay: bool,
    dimension: u8,
    mode: u8,
    players: usize,
    // Borrowed while it is being compared, owned once it is the last one (`Cow` compares by
    // content, so the two forms are never different keys).
    world: std::borrow::Cow<'a, str>,
    recording: bool,
    music: Option<String>,
}

impl DiscordPresenceKey<'_> {
    /// Whether `other` shows the same card. Written out because the two keys are made for
    /// different lifetimes and a derived `PartialEq` only compares a key with itself.
    fn same(&self, other: &DiscordPresenceKey<'_>) -> bool {
        self.enabled == other.enabled
            && self.title == other.title
            && self.replay == other.replay
            && self.dimension == other.dimension
            && self.mode == other.mode
            && self.players == other.players
            && self.world.as_ref() == other.world.as_ref()
            && self.recording == other.recording
            && self.music.as_deref() == other.music.as_deref()
    }
    /// The same key with its world name owned, for the frame after this one.
    fn into_owned(self) -> DiscordPresenceKey<'static> {
        DiscordPresenceKey {
            enabled: self.enabled,
            title: self.title,
            replay: self.replay,
            dimension: self.dimension,
            mode: self.mode,
            players: self.players,
            world: std::borrow::Cow::Owned(self.world.into_owned()),
            recording: self.recording,
            music: self.music,
        }
    }
}

impl Game<'_> {
    /// Who the player is with, which the card names and the party size counts.
    fn presence_play(&self) -> Play {
        if let Some(host) = &self.lan {
            Play::Hosting {
                players: 1 + host.hub.guests.len(),
            }
        } else if let Some(server) = &self.integrated {
            match (server.published(), &self.remote) {
                (Some(_), Some(remote)) => Play::Hosting {
                    players: remote.player_count(),
                },
                _ => Play::Singleplayer,
            }
        } else if let Some(remote) = &self.remote {
            Play::Multiplayer {
                players: remote.player_count(),
            }
        } else {
            Play::Singleplayer
        }
    }
    /// Each frame: only a change reaches the presence thread.
    ///
    /// Building the card costs a world lookup (the biome under the player) and a few strings,
    /// which is fine a few times a second and wasteful at a phone's 120 Hz, so it is only
    /// rebuilt when something it shows may have changed, or every [`PRESENCE_INTERVAL`].
    pub(super) fn update_discord_presence(&self) {
        // One Discord status per computer: P1's, not a splitscreen player's.
        if self.options.split_guest {
            return;
        }
        let now = std::time::Instant::now();
        let key = self.discord_presence_key();
        {
            let mut last = self.discord_presence_state.borrow_mut();
            let due = last
                .published_at
                .is_none_or(|at| now.duration_since(at) >= PRESENCE_INTERVAL);
            if !due && last.key.as_ref().is_some_and(|last| last.same(&key)) {
                return;
            }
            last.key = Some(key.into_owned());
            last.published_at = Some(now);
        }
        let (status, details) = self.discord_status_and_details();
        presence::set_detailed(status, details);
    }

    /// A cheap summary of everything the card shows, except the fields only the built card
    /// knows: recomputed per frame without touching the world.
    fn discord_presence_key(&self) -> DiscordPresenceKey {
        let play = self.presence_play();
        let players = match play {
            presence::Play::Singleplayer => 0,
            presence::Play::Multiplayer { players } | presence::Play::Hosting { players } => players,
        };
        DiscordPresenceKey {
            enabled: self.settings.extras.discord_presence,
            title: self.title.is_some(),
            replay: self.replay.is_some(),
            dimension: match self.dim {
                Dim::Overworld => 0,
                Dim::Nether => 1,
                Dim::End => 2,
            },
            mode: match self.mode {
                horizon_client::command::args::GameMode::Survival => 0,
                horizon_client::command::args::GameMode::Creative => 1,
                horizon_client::command::args::GameMode::Adventure => 2,
                horizon_client::command::args::GameMode::Spectator => 3,
            },
            players,
            world: std::borrow::Cow::Borrowed(&self.level.name),
            recording: horizon_client::replay::global_recorder().status().active,
            music: horizon_client::internet_music::now_playing_for_discord(),
        }
    }

    fn discord_status_and_details(&self) -> (Status, PresenceDetails) {
        if !self.settings.extras.discord_presence {
            return (Status::Off, PresenceDetails::default());
        }
        let shaders_active = !self.settings.horizon.shader_pack.is_empty();
        let shader_name = shaders_active.then(|| {
            let raw = self.settings.horizon.shader_pack.as_str();
            let base = raw.rsplit(['/', '\\']).next().unwrap_or(raw);
            base.strip_suffix(".zip")
                .or_else(|| base.strip_suffix(".ZIP"))
                .unwrap_or(base)
                .trim()
                .to_owned()
        }).filter(|s| !s.is_empty());
        let screen_recording = horizon_client::recorder::status().phase.active();
        let music_now_playing = horizon_client::internet_music::now_playing_for_discord();
        if let Some(replay) = &self.replay {
            let view = match replay.camera_mode {
                horizon_client::replay::CameraMode::FreeCam => ReplayView::FreeCam,
                horizon_client::replay::CameraMode::Spectate(_) => ReplayView::Spectating,
                horizon_client::replay::CameraMode::PathPreview => ReplayView::PathPreview,
                horizon_client::replay::CameraMode::RenderPath => ReplayView::Rendering,
            };
            return (
                Status::Replay {
                    view,
                    paused: !replay.playing,
                },
                PresenceDetails {
                    replay_name: Some(replay.meta.server_name.clone()),
                    shaders_active,
                    shader_name,
                    screen_recording,
                    music_now_playing,
                    ..Default::default()
                },
            );
        }
        if self.title.is_some() {
            return (
                Status::Menus,
                PresenceDetails {
                    music_now_playing,
                    ..Default::default()
                },
            );
        }
        let play = self.presence_play();
        let is_multiplayer = matches!(play, Play::Multiplayer { .. });
        let (server_name, server_address, server_brand, ping_ms) = if is_multiplayer {
            let remote = self.remote.as_ref();
            let addr = remote
                .map(|r| horizon_client::net::shown_address(&r.session.address))
                .or_else(|| self.server_address().map(horizon_client::net::shown_address))
                .filter(|s| !s.is_empty() && s != "local" && s != "replay");
            let name = remote.and_then(|r| r.server_display_name.clone());
            let brand = remote
                .map(|r| r.brand.trim())
                .filter(|b| !b.is_empty() && *b != "unknown" && *b != "replay")
                .map(|b| {
                    let short = b.split(['/', ' ']).next().unwrap_or(b);
                    let mut chars = short.chars();
                    match chars.next() {
                        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                        None => String::new(),
                    }
                })
                .filter(|b| !b.is_empty());
            // Bucket ping to 10ms steps so Discord rate limits aren't hit by 1ms jitter.
            let ping = self
                .debug_charts
                .ping
                .latest()
                .filter(|&ms| ms > 0)
                .map(|ms| (((ms as u64) + 5) / 10).max(1) * 10);
            (name, addr, brand, ping)
        } else {
            (None, None, None, None)
        };
        let world_name = (!is_multiplayer && !self.level.name.is_empty())
            .then(|| self.level.name.clone());
        let biome = self
            .player
            .as_ref()
            .and_then(|p| self.biome_name_at(p.position))
            .map(|raw| {
                let name = raw.strip_prefix("minecraft:").unwrap_or(&raw);
                name.split('_')
                    .filter(|part| !part.is_empty())
                    .map(|part| {
                        let mut chars = part.chars();
                        match chars.next() {
                            Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                            None => String::new(),
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .filter(|b| !b.is_empty());
        let day = Some((self.world.day_time.max(0) / 24_000) as u64 + 1);
        let hearts = self
            .player
            .as_ref()
            .filter(|p| !p.health.dead_or_dying())
            .map(|p| ((p.health.health() / 2.0).ceil().clamp(0.0, 20.0)) as u8);
        let recording_replay = horizon_client::replay::global_recorder().status().active;
        (
            Status::World {
                play,
                dimension: match self.dim {
                    Dim::Overworld => Dimension::Overworld,
                    Dim::Nether => Dimension::Nether,
                    Dim::End => Dimension::End,
                },
                mode: self.mode,
            },
            PresenceDetails {
                world_name,
                server_name,
                server_address,
                server_brand,
                biome,
                ping_ms,
                day,
                hearts,
                shaders_active,
                shader_name,
                recording_replay,
                screen_recording,
                music_now_playing,
                ..Default::default()
            },
        )
    }
}
