
use amane::{
    App,
    Full,
    Layer,
    LayerWindow,
    Parent,
    Rectangle,
    Vertical,
    Zone,
};

const BAR_HEIGHT: f32 = 26.0;
const BAR_BACKGROUND: &str = "#000000";

fn main() {
    App::new()
        .window(top_bar)
        .run();
}

fn top_bar() -> LayerWindow {
    LayerWindow::new()
        // Occupy the full screen width.
        .width(Full)

        // Aether panel height.
        .height(BAR_HEIGHT)

        // Stick to the top edge.
        .anchor_vertical(Vertical::Top)

        // Stay above normal application windows.
        .layer(Layer::Top)

        // Reserve 26 pixels for the bar.
        .space(Zone::Reserve)

        // Draw an empty background.
        .child(
            Rectangle::new()
                .width(Parent)
                .height(Parent)
                .fill(BAR_BACKGROUND),
        )
}
