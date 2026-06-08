use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

#[allow(dead_code)]
pub struct VramState {
    pub ngl: AtomicUsize,
    pub context: AtomicUsize,
    pub batch: AtomicUsize,
}

#[allow(dead_code)]
impl VramState {
    pub fn new() -> Self {
        Self {
            ngl: AtomicUsize::new(999),
            context: AtomicUsize::new(4096),
            batch: AtomicUsize::new(512),
        }
    }

    pub fn tune(&self) {
        let output = Command::new("nvidia-smi")
            .arg("--query-gpu=utilization.gpu")
            .arg("--format=csv,noheader")
            .output();

        if let Ok(out) = output {
            let s = String::from_utf8_lossy(&out.stdout);
            let load: usize = s.trim().replace("%", "").parse().unwrap_or(50);

            if load > 80 {
                self.ngl.store(20, Ordering::Relaxed);
                self.batch.store(128, Ordering::Relaxed);
            } else {
                self.ngl.store(999, Ordering::Relaxed);
                self.batch.store(512, Ordering::Relaxed);
            }
        }
    }
}
