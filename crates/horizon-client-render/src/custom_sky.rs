//! OptiFine Custom Sky (`assets/minecraft/optifine/sky/world0/sky<N>.properties`)
//! parsing and layer selection.
//!
//! Each layer describes a skybox texture drawn for a range of day times,
//! optionally restricted by weather and biomes. This module is the pure
//! parsing/selection half: the renderer asks [`CustomSky::active`] which
//! layers apply at a given tick and blends them in file order.

use std::collections::HashMap;

/// One parsed `sky<N>.properties` layer.
#[derive(Clone, Debug, PartialEq)]
pub struct SkyLayer {
    /// Texture path inside the pack, e.g. `optifine/sky/world0/sky1`.
    pub source: String,
    /// First tick of day (0..24000) the layer is visible, inclusive.
    pub start_time: i32,
    /// Last tick of day the layer is visible, exclusive; may wrap past 24000.
    pub end_time: i32,
    /// Weather restriction: `None` means any weather.
    pub weather: Option<Weather>,
    /// Biome names the layer is restricted to; empty means all biomes.
    pub biomes: Vec<String>,
    /// Blend mode name from the file (`add`, `multiply`, ...), kept verbatim.
    pub blend: String,
    /// Whether the skybox rotates with time.
    pub rotate: bool,
    /// Rotation speed multiplier.
    pub speed: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weather {
    Clear,
    Rain,
    Thunder,
}

impl Weather {
    fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "clear" | "none" => Some(Self::Clear),
            "rain" | "snow" => Some(Self::Rain),
            "thunder" | "thunderstorm" => Some(Self::Thunder),
            _ => None,
        }
    }
}

/// Parses one OptiFine sky properties file. Returns `None` when the file has
/// no usable `source` texture.
pub fn parse_layer(text: &str, fallback_source: &str) -> Option<SkyLayer> {
    let mut props: HashMap<String, String> = HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('!') {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            props.insert(
                key.trim().to_ascii_lowercase(),
                value.trim().to_owned(),
            );
        }
    }
    let source = props
        .get("source")
        .cloned()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| fallback_source.to_owned());
    if source.is_empty() {
        return None;
    }
    let start_time = parse_time(props.get("starttime"), 0);
    let mut end_time = parse_time(props.get("endtime"), 24000);
    if end_time <= start_time {
        end_time += 24000;
    }
    Some(SkyLayer {
        source,
        start_time,
        end_time,
        weather: props.get("weather").and_then(|w| Weather::parse(w)),
        biomes: props
            .get("biomes")
            .map(|b| {
                b.split_whitespace()
                    .map(|s| s.to_owned())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default(),
        blend: props
            .get("blend")
            .cloned()
            .unwrap_or_else(|| "add".to_owned()),
        rotate: props
            .get("rotate")
            .map(|v| v.eq_ignore_ascii_case("true"))
            .unwrap_or(true),
        speed: props
            .get("speed")
            .and_then(|v| v.parse().ok())
            .unwrap_or(1.0),
    })
}

/// OptiFine times are `H:MM` (hour 0 = 06:00 in game ticks) or raw ticks.
fn parse_time(value: Option<&String>, default: i32) -> i32 {
    let Some(value) = value else {
        return default;
    };
    let value = value.trim();
    if let Some((h, m)) = value.split_once(':') {
        let hours: i32 = h.trim().parse().unwrap_or(0);
        let minutes: i32 = m.trim().parse().unwrap_or(0);
        // OptiFine hour 0 is sunrise (tick 6000 is noon in vanilla terms:
        // day tick 0 is 06:00). Convert clock time to day ticks.
        let clock_minutes = hours.rem_euclid(24) * 60 + minutes.rem_euclid(60);
        let ticks = ((clock_minutes - 360).rem_euclid(1440) * 1000) / 60;
        return ticks;
    }
    value.parse().unwrap_or(default).rem_euclid(24000)
}

/// A world's set of custom sky layers, in file order.
#[derive(Clone, Debug, Default)]
pub struct CustomSky {
    pub layers: Vec<SkyLayer>,
}

impl CustomSky {
    /// Layers active at `day_time` (0..24000) under `weather` in `biome`,
    /// with their fade weight (OptiFine fades 1 hour at each end).
    pub fn active(
        &self,
        day_time: i64,
        weather: Weather,
        biome: Option<&str>,
    ) -> Vec<(&SkyLayer, f32)> {
        let t = day_time.rem_euclid(24000) as i32;
        let mut out = Vec::new();
        for layer in &self.layers {
            if layer.weather.is_some_and(|w| w != weather) {
                continue;
            }
            if !layer.biomes.is_empty()
                && biome.is_none_or(|b| !layer.biomes.iter().any(|x| x == b))
            {
                continue;
            }
            // Minutes since the (possibly wrapped) window opened.
            let span = layer.end_time - layer.start_time;
            let elapsed = (t - layer.start_time).rem_euclid(24000);
            if elapsed >= span.min(24000) && span < 24000 {
                continue;
            }
            let fade = 1000.min(span / 2).max(1);
            let weight = if elapsed < fade {
                elapsed as f32 / fade as f32
            } else if elapsed > span - fade {
                ((span - elapsed) as f32 / fade as f32).max(0.0)
            } else {
                1.0
            };
            out.push((layer, weight.clamp(0.0, 1.0)));
        }
        out
    }

    pub fn is_empty(&self) -> bool {
        self.layers.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_optifine_properties() {
        let layer = parse_layer(
            "source=optifine/sky/world0/day\nstartTime=0:00\nendTime=12:00\nweather=clear\nblend=add\n",
            "fallback",
        )
        .unwrap();
        assert_eq!(layer.source, "optifine/sky/world0/day");
        assert_eq!(layer.weather, Some(Weather::Clear));
        // 0:00 clock is 06:00 game time = tick 18000 of the previous cycle,
        // expressed as day ticks by parse_time.
        assert_eq!(layer.start_time, 18000);
    }

    #[test]
    fn wrapped_window_is_active_at_midnight() {
        let mut sky = CustomSky::default();
        sky.layers.push(SkyLayer {
            source: "night".into(),
            start_time: 18000,
            end_time: 6000 + 24000,
            weather: None,
            biomes: Vec::new(),
            blend: "add".into(),
            rotate: true,
            speed: 1.0,
        });
        assert_eq!(sky.active(0, Weather::Clear, None).len(), 1);
        assert!(sky.active(12000, Weather::Clear, None).is_empty());
    }

    #[test]
    fn weather_and_biome_restrictions_apply() {
        let layer = parse_layer(
            "source=x\nweather=rain\nbiomes=minecraft:desert minecraft:badlands\n",
            "f",
        )
        .unwrap();
        let sky = CustomSky {
            layers: vec![layer],
        };
        assert!(sky.active(6000, Weather::Clear, Some("minecraft:desert")).is_empty());
        assert_eq!(
            sky.active(6000, Weather::Rain, Some("minecraft:desert")).len(),
            1
        );
        assert!(sky.active(6000, Weather::Rain, Some("minecraft:plains")).is_empty());
    }
}
