use std::fs;

use axum::{
    body::{ to_bytes, Body },
    http::{ Method, Request, StatusCode },
    routing::{ get, post },
    Router,
};
use tempfile::TempDir;
use tower::ServiceExt;

use super::build_app;

const MAX_RESPONSE_SIZE: usize = 1024 * 1024;

fn create_test_static_directory() -> TempDir {
    let directory = tempfile::tempdir().expect("The temporary static directory should be created");

    fs::write(
        directory.path().join("index.html"),
        "<html><body>Portfolio index</body></html>"
    ).expect("The index file should be written");

    fs::write(directory.path().join("asset.txt"), "Static asset content").expect(
        "The static asset should be written"
    );

    directory
}

fn create_test_app(static_directory: &TempDir) -> Router {
    let telemetry_router = Router::new().route(
        "/telemetry",
        get(|| async { "Mock telemetry" })
    );

    let knapsack_router = Router::new().route(
        "/knapsack/{name}",
        post(|axum::extract::Path(name): axum::extract::Path<String>| async move {
            format!("Mock knapsack: {name}")
        })
    );

    build_app(telemetry_router, knapsack_router, static_directory.path())
}

fn request(method: Method, uri: &str) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(uri)
        .body(Body::empty())
        .expect("The test request should be valid")
}

async fn response_body_as_text(response: axum::response::Response) -> String {
    let bytes = to_bytes(response.into_body(), MAX_RESPONSE_SIZE).await.expect(
        "The response body should be readable"
    );

    String::from_utf8(bytes.to_vec()).expect("The response should contain valid UTF-8")
}

#[tokio::test]
async fn health_endpoint_returns_ok() {
    let static_directory = create_test_static_directory();

    let app = create_test_app(&static_directory);

    let response = app
        .oneshot(request(Method::GET, "/api/health")).await
        .expect("The router should handle the request");

    let status = response.status();
    let body = response_body_as_text(response).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, "OK");
}

#[tokio::test]
async fn health_endpoint_rejects_post() {
    let static_directory = create_test_static_directory();

    let app = create_test_app(&static_directory);

    let response = app
        .oneshot(request(Method::POST, "/api/health")).await
        .expect("The router should handle the request");

    assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
}

#[tokio::test]
async fn telemetry_router_is_nested_under_api() {
    let static_directory = create_test_static_directory();

    let app = create_test_app(&static_directory);

    let response = app
        .oneshot(request(Method::GET, "/api/telemetry")).await
        .expect("The router should handle the request");

    let status = response.status();
    let body = response_body_as_text(response).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, "Mock telemetry");
}

#[tokio::test]
async fn telemetry_route_is_not_available_outside_api() {
    let static_directory = create_test_static_directory();

    let app = create_test_app(&static_directory);

    let response = app
        .oneshot(request(Method::GET, "/telemetry")).await
        .expect("The router should handle the request");

    let status = response.status();
    let body = response_body_as_text(response).await;

    assert_eq!(status, StatusCode::OK);

    assert_eq!(body, "<html><body>Portfolio index</body></html>");
}

#[tokio::test]
async fn knapsack_router_is_nested_under_api() {
    let static_directory = create_test_static_directory();

    let app = create_test_app(&static_directory);

    let response = app
        .oneshot(request(Method::POST, "/api/knapsack/rust")).await
        .expect("The router should handle the request");

    let status = response.status();
    let body = response_body_as_text(response).await;

    assert_eq!(status, StatusCode::OK);

    assert_eq!(body, "Mock knapsack: rust");
}

#[tokio::test]
async fn knapsack_route_preserves_path_parameter() {
    let static_directory = create_test_static_directory();

    let app = create_test_app(&static_directory);

    let response = app
        .oneshot(request(Method::POST, "/api/knapsack/hybrid")).await
        .expect("The router should handle the request");

    let body = response_body_as_text(response).await;

    assert_eq!(body, "Mock knapsack: hybrid");
}

#[tokio::test]
async fn static_asset_is_served() {
    let static_directory = create_test_static_directory();

    let app = create_test_app(&static_directory);

    let response = app
        .oneshot(request(Method::GET, "/asset.txt")).await
        .expect("The router should handle the request");

    let status = response.status();
    let body = response_body_as_text(response).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, "Static asset content");
}

#[tokio::test]
async fn root_route_serves_index_file() {
    let static_directory = create_test_static_directory();

    let app = create_test_app(&static_directory);

    let response = app
        .oneshot(request(Method::GET, "/")).await
        .expect("The router should handle the request");

    let status = response.status();
    let body = response_body_as_text(response).await;

    assert_eq!(status, StatusCode::OK);

    assert_eq!(body, "<html><body>Portfolio index</body></html>");
}

#[tokio::test]
async fn unknown_frontend_route_falls_back_to_index() {
    let static_directory = create_test_static_directory();

    let app = create_test_app(&static_directory);

    let response = app
        .oneshot(request(Method::GET, "/portfolio/projects/knapsack")).await
        .expect("The router should handle the request");

    let status = response.status();
    let body = response_body_as_text(response).await;

    assert_eq!(status, StatusCode::OK);

    assert_eq!(body, "<html><body>Portfolio index</body></html>");
}

#[tokio::test]
async fn unknown_api_route_also_reaches_fallback() {
    let static_directory = create_test_static_directory();

    let app = create_test_app(&static_directory);

    let response = app
        .oneshot(request(Method::GET, "/api/unknown")).await
        .expect("The router should handle the request");

    let status = response.status();
    let body = response_body_as_text(response).await;

    assert_eq!(status, StatusCode::OK);

    assert_eq!(body, "<html><body>Portfolio index</body></html>");
}

#[tokio::test]
async fn missing_index_returns_not_found() {
    let static_directory = tempfile::tempdir().expect("The temporary directory should be created");

    let app = build_app(Router::new(), Router::new(), static_directory.path());

    let response = app
        .oneshot(request(Method::GET, "/unknown")).await
        .expect("The router should handle the request");

    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}
