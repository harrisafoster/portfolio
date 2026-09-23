#![cfg_attr(coverage_nightly, coverage(off))] // Unit tests require a simulated telemetry provider, thus this module is excluded from coverage.

use sysinfo::{ Components, System };

use super::model::{ TelemetryProvider, TelemetrySnapshot };

pub struct SysinfoTelemetryProvider {
    sys: System,
    components: Components,
}

impl SysinfoTelemetryProvider {
    pub fn new() -> Self {
        Self {
            sys: System::new_all(),
            components: Components::new_with_refreshed_list(),
        }
    }
}

impl TelemetryProvider for SysinfoTelemetryProvider {
    fn collect(&mut self) -> TelemetrySnapshot {
        self.sys.refresh_cpu_all();
        self.sys.refresh_memory();
        self.components.refresh(false);

        let cpus = self.sys.cpus();

        let cpu_usage = if cpus.is_empty() {
            0.0
        } else {
            cpus
                .iter()
                .map(|cpu| cpu.cpu_usage())
                .sum::<f32>() / (cpus.len() as f32)
        };

        let cpu_temp_c = self.components
            .iter()
            .find(|component| {
                let label = component.label().to_lowercase();

                label.contains("cpu") || label.contains("soc") || label.contains("thermal")
            })
            .and_then(|component| { component.temperature() });

        TelemetrySnapshot {
            cpu_usage,
            ram_used_bytes: self.sys.used_memory(),
            ram_total_bytes: self.sys.total_memory(),
            cpu_temp_c,
            uptime_secs: System::uptime(),
        }
    }
}
