//! Frontend-independent game launch parameters. No launcher widgets or config reads.
use std::path::PathBuf;

#[derive(Clone)]
pub(crate) struct LaunchRequest {
    pub resources: PathBuf,
    pub game_home: PathBuf,
    pub session_file: Option<PathBuf>,
    pub offline_name: String,
    pub server: String,
    pub world: Option<String>,
    pub replay_path: Option<PathBuf>,
    pub control_socket: Option<PathBuf>,
    pub extra_arguments: Vec<String>,
    pub open_gl: bool,
    pub gpu_batching: bool,
}
impl LaunchRequest {
    pub fn arguments(&self) -> Vec<String> {
        let mut args = vec![
            "--resources".into(),
            self.resources.to_string_lossy().into_owned(),
            "--game-dir".into(),
            self.game_home.to_string_lossy().into_owned(),
        ];
        if let Some(socket) = &self.control_socket {
            args.extend([
                "--control-socket".into(),
                socket.to_string_lossy().into_owned(),
            ]);
        }
        if let Some(session) = &self.session_file {
            args.extend([
                "--session-file".into(),
                session.to_string_lossy().into_owned(),
            ]);
        } else if !self.offline_name.is_empty() {
            args.extend(["--name".into(), self.offline_name.clone()]);
        }
        if let Some(replay) = &self.replay_path {
            args.extend([
                "--replay".into(),
                replay.to_string_lossy().into_owned(),
            ]);
        } else if let Some(world) = &self.world {
            args.extend(["--world".into(), world.clone()]);
        } else if !self.server.is_empty() {
            args.extend(["--server".into(), self.server.clone()]);
        }
        args.extend(self.extra_arguments.iter().cloned());
        args
    }
}
/// The native host owns the window lifecycle; a future frontend supplies this request.
#[cfg(target_os = "android")]
pub(crate) fn start(
    request: LaunchRequest,
) -> horizon_client::Result<Box<dyn winit::application::ApplicationHandler>> {
    start_with_handoff(request, || None)
}

#[cfg(target_os = "android")]
pub(crate) fn start_with_handoff(
    request: LaunchRequest,
    take_handoff: impl FnOnce() -> Option<crate::game::AndroidLauncherHandoff>,
) -> horizon_client::Result<Box<dyn winit::application::ApplicationHandler>> {
    if !request.game_home.is_absolute() || !request.resources.is_absolute() {
        return Err("Game and resource directories must be absolute".into());
    }
    let previous = std::env::current_dir()?;
    let _ = std::fs::create_dir_all(request.game_home.join("screenshots"));
    std::env::set_current_dir(&request.game_home)?;
    if request.open_gl {
        horizon_client::android_runtime::configure_graphics(true);
    } else {
        horizon_client::android_runtime::configure_graphics(false);
        // Use Auto (Vulkan first with automatic OpenGL ES fallback) so PowerVR and
        // devices with broken Vulkan drivers never instantly fail when tapping Play.
        horizon_client::android_runtime::set_prefer_vulkan(false);
    }
    horizon_client::android_runtime::configure_gpu(request.gpu_batching);
    crate::game::android_reset_bundled_mods();
    let result = crate::game::android_game_with_handoff(request.arguments(), take_handoff);
    if result.is_err() {
        let _ = std::env::set_current_dir(previous);
    }
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    fn request() -> LaunchRequest {
        LaunchRequest {
            resources: "resources with spaces".into(),
            game_home: "profile".into(),
            session_file: None,
            offline_name: "Offline".into(),
            server: "example.test".into(),
            world: None,
            replay_path: None,
            control_socket: None,
            extra_arguments: vec![],
            open_gl: false,
            gpu_batching: false,
        }
    }
    #[test]
    fn session_identity_wins_over_offline_name() {
        let mut r = request();
        r.session_file = Some("private/session.json".into());
        let args = r.arguments();
        assert!(!args.iter().any(|a| a == "--name"));
        assert!(
            args.windows(2)
                .any(|a| a == ["--session-file", "private/session.json"])
        );
    }
    #[test]
    fn paths_are_arguments_not_shell_text_and_snapshot_is_independent() {
        let mut r = request();
        let snapshot = r.arguments();
        r.offline_name = "Changed".into();
        assert_eq!(snapshot[1], "resources with spaces");
        assert!(snapshot.windows(2).any(|a| a == ["--name", "Offline"]));
        assert!(snapshot.windows(2).any(|a| a == ["--game-dir", "profile"]));
        assert!(
            snapshot
                .windows(2)
                .any(|a| a == ["--server", "example.test"])
        );
    }
    #[test]
    fn world_launch_wins_over_server() {
        let mut r = request();
        r.world = Some("My World".into());
        let args = r.arguments();
        assert!(args.windows(2).any(|a| a == ["--world", "My World"]));
        assert!(!args.iter().any(|a| a == "--server"));
    }
}
