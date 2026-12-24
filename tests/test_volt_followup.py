"""Source-contract checks for the pinned engine patch and Android handoff boundaries.
Native CI compiles these paths; device input/network behavior requires device tests.
"""
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]
PATCH = (ROOT / 'packaging/android/engine-ui/volt-ui.patch').read_text()
HANDOFF = (ROOT / 'crates/horizon-client/src/android/rust_handoff.rs').read_text()


class FollowupContracts(unittest.TestCase):
    def test_four_binding_imports_survive_runtime_press_and_release(self):
        self.assertIn('+    pub fourth_key: String', PATCH)
        self.assertIn('+        for t in [&self.key, &self.second_key, &self.third_key, &self.fourth_key]', PATCH)
        self.assertIn('self.custom_fingers.insert(id, owned)', PATCH)
        self.assertIn('for token in tokens.into_iter().rev()', PATCH)
        self.assertIn('action:horizon.toggle_keyboard', PATCH)
        self.assertIn('action:horizon.open_menu', PATCH)

    def test_browse_renames_only_without_deleting_catalog_actions(self):
        self.assertIn('-"Catalog"'.replace('-"', '-        "'), PATCH)
        self.assertIn('+        "Browse",', PATCH)
        for line in PATCH.splitlines():
            if line.startswith('-') and not line.startswith('---'):
                self.assertNotIn('catalog_install(', line)
                self.assertNotIn('catalog_remove(', line)
                self.assertNotIn('auto_updates_on(', line)

    def test_settings_persistence_merges_without_clobbering_touch_or_graphics(self):
        settings = (ROOT / 'crates/horizon-client-render/src/settings.rs').read_text()
        catalog = (ROOT / 'crates/horizon-client/src/android/catalog.rs').read_text()
        pages = (ROOT / 'crates/horizon-client/src/android/launcher_pages.rs').read_text()
        self.assertIn('pub fn save_without_touch(&self, path: &Path)', settings)
        self.assertIn('pub fn sync_graphics_to_launcher(dir: &Path)', HANDOFF)
        self.assertIn('pub fn merge_graphics_changes(engine_path: &Path', HANDOFF)
        self.assertIn('pub fn save_launcher_options(path: &Path', HANDOFF)
        self.assertIn('pub fn patch_touch_fields(home: &Path', HANDOFF)
        self.assertIn('if previous_value.as_ref() == Some(&merged)', HANDOFF)
        self.assertIn('crate::rust_handoff::save_launcher_options(', catalog)
        self.assertIn('crate::rust_handoff::patch_touch_fields(&game, &touch_patches)', catalog)
        self.assertIn('self.catalog.config.apply_experimental_to_game(&self.home)', pages)
        self.assertIn('sunrise_gameplay_common::game::Screen::Options', PATCH)
        self.assertIn('self.mobile_options_apply(true);', PATCH)
    def test_controls_sync_before_launcher_load_and_before_game_launch(self):
        launcher = (ROOT / 'crates/horizon-client/src/android/launcher.rs').read_text()
        layout = (ROOT / 'crates/horizon-client-render/src/touch/layout.rs').read_text()
        self.assertLess(launcher.index('rust_handoff::sync_control_settings(&game_home)'),
                        launcher.index('let touch_file = game_home.join("volt-touch.json")'))
        self.assertIn('mtime > *bt || (mtime == *bt && rank > *br)', HANDOFF)
        self.assertIn('pub fn mirror_launcher_touch(home: &Path)', HANDOFF)
        self.assertIn('et >= lt', HANDOFF)
        self.assertIn('"-launcher.json" | "-touch.json"', HANDOFF)
        self.assertIn('sync_control_settings(&handoff.game_home)?;', HANDOFF)
        self.assertIn('target.with_extension("handoff.partial")', HANDOFF)
        self.assertIn('volt-touch.json', layout)
        self.assertIn('volt-touch.json', PATCH)

    def test_directory_provider_and_open_folder_share_player_path(self):
        host = (ROOT / 'packaging/android/java/dev/horizon/android/HorizonActivity.java').read_text()
        runtime = (ROOT / 'packaging/android/starling-runtime/java/io/github/juanluci/starling/StarlingActivity.java').read_text()
        provider = (ROOT / 'packaging/android/starling-runtime/java/io/github/juanluci/starling/GameFolderProvider.java').read_text()
        self.assertIn('final String storageFolder, final String playerFolder', host)
        self.assertIn('StandardCopyOption.ATOMIC_MOVE', host)
        for text in [host, runtime]: self.assertIn('".volt-player-folder"', text)
        self.assertIn('playerDocuments(this).idOf(target)', runtime)
        self.assertIn('new GameFolder(new File(selected), true)', runtime)
        self.assertIn('StarlingActivity.playerDocuments(context)', provider)
        self.assertIn('launch_rust(&handoff.private_home, &handoff.game_home)', HANDOFF)
        # Changing which path is advertised must not migrate/delete worlds.
        self.assertNotIn('deleteRecursively', host)

    def test_accounts_and_appearance_are_profile_keyed_atomic_and_fail_closed(self):
        self.assertIn('fn sync_accounts_to_rust(private_home: &Path, offline_name: &str) -> Result<String, String>', HANDOFF)
        self.assertIn('write_account_metadata(&rust_dir, &rust_accounts)?;', HANDOFF)
        self.assertIn('accounts.handoff.partial', HANDOFF)
        self.assertIn('all.insert(profile_key.to_owned()', HANDOFF)
        self.assertIn('"wardrobe": {', HANDOFF)
        self.assertIn('"cape": cape_choice', HANDOFF)
        self.assertIn('sync_appearance_to_rust(&handoff.private_home, &handoff.game_home, &profile_key)?;', HANDOFF)
        self.assertIn('"ely{uuid}"', HANDOFF)
        self.assertIn('"offline:{sanitized_offline}"', HANDOFF)

    def test_startup_does_not_reapply_or_overwrite_game_preferences(self):
        catalog = (ROOT / 'crates/horizon-client/src/android/catalog.rs').read_text()
        self.assertIn('.volt-applied-overrides.json', catalog)
        early = catalog[catalog.index('pub fn apply_experimental_to_game'):]
        self.assertLess(early.index('prev_val.as_ref() == Some(&overrides_val)'), early.index('Settings::load(&options_path)'))
        self.assertIn('if options_path.is_file() && !marker.exists()', early)
        self.assertIn('if to.exists() { continue; }', HANDOFF)
        self.assertIn('starling_game_directory()', catalog)
        self.assertIn('if !destination.exists() && !outdated', catalog)

    def test_recording_uses_hardware_surface_and_saves_to_recordings_folder(self):
        java = ROOT / 'packaging/android/starling-runtime/java/io/github/juanluci/starling'
        rec = (java / 'GameRecording.java').read_text()
        service = (java / 'GameRecordingService.java').read_text()
        activity = (java / 'StarlingActivity.java').read_text()
        manifest = (ROOT / 'packaging/android/starling-runtime/AndroidManifest.xml').read_text()
        for q in ['480', '720', '1080', '1440']:
            self.assertIn(q, rec)
        for fps in ['30', '60', '90', '120', '144']:
            self.assertIn(fps, rec)
        self.assertIn('createInputSurface()', rec)
        self.assertIn('MediaMuxer', rec)
        self.assertIn('recordingsDir', rec)
        self.assertIn('GameRecording.recordingsDir(this)', service)
        self.assertNotIn('Control-free capture is not supported', rec)
        self.assertIn('FOREGROUND_SERVICE_MEDIA_PROJECTION', manifest)
        self.assertIn('GameRecording.stopNow()', activity)
        self.assertIn('GameRecordingService.finishNow()', activity)
        self.assertIn('public android.view.Surface recordingSurface()', activity)
        self.assertIn('pub struct RecordTarget', PATCH)
        self.assertIn('controls_range', PATCH)
        self.assertIn('mobile_detach_recorder', PATCH)

    def test_animated_capes_browse_icons_and_slidable_controls(self):
        skins = (ROOT / 'launcher/src/skins.rs').read_text()
        pt = (ROOT / 'crates/horizon-core/src/player_texture.rs').read_text()
        touch_ui = (ROOT / 'crates/horizon-client/src/touch_ui.rs').read_text()
        skin_online = (ROOT / 'crates/horizon-client/src/android/skin_online.rs').read_text()
        self.assertIn('MAX_CAPE_IMPORT_BYTES', skins)
        self.assertIn('read_cape_file', skins)
        self.assertIn('MAX_CAPE_FRAMES: usize = 128', pt)
        self.assertIn('content_hash', skin_online)
        self.assertIn('Slidable', touch_ui)
        self.assertIn('draw_wavey_cape', PATCH)
        self.assertIn('tick_animated_cape', PATCH)
        self.assertIn('catalog_fetch_visible_icons', PATCH)
        self.assertIn('fn image_raw(', PATCH)

    def test_launcher_touch_saves_mirror_to_game(self):
        handoff = (ROOT / 'crates/horizon-client/src/android/rust_handoff.rs').read_text()
        launcher = (ROOT / 'crates/horizon-client/src/android/launcher.rs').read_text()
        pages = (ROOT / 'crates/horizon-client/src/android/launcher_pages.rs').read_text()
        catalog = (ROOT / 'crates/horizon-client/src/android/catalog.rs').read_text()
        self.assertIn('pub fn mirror_launcher_touch(home: &Path)', handoff)
        self.assertGreaterEqual(launcher.count('mirror_launcher_touch('), 4)
        self.assertGreaterEqual(pages.count('mirror_launcher_touch('), 3)
        self.assertGreaterEqual(catalog.count('mirror_launcher_touch('), 2)

    def test_music_saf_import_and_v121_regressions(self):
        sr = ROOT / 'packaging/android/starling-runtime/java/io/github/juanluci/starling'
        gf = (sr / 'GameFolder.java').read_text()
        gfp = (sr / 'GameFolderProvider.java').read_text()
        sa = (sr / 'StarlingActivity.java').read_text()
        for needle in ['"musics"', 'withSharedMusics', 'copyTreeVerified',
                       'FileAlreadyExistsException', 'String move(']:
            self.assertIn(needle, gf)
        for needle in ['FLAG_SUPPORTS_COPY', 'FLAG_SUPPORTS_MOVE',
                       'copyDocument(', 'moveDocument(', 'removeDocument(',
                       'audioExtensionForMime']:
            self.assertIn(needle, gfp)
        self.assertIn('new GameFolder(new File(selected), true)', sa)
        self.assertIn('PICK_MUSIC = 4104', sa)
        self.assertIn('pickMusicFiles(', sa)

        ha = ROOT / 'crates/horizon-client/src/android'
        im = (ROOT / 'crates/horizon-client/src/internet_music.rs').read_text()
        ds = (ha / 'document_store.rs').read_text()
        docs = (ha / 'documents.rs').read_text()
        plat = (ha / 'platform.rs').read_text()
        pages = (ha / 'launcher_pages.rs').read_text()
        launcher = (ha / 'launcher.rs').read_text()
        for needle in ['pub fn register_extra_root(', 'drain_pending_playlist_adds_locked',
                       'pub fn is_supported_audio_path(', 'pub fn exported_track_for_path(']:
            self.assertIn(needle, im)
        self.assertIn('verify_no_symlinks_in', ds)
        self.assertIn('["performance", "recordings", "musics"]', ds)
        self.assertIn('pub fn begin_music_import(', docs)
        self.assertIn('sanitize_music_filename', docs)
        self.assertIn('map_to_game_folder_id', plat)
        self.assertIn('Action::MusicImportSongs', pages)
        self.assertIn('+ Add Songs', pages)
        self.assertIn('self.catalog.page != Page::Music', launcher)

    def test_v123_control_isolation_and_disabled_mods_stay_off(self):
        patch = (ROOT / 'packaging/android/engine-ui/volt-ui.patch').read_text(errors='ignore')
        self.assertIn('fn clear_pending_role(&mut self, id: u64, role: Role)', patch)
        self.assertIn('!started && !passthrough && let (Some(old), Some(next)) = (old, hit)', patch)
        self.assertIn('if started && let Some(index) = hit {', patch)
        self.assertIn('Select a button first (or tap All).', patch)
        self.assertIn('if !matches!(t.phase, TouchPhase::Ended | TouchPhase::Cancelled) {', patch)
        self.assertIn('if i == zoom_idx || i == sw_idx || !self.settings[i].enabled {', patch)
        self.assertIn('Status::Never', patch)
        self.assertIn('self.touch_set_toggle(1, false);', patch)
        self.assertIn('r.forget_menu_blur();', patch)
        self.assertIn('self.client.settings.save(&Self::options_path());', patch)
        java_import = (ROOT / 'crates/horizon-client-render/src/touch/java_import.rs').read_text()
        self.assertIn('let mut picked_primary_event = false;', java_import)

    def test_v123_launcher_freeze_pacing_atlas_and_vulkan_recovery(self):
        gfx = (ROOT / 'crates/horizon-client-render/src/gfx.rs').read_text()
        startup = (ROOT / 'crates/horizon-client-render/src/graphics_startup.rs').read_text()
        launcher = (ROOT / 'crates/horizon-client/src/android/launcher.rs').read_text()
        pages = (ROOT / 'crates/horizon-client/src/android/launcher_pages.rs').read_text()
        ime = (ROOT / 'crates/horizon-client/src/android/native_ime.rs').read_text()
        activity = (ROOT / 'packaging/android/java/dev/horizon/android/HorizonActivity.java').read_text()

        # Android starts in FIFO directly to avoid Immediate -> FIFO double configure in Launcher::open.
        self.assertIn('avoids an Immediate -> FIFO double swapchain', gfx)
        self.assertNotIn(
            'if caps.present_modes.contains(&wgpu::PresentMode::Immediate) {\n'
            '                            wgpu::PresentMode::Immediate',
            gfx,
        )
        # Deferred patch submission runs only on Ok(false) when the device is not lost; device loss propagates.
        self.assertIn('if matches!(rendered, Ok(false)) && device_ok && !frame.hud.patches.is_empty()', gfx)
        self.assertIn('timeout: Some(std::time::Duration::from_millis(16)),\n                })? {', gfx)
        self.assertIn('pub fn clear(home: &Path)', startup)

        # Launcher pages return Result<bool> and never wipe the atlas on Ok(false) skipped frames.
        self.assertIn('pub(super) fn draw_pages(&mut self) -> Result<bool>', pages)
        self.assertNotIn('if !rendered && !b.patches.is_empty()', pages)
        self.assertNotIn('if !rendered? && !b.patches.is_empty()', pages)
        self.assertNotIn('if !r.render(&game::loading_frame(&b))? && !b.patches.is_empty()', pages)
        self.assertIn('graphics_startup::clear(&self.home);', pages)

        # about_to_wait gates request_redraw() on elapsed >= interval; runtime recovery + guard + focus restore exist.
        self.assertIn('let elapsed = now.saturating_duration_since(self.last_redraw_at);', launcher)
        self.assertIn('if elapsed >= interval {', launcher)
        self.assertIn('fn recover_renderer(&mut self, events: &ActiveEventLoop, reason: &str) -> bool', launcher)
        self.assertIn('fn sync_vulkan_guard(&mut self)', launcher)
        # Every phone plays its background video, at a size its memory bandwidth can carry.
        size = launcher.split('fn launcher_wallpaper_size(&self, size: [u32; 2], viewport: [u32; 2]) -> [u32; 2]', 1)[1]
        size = size.split('fn start_wallpaper(', 1)[0]
        self.assertIn('if self.wallpaper_reduced {\n            crate::wallpapers::capped(size, [960, 540])', size)
        self.assertIn('crate::wallpapers::capped(size, [1280, 720])', size)
        wallpapers = (ROOT / 'crates/horizon-client/src/android/wallpapers.rs').read_text()
        self.assertIn('ram_mib <= 4_200) {\n        capped(size, [1280, 720])', wallpapers)
        self.assertIn('frame_size([item.width, item.height], viewport)', launcher)
        self.assertIn('launcher_opengl_fallback', launcher)
        self.assertIn('if current_cutout != 1 {', ime)
        self.assertIn('if (attrsChanged) {', activity)

    def test_the_dashboard_has_a_mods_page_for_the_old_volt_only(self):
        catalog = (ROOT / 'crates/horizon-client/src/android/catalog.rs').read_text()
        pages = (ROOT / 'crates/horizon-client/src/android/launcher_pages.rs').read_text()
        self.assertIn('pub fn has_mods_page(self) -> bool {\n        self.is_legacy()', catalog)
        self.assertIn('result.discover_page = result.config.volt_version.first_discover_page();', catalog)
        follow = catalog.split('pub fn follow_game_home(', 1)[1].split('\n    }\n', 1)[0]
        self.assertIn('if *page == Page::Mods {\n                    *page = Page::Packs;', follow)
        self.assertIn('let categories = &categories[hidden..];', pages)
        self.assertIn('has_mods || *filter != InstalledFilter::Mods', pages)
        self.assertIn('let page = if page == Page::Mods && !version.has_mods_page() {', pages)

    def test_v123_physical_keyboard_keybinds_and_control_studio_add(self):
        patch = (ROOT / 'packaging/android/engine-ui/volt-ui.patch').read_text(errors='ignore')
        mirror = (ROOT / 'packaging/android/starling-runtime/java/io/github/juanluci/starling/TextMirror.java').read_text()
        ime = (ROOT / 'crates/horizon-client/src/android/native_ime.rs').read_text()
        platform = (ROOT / 'crates/horizon-client/src/android/platform.rs').read_text()
        launcher = (ROOT / 'crates/horizon-client/src/android/launcher.rs').read_text()
        pages = (ROOT / 'crates/horizon-client/src/android/launcher_pages.rs').read_text()
        touch_ui = (ROOT / 'crates/horizon-client/src/touch_ui.rs').read_text()

        # In-game keybind capture: TextMirror CAPTURE flag, mobile_platform mapping, mobile_back_key, F2 guard, volt_mods labels.
        self.assertIn('static final int CAPTURE = 8;', mirror)
        self.assertIn('public boolean dispatchKeyEvent(KeyEvent event)', mirror)
        self.assertIn('pub fn show_capture()', patch)
        self.assertIn('fn android_capture_key(code: i32)', patch)
        self.assertIn('&& !self.options_waiting_for_key()', patch)
        self.assertIn('if self.client.mobile.ui.mods.capturing_key.is_some()', patch)
        self.assertIn('if raw == " " {', patch)
        self.assertIn('KeyCode::Backspace => "BACKSPACE"', patch)

        # Launcher keybind capture: keep winit hardware KeyEvents active, bypass navigate/Enter while picking.
        self.assertIn('pub fn show_key_capture() -> bool', ime)
        self.assertIn('winit::platform::android::set_native_text_input_active(block_winit_keys);', ime)
        self.assertIn('pub fn show_key_capture()', platform)
        self.assertIn('if self.editor_picking_key() {', launcher)
        self.assertIn('crate::platform::show_key_capture();', launcher)
        self.assertIn('crate::platform::show_key_capture();', pages)
        self.assertIn('horizon_client::keypad::resolve_key(key.physical_key, &key.logical_key)', pages)

        # Control Studio Add button: 256 cap parity, status message, mouse routing, responsive pod layout.
        self.assertIn('+    pub const MOST_CUSTOM_BUTTONS: usize = 256;', patch)
        self.assertIn('< crate::android_controls::Settings::MOST_CUSTOM_BUTTONS', patch)
        self.assertIn('Button limit reached (256 max).', patch)
        self.assertIn('pub(in crate::game) fn mobile_editor_mouse', patch)
        self.assertIn('fn editor_pod_layout(w: f32, expanded: bool) -> (f32, f32, [f32; 7])', patch)
        self.assertIn('pub(super) fn control_editor_pointer(', pages)
        self.assertIn('self.control_editor_pointer(', launcher)
        self.assertIn('fn editor_pod_layout(w: f32, expanded: bool) -> (f32, f32, [f32; 9])', touch_ui)
        self.assertIn('Button limit reached (256 max).', touch_ui)
