use std::{ io, sync::Arc, time::Duration };

use async_trait::async_trait;
use axum::{
    body::{ to_bytes, Body },
    http::{ Method, Request, StatusCode },
    response::Response,
    Router,
};
use serde_json::Value;
use tokio::sync::Notify;
use tower::ServiceExt;

use super::{
    model::{ ExecutionFailure, ExecutionOutput, KnapsackExecutor },
    router,
    ExecutionState,
};

const MAX_RESPONSE_SIZE: usize = 1024 * 1024;

#[derive(Clone, Copy)]
enum MockOutcome {
    Success,
    FailedProcess,
    MissingExecutable,
    LaunchFailure,
    Timeout,
    MissingExitCode,
    InvalidUtf8,
}

struct MockKnapsackExecutor {
    outcome: MockOutcome,
}

impl MockKnapsackExecutor {
    fn new(outcome: MockOutcome) -> Self {
        Self { outcome }
    }
}

#[async_trait]
impl KnapsackExecutor for MockKnapsackExecutor {
    async fn execute(&self, _name: &str) -> Result<ExecutionOutput, ExecutionFailure> {
        match self.outcome {
            MockOutcome::Success =>
                Ok(ExecutionOutput {
                    success: true,
                    exit_code: Some(0),
                    stdout: b"Mock knapsack result".to_vec(),
                    stderr: Vec::new(),
                }),

            MockOutcome::FailedProcess =>
                Ok(ExecutionOutput {
                    success: false,
                    exit_code: Some(1),
                    stdout: Vec::new(),
                    stderr: b"Mock process failure".to_vec(),
                }),

            MockOutcome::MissingExecutable => {
                Err(ExecutionFailure::ExecutableNotFound("mock/path/rust-knapsack".to_owned()))
            }

            MockOutcome::LaunchFailure => {
                Err(
                    ExecutionFailure::LaunchFailed(
                        io::Error::new(io::ErrorKind::PermissionDenied, "mock permission denied")
                    )
                )
            }

            MockOutcome::Timeout => { Err(ExecutionFailure::Timeout) }

            MockOutcome::MissingExitCode =>
                Ok(ExecutionOutput {
                    success: false,
                    exit_code: None,
                    stdout: Vec::new(),
                    stderr: b"Process terminated without an exit code".to_vec(),
                }),

            MockOutcome::InvalidUtf8 =>
                Ok(ExecutionOutput {
                    success: true,
                    exit_code: Some(0),
                    stdout: vec![0x48, 0x65, 0xff, 0x6c, 0x6f],
                    stderr: vec![0xff],
                }),
        }
    }
}

struct BlockingKnapsackExecutor {
    started: Arc<Notify>,
    release: Arc<Notify>,
}

#[async_trait]
impl KnapsackExecutor for BlockingKnapsackExecutor {
    async fn execute(&self, _name: &str) -> Result<ExecutionOutput, ExecutionFailure> {
        self.started.notify_one();
        self.release.notified().await;

        Ok(ExecutionOutput {
            success: true,
            exit_code: Some(0),
            stdout: b"Blocking execution completed".to_vec(),
            stderr: Vec::new(),
        })
    }
}

fn create_test_state(outcome: MockOutcome) -> Arc<ExecutionState> {
    Arc::new(ExecutionState::new(Arc::new(MockKnapsackExecutor::new(outcome))))
}

fn create_test_app(state: Arc<ExecutionState>) -> Router {
    Router::new().nest("/api", router().with_state(state))
}

fn create_test_app_with_outcome(outcome: MockOutcome) -> Router {
    create_test_app(create_test_state(outcome))
}

fn request(method: Method, uri: &str) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(uri)
        .body(Body::empty())
        .expect("The test request should be valid")
}

fn post_request(uri: &str) -> Request<Body> {
    request(Method::POST, uri)
}

async fn response_body_as_bytes(response: Response) -> Vec<u8> {
    to_bytes(response.into_body(), MAX_RESPONSE_SIZE).await
        .expect("The response body should be readable")
        .to_vec()
}

async fn response_body_as_text(response: Response) -> String {
    let bytes = response_body_as_bytes(response).await;

    String::from_utf8(bytes).expect("The response body should contain valid UTF-8")
}

async fn response_body_as_json(response: Response) -> Value {
    let bytes = response_body_as_bytes(response).await;

    serde_json::from_slice(&bytes).expect("The response body should contain valid JSON")
}

#[tokio::test]
async fn unknown_executable_returns_not_found() {
    let app = create_test_app_with_outcome(MockOutcome::Success);

    let response = app
        .oneshot(post_request("/api/knapsack/unknown")).await
        .expect("The router should handle the request");

    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn unknown_executable_returns_explanatory_message() {
    let app = create_test_app_with_outcome(MockOutcome::Success);

    let response = app
        .oneshot(post_request("/api/knapsack/unknown")).await
        .expect("The router should handle the request");

    let status = response.status();
    let body = response_body_as_text(response).await;

    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body, "Unknown executable: unknown");
}

#[tokio::test]
async fn empty_executable_name_does_not_match_route() {
    let app = create_test_app_with_outcome(MockOutcome::Success);

    let response = app
        .oneshot(post_request("/api/knapsack/")).await
        .expect("The router should handle the request");

    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn executable_names_are_case_sensitive() {
    for name in ["Python", "RUST", "Hybrid"] {
        let app = create_test_app_with_outcome(MockOutcome::Success);

        let response = app
            .oneshot(post_request(&format!("/api/knapsack/{name}"))).await
            .expect("The router should handle the request");

        assert_eq!(response.status(), StatusCode::NOT_FOUND, "{name} should not be accepted");
    }
}

#[tokio::test]
async fn unsupported_filename_is_rejected() {
    let app = create_test_app_with_outcome(MockOutcome::Success);

    let response = app
        .oneshot(post_request("/api/knapsack/rust-knapsack")).await
        .expect("The router should handle the request");

    let status = response.status();
    let body = response_body_as_text(response).await;

    assert_eq!(status, StatusCode::NOT_FOUND);

    assert_eq!(body, "Unknown executable: rust-knapsack");
}

#[tokio::test]
async fn filename_with_exe_extension_is_rejected() {
    let app = create_test_app_with_outcome(MockOutcome::Success);

    let response = app
        .oneshot(post_request("/api/knapsack/rust-knapsack.exe")).await
        .expect("The router should handle the request");

    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn query_string_does_not_change_executable_name() {
    let app = create_test_app_with_outcome(MockOutcome::Success);

    let response = app
        .oneshot(post_request("/api/knapsack/unknown?name=rust")).await
        .expect("The router should handle the request");

    let status = response.status();
    let body = response_body_as_text(response).await;

    assert_eq!(status, StatusCode::NOT_FOUND);

    assert_eq!(body, "Unknown executable: unknown");
}

#[tokio::test]
async fn get_request_returns_method_not_allowed() {
    let app = create_test_app_with_outcome(MockOutcome::Success);

    let response = app
        .oneshot(request(Method::GET, "/api/knapsack/rust")).await
        .expect("The router should handle the request");

    assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
}

#[tokio::test]
async fn put_request_returns_method_not_allowed() {
    let app = create_test_app_with_outcome(MockOutcome::Success);

    let response = app
        .oneshot(request(Method::PUT, "/api/knapsack/rust")).await
        .expect("The router should handle the request");

    assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
}

#[tokio::test]
async fn delete_request_returns_method_not_allowed() {
    let app = create_test_app_with_outcome(MockOutcome::Success);

    let response = app
        .oneshot(request(Method::DELETE, "/api/knapsack/rust")).await
        .expect("The router should handle the request");

    assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
}

#[tokio::test]
async fn rust_execution_returns_successful_json() {
    let app = create_test_app_with_outcome(MockOutcome::Success);

    let response = app
        .oneshot(post_request("/api/knapsack/rust")).await
        .expect("The router should handle the request");

    assert_eq!(response.status(), StatusCode::OK);

    let body = response_body_as_json(response).await;

    assert_eq!(body["executable"], "rust");
    assert_eq!(body["success"], true);
    assert_eq!(body["exitCode"], 0);

    assert_eq!(body["stdout"], "Mock knapsack result");

    assert_eq!(body["stderr"], "");

    assert!(body["durationMs"].is_number(), "durationMs should be numeric: {body}");
}

#[tokio::test]
async fn python_execution_returns_successful_json() {
    let app = create_test_app_with_outcome(MockOutcome::Success);

    let response = app
        .oneshot(post_request("/api/knapsack/python")).await
        .expect("The router should handle the request");

    assert_eq!(response.status(), StatusCode::OK);

    let body = response_body_as_json(response).await;

    assert_eq!(body["executable"], "python");
    assert_eq!(body["success"], true);
}

#[tokio::test]
async fn hybrid_execution_returns_successful_json() {
    let app = create_test_app_with_outcome(MockOutcome::Success);

    let response = app
        .oneshot(post_request("/api/knapsack/hybrid")).await
        .expect("The router should handle the request");

    assert_eq!(response.status(), StatusCode::OK);

    let body = response_body_as_json(response).await;

    assert_eq!(body["executable"], "hybrid");
    assert_eq!(body["success"], true);
}

#[tokio::test]
async fn failed_process_is_returned_as_json() {
    let app = create_test_app_with_outcome(MockOutcome::FailedProcess);

    let response = app
        .oneshot(post_request("/api/knapsack/rust")).await
        .expect("The router should handle the request");

    assert_eq!(response.status(), StatusCode::OK);

    let body = response_body_as_json(response).await;

    assert_eq!(body["executable"], "rust");
    assert_eq!(body["success"], false);
    assert_eq!(body["exitCode"], 1);
    assert_eq!(body["stdout"], "");

    assert_eq!(body["stderr"], "Mock process failure");
}

#[tokio::test]
async fn missing_exit_code_is_serialized_as_null() {
    let app = create_test_app_with_outcome(MockOutcome::MissingExitCode);

    let response = app
        .oneshot(post_request("/api/knapsack/rust")).await
        .expect("The router should handle the request");

    assert_eq!(response.status(), StatusCode::OK);

    let body = response_body_as_json(response).await;

    assert_eq!(body["success"], false);

    assert!(body["exitCode"].is_null(), "exitCode should be null: {body}");

    assert_eq!(body["stderr"], "Process terminated without an exit code");
}

#[tokio::test]
async fn invalid_utf8_output_is_converted_lossily() {
    let app = create_test_app_with_outcome(MockOutcome::InvalidUtf8);

    let response = app
        .oneshot(post_request("/api/knapsack/rust")).await
        .expect("The router should handle the request");

    assert_eq!(response.status(), StatusCode::OK);

    let body = response_body_as_json(response).await;

    assert_eq!(body["success"], true);
    assert_eq!(body["stdout"], "He�lo");
    assert_eq!(body["stderr"], "�");
}

#[tokio::test]
async fn missing_executable_returns_internal_server_error() {
    let app = create_test_app_with_outcome(MockOutcome::MissingExecutable);

    let response = app
        .oneshot(post_request("/api/knapsack/rust")).await
        .expect("The router should handle the request");

    let status = response.status();
    let body = response_body_as_text(response).await;

    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);

    assert_eq!(body, "Executable not found: mock/path/rust-knapsack");
}

#[tokio::test]
async fn launch_failure_returns_internal_server_error() {
    let app = create_test_app_with_outcome(MockOutcome::LaunchFailure);

    let response = app
        .oneshot(post_request("/api/knapsack/hybrid")).await
        .expect("The router should handle the request");

    let status = response.status();
    let body = response_body_as_text(response).await;

    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);

    assert_eq!(body, "Failed to launch executable: mock permission denied");
}

#[tokio::test]
async fn timeout_returns_gateway_timeout() {
    let app = create_test_app_with_outcome(MockOutcome::Timeout);

    let response = app
        .oneshot(post_request("/api/knapsack/python")).await
        .expect("The router should handle the request");

    let status = response.status();
    let body = response_body_as_text(response).await;

    assert_eq!(status, StatusCode::GATEWAY_TIMEOUT);

    assert_eq!(body, "Executable exceeded the 60 second timeout");
}

#[tokio::test]
async fn second_execution_returns_too_many_requests() {
    let state = create_test_state(MockOutcome::Success);

    let permit = state.semaphore.try_acquire().expect("The test should acquire the only permit");

    let app = create_test_app(Arc::clone(&state));

    let response = app
        .oneshot(post_request("/api/knapsack/rust")).await
        .expect("The router should handle the request");

    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);

    drop(permit);
}

#[tokio::test]
async fn busy_response_contains_explanatory_message() {
    let state = create_test_state(MockOutcome::Success);

    let permit = state.semaphore.try_acquire().expect("The test should acquire the only permit");

    let app = create_test_app(Arc::clone(&state));

    let response = app
        .oneshot(post_request("/api/knapsack/python")).await
        .expect("The router should handle the request");

    let status = response.status();
    let body = response_body_as_text(response).await;

    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);

    assert_eq!(body, "Another calculation is already running. Please try again shortly.");

    drop(permit);
}

#[tokio::test]
async fn execution_is_allowed_after_permit_is_released() {
    let state = create_test_state(MockOutcome::Success);

    {
        let permit = state.semaphore
            .try_acquire()
            .expect("The test should acquire the only permit");

        let busy_app = create_test_app(Arc::clone(&state));

        let busy_response = busy_app
            .oneshot(post_request("/api/knapsack/rust")).await
            .expect("The router should handle the request");

        assert_eq!(busy_response.status(), StatusCode::TOO_MANY_REQUESTS);

        drop(permit);
    }

    let available_app = create_test_app(Arc::clone(&state));

    let response = available_app
        .oneshot(post_request("/api/knapsack/rust")).await
        .expect("The router should handle the request");

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn concurrent_request_is_rejected() {
    let started = Arc::new(Notify::new());
    let release = Arc::new(Notify::new());

    let state = Arc::new(
        ExecutionState::new(
            Arc::new(BlockingKnapsackExecutor {
                started: Arc::clone(&started),
                release: Arc::clone(&release),
            })
        )
    );

    let app = create_test_app(state);

    let first_app = app.clone();

    let first_request = tokio::spawn(async move {
        first_app
            .oneshot(post_request("/api/knapsack/python")).await
            .expect("The first request should complete")
    });

    tokio::time
        ::timeout(Duration::from_secs(1), started.notified()).await
        .expect("The first request should reach the executor");

    let second_response = app
        .oneshot(post_request("/api/knapsack/rust")).await
        .expect("The second request should complete");

    let second_status = second_response.status();

    let second_body = response_body_as_text(second_response).await;

    assert_eq!(second_status, StatusCode::TOO_MANY_REQUESTS);

    assert_eq!(second_body, "Another calculation is already running. Please try again shortly.");

    release.notify_one();

    let first_response = first_request.await.expect("The first request task should not panic");

    assert_eq!(first_response.status(), StatusCode::OK);
}

#[tokio::test]
async fn permit_is_released_after_executor_error() {
    let state = create_test_state(MockOutcome::LaunchFailure);

    let first_app = create_test_app(Arc::clone(&state));

    let first_response = first_app
        .oneshot(post_request("/api/knapsack/rust")).await
        .expect("The first request should complete");

    assert_eq!(first_response.status(), StatusCode::INTERNAL_SERVER_ERROR);

    assert_eq!(
        state.semaphore.available_permits(),
        1,
        "The permit should be released after an executor error"
    );

    let second_app = create_test_app(Arc::clone(&state));

    let second_response = second_app
        .oneshot(post_request("/api/knapsack/rust")).await
        .expect("The second request should complete");

    assert_eq!(second_response.status(), StatusCode::INTERNAL_SERVER_ERROR);

    assert_eq!(state.semaphore.available_permits(), 1);
}
