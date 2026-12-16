use crate::models::{SelfMetricsSnapshot, TelemetrySnapshot};
use chrono::Utc;
use std::collections::HashSet;
use std::time::Instant;
use sysinfo::{Networks, Pid, ProcessesToUpdate, System};

pub(crate) fn normalize_process_cpu(raw_sum: f32, logical_cores: usize) -> f32 {
    if !raw_sum.is_finite() || raw_sum <= 0.0 {
        return 0.0;
    }
    (raw_sum / logical_cores.max(1) as f32).clamp(0.0, 100.0)
}

#[cfg(target_os = "windows")]
fn process_private_ram_bytes(pid: u32) -> Option<u64> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ,
    };

    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ, false, pid)
            .or_else(|_| OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid))
            .ok()?;

        let mut pmc = PROCESS_MEMORY_COUNTERS_EX::default();
        let size = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        pmc.cb = size;

        let ok = GetProcessMemoryInfo(
            handle,
            (&mut pmc as *mut PROCESS_MEMORY_COUNTERS_EX).cast::<PROCESS_MEMORY_COUNTERS>(),
            size,
        )
        .is_ok();
        let _ = CloseHandle(handle);

        if !ok {
            return None;
        }

        let private_bytes = pmc.PrivateUsage as u64;
        let working_set = pmc.WorkingSetSize as u64;
        let effective = if private_bytes > 0 && working_set > 0 {
            private_bytes.min(working_set)
        } else {
            private_bytes.max(working_set)
        };
        (effective > 0).then_some(effective)
    }
}

fn measure_process_ram_bytes(pid: u32, proc: &sysinfo::Process) -> u64 {
    #[cfg(target_os = "windows")]
    {
        process_private_ram_bytes(pid).unwrap_or_else(|| proc.memory())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = pid;
        proc.memory()
    }
}

pub struct TelemetryService {
    sys: System,
    networks: Networks,
    started_at: Instant,
    last_net_sample: Instant,
}

impl TelemetryService {
    pub fn new() -> Self {
        let mut sys = System::new_all();
        sys.refresh_all();
        let networks = Networks::new_with_refreshed_list();
        let now = Instant::now();
        Self {
            sys,
            networks,
            started_at: now,
            last_net_sample: now,
        }
    }

    pub fn sample(
        &mut self,
        webhook_port: u16,
    ) -> (TelemetrySnapshot, SelfMetricsSnapshot) {
        let tick_start = Instant::now();
        self.sys.refresh_cpu_all();
        self.sys.refresh_memory();
        self.sys.refresh_processes(ProcessesToUpdate::All, true);
        self.networks.refresh(true);

        let dt_sec = self.last_net_sample.elapsed().as_secs_f64().max(0.25);
        self.last_net_sample = Instant::now();

        let mut rx_total: u64 = 0;
        let mut tx_total: u64 = 0;
        for (_name, data) in &self.networks {
            rx_total = rx_total.saturating_add(data.received());
            tx_total = tx_total.saturating_add(data.transmitted());
        }

        let core_loads: Vec<f32> = self.sys.cpus().iter().map(|c| c.cpu_usage()).collect();
        let logical_cores = core_loads.len().max(1);
        let cpu_percent = self.sys.global_cpu_usage();

        let mem_total = self.sys.total_memory() as f64;
        let mem_used = self.sys.used_memory() as f64;
        let mem_percent = if mem_total > 0.0 {
            ((mem_used / mem_total) * 100.0) as f32
        } else {
            0.0
        };

        let my_pid_u32 = std::process::id();
        let my_pid = Pid::from_u32(my_pid_u32);

        // Measure Rust core process + all descendant WebView2 processes
        let mut rust_core_ram_bytes: u64 = 0;
        let mut rust_cpu_raw: f32 = 0.0;
        if let Some(proc) = self.sys.process(my_pid) {
            rust_core_ram_bytes = measure_process_ram_bytes(my_pid_u32, proc);
            rust_cpu_raw = proc.cpu_usage();
        }

        let mut tree_pids: HashSet<Pid> = HashSet::new();
        tree_pids.insert(my_pid);
        let mut expanded = true;
        while expanded {
            expanded = false;
            for (pid, proc) in self.sys.processes() {
                if !tree_pids.contains(pid) {
                    if let Some(ppid) = proc.parent() {
                        if tree_pids.contains(&ppid) {
                            tree_pids.insert(*pid);
                            expanded = true;
                        }
                    }
                }
            }
        }

        let mut webview_ram_bytes: u64 = 0;
        for pid in &tree_pids {
            if *pid == my_pid {
                continue;
            }
            if let Some(proc) = self.sys.process(*pid) {
                webview_ram_bytes =
                    webview_ram_bytes.saturating_add(measure_process_ram_bytes(pid.as_u32(), proc));
                rust_cpu_raw += proc.cpu_usage();
            }
        }

        let rust_cpu_percent = normalize_process_cpu(rust_cpu_raw, logical_cores);

        // Also detect if Electron Axiom Island v1.3.0 is running side-by-side for live comparison
        let mut electron_ram_bytes: u64 = 0;
        let mut electron_count: usize = 0;
        for (pid, proc) in self.sys.processes() {
            let name = proc.name().to_string_lossy().to_lowercase();
            let cmd = proc
                .cmd()
                .iter()
                .map(|s| s.to_string_lossy().to_lowercase())
                .collect::<Vec<_>>()
                .join(" ");
            let is_axiom_electron = (name.contains("axiom island") && !name.contains("rust"))
                || (name == "electron.exe" && cmd.contains("axiom-island") && !cmd.contains("axiom-island-rust"));
            if is_axiom_electron {
                electron_ram_bytes =
                    electron_ram_bytes.saturating_add(measure_process_ram_bytes(pid.as_u32(), proc));
                electron_count += 1;
            }
        }

        let rust_core_ram_mb = (rust_core_ram_bytes as f64 / (1024.0 * 1024.0) * 10.0).round() / 10.0;
        let webview_ram_mb = (webview_ram_bytes as f64 / (1024.0 * 1024.0) * 10.0).round() / 10.0;
        let total_ram_mb = ((rust_core_ram_bytes + webview_ram_bytes) as f64 / (1024.0 * 1024.0) * 10.0).round() / 10.0;
        let electron_ram_mb = (electron_ram_bytes as f64 / (1024.0 * 1024.0) * 10.0).round() / 10.0;

        let now_ms = Utc::now().timestamp_millis();
        let backend_tick_ms = (tick_start.elapsed().as_secs_f64() * 1000.0 * 100.0).round() / 100.0;

        let telemetry = TelemetrySnapshot {
            platform: std::env::consts::OS.to_string(),
            arch: std::env::consts::ARCH.to_string(),
            hostname: System::host_name().unwrap_or_else(|| "Desktop".into()),
            cpu_percent: (cpu_percent * 10.0).round() / 10.0,
            core_loads: core_loads.into_iter().map(|v| (v * 10.0).round() / 10.0).collect(),
            memory_used_gb: (mem_used / (1024.0 * 1024.0 * 1024.0) * 100.0).round() / 100.0,
            memory_total_gb: (mem_total / (1024.0 * 1024.0 * 1024.0) * 100.0).round() / 100.0,
            memory_percent: (mem_percent * 10.0).round() / 10.0,
            uptime_seconds: System::uptime(),
            net_rx_bytes_per_sec: (rx_total as f64 / dt_sec) as u64,
            net_tx_bytes_per_sec: (tx_total as f64 / dt_sec) as u64,
            timestamp: now_ms,
        };

        let self_metrics = SelfMetricsSnapshot {
            rust_pid: my_pid_u32,
            rust_core_ram_mb,
            webview_ram_mb,
            total_ram_mb,
            rust_cpu_percent: (rust_cpu_percent * 10.0).round() / 10.0,
            electron_detected: electron_count > 0,
            electron_ram_mb,
            electron_process_count: electron_count,
            webhook_port,
            backend_tick_ms,
            hit_test_interval_ms: 45,
            uptime_sec: self.started_at.elapsed().as_secs(),
            timestamp: now_ms,
        };

        (telemetry, self_metrics)
    }

    pub fn system(&self) -> &System {
        &self.sys
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_multi_core_cpu_usage() {
        let v = normalize_process_cpu(84.8, 16);
        assert!((v - 5.3).abs() < 0.001, "expected 5.3, got {v}");
    }

    #[test]
    fn handles_zero_cores_and_bounds() {
        assert!((normalize_process_cpu(42.5, 0) - 42.5).abs() < 0.001);
        assert!((normalize_process_cpu(2400.0, 16) - 100.0).abs() < 0.001);
        assert_eq!(normalize_process_cpu(-12.0, 16), 0.0);
        assert_eq!(normalize_process_cpu(f32::NAN, 16), 0.0);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn measures_current_process_private_ram_on_windows() {
        let bytes = process_private_ram_bytes(std::process::id());
        assert!(bytes.is_some_and(|b| b > 0), "expected positive private RAM bytes, got {bytes:?}");
    }
}
