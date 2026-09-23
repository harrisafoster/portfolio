use std::sync::{ Arc, Mutex };

use axum::{
    body::{ to_bytes, Body },
    http::{ header::CONTENT_TYPE, Method, Request, StatusCode },
    response::Response,
    Router,
};
use serde_json::Value;
use tower::ServiceExt;

use super::{ model::{ TelemetryProvider, TelemetrySnapshot }, router, TelemetryState };

const MAX_RESPONSE_SIZE: usize = 1024 * 1024;

struct MockTelemetryProvider {
    snapshot: TelemetrySnapshot,
}

impl MockTelemetryProvider {
    fn new(snapshot: TelemetrySnapshot) -> Self {
        Self { snapshot }
    }
}

impl TelemetryProvider for MockTelemetryProvider {
    fn collect(&mut self) -> TelemetrySnapshot {
        TelemetrySnapshot {
            cpu_usage: self.snapshot.cpu_usage,
            ram_used_bytes: self.snapshot.ram_used_bytes,
            ram_total_bytes: self.snapshot.ram_total_bytes,
            cpu_temp_c: self.snapshot.cpu_temp_c,
            uptime_secs: self.snapshot.uptime_secs,
        }
    }
}

fn create_test_state(snapshot: TelemetrySnapshot) -> Arc<TelemetryState> {
    Arc::new(TelemetryState::new(Arc::new(Mutex::new(MockTelemetryProvider::new(snapshot)))))
}

fn create_test_app(snapshot: TelemetrySnapshot) -> Router {
    Router::new().nest("/api", router().with_state(create_test_state(snapshot)))
}

fn default_snapshot() -> TelemetrySnapshot {
    TelemetrySnapshot {
        cpu_usage: 47.56,
        ram_used_bytes: 4_294_967_296,
        ram_total_bytes: 8_589_934_592,
        cpu_temp_c: Some(54.36),
        uptime_secs: 183_900,
    }
}

fn request(method: Method, uri: &str) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(uri)
        .body(Body::empty())
        .expect("The test request should be valid")
}

async fn response_body_as_bytes(response: Response) -> Vec<u8> {
    to_bytes(response.into_body(), MAX_RESPONSE_SIZE).await
        .expect("The response body should be readable")
        .to_vec()
}

async fn response_body_as_json(response: Response) -> Value {
    let bytes = response_body_as_bytes(response).await;

    serde_json::from_slice(&bytes).expect("The response body should contain valid JSON")
}

#[tokio::test]
async fn telemetry_endpoint_returns_ok() {
    let app = create_test_app(default_snapshot());

    let response = app
        .oneshot(request(Method::GET, "/api/telemetry")).await
        .expect("The router should handle the request");

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn telemetry_endpoint_returns_json() {
    let app = create_test_app(default_snapshot());

    let response = app
        .oneshot(request(Method::GET, "/api/telemetry")).await
        .expect("The router should handle the request");

    assert_eq!(
        response
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|value| { value.to_str().ok() }),
        Some("application/json")
    );
}

#[tokio::test]
async fn telemetry_response_uses_camel_case() {
    let app = create_test_app(default_snapshot());

    let response = app
        .oneshot(request(Method::GET, "/api/telemetry")).await
        .expect("The router should handle the request");

    let body = response_body_as_json(response).await;

    assert!(body.get("cpuUsage").is_some());
    assert!(body.get("ramUsedMb").is_some());
    assert!(body.get("ramTotalMb").is_some());
    assert!(body.get("cpuTempC").is_some());
    assert!(body.get("uptime").is_some());

    assert!(body.get("cpu_usage").is_none());
    assert!(body.get("ram_used_mb").is_none());
    assert!(body.get("ram_total_mb").is_none());
    assert!(body.get("cpu_temp_c").is_none());
}

#[tokio::test]
async fn telemetry_endpoint_returns_expected_values() {
    let app = create_test_app(default_snapshot());

    let response = app
        .oneshot(request(Method::GET, "/api/telemetry")).await
        .expect("The router should handle the request");

    let body = response_body_as_json(response).await;

    assert_eq!(body["cpuUsage"], 47.6);
    assert_eq!(body["ramUsedMb"], 4096);
    assert_eq!(body["ramTotalMb"], 8192);
    assert_eq!(body["cpuTempC"], 54.4);
    assert_eq!(body["uptime"], "2d 3h 5m");
}

#[tokio::test]
async fn telemetry_values_are_rounded_to_one_decimal() {
    let app = create_test_app(TelemetrySnapshot {
        cpu_usage: 12.345,
        ram_used_bytes: 0,
        ram_total_bytes: 0,
        cpu_temp_c: Some(67.891),
        uptime_secs: 0,
    });

    let response = app
        .oneshot(request(Method::GET, "/api/telemetry")).await
        .expect("The router should handle the request");

    let body = response_body_as_json(response).await;

    assert_eq!(body["cpuUsage"], 12.3);
    assert_eq!(body["cpuTempC"], 67.9);
}

#[tokio::test]
async fn missing_temperature_is_returned_as_zero() {
    let app = create_test_app(TelemetrySnapshot {
        cpu_usage: 10.0,
        ram_used_bytes: 0,
        ram_total_bytes: 0,
        cpu_temp_c: None,
        uptime_secs: 0,
    });

    let response = app
        .oneshot(request(Method::GET, "/api/telemetry")).await
        .expect("The router should handle the request");

    let body = response_body_as_json(response).await;

    assert_eq!(body["cpuTempC"], 0.0);
}

#[tokio::test]
async fn byte_values_are_converted_to_megabytes() {
    let app = create_test_app(TelemetrySnapshot {
        cpu_usage: 0.0,
        ram_used_bytes: 512 * 1024 * 1024,
        ram_total_bytes: 2048 * 1024 * 1024,
        cpu_temp_c: None,
        uptime_secs: 0,
    });

    let response = app
        .oneshot(request(Method::GET, "/api/telemetry")).await
        .expect("The router should handle the request");

    let body = response_body_as_json(response).await;

    assert_eq!(body["ramUsedMb"], 512);
    assert_eq!(body["ramTotalMb"], 2048);
}

#[tokio::test]
async fn partial_megabytes_are_truncated() {
    let app = create_test_app(TelemetrySnapshot {
        cpu_usage: 0.0,
        ram_used_bytes: 10 * 1024 * 1024 + 524_288,
        ram_total_bytes: 20 * 1024 * 1024 + 1_048_575,
        cpu_temp_c: None,
        uptime_secs: 0,
    });

    let response = app
        .oneshot(request(Method::GET, "/api/telemetry")).await
        .expect("The router should handle the request");

    let body = response_body_as_json(response).await;

    assert_eq!(body["ramUsedMb"], 10);
    assert_eq!(body["ramTotalMb"], 20);
}

#[tokio::test]
async fn zero_uptime_is_formatted_correctly() {
    let app = create_test_app(TelemetrySnapshot {
        cpu_usage: 0.0,
        ram_used_bytes: 0,
        ram_total_bytes: 0,
        cpu_temp_c: None,
        uptime_secs: 0,
    });

    let response = app
        .oneshot(request(Method::GET, "/api/telemetry")).await
        .expect("The router should handle the request");

    let body = response_body_as_json(response).await;

    assert_eq!(body["uptime"], "0d 0h 0m");
}

#[tokio::test]
async fn uptime_below_one_minute_is_formatted_as_zero_minutes() {
    let app = create_test_app(TelemetrySnapshot {
        cpu_usage: 0.0,
        ram_used_bytes: 0,
        ram_total_bytes: 0,
        cpu_temp_c: None,
        uptime_secs: 59,
    });

    let response = app
        .oneshot(request(Method::GET, "/api/telemetry")).await
        .expect("The router should handle the request");

    let body = response_body_as_json(response).await;

    assert_eq!(body["uptime"], "0d 0h 0m");
}

#[tokio::test]
async fn uptime_minutes_are_formatted_correctly() {
    let app = create_test_app(TelemetrySnapshot {
        cpu_usage: 0.0,
        ram_used_bytes: 0,
        ram_total_bytes: 0,
        cpu_temp_c: None,
        uptime_secs: 59 * 60,
    });

    let response = app
        .oneshot(request(Method::GET, "/api/telemetry")).await
        .expect("The router should handle the request");

    let body = response_body_as_json(response).await;

    assert_eq!(body["uptime"], "0d 0h 59m");
}

#[tokio::test]
async fn uptime_hours_are_formatted_correctly() {
    let app = create_test_app(TelemetrySnapshot {
        cpu_usage: 0.0,
        ram_used_bytes: 0,
        ram_total_bytes: 0,
        cpu_temp_c: None,
        uptime_secs: 23 * 3600 + 42 * 60,
    });

    let response = app
        .oneshot(request(Method::GET, "/api/telemetry")).await
        .expect("The router should handle the request");

    let body = response_body_as_json(response).await;

    assert_eq!(body["uptime"], "0d 23h 42m");
}

#[tokio::test]
async fn uptime_days_are_formatted_correctly() {
    let uptime_secs = 12 * 86_400 + 8 * 3_600 + 27 * 60;

    let app = create_test_app(TelemetrySnapshot {
        cpu_usage: 0.0,
        ram_used_bytes: 0,
        ram_total_bytes: 0,
        cpu_temp_c: None,
        uptime_secs,
    });

    let response = app
        .oneshot(request(Method::GET, "/api/telemetry")).await
        .expect("The router should handle the request");

    let body = response_body_as_json(response).await;

    assert_eq!(body["uptime"], "12d 8h 27m");
}

#[tokio::test]
async fn uptime_seconds_are_not_displayed() {
    let app = create_test_app(TelemetrySnapshot {
        cpu_usage: 0.0,
        ram_used_bytes: 0,
        ram_total_bytes: 0,
        cpu_temp_c: None,
        uptime_secs: 86_400 + 3_600 + 60 + 59,
    });

    let response = app
        .oneshot(request(Method::GET, "/api/telemetry")).await
        .expect("The router should handle the request");

    let body = response_body_as_json(response).await;

    assert_eq!(body["uptime"], "1d 1h 1m");
}

#[tokio::test]
async fn post_request_returns_method_not_allowed() {
    let app = create_test_app(default_snapshot());

    let response = app
        .oneshot(request(Method::POST, "/api/telemetry")).await
        .expect("The router should handle the request");

    assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
}

#[tokio::test]
async fn put_request_returns_method_not_allowed() {
    let app = create_test_app(default_snapshot());

    let response = app
        .oneshot(request(Method::PUT, "/api/telemetry")).await
        .expect("The router should handle the request");

    assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
}

#[tokio::test]
async fn incorrect_route_returns_not_found() {
    let app = create_test_app(default_snapshot());

    let response = app
        .oneshot(request(Method::GET, "/api/system-telemetry")).await
        .expect("The router should handle the request");

    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}
