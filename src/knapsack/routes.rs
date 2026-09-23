use std::sync::Arc;
use std::time::{ Duration, Instant };

use axum::{
    extract::{ Path as AxumPath, State },
    http::StatusCode,
    response::{ IntoResponse, Response },
    routing::post,
    Json,
    Router,
};

use super::model::{ ExecutionFailure, ExecutionState, KnapsackResult };

pub fn router() -> Router<Arc<ExecutionState>> {
    Router::new().route("/knapsack/{name}", post(run_executable))
}

async fn run_executable(
    State(state): State<Arc<ExecutionState>>,
    AxumPath(name): AxumPath<String>
) -> Result<Json<KnapsackResult>, ExecutionError> {
    if !matches!(name.as_str(), "python" | "rust" | "hybrid") {
        return Err(ExecutionError::UnknownExecutable(name));
    }

    let _permit = state.semaphore.try_acquire().map_err(|_| ExecutionError::ServerBusy)?;

    let started_at = Instant::now();

    let output = state.executor.execute(&name).await.map_err(ExecutionError::from)?;

    Ok(
        Json(KnapsackResult {
            executable: name,
            success: output.success,
            exit_code: output.exit_code,
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            duration_ms: started_at.elapsed().as_millis(),
        })
    )
}

enum ExecutionError {
    ServerBusy,
    UnknownExecutable(String),
    ExecutableNotFound(String),
    LaunchFailed(std::io::Error),
    Timeout(Duration),
}

impl From<ExecutionFailure> for ExecutionError {
    fn from(error: ExecutionFailure) -> Self {
        match error {
            ExecutionFailure::ExecutableNotFound(path) => { Self::ExecutableNotFound(path) }
            ExecutionFailure::LaunchFailed(error) => { Self::LaunchFailed(error) }
            ExecutionFailure::Timeout => { Self::Timeout(Duration::from_secs(60)) }
        }
    }
}

impl IntoResponse for ExecutionError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            Self::ServerBusy =>
                (
                    StatusCode::TOO_MANY_REQUESTS,
                    "Another calculation is already running. Please try again shortly.".to_owned(),
                ),
            Self::UnknownExecutable(name) =>
                (StatusCode::NOT_FOUND, format!("Unknown executable: {name}")),
            Self::ExecutableNotFound(path) =>
                (StatusCode::INTERNAL_SERVER_ERROR, format!("Executable not found: {path}")),
            Self::LaunchFailed(error) =>
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("Failed to launch executable: {error}"),
                ),
            Self::Timeout(duration) =>
                (
                    StatusCode::GATEWAY_TIMEOUT,
                    format!("Executable exceeded the {} second timeout", duration.as_secs()),
                ),
        };

        (status, message).into_response()
    }
}
