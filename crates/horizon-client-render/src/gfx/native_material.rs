//! The material stage of Horizon's own shader packs (docs/shaders.md): the pack's `material`
//! function gives the lit colour of each point of a block's surface, before the alpha test and
//! fog. Terrain still draws with Horizon's meshes, culling and draw lists; only its pipelines
//! change. Their shader is the pack's stage (`CheckedStage::source`), then a copy of
//! terrain.wgsl's terrain section whose names all take a `horizon_terrain_` prefix
//! (`wgsl_prefix.rs`), then entries that hand the pack what vanilla's `fs_solid` and
//! `fs_translucent` combine: the texture, the vertex tint, the light levels and the lightmap's
//! colour. They read the terrain's group 0, the flat draws' group 1 where those run, and the
//! pack's frame at group 3.

use horizon_shader_api::{StageKind, check::CheckedStage, stages::GROUP};

use super::native_post::{FrameBindings, NativeFrame, present_constants};
use super::wgsl_prefix::prefixed;

const PREFIX: &str = "horizon_terrain_";

/// The entries around the pack's `material`: vanilla's vertex work without the lightmap
/// product, then the material, the alpha test and fog as `fs_solid` and `fs_translucent` do.
const ENTRIES_HEAD: &str = "
@group(3) @binding(5) var<uniform> horizon_terrain_layer_kinds: array<vec4<u32>, 256>;
override horizon_terrain_volt_pack: bool = false;
override horizon_terrain_wave_plants: bool = false;
override horizon_terrain_wave_leaves: bool = false;
override horizon_terrain_wave_water: bool = false;
override horizon_terrain_storm_wind: bool = false;
override horizon_terrain_wind_speed: f32 = 1.0;
override horizon_terrain_wind_strength: f32 = 1.0;

// The manifest's `[material] fog`: false when the pack fogs its surfaces itself.
override horizon_material_fog: bool = true;
fn horizon_material_fogged(color: vec4<f32>, spherical: f32, cylindrical: f32) -> vec4<f32> {
    if horizon_material_fog {
        return horizon_terrain_apply_fog(color, spherical, cylindrical);
    }
    return color;
}
struct HorizonMaterialOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) tint: vec4<f32>,
    @location(2) lightmap: vec3<f32>,
    @location(3) position: vec3<f32>,
    // Packed (light.x, light.y, spherical, cylindrical) to stay within mobile varying limits.
    @location(4) light_dist: vec4<f32>,
    // Packed (layer, face, fluid_quad, bitcast<u32>(emission)).
    @location(5) @interpolate(flat) flat_info: vec4<u32>,
}
fn horizon_material_layer_kind(raw_layer: u32) -> u32 {
    let idx = raw_layer & 0x7fffu;
    if idx >= 8192u {
        return 0u;
    }
    let packed4 = horizon_terrain_layer_kinds[idx >> 5u];
    let comp = (idx >> 3u) & 3u;
    var word = packed4.x;
    if comp == 1u {
        word = packed4.y;
    } else if comp == 2u {
        word = packed4.z;
    } else if comp == 3u {
        word = packed4.w;
    }
    return (word >> ((idx & 7u) * 4u)) & 15u;
}
fn horizon_material_vertex(position: vec3<f32>, uv: vec2<f32>, layer: u32, color: vec4<f32>,
    light: vec2<u32>, origin: vec3<f32>) -> HorizonMaterialOut {
    let flags = u32(round(color.a * 255.0));
    let high = flags >> 4u;
    let fluid = high >= 8u && (high & 7u) < 6u;
    let face = min(high & 7u, 5u);
    let tier = 15u - (flags & 15u);
    let emission = select(min(f32(tier) * 7.0 / 15.0, 1.0), 0.0, tier == 0u);
    let block = max(f32(light.y), horizon_terrain_dynamic_block_light(position + origin));
    let sky = f32(light.x);
    let light_norm = min(vec2(block, sky) / 240.0, vec2(1.0));
    var pos = horizon_vertex_move(VertexInput(position + origin, uv,
        horizon_sprite_material(layer & 0x7fffu), light_norm, vec4(color.rgb, 1.0), face, u32(fluid),
        position, horizon_sprite_tags(layer & 0x7fffu), emission));
    var mat_tag = 1.0;
    if horizon_terrain_volt_pack {
        let kind = horizon_material_layer_kind(layer);
        if kind == 5u || kind == 6u {
            mat_tag = 0.125;
        } else if kind == 9u {
            mat_tag = 0.28;
        } else if kind >= 1u && kind <= 4u {
            mat_tag = 0.44;
        } else if kind == 7u {
            mat_tag = 0.60;
        } else if tier > 0u {
            mat_tag = 0.76;
        } else if kind == 8u {
            mat_tag = 0.90;
        }
        if kind >= 1u && kind <= 5u {
            let dist_fade = clamp(1.0 - length(pos) * (1.0 / 56.0), 0.0, 1.0);
            if dist_fade > 0.001 {
                let cam_mod = frame.camera_position - floor(frame.camera_position * (1.0 / 64.0)) * 64.0;
                let wp = pos + cam_mod;
                let storm = select(1.0, 1.0 + frame.rain * 0.45 + frame.thunder * 0.40, horizon_terrain_storm_wind);
                let rate = select(1.0, 1.30, horizon_terrain_storm_wind && frame.rain > 0.2);
                let t = frame.time * horizon_terrain_wind_speed * rate;
                let amp = horizon_terrain_wind_strength * storm * dist_fade;
                if kind == 1u && horizon_terrain_wave_leaves {
                    let px = wp.x * 0.7853982 + wp.y * 0.5890486 + wp.z * 0.3926991;
                    let pz = wp.z * 0.7853982 - wp.x * 0.3926991 + wp.y * 0.4908739;
                    let gust = 0.75 + 0.25 * sin(t * 0.7 + (wp.x + wp.z) * 0.0981748);
                    let s = 0.036 * amp * gust;
                    pos.x += sin(t * 2.1 + px) * s;
                    pos.y += cos(t * 1.7 + px + pz) * (s * 0.35);
                    pos.z += cos(t * 1.85 + pz) * s;
                } else if (kind >= 2u && kind <= 4u) && horizon_terrain_wave_plants {
                    var weight = clamp(1.0 - uv.y, 0.0, 1.0);
                    if kind == 3u {
                        weight = 1.0 + 0.80 * clamp(1.0 - uv.y, 0.0, 1.0);
                    } else if kind == 4u {
                        weight = clamp(uv.y, 0.0, 1.0);
                    }
                    let px = wp.x * 1.1780972 + wp.z * 0.7853982;
                    let pz = wp.z * 1.1780972 - wp.x * 0.5890486;
                    let gust = 0.70 + 0.30 * sin(t * 0.85 + (wp.x * 0.1963495 + wp.z * 0.0981748));
                    let s = 0.055 * weight * amp * gust;
                    let dx = sin(t * 2.6 + px) * s;
                    let dz = cos(t * 2.25 + pz) * (s * 0.85);
                    pos.x += dx;
                    pos.z += dz;
                    pos.y -= (dx * dx + dz * dz) * 1.8;
                } else if kind == 5u && horizon_terrain_wave_water {
                    let w1 = sin(t * 2.2 + wp.x * 0.7853982 + wp.z * 0.3926991);
                    let w2 = cos(t * 1.65 - wp.x * 0.3926991 + wp.z * 0.7853982);
                    pos.y += ((w1 + w2) * 0.5 - 0.55) * 0.026 * min(amp, 1.5);
                }
            }
        }
    }
    var out: HorizonMaterialOut;
    out.clip = horizon_terrain_globals.view_proj * vec4(pos, 1.0);
    out.uv = uv;
    out.tint = vec4(color.rgb, mat_tag);
    out.lightmap = horizon_terrain_sample_lightmap(sky / 16.0, block / 16.0).rgb;
    out.position = pos;
    out.light_dist = vec4(light_norm, length(pos), max(length(pos.xz), abs(pos.y)));
    out.flat_info = vec4(layer, face, u32(fluid), bitcast<u32>(emission));
    return out;
}
@vertex fn horizon_material_vs(
    @location(0) position: vec3<f32>, @location(1) uv: vec2<u32>,
    @location(2) layer: u32, @location(3) color: vec4<f32>, @location(4) light: vec2<u32>,
    @location(5) origin: vec4<f32>) -> HorizonMaterialOut {
    return horizon_material_vertex(position, horizon_terrain_terrain_uv(uv, origin.w), layer,
        color, light, origin.xyz);
}
";
const ENTRIES_FLAT: &str = "
@vertex fn horizon_material_vs_flat(
    @builtin(vertex_index) vertex: u32,
    @location(0) position: vec3<f32>, @location(1) uv: vec2<u32>,
    @location(2) layer: u32, @location(3) color: vec4<f32>, @location(4) light: vec2<u32>
) -> HorizonMaterialOut {
    let origin = horizon_terrain_slot_origins[horizon_terrain_block_slots[vertex >> 8u]];
    return horizon_material_vertex(position, horizon_terrain_terrain_uv(uv, origin.w), layer,
        color, light, origin.xyz);
}
";
const ENTRIES_SPRITE: &str = "
fn horizon_block_sprite(uv: vec2<f32>, layer: u32, lod: f32) -> vec4<f32> {
    let s = horizon_terrain_sprite_sampler;
    let idx = layer & 0x7fffu;
    let l = i32(idx % horizon_terrain_SPRITE_SPLIT);
    switch idx / horizon_terrain_SPRITE_SPLIT {
        case 0u: { return textureSampleLevel(horizon_terrain_sprites, s, uv, l, lod); }
        case 1u: { return textureSampleLevel(horizon_terrain_sprites_1, s, uv, l, lod); }
        case 2u: { return textureSampleLevel(horizon_terrain_sprites_2, s, uv, l, lod); }
        case 3u: { return textureSampleLevel(horizon_terrain_sprites_3, s, uv, l, lod); }
        case 4u: { return textureSampleLevel(horizon_terrain_sprites_4, s, uv, l, lod); }
        case 5u: { return textureSampleLevel(horizon_terrain_sprites_5, s, uv, l, lod); }
        case 6u: { return textureSampleLevel(horizon_terrain_sprites_6, s, uv, l, lod); }
        default: { return textureSampleLevel(horizon_terrain_sprites_7, s, uv, l, lod); }
    }
}
fn horizon_block_sprite_size() -> vec2<f32> {
    return vec2<f32>(textureDimensions(horizon_terrain_sprites).xy);
}
";
const ENTRIES_SPRITE_GLES: &str = "
fn horizon_block_sprite(uv: vec2<f32>, layer: u32, lod: f32) -> vec4<f32> {
    let s = horizon_terrain_sprite_sampler;
    let idx = layer & 0x7fffu;
    let l = i32(idx % horizon_terrain_SPRITE_SPLIT);
    let array_index = idx / horizon_terrain_SPRITE_SPLIT;
    if horizon_terrain_SPRITE_ARRAYS == 1u || array_index == 0u { return textureSampleLevel(horizon_terrain_sprites, s, uv, l, lod); }
    if array_index == 1u { return textureSampleLevel(horizon_terrain_sprites_1, s, uv, l, lod); }
    if array_index == 2u { return textureSampleLevel(horizon_terrain_sprites_2, s, uv, l, lod); }
    if array_index == 3u { return textureSampleLevel(horizon_terrain_sprites_3, s, uv, l, lod); }
    if array_index == 4u { return textureSampleLevel(horizon_terrain_sprites_4, s, uv, l, lod); }
    if array_index == 5u { return textureSampleLevel(horizon_terrain_sprites_5, s, uv, l, lod); }
    if array_index == 6u { return textureSampleLevel(horizon_terrain_sprites_6, s, uv, l, lod); }
    return textureSampleLevel(horizon_terrain_sprites_7, s, uv, l, lod);
}
fn horizon_block_sprite_size() -> vec2<f32> {
    return vec2<f32>(textureDimensions(horizon_terrain_sprites).xy);
}
";

// The prelude's `block_normal_map` and `block_specular_map`: the resource packs' LabPBR maps
// in the pack's frame group (3), one array each, a blank 1x1 without them.
const PBR_LIVE: &str = "
@group(3) @binding(12) var horizon_pbr_normals: texture_2d_array<f32>;
@group(3) @binding(13) var horizon_pbr_specular: texture_2d_array<f32>;
fn horizon_block_pbr_present() -> bool {
    return textureDimensions(horizon_pbr_normals).x > 1u;
}
fn horizon_block_pbr_size() -> vec2<f32> {
    return vec2<f32>(textureDimensions(horizon_pbr_normals).xy);
}
fn horizon_block_pbr(uv: vec2<f32>, layer: u32, lod: f32, map: u32) -> vec4<f32> {
    if !horizon_block_pbr_present() || layer >= textureNumLayers(horizon_pbr_normals) {
        return select(vec4<f32>(0.5, 0.5, 1.0, 1.0), vec4<f32>(0.0), map == 1u);
    }
    let s = horizon_terrain_sprite_sampler;
    let scale = f32(textureDimensions(horizon_terrain_sprites).x)
        / f32(max(textureDimensions(horizon_pbr_normals).x, 1u));
    let l = max(lod - log2(max(scale, 1e-4)), 0.0);
    if map == 0u {
        return textureSampleLevel(horizon_pbr_normals, s, uv, i32(layer), l);
    }
    return textureSampleLevel(horizon_pbr_specular, s, uv, i32(layer), l);
}
";

const PBR_STUB_MATERIAL: &str = "
fn horizon_block_pbr_present() -> bool {
    return false;
}
fn horizon_block_pbr_size() -> vec2<f32> {
    return vec2<f32>(16.0);
}
fn horizon_block_pbr(uv: vec2<f32>, layer: u32, lod: f32, map: u32) -> vec4<f32> {
    return select(vec4<f32>(0.5, 0.5, 1.0, 1.0), vec4<f32>(0.0), map == 1u);
}
";

const ENTRIES_TAIL: &str = "
fn horizon_material_color(in: HorizonMaterialOut, translucent: bool) -> vec4<f32> {
    let layer = in.flat_info.x;
    let face = in.flat_info.y;
    let fluid_quad = in.flat_info.z;
    let emission = bitcast<f32>(in.flat_info.w);
    let albedo = horizon_terrain_sprite(in.uv, layer & 0x7fffu);
    horizon_block_layer = layer & 0x7fffu;
    // The mip level of this point in the terrain sprite atlas: its own texels, as the sampler would pick.
    let texels = in.uv * horizon_block_sprite_size();
    let footprint = max(dot(dpdx(texels), dpdx(texels)), dot(dpdy(texels), dpdy(texels)));
    horizon_block_lod = max(0.5 * log2(max(footprint, 1e-8)), 0.0);
    // Water draws translucent and lava solid, so the pass resolves the fluid kind.
    let fluid = select(0u, select(2u, 1u, translucent), fluid_quad != 0u);
    let normal = horizon_material_normal(in.position);
    let tangent = horizon_material_tangent(in.position, in.uv, normal);
    let colored_light = horizon_terrain_native_colored_light(in.position);
    return material(MaterialInput(albedo, in.tint, in.light_dist.xy, in.lightmap, in.position, in.uv,
        translucent, horizon_sprite_tags(layer & 0x7fffu),
        horizon_sprite_material(layer & 0x7fffu), in.clip.xy / frame.resolution,
        face, fluid, emission, normal, tangent, colored_light, 0.0)).color;
}
@fragment fn horizon_material_fs_solid(in: HorizonMaterialOut) -> @location(0) vec4<f32> {
    let color = horizon_material_color(in, false);
    // Bit 15 of the layer marks opaque leaves (forceOpaque): no alpha cutout.
    if color.a < 0.5 && (in.flat_info.x & 0x8000u) == 0u { discard; }
    return horizon_material_fogged(vec4(color.rgb, 1.0), in.light_dist.z, in.light_dist.w);
}
@fragment fn horizon_material_fs_translucent(in: HorizonMaterialOut) -> @location(0) vec4<f32> {
    let color = horizon_material_color(in, true);
    if color.a < 0.01 { discard; }
    return horizon_material_fogged(color, in.light_dist.z, in.light_dist.w);
}
";

/// What terrain pipelines are built against: the renderer's layouts and constants.
pub struct TerrainShape<'a> {
    /// The terrain's group 0.
    pub globals: &'a wgpu::BindGroupLayout,
    /// The sky's minimal group 0 (`Globals` uniform only, 0 sampled textures).
    pub sky_globals: &'a wgpu::BindGroupLayout,
    /// The flat draws' group 1, where they run (`flat.rs`).
    pub flat: Option<&'a wgpu::BindGroupLayout>,
    /// terrain.wgsl's `SPRITE_ARRAYS` and `SPRITE_SPLIT`.
    pub sprites: [f64; 2],
    /// The world target's colour format.
    pub format: wgpu::TextureFormat,
    /// The intermediate format for post-processing passes (`Rgba16Float` or `Rgba8Unorm`).
    pub intermediate_format: wgpu::TextureFormat,
    /// Whether the device is running on the OpenGL ES backend.
    pub gl: bool,
    /// Whether low-end terrain sampling compatibility is active.
    pub low_end: bool,
    /// The pack's tags of each tagged sprite layer, as `(layer, bits)`
    /// (`Manifest::sprite_tags`).
    pub sprite_tags: &'a [(u32, u32)],
    /// The pack's material id of each sprite layer with one, as `(layer, id)`
    /// (`Manifest::sprite_materials`).
    pub sprite_materials: &'a [(u32, u32)],
    /// The entities' group 0 (their atlas), for the shadow pass's entity draw.
    pub entities: &'a wgpu::BindGroupLayout,
    /// The weather's groups 0 and 1 (the entities' atlas, the fall clock), for the weather
    /// stage.
    pub weather_groups: [&'a wgpu::BindGroupLayout; 2],
    /// The resource packs' LabPBR maps (normals, specular), when they ship any.
    pub pbr: Option<&'a [wgpu::Texture; 2]>,
}

/// The pack's terrain pipelines: solid (with the cutout test) and translucent, for the
/// renderer's instanced draws and, where they run, its flat ones.
pub struct NativeMaterial {
    pub solid: wgpu::RenderPipeline,
    pub translucent: wgpu::RenderPipeline,
    pub flat: Option<(wgpu::RenderPipeline, wgpu::RenderPipeline)>,
}

/// terrain.wgsl's terrain section (its globals, bindings, sampling, lighting and fog), with
/// every name it declares prefixed.
fn vanilla_terrain(gl: bool, has_flat: bool) -> String {
    prefixed(
        &super::terrain_source::terrain_for_native(gl, has_flat),
        PREFIX,
    )
}

/// The function `name(layer)`, the value of each sprite layer in `table` and 0 for the rest:
/// `horizon_sprite_tags` (`MaterialInput.tags`) and `horizon_sprite_material`
/// (`MaterialInput.material`).
fn layer_table(name: &str, table: &[(u32, u32)]) -> String {
    let mut out = format!("fn {name}(layer: u32) -> u32 {{\n    switch layer {{\n");
    let mut table = table.to_vec();
    table.sort_unstable_by_key(|&(layer, value)| (value, layer));
    for group in table.chunk_by(|a, b| a.1 == b.1) {
        let layers: Vec<String> = group.iter().map(|(layer, _)| format!("{layer}u")).collect();
        out += &format!(
            "        case {}: {{ return {}u; }}\n",
            layers.join(", "),
            group[0].1
        );
    }
    out + "        default: { return 0u; }\n    }\n}\n"
}

fn decl_ident<'a>(line: &'a str, kw: &str) -> Option<&'a str> {
    let rest = line.trim_start().strip_prefix(kw)?;
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let rest = rest.trim_start();
    let ident_len = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .map(char::len_utf8)
        .sum::<usize>();
    (ident_len > 0).then(|| &rest[..ident_len])
}

fn override_ident(line: &str) -> Option<&str> {
    decl_ident(line, "override")
}

fn const_ident(line: &str) -> Option<&str> {
    let trimmed = line.trim();
    if !trimmed.ends_with(';') {
        return None;
    }
    decl_ident(trimmed, "const")
}

/// Extracts the pack's `[vertex]` stage code after `<prelude>` and shared files
/// so all `override` constants (e.g. `waving_plants`), helper functions, and `fn vertex`
/// are linked into the material module without duplicating shared declarations.
fn has_fn_vertex(source: &str) -> bool {
    source.lines().any(|line| {
        let trimmed = line.trim_start();
        trimmed.starts_with("fn vertex(") || trimmed.starts_with("fn vertex ")
    })
}

fn vertex_shim(material_source: &str, vertex_stage: Option<&CheckedStage>) -> String {
    let mut out = String::new();
    if !material_source.contains("struct VertexInput {") {
        out += &horizon_shader_api::inputs::VERTEX_INPUT.wgsl();
    }
    if let Some(vs) = vertex_stage {
        // `stages::compose` already appends the `[vertex]` stage files into `StageKind::Material`.
        // Only emit `vertex_own` if `material_source` does not already define `fn vertex(...)`.
        if !has_fn_vertex(material_source) {
            let api = if material_source.contains("0.2 prelude") {
                horizon_shader_api::Api::V0_2
            } else {
                horizon_shader_api::Api::V0_1
            };
            let v_prelude = StageKind::Vertex.prelude(api);
            let m_prelude = StageKind::Material.prelude(api);
            let v_after = vs.source.strip_prefix(&v_prelude).unwrap_or(&vs.source);
            let m_after = material_source
                .strip_prefix(&m_prelude)
                .unwrap_or(material_source);

            // Strip common line-aligned prefix (texture declarations + shared WGSL files)
            let mut common_bytes = 0usize;
            for (vl, ml) in v_after.split_inclusive('\n').zip(m_after.split_inclusive('\n')) {
                if vl == ml {
                    common_bytes += vl.len();
                } else {
                    break;
                }
            }
            let vertex_own = &v_after[common_bytes..];

            // Collect override and const names already declared in material_source so we never emit duplicates.
            let existing_overrides: std::collections::HashSet<&str> = material_source
                .lines()
                .filter_map(override_ident)
                .collect();
            let existing_consts: std::collections::HashSet<&str> = material_source
                .lines()
                .filter_map(const_ident)
                .collect();

            for line in vertex_own.split_inclusive('\n') {
                if let Some(id) = override_ident(line)
                    && existing_overrides.contains(id)
                {
                    continue;
                }
                if let Some(id) = const_ident(line)
                    && existing_consts.contains(id)
                {
                    continue;
                }
                out += line;
            }
            if !out.ends_with('\n') {
                out.push('\n');
            }
        }
        out += "fn horizon_vertex_move(input: VertexInput) -> vec3<f32> { return vertex(input); }\n";
    } else {
        out += "fn horizon_vertex_move(input: VertexInput) -> vec3<f32> { return input.position; }\n";
    }
    out
}

fn strip_unused_frame_bindings(source: &str, bindings: FrameBindings) -> String {
    let mut out = source.to_owned();
    if !bindings.reflection {
        out = out.replace("@group(3) @binding(1) var reflection: texture_2d<f32>;\n", "");
    }
    if !bindings.reflection && !bindings.block_light {
        out = out.replace("@group(3) @binding(2) var reflection_sampler: sampler;\n", "");
    }
    if !bindings.shadow {
        out = out
            .replace("@group(3) @binding(3) var shadow_map: texture_depth_2d;\n", "")
            .replace("@group(3) @binding(4) var shadow_sampler: sampler_comparison;\n", "");
    }
    if !bindings.translucent_shadow {
        out = out
            .replace(
                "@group(3) @binding(7) var shadow_map_translucent: texture_depth_2d;\n",
                "",
            )
            .replace("@group(3) @binding(8) var shadow_color: texture_2d<f32>;\n", "");
    }
    if !bindings.opaque_depth {
        out = out.replace("@group(3) @binding(6) var opaque_depth: texture_depth_2d;\n", "");
    }
    if !bindings.opaque_color {
        out = out.replace("@group(3) @binding(11) var opaque_color: texture_2d<f32>;\n", "");
    }
    if !bindings.block_light {
        out = out
            .replace(
                "@group(3) @binding(9) var block_light_colors: texture_3d<f32>;\n",
                "",
            )
            .replace(
                "@group(3) @binding(10) var<uniform> block_light_grid: vec4<f32>;\n",
                "",
            );
        for helper in [
            "fn block_light_color(position: vec3<f32>) -> vec4<f32> {\n    let size = vec3<f32>(textureDimensions(block_light_colors));\n    let uvw = (position - block_light_grid.xyz) / (block_light_grid.w * size);\n    if any(uvw < vec3<f32>(0.0)) || any(uvw > vec3<f32>(1.0)) {\n        return vec4<f32>(0.0);\n    }\n    let c = textureSampleLevel(block_light_colors, reflection_sampler, uvw, 0.0);\n    return vec4<f32>(c.rgb * 4.0, c.a);\n}",
            "fn block_light_color(position: vec3<f32>) -> vec4<f32> {\n    let size = vec3<f32>(textureDimensions(block_light_colors));\n    let uvw = (position - block_light_grid.xyz) / (block_light_grid.w * size);\n    if any(uvw < vec3<f32>(0.0)) || any(uvw > vec3<f32>(1.0)) {\n        return vec4<f32>(0.0);\n    }\n    let c = textureSampleLevel(block_light_colors, reflection_sampler, uvw, 0.0);\n    return vec4<f32>(horizon_decode(c.rgb * 4.0), c.a);\n}",
        ] {
            out = out.replace(
                helper,
                "fn block_light_color(position: vec3<f32>) -> vec4<f32> {\n    return vec4<f32>(0.0);\n}",
            );
        }
    }
    out
}

fn shader_source_with(
    source: &str,
    vertex: Option<&CheckedStage>,
    tags: &[(u32, u32)],
    materials: &[(u32, u32)],
    bindings: FrameBindings,
    gl: bool,
    has_flat: bool,
) -> String {
    let filtered = strip_unused_frame_bindings(source, bindings);
    let pbr = if bindings.pbr {
        PBR_LIVE
    } else {
        PBR_STUB_MATERIAL
    };
    let flat_entry = if has_flat { ENTRIES_FLAT } else { "" };
    let sprite_fn = if gl {
        ENTRIES_SPRITE_GLES
    } else {
        ENTRIES_SPRITE
    };
    format!(
        "{filtered}\n{}\n// Horizon's terrain (terrain.wgsl)\n{}{}{}{ENTRIES_HEAD}{flat_entry}{sprite_fn}{pbr}{ENTRIES_TAIL}",
        vertex_shim(&filtered, vertex),
        vanilla_terrain(gl, has_flat),
        layer_table("horizon_sprite_tags", tags),
        layer_table("horizon_sprite_material", materials)
    )
}

#[cfg(test)]
fn shader_source(
    source: &str,
    vertex: Option<&CheckedStage>,
    tags: &[(u32, u32)],
    materials: &[(u32, u32)],
) -> String {
    shader_source_with(source, vertex, tags, materials, FrameBindings::all(), false, true)
}

/// The material's naga module, its errors in the stage's file.
fn module_with(
    stage: &CheckedStage,
    vertex: Option<&CheckedStage>,
    tags: &[(u32, u32)],
    materials: &[(u32, u32)],
    bindings: FrameBindings,
    gl: bool,
    has_flat: bool,
) -> Result<naga::Module, String> {
    let text = shader_source_with(&stage.source, vertex, tags, materials, bindings, gl, has_flat);
    naga::front::wgsl::parse_str(&text)
        .map_err(|e| format!("{}: {}", stage.file, e.emit_to_string(&text)))
}

#[cfg(test)]
fn module(
    stage: &CheckedStage,
    vertex: Option<&CheckedStage>,
    tags: &[(u32, u32)],
    materials: &[(u32, u32)],
) -> Result<naga::Module, String> {
    module_with(stage, vertex, tags, materials, FrameBindings::all(), false, true)
}

impl NativeMaterial {
    /// The pipelines of the pack's material `stage` with the option values `constants`.
    pub fn new(
        device: &wgpu::Device,
        shape: &TerrainShape<'_>,
        frame: &NativeFrame,
        stage: &CheckedStage,
        vertex_stage: Option<&CheckedStage>,
        constants: &[(String, f64)],
        fog: bool,
    ) -> Result<Self, String> {
        let module = module_with(
            stage,
            vertex_stage,
            shape.sprite_tags,
            shape.sprite_materials,
            frame.bindings,
            shape.gl,
            shape.flat.is_some(),
        )?;
        let mut constants = present_constants(&module, constants);
        let sprite_names = [
            "horizon_terrain_SPRITE_ARRAYS",
            "horizon_terrain_SPRITE_SPLIT",
        ];
        constants.extend(sprite_names.into_iter().zip(shape.sprites));
        if shape.low_end || shape.gl {
            constants.push(("horizon_terrain_TERRAIN_SIMPLE_SAMPLE", 1.0));
        }
        if cfg!(target_os = "android") {
            constants.push(("horizon_terrain_TERRAIN_FILTERING", 0.0));
        }
        constants.push(("horizon_material_fog", f64::from(u8::from(fog))));
        let checks = super::GpuChecks::push(device);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(&stage.label),
            source: wgpu::ShaderSource::Naga(std::borrow::Cow::Owned(module)),
        });
        let layout = |flat: Option<&wgpu::BindGroupLayout>| {
            let mut groups: [Option<&wgpu::BindGroupLayout>; GROUP as usize + 1] =
                Default::default();
            groups[0] = Some(shape.globals);
            groups[1] = flat;
            groups[GROUP as usize] = Some(&frame.layout);
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Native shader pack terrain"),
                bind_group_layouts: &groups,
                ..Default::default()
            })
        };
        let instance_attributes = wgpu::vertex_attr_array![5=>Float32x4];
        let vertices = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<super::TerrainVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &super::TERRAIN_ATTRIBUTES,
        };
        let instances = wgpu::VertexBufferLayout {
            array_stride: 16,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &instance_attributes,
        };
        // As the renderer's terrain pipelines (gfx.rs): back faces culled, reversed depth.
        let pipeline = |layout: &wgpu::PipelineLayout,
                        vertex: &str,
                        buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
                        fragment: &str,
                        blend: Option<wgpu::BlendState>| {
            let options = wgpu::PipelineCompilationOptions {
                constants: &constants,
                ..Default::default()
            };
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(&stage.label),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(vertex),
                    compilation_options: options.clone(),
                    buffers,
                },
                primitive: wgpu::PrimitiveState {
                    cull_mode: Some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fragment),
                    compilation_options: options,
                    targets: &[Some(wgpu::ColorTargetState {
                        format: shape.format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let blend = Some(wgpu::BlendState::ALPHA_BLENDING);
        let instanced = layout(None);
        let buffers = [Some(vertices.clone()), Some(instances)];
        let solid = pipeline(
            &instanced,
            "horizon_material_vs",
            &buffers,
            "horizon_material_fs_solid",
            None,
        );
        let translucent = pipeline(
            &instanced,
            "horizon_material_vs",
            &buffers,
            "horizon_material_fs_translucent",
            blend,
        );
        let flat = shape.flat.map(|group| {
            let layout = layout(Some(group));
            let buffers = [Some(vertices.clone())];
            let vs = "horizon_material_vs_flat";
            (
                pipeline(&layout, vs, &buffers, "horizon_material_fs_solid", None),
                pipeline(
                    &layout,
                    vs,
                    &buffers,
                    "horizon_material_fs_translucent",
                    blend,
                ),
            )
        });
        if let Some(e) = checks.pop() {
            return Err(format!("{}: {e}", stage.file));
        }
        Ok(Self {
            solid,
            translucent,
            flat,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_shader_api::{MANIFEST, Pack, StageKind, check};

    fn stage(material: &str) -> CheckedStage {
        let manifest = "schema = 1\nid = \"t\"\nname = \"T\"\nversion = \"1\"\napi = \"0.1\"\n\
            [material]\nfile = \"material.wgsl\"\n\
            [[options]]\nid = \"gain\"\nname = \"Gain\"\ntype = \"float\"\n\
            default = 1.0\nmin = 0.0\nmax = 2.0\n";
        let files = [(MANIFEST, manifest), ("material.wgsl", material)]
            .map(|(n, t)| (n.to_owned(), t.as_bytes().to_vec()))
            .into();
        let mut report = check(&Pack::from_files(files).unwrap()).unwrap();
        assert_eq!(report.stages[0].kind, StageKind::Material);
        report.stages.remove(0)
    }

    #[test]
    fn vertex_stage_overrides_and_helpers_link_with_material() {
        let manifest = "schema = 1\nid = \"t\"\nname = \"T\"\nversion = \"1\"\napi = \"0.1\"\n\
            shared = [\"common.wgsl\"]\n\
            [vertex]\nfile = \"vertex.wgsl\"\n\
            [material]\nfile = \"material.wgsl\"\n\
            [[options]]\nid = \"waving_plants\"\nname = \"Waving Plants\"\ntype = \"bool\"\ndefault = true\n\
            [[options]]\nid = \"wind_speed\"\nname = \"Wind Speed\"\ntype = \"float\"\ndefault = 1.0\nmin = 0.0\nmax = 4.0\n";
        let common = "const WAVE_AMP: f32 = 0.05;\n";
        let vertex = "override waving_plants: bool = true;\n\
            override wind_speed: f32 = 1.0;\n\
            fn plant_sway(p: vec3<f32>) -> vec3<f32> {\n    \
                return p + vec3<f32>(sin(frame.time * wind_speed) * WAVE_AMP, 0.0, 0.0);\n\
            }\n\
            fn vertex(input: VertexInput) -> vec3<f32> {\n    \
                if !waving_plants {\n        \
                    return input.position;\n    \
                }\n    \
                return plant_sway(input.position);\n\
            }\n";
        let material = "override wind_speed: f32 = 1.0;\n\
            fn material(input: MaterialInput) -> Surface {\n    \
                return Surface(input.albedo * clamp(wind_speed, 0.5, 1.5));\n\
            }\n";
        let files = [
            (MANIFEST, manifest),
            ("common.wgsl", common),
            ("vertex.wgsl", vertex),
            ("material.wgsl", material),
        ]
        .map(|(n, t)| (n.to_owned(), t.as_bytes().to_vec()))
        .into();
        let report = check(&Pack::from_files(files).unwrap()).unwrap();
        let vs = report.stages.iter().find(|s| s.kind == StageKind::Vertex);
        let ms = report
            .stages
            .iter()
            .find(|s| s.kind == StageKind::Material)
            .unwrap();
        let m = module(ms, vs, &[], &[]).expect("material + vertex with waving_plants compiles");
        let pairs = [
            ("waving_plants".into(), 1.0),
            ("wind_speed".into(), 2.0),
        ];
        let constants = present_constants(&m, &pairs);
        assert!(constants.contains(&("waving_plants", 1.0)));
        assert!(constants.contains(&("wind_speed", 2.0)));
    }

    #[test]
    fn the_terrain_takes_a_prefix_and_validates_with_a_pack() {
        let terrain = vanilla_terrain(false, true);
        for name in [
            "Globals",
            "globals",
            "sprites_7",
            "sprite",
            "SPRITE_SPLIT",
            "block_slots",
            "sample_lightmap",
            "apply_fog",
        ] {
            assert!(terrain.contains(&format!("{PREFIX}{name}")), "{name}");
        }
        assert!(!terrain.contains("fs_sky"), "the sky stays out");
        // A pack may use any name Horizon's terrain uses unprefixed.
        let own = "override gain: f32;\nconst PI: f32 = 3.0;\n\
            fn sprite(c: vec4<f32>) -> vec4<f32> { return c * PI; }\n\
            fn apply_fog(c: vec4<f32>) -> vec4<f32> { return c * gain; }\n\
            fn material(input: MaterialInput) -> Surface {\n    \
                let lit = input.albedo * input.tint * vec4(input.lightmap, 1.0);\n    \
                let t = vec2<i32>(input.screen * frame.resolution);\n    \
                let behind = textureLoad(opaque_color, t, 0) * textureLoad(opaque_depth, t, 0);\n    \
                let mirrored = textureSampleLevel(reflection, reflection_sampler, input.screen, 0.0);\n    \
                let kind = f32(input.face + input.fluid) * input.emission * mirrored.a;\n    \
                let frame_of = vec4(cross(input.normal, input.tangent.xyz) * input.tangent.w, kind);\n    \
                return Surface(apply_fog(sprite(lit)) + (behind + frame_of) * 0.0);\n}\n";
        let stage = stage(own);
        let tags = [(7, 1), (3, 1), (9, 2)];
        let materials = [(5, 1000)];
        assert!(layer_table("t", &tags).contains("case 3u, 7u: { return 1u; }"));
        let module = module(&stage, None, &tags, &materials).unwrap();
        let info = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|e| {
            panic!(
                "{}",
                e.emit_to_string(&shader_source(&stage.source, None, &tags, &materials))
            )
        });
        let entries: Vec<&str> = module
            .entry_points
            .iter()
            .map(|e| e.name.as_str())
            .collect();
        for entry in [
            "horizon_material_vs",
            "horizon_material_vs_flat",
            "horizon_material_fs_solid",
            "horizon_material_fs_translucent",
        ] {
            assert!(entries.contains(&entry), "{entry}");
        }
        drop(info);
        assert_eq!(
            present_constants(&module, &[("gain".into(), 1.5), ("other".into(), 1.0)]),
            [("gain", 1.5)]
        );
    }
}
