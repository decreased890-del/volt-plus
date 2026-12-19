//! Built-in Volt+ Cosmetics catalog, saved loadouts, and local animation state.
//!
//! Designed for local visibility first (launcher preview and local player rendering),
//! with JSON persistence in `volt-cosmetics.json` so loadouts survive restarts.
//! Wings are stored in their own slot so they can be worn simultaneously with capes.

use serde::{Deserialize, Serialize};
use std::path::Path;

pub const FILE_NAME: &str = "volt-cosmetics.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CosmeticCategory {
    Wings,
    Pets,
    Emotes,
    FistGear,
    Trails,
    Auras,
}

impl CosmeticCategory {
    pub const ALL: [Self; 6] = [
        Self::Wings,
        Self::Pets,
        Self::Emotes,
        Self::FistGear,
        Self::Trails,
        Self::Auras,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Wings => "Wings",
            Self::Pets => "Pets",
            Self::Emotes => "Emotes",
            Self::FistGear => "Fist Gear",
            Self::Trails => "Trails",
            Self::Auras => "Hats & Auras",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CosmeticItem {
    pub id: &'static str,
    pub name: &'static str,
    pub category: CosmeticCategory,
    pub primary_color: u32,
    pub accent_color: u32,
    pub description: &'static str,
}

pub const CATALOG: &[CosmeticItem] = &[
    // Wings (coexist with capes!)
    CosmeticItem {
        id: "wings_volt_energy",
        name: "Volt Energy Wings",
        category: CosmeticCategory::Wings,
        primary_color: 0x9A86FF,
        accent_color: 0x5CE1E6,
        description: "Pulsing violet-cyan energy wings. Wearable with capes.",
    },
    CosmeticItem {
        id: "wings_angel",
        name: "Angel Wings",
        category: CosmeticCategory::Wings,
        primary_color: 0xF5F7FF,
        accent_color: 0xD8E2FF,
        description: "Soft feathered wings with a gentle glide flap.",
    },
    CosmeticItem {
        id: "wings_phoenix",
        name: "Solar Phoenix",
        category: CosmeticCategory::Wings,
        primary_color: 0xFF7B2F,
        accent_color: 0xFFD166,
        description: "Blazing flame wings that shimmer in motion.",
    },
    CosmeticItem {
        id: "wings_phantom",
        name: "Phantom Wings",
        category: CosmeticCategory::Wings,
        primary_color: 0x3D4C8A,
        accent_color: 0x6FFFE9,
        description: "Spectral membrane wings with glowing tips.",
    },
    CosmeticItem {
        id: "wings_shadow_bat",
        name: "Shadow Bat",
        category: CosmeticCategory::Wings,
        primary_color: 0x262335,
        accent_color: 0xB56BFF,
        description: "Dark sculpted wings trimmed in amethyst.",
    },
    // Pets
    CosmeticItem {
        id: "pet_volt_spark",
        name: "Volt Spark",
        category: CosmeticCategory::Pets,
        primary_color: 0x9A86FF,
        accent_color: 0xFFFFFF,
        description: "Orbiting electric orb that bobs beside your shoulder.",
    },
    CosmeticItem {
        id: "pet_mini_dragon",
        name: "Mini Dragon",
        category: CosmeticCategory::Pets,
        primary_color: 0x6D4AFF,
        accent_color: 0xFF6B9D,
        description: "Tiny winged dragon fluttering in a figure-8.",
    },
    CosmeticItem {
        id: "pet_floatie_slime",
        name: "Floatie Slime",
        category: CosmeticCategory::Pets,
        primary_color: 0x52D681,
        accent_color: 0xB5F7C6,
        description: "Bouncy translucent slime companion.",
    },
    CosmeticItem {
        id: "pet_arcane_owl",
        name: "Arcane Owl",
        category: CosmeticCategory::Pets,
        primary_color: 0x4ECDC4,
        accent_color: 0xFFE66D,
        description: "Wise mystic owl with slow glowing wingbeats.",
    },
    CosmeticItem {
        id: "pet_star_wisp",
        name: "Star Wisp",
        category: CosmeticCategory::Pets,
        primary_color: 0xFFE066,
        accent_color: 0xFFFFFF,
        description: "Bright wandering star leaving faint dust.",
    },
    // Emotes
    CosmeticItem {
        id: "emote_wave",
        name: "Wave",
        category: CosmeticCategory::Emotes,
        primary_color: 0x60A5FA,
        accent_color: 0xDBEAFE,
        description: "Friendly overhead wave animation.",
    },
    CosmeticItem {
        id: "emote_volt_salute",
        name: "Volt Salute",
        category: CosmeticCategory::Emotes,
        primary_color: 0x9A86FF,
        accent_color: 0x5CE1E6,
        description: "Sharp lightning salute with a glowing pulse.",
    },
    CosmeticItem {
        id: "emote_victory_spin",
        name: "Victory Spin",
        category: CosmeticCategory::Emotes,
        primary_color: 0xFBBF24,
        accent_color: 0xFEF3C7,
        description: "Smooth 360 celebration spin.",
    },
    CosmeticItem {
        id: "emote_backflip",
        name: "Backflip",
        category: CosmeticCategory::Emotes,
        primary_color: 0xFB7185,
        accent_color: 0xFFE4E6,
        description: "Crisp aerial tuck and landing pose.",
    },
    CosmeticItem {
        id: "emote_levitate",
        name: "Levitate",
        category: CosmeticCategory::Emotes,
        primary_color: 0xA78BFA,
        accent_color: 0x38BDF8,
        description: "Hover gracefully with swirling energy.",
    },
    // Fist Gear / Effects
    CosmeticItem {
        id: "fist_volt_gauntlets",
        name: "Volt Gauntlets",
        category: CosmeticCategory::FistGear,
        primary_color: 0x9A86FF,
        accent_color: 0x5CE1E6,
        description: "Charged armored cuffs with crackling arcs.",
    },
    CosmeticItem {
        id: "fist_plasma_knuckles",
        name: "Plasma Knuckles",
        category: CosmeticCategory::FistGear,
        primary_color: 0xF472B6,
        accent_color: 0xFDE047,
        description: "High-voltage impact rings around the fists.",
    },
    CosmeticItem {
        id: "fist_frost_claws",
        name: "Frost Claws",
        category: CosmeticCategory::FistGear,
        primary_color: 0x67E8F9,
        accent_color: 0xE0F2FE,
        description: "Crystalline ice shards radiating cold mist.",
    },
    CosmeticItem {
        id: "fist_ember_fists",
        name: "Ember Fists",
        category: CosmeticCategory::FistGear,
        primary_color: 0xF97316,
        accent_color: 0xFEF08A,
        description: "Molten wraps that spark on every swing.",
    },
    CosmeticItem {
        id: "fist_void_touch",
        name: "Void Touch",
        category: CosmeticCategory::FistGear,
        primary_color: 0x4C1D95,
        accent_color: 0xC084FC,
        description: "Dark gravity wisps curling off both hands.",
    },
    // Trails
    CosmeticItem {
        id: "trail_electric",
        name: "Electric Bolts",
        category: CosmeticCategory::Trails,
        primary_color: 0x9A86FF,
        accent_color: 0x5CE1E6,
        description: "Jagged neon sparks trailing behind movement.",
    },
    CosmeticItem {
        id: "trail_starlight",
        name: "Starlight",
        category: CosmeticCategory::Trails,
        primary_color: 0xFDE68A,
        accent_color: 0xFFFFFF,
        description: "Twinkling stars drifting in your wake.",
    },
    CosmeticItem {
        id: "trail_ember",
        name: "Ember Sparks",
        category: CosmeticCategory::Trails,
        primary_color: 0xFF6B35,
        accent_color: 0xFFD166,
        description: "Rising glowing embers as you sprint.",
    },
    CosmeticItem {
        id: "trail_prism",
        name: "Prism Ribbon",
        category: CosmeticCategory::Trails,
        primary_color: 0x38BDF8,
        accent_color: 0xF472B6,
        description: "Smooth color-shifting light ribbon.",
    },
    CosmeticItem {
        id: "trail_void",
        name: "Void Mist",
        category: CosmeticCategory::Trails,
        primary_color: 0x6D28D9,
        accent_color: 0x1E1B4B,
        description: "Swirling shadow particles along your path.",
    },
    // Hats & Auras
    CosmeticItem {
        id: "aura_volt_crown",
        name: "Volt Crown",
        category: CosmeticCategory::Auras,
        primary_color: 0xFBBF24,
        accent_color: 0x9A86FF,
        description: "Floating geometric crown with violet gems.",
    },
    CosmeticItem {
        id: "aura_neon_halo",
        name: "Neon Halo",
        category: CosmeticCategory::Auras,
        primary_color: 0x5CE1E6,
        accent_color: 0x9A86FF,
        description: "Tilted luminous ring hovering overhead.",
    },
    CosmeticItem {
        id: "aura_crystal_horns",
        name: "Crystal Horns",
        category: CosmeticCategory::Auras,
        primary_color: 0xC084FC,
        accent_color: 0xF5D0FE,
        description: "Glowing faceted horns framing the head.",
    },
    CosmeticItem {
        id: "aura_orbit_runes",
        name: "Orbiting Runes",
        category: CosmeticCategory::Auras,
        primary_color: 0x38BDF8,
        accent_color: 0xBAE6FD,
        description: "Three rotating glyphs circling your character.",
    },
    CosmeticItem {
        id: "aura_aurora",
        name: "Aurora Aura",
        category: CosmeticCategory::Auras,
        primary_color: 0x34D399,
        accent_color: 0x818CF8,
        description: "Soft northern-lights halo rippling outward.",
    },
];

pub fn find_item(id: &str) -> Option<&'static CosmeticItem> {
    CATALOG.iter().find(|item| item.id == id)
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EquippedCosmetics {
    pub wings: Option<String>,
    pub pet: Option<String>,
    pub emote: Option<String>,
    pub fist_gear: Option<String>,
    pub trail: Option<String>,
    pub aura: Option<String>,
}

impl EquippedCosmetics {
    pub fn get(&self, cat: CosmeticCategory) -> Option<&str> {
        match cat {
            CosmeticCategory::Wings => self.wings.as_deref(),
            CosmeticCategory::Pets => self.pet.as_deref(),
            CosmeticCategory::Emotes => self.emote.as_deref(),
            CosmeticCategory::FistGear => self.fist_gear.as_deref(),
            CosmeticCategory::Trails => self.trail.as_deref(),
            CosmeticCategory::Auras => self.aura.as_deref(),
        }
    }

    pub fn set(&mut self, cat: CosmeticCategory, id: Option<String>) {
        match cat {
            CosmeticCategory::Wings => self.wings = id,
            CosmeticCategory::Pets => self.pet = id,
            CosmeticCategory::Emotes => self.emote = id,
            CosmeticCategory::FistGear => self.fist_gear = id,
            CosmeticCategory::Trails => self.trail = id,
            CosmeticCategory::Auras => self.aura = id,
        }
    }

    pub fn toggle(&mut self, cat: CosmeticCategory, id: &str) {
        if self.get(cat) == Some(id) {
            self.set(cat, None);
        } else {
            self.set(cat, Some(id.to_owned()));
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CosmeticLoadout {
    pub name: String,
    pub equipped: EquippedCosmetics,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CosmeticsStore {
    pub equipped: EquippedCosmetics,
    pub loadouts: Vec<CosmeticLoadout>,
    #[serde(skip)]
    pub active_category: CosmeticCategory,
    #[serde(skip)]
    pub anim_time: f32,
    #[serde(skip)]
    pub active_emote_timer: f32,
}

impl Default for CosmeticsStore {
    fn default() -> Self {
        Self {
            equipped: EquippedCosmetics {
                wings: Some("wings_volt_energy".to_owned()),
                pet: Some("pet_volt_spark".to_owned()),
                emote: Some("emote_volt_salute".to_owned()),
                fist_gear: Some("fist_volt_gauntlets".to_owned()),
                trail: Some("trail_electric".to_owned()),
                aura: Some("aura_neon_halo".to_owned()),
            },
            loadouts: vec![
                CosmeticLoadout {
                    name: "Volt Default".to_owned(),
                    equipped: EquippedCosmetics {
                        wings: Some("wings_volt_energy".to_owned()),
                        pet: Some("pet_volt_spark".to_owned()),
                        emote: Some("emote_volt_salute".to_owned()),
                        fist_gear: Some("fist_volt_gauntlets".to_owned()),
                        trail: Some("trail_electric".to_owned()),
                        aura: Some("aura_neon_halo".to_owned()),
                    },
                },
                CosmeticLoadout {
                    name: "Sky Guardian".to_owned(),
                    equipped: EquippedCosmetics {
                        wings: Some("wings_angel".to_owned()),
                        pet: Some("pet_star_wisp".to_owned()),
                        emote: Some("emote_levitate".to_owned()),
                        fist_gear: Some("fist_frost_claws".to_owned()),
                        trail: Some("trail_starlight".to_owned()),
                        aura: Some("aura_volt_crown".to_owned()),
                    },
                },
                CosmeticLoadout {
                    name: "Solar Striker".to_owned(),
                    equipped: EquippedCosmetics {
                        wings: Some("wings_phoenix".to_owned()),
                        pet: Some("pet_mini_dragon".to_owned()),
                        emote: Some("emote_victory_spin".to_owned()),
                        fist_gear: Some("fist_ember_fists".to_owned()),
                        trail: Some("trail_ember".to_owned()),
                        aura: Some("aura_orbit_runes".to_owned()),
                    },
                },
            ],
            active_category: CosmeticCategory::Wings,
            anim_time: 0.0,
            active_emote_timer: 0.0,
        }
    }
}

impl CosmeticsStore {
    pub fn load(home: &Path) -> Self {
        let path = home.join(FILE_NAME);
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str::<Self>(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, home: &Path) {
        let path = home.join(FILE_NAME);
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, json);
        }
    }

    pub fn tick(&mut self, dt: f32) {
        self.anim_time = (self.anim_time + dt.max(0.0).min(0.1)) % 3600.0;
        if self.active_emote_timer > 0.0 {
            self.active_emote_timer = (self.active_emote_timer - dt.max(0.0)).max(0.0);
        }
    }

    pub fn save_loadout(&mut self, home: &Path) {
        let idx = self.loadouts.len() + 1;
        let name = format!("Loadout {idx}");
        self.loadouts.push(CosmeticLoadout {
            name,
            equipped: self.equipped.clone(),
        });
        self.save(home);
    }

    pub fn apply_loadout(&mut self, index: usize, home: &Path) {
        if let Some(loadout) = self.loadouts.get(index) {
            self.equipped = loadout.equipped.clone();
            self.active_emote_timer = 2.0;
            self.save(home);
        }
    }

    pub fn delete_loadout(&mut self, index: usize, home: &Path) {
        if index < self.loadouts.len() {
            self.loadouts.remove(index);
            self.save(home);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_loadout_has_all_categories_and_toggle_works() {
        let mut store = CosmeticsStore::default();
        assert_eq!(store.equipped.get(CosmeticCategory::Wings), Some("wings_volt_energy"));
        store.equipped.toggle(CosmeticCategory::Wings, "wings_volt_energy");
        assert_eq!(store.equipped.get(CosmeticCategory::Wings), None);
        store.equipped.toggle(CosmeticCategory::Wings, "wings_angel");
        assert_eq!(store.equipped.get(CosmeticCategory::Wings), Some("wings_angel"));
    }

    #[test]
    fn catalog_ids_are_unique_and_tick_advances_animation() {
        let mut seen = std::collections::HashSet::new();
        for item in CATALOG {
            assert!(seen.insert(item.id), "duplicate cosmetic id: {}", item.id);
        }
        let mut store = CosmeticsStore::default();
        store.tick(0.05);
        assert!(store.anim_time > 0.0);
    }
}
