use axum::{
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use tower_http::services::ServeDir;
use std::net::SocketAddr;

#[derive(Serialize)]
struct StatusResponse {
    status: String,
    version: String,
}

#[derive(Deserialize)]
struct CreateItem {
    name: String,
}

#[tokio::main]
async fn main() {
    let app = Router::new()
        .route("/api/status", get(get_status))
        .route("/api/items", post(create_item))
        .fallback_service(ServeDir::new("public"));

    let addr = SocketAddr::from(([127, 0, 0, 1], 3000));
    println!("🚀 Server running on http://{}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    ax_server(listener, app).await;
}

async fn get_status() -> Json<StatusResponse> {
    Json(StatusResponse {
        status: "Up".to_string(),
        version: "1.94.1".to_string(),
    })
}

// Handler: POST /api/items
async fn create_item(Json(payload): Json<CreateItem>) -> Json<String> {
    Json(format!("Item '{}' created!", payload.name))
}

// Helper to keep the main clean
async fn ax_server(listener: tokio::net::TcpListener, app: Router) {
    axum::serve(listener, app).await.unwrap();
}