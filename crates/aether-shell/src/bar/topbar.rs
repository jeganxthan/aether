use aether_services::services::battery::model::BatteryInfo;
use aether_ui::font::Fonts;
use aether_ui::gfx::{Canvas, Color, Rect, SvgCache};

use crate::bar::settings;

use super::{battery, clock};

pub const BAR_HEIGHT: u32 = 28;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HoverTarget {
    #[default]
    None,
    Battery,
    Settings,
}

fn item_bounds(
    bar_width: i32,
    bar_height: i32,
    clock_width: i32,
    battery_width: i32,
    scale: f32,
) -> (Rect, Rect) {
    let padding = (12.0 * scale).round() as i32;
    let spacing = (16.0 * scale).round() as i32;
    let settings_size = (18.0 * scale).round() as i32;
    let settings_right = bar_width - padding - clock_width - spacing;
    let battery_right = settings_right - settings_size - spacing;
    let settings = Rect::new(settings_right - settings_size, 0, settings_size, bar_height);
    let battery = Rect::new(battery_right - battery_width, 0, battery_width, bar_height);
    (battery, settings)
}

pub fn hover_target(
    x: f64,
    y: f64,
    bar_width: i32,
    bar_height: i32,
    fonts: &mut Fonts,
    battery_info: Option<&BatteryInfo>,
    scale: f32,
) -> HoverTarget {
    if x < 0.0 || x >= bar_width as f64 || y < 0.0 || y >= bar_height as f64 {
        return HoverTarget::None;
    }

    let clock_width = clock::measure(fonts, scale);
    let battery_width = battery::content_width(fonts, battery_info, scale);
    let (battery_bounds, settings_bounds) =
        item_bounds(bar_width, bar_height, clock_width, battery_width, scale);
    if x >= battery_bounds.x as f64 && x < (battery_bounds.x + battery_bounds.w) as f64 {
        HoverTarget::Battery
    } else if x >= settings_bounds.x as f64 && x < (settings_bounds.x + settings_bounds.w) as f64 {
        HoverTarget::Settings
    } else {
        HoverTarget::None
    }
}

pub fn draw(
    cv: &mut Canvas<'_>,
    fonts: &mut Fonts,
    svgs: &mut SvgCache,
    battery_info: Option<&BatteryInfo>,
    scale: f32,
    hovered: HoverTarget,
) {
    cv.transparent_blur(Rect::new(0, 0, cv.w, cv.h), 0.0, Color::rgba(0, 0, 0, 18));

    let padding = (12.0 * scale).round() as i32;
    let spacing = (16.0 * scale).round() as i32;

    let clock_width = clock::draw(cv, fonts, cv.w - padding, cv.h, scale);

    let settings_right = cv.w - padding - clock_width - spacing;
    let settings_size = (18.0 * scale).round() as i32;
    let battery_right = settings_right - settings_size - spacing;
    let battery_width = battery::content_width(fonts, battery_info, scale);
    let (battery_bounds, settings_bounds) =
        item_bounds(cv.w, cv.h, clock_width, battery_width, scale);
    let hover_padding = (6.0 * scale).round() as i32;
    let hover_rect = |bounds: Rect| {
        Rect::new(
            bounds.x - hover_padding,
            (4.0 * scale).round() as i32,
            bounds.w + 2 * hover_padding,
            cv.h - (8.0 * scale).round() as i32,
        )
    };

    let hovered_bounds = match hovered {
        HoverTarget::Battery => Some(battery_bounds),
        HoverTarget::Settings => Some(settings_bounds),
        HoverTarget::None => None,
    };
    if let Some(bounds) = hovered_bounds {
        cv.fill_rounded_rect(
            hover_rect(bounds),
            8.0 * scale,
            Color::rgba(255, 255, 255, 28),
        );
    }

    // Draw foreground after blur background.
    battery::draw(cv, fonts, svgs, battery_info, battery_right, cv.h, scale);

    settings::draw(cv, svgs, settings_right, cv.h, scale);
}

#[cfg(test)]
mod tests {
    use super::{HoverTarget, hover_target, item_bounds};
    use crate::bar::{battery, clock};
    use aether_ui::font::Fonts;

    #[test]
    fn hover_identifies_battery_and_settings_individually() {
        let mut fonts = Fonts::new();
        let battery_width = battery::content_width(&mut fonts, None, 1.0);
        let clock_width = clock::measure(&mut fonts, 1.0);
        let (battery_bounds, settings_bounds) =
            item_bounds(1000, 28, clock_width, battery_width, 1.0);
        assert_eq!(
            hover_target(
                (battery_bounds.x + battery_bounds.w / 2) as f64,
                10.0,
                1000,
                28,
                &mut fonts,
                None,
                1.0
            ),
            HoverTarget::Battery
        );
        assert_eq!(
            hover_target(
                (settings_bounds.x + settings_bounds.w / 2) as f64,
                10.0,
                1000,
                28,
                &mut fonts,
                None,
                1.0
            ),
            HoverTarget::Settings
        );
        assert_eq!(
            hover_target(700.0, 10.0, 1000, 28, &mut fonts, None, 1.0),
            HoverTarget::None
        );
    }
}
