use std::io;
use std::sync::Arc;

use async_trait::async_trait;
use serde::Serialize;
use tokio::sync::Semaphore;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KnapsackResult {
    pub executable: String,
    pub success: bool,
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub duration_ms: u128,
}

pub struct ExecutionOutput {
    pub success: bool,
    pub exit_code: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

#[derive(Debug)]
pub enum ExecutionFailure {
    ExecutableNotFound(String),
    LaunchFailed(io::Error),
    Timeout,
}

#[async_trait]
pub trait KnapsackExecutor: Send + Sync {
    async fn execute(&self, name: &str) -> Result<ExecutionOutput, ExecutionFailure>;
}

pub struct ExecutionState {
    pub semaphore: Semaphore,
    pub executor: Arc<dyn KnapsackExecutor>,
}

impl ExecutionState {
    pub fn new(executor: Arc<dyn KnapsackExecutor>) -> Self {
        Self {
            semaphore: Semaphore::new(1),
            executor,
        }
    }
}
