use aether_shell::{bar::battery, wayland};

fn main() {
    let (tx, rx) = calloop::channel::channel();
    battery::spawn_listener(tx);
    wayland::run(rx);
}
