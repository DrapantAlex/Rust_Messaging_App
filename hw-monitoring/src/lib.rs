use chrono::Local;
use sysinfo::{ProcessRefreshKind, RefreshKind, System};
use std::fs::OpenOptions;
use std::io::Write;
use std::sync::Arc;
use tokio::sync::Mutex;
use tokio::time::{interval, Duration};
use fs2::FileExt; 

pub struct CpuMonitor {
    process_name: String,
    log_path: String,
    system: Arc<Mutex<System>>,
}

impl CpuMonitor {
    // Create a new CPU monitor for a specific process
    // process_name: "server", "client"...
    pub fn new(process_name: &str) -> Self {
        let full_name = format!("{}-{}", process_name, std::process::id());
        let log_path = "logs/cpu_usage.log".to_string();
        
        Self {
            process_name: full_name,
            log_path,
            system: Arc::new(Mutex::new(System::new_with_specifics(
                RefreshKind::new().with_processes(ProcessRefreshKind::new().with_cpu())
            ))),
        }
    } 

    // Start monitoring CPU usage every 2 minutes (FOR TESTING EVERY 30 SECONDS) #TODO
    // spawned as a tokio task in the various main(s)
    pub async fn start_monitoring(self) {
        let mut interval = interval(Duration::from_secs(30)); 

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
                        Local::now().format("%d-%m-%Y  %H:%M:%S"),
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

    //to avoid race conditions we use fs2 to lock the file during write operations
    fn write_to_log(path: &str, entry: &str) -> std::io::Result<()> {
        // extract directory from path and create it
        if let Some(parent) = std::path::Path::new(path).parent() {
            std::fs::create_dir_all(parent)?;
        }
        
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .read(true) //should allow shared reding
            .open(path)?;
        
        file.lock_exclusive()?;

        file.write_all(entry.as_bytes())?;
        file.flush()?;

        // file.unlock()?; !!!! unnecessary, it's counter-intuitive tho
        // Lock is automatically released when `file` goes out of scope,
        // best practice for rust fs2

        Ok(())
    }
}