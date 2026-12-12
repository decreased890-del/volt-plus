//! One of Horizon's own shader packs while it runs (docs/shaders.md): the frame its stages
//! read, its sky, material and post stages, and the timer of their passes.

use horizon_shader_api::{Report, StageKind};

use super::native_material::{NativeMaterial, TerrainShape};
use super::native_post::{FrameBindings, NativeFrame, NativePost};
use super::native_shadow::NativeShadow;
use super::native_sky::NativeSky;
use super::pack_timing::PassTiming;

pub struct NativePack {
    pub frame: NativeFrame,
    pub sky: Option<NativeSky>,
    pub material: Option<NativeMaterial>,
    pub post: Option<NativePost>,
    /// With a sky stage, what of Minecraft's sky still draws over it (`[sky]`).
    pub vanilla_clouds: bool,
    pub vanilla_sun: bool,
    pub vanilla_stars: bool,
    pub weather: Option<wgpu::RenderPipeline>,
    /// The draw of the shadow map the stages read, if the pack asks for one.
    pub shadow: Option<NativeShadow>,
    /// GPU time of each pass, while the renderer asks for it (`pack_timing.rs`).
    pub timing: Option<PassTiming>,
    /// Frames drawn since the pack was installed: the breadcrumb window (`crash::trace`) is
    /// open for the first few, as `PackPost::run` does for a `shaders/` pack.
    pub frames: u32,
}

impl NativePack {
    /// The pack of the checked stages `report` with the option values `constants`, drawing
    /// onto the world's targets as `terrain` describes; the sky reads the terrain's group 0.
    /// Also returns its stages' labels, in the order they draw. Errors name the stage wgpu
    /// refused.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        terrain: &TerrainShape<'_>,
        report: Report,
        constants: &[(String, f64)],
        lights: super::block_light::LightTable,
    ) -> Result<(Self, Vec<String>), String> {
        // A backend may refuse a layout or pipeline the pack asks for (a stage's bindings
        // past its sampled-texture limit, say): the pack is refused with that error instead
        // of a validation error escaping to the renderer's uncaptured handler.
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        crate::crash::trace("native:build");
        let built = Self::build(device, queue, terrain, report, constants, lights);
        let refused = pollster::block_on(scope.pop());
        match (built, refused) {
            (Ok(built), None) => Ok(built),
            (Ok(_), Some(e)) => Err(e.to_string()),
            (Err(e), _) => Err(e),
        }
    }

    fn build(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        terrain: &TerrainShape<'_>,
        report: Report,
        constants: &[(String, f64)],
        lights: super::block_light::LightTable,
    ) -> Result<(Self, Vec<String>), String> {
        let format = terrain.format;
        let textures = super::native_post::pack_textures(device, queue, &report);
        let settings = report
            .shadow
            .as_ref()
            .map(|settings| super::native_shadow::fitted(device, settings));
        let reads_translucent_shadow = report
            .stages
            .iter()
            .any(|s| s.reads("shadow_map_translucent") || s.reads("shadow_color"));
        let reads_non_post = |name: &str| {
            report
                .stages
                .iter()
                .any(|s| s.kind != StageKind::Post && s.reads(name))
        };
        let option = report.reflection.as_ref().and_then(|r| r.option.as_ref());
        let reflects = report
            .stages
            .iter()
            .find(|s| s.kind == StageKind::Material)
            .is_some_and(|s| s.reads("reflection"))
            && option.is_none_or(|id| {
                constants
                    .iter()
                    .find(|(k, _)| k == id)
                    .is_none_or(|(_, v)| *v != 0.0)
            });
        let material_prelude = StageKind::Material.prelude(report.manifest.api);
        let uses_pbr = terrain.pbr.is_some()
            && report
                .stages
                .iter()
                .find(|s| s.kind == StageKind::Material)
                .is_some_and(|s| {
                    let body = s.source.strip_prefix(&material_prelude).unwrap_or(&s.source);
                    body.contains("block_normal_map")
                        || body.contains("block_specular_map")
                        || body.contains("block_pbr_maps")
                        || body.contains("block_pbr_size")
                });
        let bindings = FrameBindings {
            reflection: reads_non_post("reflection"),
            shadow: settings.is_some()
                || reads_non_post("shadow_map")
                || reads_non_post("shadow_sampler"),
            translucent_shadow: report
                .stages
                .iter()
                .any(|s| {
                    s.kind != StageKind::Post
                        && (s.reads("shadow_map_translucent") || s.reads("shadow_color"))
                }),
            opaque_depth: reads_non_post("opaque_depth"),
            opaque_color: reads_non_post("opaque_color"),
            block_light: reads_non_post("block_light_colors") || reads_non_post("block_light_grid"),
            pbr: uses_pbr,
        };
        let frame_sampled_textures = u32::from(bindings.reflection)
            + u32::from(bindings.shadow)
            + u32::from(bindings.translucent_shadow) * 2
            + u32::from(bindings.opaque_depth)
            + u32::from(bindings.opaque_color)
            + u32::from(bindings.block_light)
            + u32::from(bindings.pbr) * 2
            + textures.len() as u32;
        let max_textures = device.limits().max_sampled_textures_per_shader_stage;
        if report.stages.iter().any(|s| s.kind == StageKind::Material)
            && 10u32.saturating_add(frame_sampled_textures) > max_textures
        {
            return Err(format!(
                "material stage uses {} sampled textures, exceeding GPU limit {max_textures}",
                10 + frame_sampled_textures
            ));
        }
        let frame_samplers = u32::from(bindings.reflection)
            + u32::from(bindings.shadow)
            + textures.len() as u32;
        let max_samplers = device.limits().max_samplers_per_shader_stage;
        if report.stages.iter().any(|s| s.kind == StageKind::Material)
            && 2u32.saturating_add(frame_samplers) > max_samplers
        {
            return Err(format!(
                "material stage uses {} samplers, exceeding GPU limit {max_samplers}",
                2 + frame_samplers
            ));
        }
        let mut frame = NativeFrame::new_for_pack(
            device,
            settings.as_ref(),
            textures,
            lights,
            terrain.pbr,
            bindings,
        )?;
        frame.reads_opaque_depth = bindings.opaque_depth;
        frame.reads_opaque_color = bindings.opaque_color;
        frame.reads_translucent_shadow = reads_translucent_shadow;
        crate::crash::trace("native:build-shadow");
        let shadow = report
            .shadow
            .as_ref()
            .map(|s| NativeShadow::new(device, terrain, &frame, &s.solid_materials))
            .transpose()?;
        // The mirror is drawn for a material that reads it, while `[reflection] option` is on.
        frame.reflects = reflects;
        let fog = report.material_fog;
        let keeps = |key: fn(&horizon_shader_api::Stage) -> Option<bool>| {
            report.sky.as_ref().and_then(key).unwrap_or(true)
        };
        let vanilla_clouds = keeps(|s| s.clouds);
        let vanilla_sun = keeps(|s| s.sun);
        let vanilla_stars = keeps(|s| s.stars);
        let weather = report
            .stages
            .iter()
            .find(|s| s.kind == StageKind::Weather)
            .map(|stage| {
                super::weather::native_pipeline(
                    device,
                    format,
                    terrain.weather_groups[0],
                    terrain.weather_groups[1],
                    &frame,
                    stage,
                    constants,
                )
            })
            .transpose()?;
        let weather_label = report
            .stages
            .iter()
            .find(|s| s.kind == StageKind::Weather)
            .map(|s| s.label.clone());
        let (post, others): (Vec<_>, Vec<_>) = report
            .stages
            .into_iter()
            .partition(|s| s.kind == StageKind::Post);
        crate::crash::trace("native:build-sky");
        let sky = others
            .iter()
            .find(|s| s.kind == StageKind::Sky)
            .map(|stage| {
                NativeSky::new(
                    device,
                    terrain.sky_globals,
                    &frame,
                    stage,
                    constants,
                    format,
                    terrain.gl,
                )
            })
            .transpose()?;
        let vertex_stage = others.iter().find(|s| s.kind == StageKind::Vertex);
        crate::crash::trace("native:build-material");
        let material = others
            .iter()
            .find(|s| s.kind == StageKind::Material)
            .map(|stage| NativeMaterial::new(device, terrain, &frame, stage, vertex_stage, constants, fog))
            .transpose()?;
        crate::crash::trace("native:build-post");
        let post = (!post.is_empty())
            .then(|| {
                NativePost::new(
                    device,
                    post,
                    &report.manifest,
                    constants,
                    format,
                    terrain.intermediate_format,
                    &frame,
                )
            })
            .transpose()?;
        let mut labels: Vec<String> = sky.iter().map(|s| s.label.clone()).collect();
        labels.extend(
            others
                .iter()
                .filter(|s| material.is_some() && s.kind == StageKind::Material)
                .map(|s| s.label.clone()),
        );
        labels.extend(weather_label);
        if let Some(post) = &post {
            labels.extend(post.labels().into_iter().map(str::to_owned));
        }
        let pack = Self {
            frame,
            sky,
            material,
            post,
            vanilla_clouds,
            vanilla_sun,
            vanilla_stars,
            weather,
            shadow,
            timing: None,
            frames: 0,
        };
        Ok((pack, labels))
    }

    /// Whether the pack draws anything the game runs today.
    pub fn draws(&self) -> bool {
        self.sky.is_some()
            || self.material.is_some()
            || self.weather.is_some()
            || self.post.is_some()
    }
}
