#![cfg_attr(coverage_nightly, feature(coverage_attribute))]

mod knapsack;
mod telemetry;

use std::{ net::SocketAddr, path::{ Path, PathBuf }, sync::{ Arc, Mutex } };

use axum::{ routing::get, Router };
use tower_http::services::{ ServeDir, ServeFile };

fn build_app(
    telemetry_router: Router,
    knapsack_router: Router,
    static_directory: impl AsRef<Path>
) -> Router {
    let static_directory = static_directory.as_ref().to_path_buf();

    let index_file = static_directory.join("index.html");

    let static_file_service = ServeDir::new(static_directory).fallback(ServeFile::new(index_file));

    Router::new()
        .route(
            "/api/health",
            get(|| async { "OK" })
        )
        .nest("/api", telemetry_router)
        .nest("/api", knapsack_router)
        .fallback_service(static_file_service)
}

#[cfg_attr(coverage_nightly, coverage(off))]
#[tokio::main]
async fn main() {
    let telemetry_state = Arc::new(
        telemetry::TelemetryState::new(
            Arc::new(Mutex::new(telemetry::SysinfoTelemetryProvider::new()))
        )
    );

    let execution_state = Arc::new(
        knapsack::ExecutionState::new(Arc::new(knapsack::ProcessKnapsackExecutor::new()))
    );

    let telemetry_router = telemetry::router().with_state(telemetry_state);

    let knapsack_router = knapsack::router().with_state(execution_state);

    let app = build_app(telemetry_router, knapsack_router, PathBuf::from("web/dist/web/browser"));

    let addr = SocketAddr::from(([0, 0, 0, 0], 3000));

    println!("Server running on http://{addr}");

    let listener = tokio::net::TcpListener
        ::bind(addr).await
        .expect("The server address should be available");

    axum::serve(listener, app).await.expect("The server should run successfully");
}

#[cfg(test)]
mod tests;
