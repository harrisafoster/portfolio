use std::sync::Arc;

use axum::{ extract::State, routing::get, Json, Router };

use super::model::{ SystemTelemetry, TelemetryState };

pub fn router() -> Router<Arc<TelemetryState>> {
    Router::new().route("/telemetry", get(get_telemetry))
}

async fn get_telemetry(State(state): State<Arc<TelemetryState>>) -> Json<SystemTelemetry> {
    let snapshot = state.provider
        .lock()
        .expect("The telemetry provider lock should not be poisoned")
        .collect();

    let uptime = format_uptime(snapshot.uptime_secs);

    Json(SystemTelemetry {
        cpu_usage: round_to_one_decimal(snapshot.cpu_usage),
        ram_used_mb: snapshot.ram_used_bytes / 1024 / 1024,
        ram_total_mb: snapshot.ram_total_bytes / 1024 / 1024,
        cpu_temp_c: round_to_one_decimal(snapshot.cpu_temp_c.unwrap_or(f32::NAN)),
        uptime,
    })
}

fn round_to_one_decimal(value: f32) -> f32 {
    (value * 10.0).round() / 10.0
}

fn format_uptime(uptime_secs: u64) -> String {
    let days = uptime_secs / 86_400;
    let hours = (uptime_secs % 86_400) / 3_600;
    let minutes = (uptime_secs % 3_600) / 60;

    format!("{days}d {hours}h {minutes}m")
}
