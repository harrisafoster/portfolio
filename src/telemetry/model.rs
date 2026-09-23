use std::sync::{ Arc, Mutex };

use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemTelemetry {
    pub cpu_usage: f32,
    pub ram_used_mb: u64,
    pub ram_total_mb: u64,
    pub cpu_temp_c: f32,
    pub uptime: String,
}

pub struct TelemetrySnapshot {
    pub cpu_usage: f32,
    pub ram_used_bytes: u64,
    pub ram_total_bytes: u64,
    pub cpu_temp_c: Option<f32>,
    pub uptime_secs: u64,
}

pub trait TelemetryProvider: Send {
    fn collect(&mut self) -> TelemetrySnapshot;
}

pub struct TelemetryState {
    pub provider: Arc<Mutex<dyn TelemetryProvider>>,
}

impl TelemetryState {
    pub fn new(provider: Arc<Mutex<dyn TelemetryProvider>>) -> Self {
        Self { provider }
    }
}
