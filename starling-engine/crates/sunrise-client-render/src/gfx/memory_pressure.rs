//! Android memory pressure: give back the renderer's rebuildable caches before the system
//! ends the process. This is a general safeguard, not the proven cause of the reported
//! world-entry crash: the v0.9.2 log still stops one second after the first movement packet
//! with 270 MiB free, and upstream tracks a Mali-G57 Vulkan `create_compute_pipeline`
//! SIGSEGV (starling-client/starling#1229). Volt+ now starts that process on OpenGL ES.
use super::{Renderer, arena};

impl Renderer {
    /// Hands back everything that can be remade without losing the world: spare vertex pages,
    /// empty pages, the scaled world target and its TAA history, the menu blur and post-chain
    /// caches, and the screenshot target when no screenshot is pending. Live sections, block
    /// textures and pipelines stay, so the next frame draws exactly the same world.
    pub fn release_memory(&mut self) {
        // `trim` only gives back pages with no live ranges. The graveyard delays their actual
        // drop until the GPU cannot still be reading them.
        self.graveyard.add(self.arena.trim());
        self.arena.drop_spares();
        if let Some(translucent) = &mut self.translucent_arena {
            self.graveyard.add(translucent.trim());
            translucent.drop_spares();
        }
        self.graveyard.add(self.sorted_indices.trim());
        self.sorted_indices.drop_spares();
        arena::free_later(self.graveyard.advance());

        // Made again on their next use; while the window is away nothing asks for them.
        self.menu_blur = None;
        self.post_effects = None;
        self.world_post.release_memory();
        if self.screenshot.is_none() {
            self.readback.release();
        }

        // Staged section copies keep a mapped staging belt alive. Submit what has been recorded
        // rather than dropping the encoder: that preserves the uploads and lets the belt's
        // buffers be recalled once the GPU is done with them.
        if let Some(encoder) = self.section_copies.take() {
            self.section_uploads.finish(&encoder);
            self.queue.submit([encoder.finish()]);
            self.section_copy_bytes = 0;
        }
        let _ = self.device.poll(wgpu::PollType::Poll);
    }
}
