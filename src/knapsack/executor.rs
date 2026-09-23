#![cfg_attr(coverage_nightly, coverage(off))] // Real executables required to test this file, thus it is excluded from unit test coverage.

use std::path::{ Path, PathBuf };
use std::time::Duration;

use async_trait::async_trait;
use tokio::process::Command;
use tokio::time::timeout;

use super::model::{ ExecutionFailure, ExecutionOutput, KnapsackExecutor };

const EXECUTION_TIMEOUT: Duration = Duration::from_secs(60);

pub struct ProcessKnapsackExecutor {
    assets_directory: PathBuf,
}

impl ProcessKnapsackExecutor {
    pub fn new() -> Self {
        Self {
            assets_directory: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src").join("assets"),
        }
    }

    fn resolve_executable(&self, name: &str) -> Option<PathBuf> {
        let filename = match name {
            "python" => { executable_filename("python-knapsack") }
            "rust" => { executable_filename("rust-knapsack") }
            "hybrid" => { executable_filename("hybrid-knapsack") }
            _ => {
                return None;
            }
        };

        Some(self.assets_directory.join(filename))
    }
}

#[async_trait]
impl KnapsackExecutor for ProcessKnapsackExecutor {
    async fn execute(&self, name: &str) -> Result<ExecutionOutput, ExecutionFailure> {
        let executable_path = self
            .resolve_executable(name)
            .ok_or_else(|| { ExecutionFailure::ExecutableNotFound(name.to_owned()) })?;

        if !executable_path.is_file() {
            return Err(ExecutionFailure::ExecutableNotFound(executable_path.display().to_string()));
        }

        let mut command = Command::new(&executable_path);

        command
            .current_dir(executable_path.parent().unwrap_or_else(|| Path::new(".")))
            .kill_on_drop(true);

        let output = timeout(EXECUTION_TIMEOUT, command.output()).await
            .map_err(|_| ExecutionFailure::Timeout)?
            .map_err(ExecutionFailure::LaunchFailed)?;

        Ok(ExecutionOutput {
            success: output.status.success(),
            exit_code: output.status.code(),
            stdout: output.stdout,
            stderr: output.stderr,
        })
    }
}

fn executable_filename(base_name: &str) -> String {
    if cfg!(target_os = "windows") { format!("{base_name}.exe") } else { base_name.to_owned() }
}
