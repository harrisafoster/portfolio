mod model;
mod provider;
mod routes;

#[cfg(test)]
mod tests;

pub use model::TelemetryState;
pub use provider::SysinfoTelemetryProvider;
pub use routes::router;
