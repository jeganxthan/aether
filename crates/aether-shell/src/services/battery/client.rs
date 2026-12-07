use zbus::{Connection, Proxy};

use super::model::BatteryInfo;

const BUS_NAME: &str = "org.aether.Service";
const OBJECT_PATH: &str = "/org/aether/Battery";
const INTERFACE: &str = "org.aether.Battery";

pub struct BatteryClient {
    connection: Connection,
}

impl BatteryClient {
    pub async fn connect() -> zbus::Result<Self> {
        let connection = Connection::system().await?;

        Ok(Self { connection })
    }

    pub async fn get_info(&self) -> zbus::Result<BatteryInfo> {
        let proxy = Proxy::new(
            &self.connection,
            BUS_NAME,
            OBJECT_PATH,
            INTERFACE,
        )
        .await?;

        let info: (
            bool,
            f64,
            f64,
            f64,
            f64,
            f64,
            f64,
            f64,
            i64,
            i64,
            i32,
            String,
        ) = proxy.call("GetBatteryInfo", &()).await?;

        Ok(BatteryInfo {
            present: info.0,
            percentage: info.1,
            capacity: info.2,
            voltage: info.3,
            energy: info.4,
            energy_full: info.5,
            energy_full_design: info.6,
            energy_rate: info.7,
            time_to_empty: info.8,
            time_to_full: info.9,
            charge_cycles: info.10,
            state: info.11,
        })
    }
}