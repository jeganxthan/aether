#[path = "services/battery/client.rs"]
pub mod battery_client;

pub mod clients {
    pub use crate::battery_client as battery;
}
