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

    /// Start monitoring CPU usage every 2 minutes but now to test it 40 seconds
    /// This should be spawned as a tokio task
    pub async fn start_monitoring(self) {
        let mut interval = interval(Duration::from_secs(40)); 

        loop {
            interval.tick().await;
            
            let mut sys = self.system.lock().await;
            sys.refresh_processes();
            
            let current_pid = sysinfo::get_current_pid().ok();
            
            if let Some(pid) = current_pid {
                if let Some(process) = sys.process(pid) {
                    let cpu_usage = process.cpu_usage();
                    let memory = process.memory(); // in bytes
                    
                    let log_entry = format!(
                        "[{}] Process: {} | CPU: {:.2}% | Memory: {:.2} MB\n",
                        Local::now().format("%Y-%m-%d %H:%M:%S"),
                        self.process_name,
                        cpu_usage,
                        memory as f64 / 1024.0 / 1024.0
                    );
                    
                    // Write to shared log file
                    if let Err(e) = Self::write_to_log(&self.log_path, &log_entry) {
                        eprintln!("Failed to write to log: {}", e);
                    }
                }
            }
        }
    }

    /// Write log entry to file (creates logs directory if needed)
    fn write_to_log(path: &str, entry: &str) -> std::io::Result<()> {
        // Create logs directory if it doesn't exist
        std::fs::create_dir_all("logs")?;
        
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)?;
        
        file.write_all(entry.as_bytes())?;
        file.flush()?;
        Ok(())
    }
}