use std::sync::Arc;

use zbus::{interface};

use super::manager::BatteryManager;

pub struct BatteryService {
    manager: Arc<BatteryManager>,
}

impl BatteryService {
    pub fn new(manager: Arc<BatteryManager>) -> Self {
        Self { manager }
    }
}

#[interface(name = "org.aether.Battery")]
impl BatteryService {
    async fn get_battery_info(
        &self,
    ) -> zbus::fdo::Result<(
        bool,   // present
        f64,    // percentage
        f64,    // capacity / battery health
        f64,    // voltage
        f64,    // energy
        f64,    // energy full
        f64,    // energy full design
        f64,    // energy rate
        i64,    // time to empty
        i64,    // time to full
        i32,    // charge cycles
        String, // state
    )> {
        let battery = self
            .manager
            .read_battery()
            .await
            .map_err(|error| zbus::fdo::Error::Failed(error.to_string()))?;
        Ok((
            battery.present,
            battery.percentage,
            battery.capacity,
            battery.voltage,
            battery.energy,
            battery.energy_full,
            battery.energy_full_design,
            battery.energy_rate,
            battery.time_to_empty,
            battery.time_to_full,
            battery.charge_cycles,
            format!("{:?}", battery.state),
        ))

    }
}