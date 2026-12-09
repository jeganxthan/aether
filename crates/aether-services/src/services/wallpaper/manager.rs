
use std::{
    path::Path,
    process::{Child, Command, Stdio},
    sync::Mutex,
};

#[derive(Clone, Debug, Default)]
struct WallpaperState {
    path: String,
    mode: String,
}

struct WallpaperInner {
    process: Option<Child>,
    state: WallpaperState,
}

pub struct WallpaperManager {
    inner: Mutex<WallpaperInner>,
}

impl WallpaperManager {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(WallpaperInner {
                process: None,
                state: WallpaperState::default(),
            }),
        }
    }

    pub fn set_wallpaper(&self, path: &str, mode: &str) -> Result<(), String> {
        let image_path = Path::new(path);

        if !image_path.is_file() {
            return Err(format!("Wallpaper file does not exist: {path}"));
        }

        let valid_modes = ["fill", "fit", "stretch", "center", "tile"];

        if !valid_modes.contains(&mode) {
            return Err(format!("Unsupported wallpaper mode: {mode}"));
        }

        let mut inner = self
            .inner
            .lock()
            .map_err(|error| error.to_string())?;

        // Start the new wallpaper process.
        let new_process = Command::new("swaybg")
            .arg("-i")
            .arg(image_path)
            .arg("-m")
            .arg(mode)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| format!("Failed to start swaybg: {error}"))?;

        // Stop the previous wallpaper process.
        if let Some(mut old_process) = inner.process.take() {
            let _ = old_process.kill();
            let _ = old_process.wait();
        }

        inner.process = Some(new_process);
        inner.state = WallpaperState {
            path: path.to_string(),
            mode: mode.to_string(),
        };

        Ok(())
    }

    pub fn get_wallpaper(&self) -> Result<(String, String, bool), String> {
        let inner = self
            .inner
            .lock()
            .map_err(|error| error.to_string())?;

        Ok((
            inner.state.path.clone(),
            inner.state.mode.clone(),
            inner.process.is_some(),
        ))
    }
}

impl Default for WallpaperManager {
    fn default() -> Self {
        Self::new()
    }
}
