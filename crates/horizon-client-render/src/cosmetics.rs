//! Local, visual-only player cosmetics. Selections are kept in `volt-cosmetics.json`; they are
//! deliberately not part of packets, player metadata, or the server-facing options file.
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

/// The selectable areas in the Cosmetics page. The order is also the on-screen navigation order
/// and the stable index used in the local settings file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum CosmeticCategory {
    Wings,
    Pets,
    Emotes,
    HandsAndSwingEffects,
    Trails,
    HeadwearAndFaceItems,
    Auras,
    FootstepsJumpLanding,
    BackAccessories,
    PosesAndProfileFlair,
    ToolAndArmorLooks,
    BlockInteractionEffects,
    JoinRespawnTeleportEffects,
    PetCustomization,
    EmoteProps,
    CosmeticSounds,
    Collections,
    LoadoutPresets,
}

impl CosmeticCategory {
    pub const ALL: [Self; 18] = [
        Self::Wings,
        Self::Pets,
        Self::Emotes,
        Self::HandsAndSwingEffects,
        Self::Trails,
        Self::HeadwearAndFaceItems,
        Self::Auras,
        Self::FootstepsJumpLanding,
        Self::BackAccessories,
        Self::PosesAndProfileFlair,
        Self::ToolAndArmorLooks,
        Self::BlockInteractionEffects,
        Self::JoinRespawnTeleportEffects,
        Self::PetCustomization,
        Self::EmoteProps,
        Self::CosmeticSounds,
        Self::Collections,
        Self::LoadoutPresets,
    ];

    pub const fn index(self) -> usize {
        self as usize
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Wings => "Wings",
            Self::Pets => "Pets",
            Self::Emotes => "Emotes",
            Self::HandsAndSwingEffects => "Hands & Swing Effects",
            Self::Trails => "Trails",
            Self::HeadwearAndFaceItems => "Headwear & Face",
            Self::Auras => "Auras",
            Self::FootstepsJumpLanding => "Footsteps, Jump & Landing",
            Self::BackAccessories => "Back Accessories",
            Self::PosesAndProfileFlair => "Poses & Profile Flair",
            Self::ToolAndArmorLooks => "Tool & Armor Looks",
            Self::BlockInteractionEffects => "Block Interaction Effects",
            Self::JoinRespawnTeleportEffects => "Join, Respawn & Teleport",
            Self::PetCustomization => "Pet Customization",
            Self::EmoteProps => "Emote Props",
            Self::CosmeticSounds => "Cosmetic Sounds",
            Self::Collections => "Collections",
            Self::LoadoutPresets => "Loadout Presets",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Wings => "Animated local wings can be worn alongside your cape.",
            Self::Pets => "A small local companion follows your player; it has no hitbox or gameplay effect.",
            Self::Emotes => "Add a small local emote marker above your avatar; no network emote is sent.",
            Self::HandsAndSwingEffects => "Add wrist accents and a short visual flourish to swings.",
            Self::Trails => "A restrained ribbon sits behind your player and can be reduced for clarity.",
            Self::HeadwearAndFaceItems => "Select a lightweight halo, visor, or crown-style accent.",
            Self::Auras => "Animated, local-only rings around your player.",
            Self::FootstepsJumpLanding => "Add a local accent ring under your avatar; movement is unchanged.",
            Self::BackAccessories => "A compact visual accessory on the back, independent of a cape.",
            Self::PosesAndProfileFlair => "Add a local avatar flair ring; pose and profile data are unchanged.",
            Self::ToolAndArmorLooks => "Tint local armor and held items without changing their stats.",
            Self::BlockInteractionEffects => "Show a small accent when your local avatar swings or mines.",
            Self::JoinRespawnTeleportEffects => "Add a local arrival-gate accent around your avatar; no gameplay effect.",
            Self::PetCustomization => "Choose the local companion's accent colour.",
            Self::EmoteProps => "Optional small props for your local avatar, visible in world and preview.",
            Self::CosmeticSounds => "Sound cues are kept off in this visual-only local cosmetics phase.",
            Self::Collections => "Apply one of the built-in local collections, then change any item freely.",
            Self::LoadoutPresets => "Save or restore three local cosmetic loadouts at any time.",
        }
    }

    pub const fn choices(self) -> &'static [&'static str] {
        match self {
            Self::Wings => &["None", "Volt Glider", "Aurora Wings"],
            Self::Pets => &["None", "Orbit Wisp", "Volt Cube"],
            Self::Emotes => &["None", "Wave", "Cheer", "Salute"],
            Self::HandsAndSwingEffects => &["None", "Volt Wraps", "Prism Wraps", "Arc Swing"],
            Self::Trails => &["None", "Volt Spark", "Prism Ribbon"],
            Self::HeadwearAndFaceItems => &["None", "Halo", "Visor", "Crown"],
            Self::Auras => &["None", "Volt Pulse", "Aurora", "Ember"],
            Self::FootstepsJumpLanding => &["None", "Pulse Step", "Leaf Step", "Frost Step"],
            Self::BackAccessories => &["None", "Signal Pack", "Orbit Ring", "Mini Cape"],
            Self::PosesAndProfileFlair => &["None", "Wave Flair", "Hero Flair", "Relaxed Flair"],
            Self::ToolAndArmorLooks => &["Default", "Volt", "Aurora", "Ember"],
            Self::BlockInteractionEffects => &["None", "Volt Shatter", "Pulse", "Bloom"],
            Self::JoinRespawnTeleportEffects => &["None", "Volt Gate", "Aurora Gate", "Pulse Ring"],
            Self::PetCustomization => &["Default", "Volt", "Aurora", "Ember"],
            Self::EmoteProps => &["None", "Star Orb", "Volt Baton"],
            Self::CosmeticSounds => &["Off"],
            Self::Collections => &["Volt Starter", "Aurora Journey", "Ember Festival"],
            Self::LoadoutPresets => &["Loadout 1", "Loadout 2", "Loadout 3"],
        }
    }

    pub fn from_index(index: usize) -> Self {
        Self::ALL[index.min(Self::ALL.len() - 1)]
    }
}

/// Clarity/performance switches; all are presentation-only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CosmeticToggle {
    Enabled,
    ReducedEffects,
    Animated,
    HideInFirstPerson,
}

/// One named local preset. It contains only appearance choices and a palette index.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CosmeticLoadout {
    pub name: String,
    pub selections: [u8; 18],
    pub palette: u8,
}

impl Default for CosmeticLoadout {
    fn default() -> Self {
        Self {
            name: "Loadout".to_owned(),
            selections: [0; 18],
            palette: 0,
        }
    }
}

/// Locally saved visual choices. `enabled` and `reduced_effects` can be changed at any time; no
/// cosmetic changes movement, collision, item behaviour, hitboxes, or network state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CosmeticsSettings {
    pub enabled: bool,
    pub reduced_effects: bool,
    pub animated: bool,
    pub hide_in_first_person: bool,
    pub palette: u8,
    pub selections: [u8; 18],
    pub active_loadout: u8,
    pub loadouts: [CosmeticLoadout; 3],
}

impl Default for CosmeticsSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            reduced_effects: false,
            animated: true,
            hide_in_first_person: false,
            palette: 0,
            selections: [0; 18],
            active_loadout: 0,
            loadouts: std::array::from_fn(|i| CosmeticLoadout {
                name: format!("Loadout {}", i + 1),
                ..CosmeticLoadout::default()
            }),
        }
    }
}

impl CosmeticsSettings {
    /// Read the per-install local cosmetics file. Invalid or older data falls back safely to the
    /// default look, without affecting `options.txt` or any server profile.
    pub fn load(path: &Path) -> Self {
        let mut settings = fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Self>(&bytes).ok())
            .unwrap_or_default();
        settings.sanitize();
        settings
    }

    /// Persist atomically so an interrupted save cannot leave a partial cosmetics profile.
    pub fn save(&self, path: &Path) {
        let Ok(bytes) = serde_json::to_vec_pretty(self) else {
            return;
        };
        let partial = path.with_extension("json.partial");
        if fs::write(&partial, bytes).is_ok() {
            let _ = fs::rename(partial, path);
        }
    }

    pub fn sanitize(&mut self) {
        self.palette %= 4;
        self.active_loadout %= self.loadouts.len() as u8;
        for category in CosmeticCategory::ALL {
            let count = category.choices().len().max(1) as u8;
            self.selections[category.index()] %= count;
        }
        for loadout in &mut self.loadouts {
            loadout.palette %= 4;
            for category in CosmeticCategory::ALL {
                let count = category.choices().len().max(1) as u8;
                loadout.selections[category.index()] %= count;
            }
        }
    }

    pub fn selection(&self, category: CosmeticCategory) -> u8 {
        self.selections[category.index()]
    }

    pub fn set_selection(&mut self, category: CosmeticCategory, value: u8) {
        let count = category.choices().len().max(1) as u8;
        self.selections[category.index()] = value % count;
    }

    pub fn cycle_selection(&mut self, category: CosmeticCategory, direction: i8) {
        let count = category.choices().len().max(1) as i16;
        let current = i16::from(self.selection(category));
        let next = (current + i16::from(direction)).rem_euclid(count) as u8;
        self.set_selection(category, next);
    }

    pub fn active_loadout(&self) -> usize {
        usize::from(self.active_loadout.min(2))
    }

    pub fn select_loadout(&mut self, slot: usize) {
        self.active_loadout = slot.min(2) as u8;
    }

    pub fn save_loadout(&mut self, slot: usize) {
        let slot = slot.min(2);
        self.loadouts[slot].selections = self.selections;
        self.loadouts[slot].palette = self.palette;
        self.active_loadout = slot as u8;
    }

    pub fn apply_loadout(&mut self, slot: usize) {
        let slot = slot.min(2);
        self.selections = self.loadouts[slot].selections;
        self.palette = self.loadouts[slot].palette;
        self.active_loadout = slot as u8;
        self.sanitize();
    }

    /// Apply one built-in collection as a starting point. All individual choices stay editable.
    pub fn apply_collection(&mut self, collection: usize) {
        self.selections = match collection.min(2) {
            0 => [
                1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0,
            ],
            1 => [
                2, 1, 2, 2, 2, 1, 2, 3, 2, 2, 2, 3, 2, 2, 1, 0, 1, 0,
            ],
            _ => [
                1, 2, 3, 3, 1, 3, 3, 2, 1, 1, 3, 2, 3, 3, 2, 0, 2, 0,
            ],
        };
        self.palette = [0, 1, 3][collection.min(2)];
        self.sanitize();
    }

    /// A clear palette for geometry rendered with the built-in white atlas texel.
    pub const fn palette_rgb(&self) -> u32 {
        match self.palette % 4 {
            0 => 0x98E83E,
            1 => 0x63D6FF,
            2 => 0xC38AFF,
            _ => 0xFFAD5C,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_agreed_cosmetic_area_has_a_choice_and_description() {
        assert_eq!(CosmeticCategory::ALL.len(), 18);
        for category in CosmeticCategory::ALL {
            assert!(!category.label().is_empty());
            assert!(!category.description().is_empty());
            assert!(!category.choices().is_empty());
        }
    }

    #[test]
    fn choices_and_loadouts_remain_local_and_round_trip() {
        let mut settings = CosmeticsSettings::default();
        settings.set_selection(CosmeticCategory::Wings, 1);
        settings.set_selection(CosmeticCategory::Auras, 2);
        settings.palette = 1;
        settings.save_loadout(2);
        settings.set_selection(CosmeticCategory::Wings, 0);
        settings.apply_loadout(2);
        assert_eq!(settings.selection(CosmeticCategory::Wings), 1);
        assert_eq!(settings.selection(CosmeticCategory::Auras), 2);
        assert_eq!(settings.palette_rgb(), 0x63D6FF);
    }

    #[test]
    fn invalid_indices_are_sanitized_without_restricting_custom_choices() {
        let mut settings = CosmeticsSettings::default();
        settings.selections[CosmeticCategory::Wings.index()] = u8::MAX;
        settings.palette = u8::MAX;
        settings.sanitize();
        assert_eq!(settings.selection(CosmeticCategory::Wings), 1);
        assert_eq!(settings.palette, 3);
        settings.set_selection(CosmeticCategory::Wings, 2);
        assert_eq!(settings.selection(CosmeticCategory::Wings), 2);
    }
}
