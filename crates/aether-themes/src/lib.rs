pub mod assets;
mod palette;
mod registry;

pub use palette::{ThemeKind, ThemePalette, ThemeService};
pub use registry::init;
