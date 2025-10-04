use chrono::Local;
use sysinfo::{ProcessRefreshKind, RefreshKind, System};
use std::fs::OpenOptions;
use std::io::Write;
use std::sync::Arc;
use tokio::sync::Mutex;
use tokio::time::{interval, Duration};

pub struct CpuMonitor {
    process_name: String,
    log_path: String,
    system: Arc<Mutex<System>>,
}

impl CpuMonitor {
    /// Create a new CPU monitor for a specific process
    /// process_name: "server", "client", "gui", etc.
    pub fn new(process_name: &str) -> Self {
        let log_path = "logs/cpu_usage.log".to_string();
        
        Self {
            process_name: process_name.to_string(),
            log_path,
            system: Arc::new(Mutex::new(System::new_with_specifics(
                RefreshKind::new().with_processes(ProcessRefreshKind::new().with_cpu())
            ))),
        }
    } 
}