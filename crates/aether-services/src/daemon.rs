use std::sync::Arc;

use zbus::Connection;

use aether_services::services::{
    appearance::{dbus::AppearanceService, manager::ThemeManager},
    battery::{dbus::BatteryService, manager::BatteryManager},
    network::wifi::{dbus::WifiService, manager::WifiManager},
    wallpaper::{WallpaperManager, WallpaperService}
};

pub async fn start() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // Create the session D-Bus connection.
    let connection = Connection::session().await?;

    // Acquire the Aether bus name.
    connection.request_name("org.aether.Service").await?;

    // Initialize Appearance.
    let theme_manager = ThemeManager::load()?;
    let appearance_service = AppearanceService::new(theme_manager);

    // Initialize Battery.
    let battery_manager = Arc::new(BatteryManager::new());
    let battery_service = BatteryService::new(battery_manager);

    // Initialize Wi-Fi.
    let wifi_manager = Arc::new(WifiManager::new().await?);
    let wifi_service = WifiService::new(wifi_manager);
    
    // Initialize Wallpaper.
    let wallpaper_manager = Arc::new(WallpaperManager::new());
    let wallpaper_service = WallpaperService::new(wallpaper_manager);

    // Register Appearance.
    connection
        .object_server()
        .at("/org/aether/Appearance", appearance_service)
        .await?;

    // Register Battery.
    connection
        .object_server()
        .at("/org/aether/Battery", battery_service)
        .await?;

    // Register Wi-Fi.
    connection
        .object_server()
        .at("/org/aether/Network/Wifi", wifi_service)
        .await?;

    connection
        .object_server()
        .at("/org/aether/wallpaper", wallpaper_service)
        .await?;

    println!("Aether services daemon started");

    tokio::signal::ctrl_c().await?;

    Ok(())
}
