
use std::sync::Arc;

use zbus::interface;

use super::manager::WallpaperManager;

pub struct WallpaperService {
    manager: Arc<WallpaperManager>,
}

impl WallpaperService {
    pub fn new(manager: Arc<WallpaperManager>) -> Self {
        Self { manager }
    }
}

#[interface(name = "org.aether.Wallpaper")]
impl WallpaperService {
    async fn set_wallpaper(
        &self,
        path: String,
        mode: String,
    ) -> zbus::fdo::Result<()> {
        self.manager
            .set_wallpaper(&path, &mode)
            .map_err(zbus::fdo::Error::Failed)
    }

    fn get_wallpaper(&self) -> zbus::fdo::Result<(String, String, bool)> {
        self.manager
            .get_wallpaper()
            .map_err(zbus::fdo::Error::Failed)
    }
}
