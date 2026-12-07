use std::borrow::Cow;

use gpui_kit::{AssetSource, Result, SharedString, assets};

assets::icon_assets!(AdditionalIcons, [Wifi, EthernetPort]);

pub const SIDEBAR_APPEARANCE: &str = "assets/icons/sidebar/appearance.svg";
pub const SIDEBAR_DISPLAY: &str = "assets/icons/sidebar/display.svg";
pub const SIDEBAR_WIFI: &str = "assets/icons/sidebar/wifi.svg";
pub const SIDEBAR_ETHERNET: &str = "assets/icons/sidebar/ethernet.svg";
pub const SIDEBAR_WIFI_MENU: &str = "assets/icons/sidebar/wifi-menu.svg";
pub const SIDEBAR_ETHERNET_MENU: &str = "assets/icons/sidebar/ethernet-menu.svg";
pub const WIFI_FULL: &str = "assets/icons/wifi/wifi-full.svg";
pub const WIFI_HALF: &str = "assets/icons/wifi/wifi-half.svg";
pub const WIFI_LOW: &str = "assets/icons/wifi/wifi-low.svg";
pub const WIFI_QUARTER: &str = "assets/icons/wifi/wifi-quater.svg";
pub const BATTERY_100: &str = "assets/icons/battery/battery-100.svg";
pub const BATTERY_90: &str = "assets/icons/battery/battery-90.svg";
pub const BATTERY_80: &str = "assets/icons/battery/battery-80.svg";
pub const BATTERY_70: &str = "assets/icons/battery/battery-70.svg";
pub const BATTERY_60: &str = "assets/icons/battery/battery-60.svg";
pub const BATTERY_50: &str = "assets/icons/battery/battery-50.svg";
pub const BATTERY_40: &str = "assets/icons/battery/battery-40.svg";
pub const BATTERY_30: &str = "assets/icons/battery/battery-30.svg";
pub const BATTERY_20: &str = "assets/icons/battery/battery-20.svg";
pub const BATTERY_10: &str = "assets/icons/battery/battery-10.svg";
pub const BATTERY_CHARGING: &str = "assets/icons/battery/battery-charging.svg";

pub fn svg_data(path: &str) -> &'static [u8] {
    match path {
        SIDEBAR_APPEARANCE => include_bytes!("../assets/icons/sidebar/appearance.svg"),
        SIDEBAR_DISPLAY => include_bytes!("../assets/icons/sidebar/display.svg"),
        SIDEBAR_WIFI => include_bytes!("../assets/icons/sidebar/wifi.svg"),
        SIDEBAR_ETHERNET => include_bytes!("../assets/icons/sidebar/ethernet.svg"),
        SIDEBAR_WIFI_MENU => include_bytes!("../assets/icons/sidebar/wifi-menu.svg"),
        SIDEBAR_ETHERNET_MENU => include_bytes!("../assets/icons/sidebar/ethernet-menu.svg"),
        WIFI_FULL => include_bytes!("../assets/icons/wifi/wifi-full.svg"),
        WIFI_HALF => include_bytes!("../assets/icons/wifi/wifi-half.svg"),
        WIFI_LOW => include_bytes!("../assets/icons/wifi/wifi-low.svg"),
        WIFI_QUARTER => include_bytes!("../assets/icons/wifi/wifi-quater.svg"),
        BATTERY_100 => include_bytes!("../assets/icons/battery/battery-100.svg"),
        BATTERY_90 => include_bytes!("../assets/icons/battery/battery-90.svg"),
        BATTERY_80 => include_bytes!("../assets/icons/battery/battery-80.svg"),
        BATTERY_70 => include_bytes!("../assets/icons/battery/battery-70.svg"),
        BATTERY_60 => include_bytes!("../assets/icons/battery/battery-60.svg"),
        BATTERY_50 => include_bytes!("../assets/icons/battery/battery-50.svg"),
        BATTERY_40 => include_bytes!("../assets/icons/battery/battery-40.svg"),
        BATTERY_30 => include_bytes!("../assets/icons/battery/battery-30.svg"),
        BATTERY_20 => include_bytes!("../assets/icons/battery/battery-20.svg"),
        BATTERY_10 => include_bytes!("../assets/icons/battery/battery-10.svg"),
        BATTERY_CHARGING => include_bytes!("../assets/icons/battery/battery-charging.svg"),
        _ => panic!("unknown bundled SVG asset: {path}"),
    }
}

pub struct AetherAssets;

impl AssetSource for AetherAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let local_icon = match path {
            SIDEBAR_APPEARANCE
            | SIDEBAR_DISPLAY
            | SIDEBAR_WIFI
            | SIDEBAR_ETHERNET
            | SIDEBAR_WIFI_MENU
            | SIDEBAR_ETHERNET_MENU
            | WIFI_FULL
            | WIFI_HALF
            | WIFI_LOW
            | WIFI_QUARTER
            | BATTERY_100
            | BATTERY_90
            | BATTERY_80
            | BATTERY_70
            | BATTERY_60
            | BATTERY_50
            | BATTERY_40
            | BATTERY_30
            | BATTERY_20
            | BATTERY_10
            | BATTERY_CHARGING => Some(svg_data(path)),
            _ => None,
        };
        if let Some(icon) = local_icon {
            return Ok(Some(Cow::Borrowed(icon)));
        }

        if let Some(asset) = AdditionalIcons.load(path)? {
            return Ok(Some(asset));
        }

        assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = assets::Assets.list(path)?;
        paths.extend(AdditionalIcons.list(path)?);
        paths.sort();
        paths.dedup();
        Ok(paths)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_bundled_svg_assets() {
        let assets = AetherAssets;
        let paths = [
            SIDEBAR_APPEARANCE,
            SIDEBAR_DISPLAY,
            SIDEBAR_WIFI,
            SIDEBAR_ETHERNET,
            SIDEBAR_WIFI_MENU,
            SIDEBAR_ETHERNET_MENU,
            WIFI_FULL,
            WIFI_HALF,
            WIFI_LOW,
            WIFI_QUARTER,
            BATTERY_100,
            BATTERY_90,
            BATTERY_80,
            BATTERY_70,
            BATTERY_60,
            BATTERY_50,
            BATTERY_40,
            BATTERY_30,
            BATTERY_20,
            BATTERY_10,
            BATTERY_CHARGING,
        ];

        for path in paths {
            let svg = std::str::from_utf8(svg_data(path)).unwrap();
            assert!(svg.starts_with("<svg "), "invalid SVG asset: {path}");
            assert!(svg.contains("<path"), "SVG has no path data: {path}");
            assert!(
                assets.load(path).unwrap().is_some(),
                "missing SVG asset: {path}"
            );
        }

        for icon in [
            assets::IconName::Wifi,
            assets::IconName::EthernetPort,
            assets::IconName::Search,
            assets::IconName::Close,
        ] {
            assert!(
                assets.load(&icon.path()).unwrap().is_some(),
                "missing icon asset: {}",
                icon.path()
            );
        }
    }
}
