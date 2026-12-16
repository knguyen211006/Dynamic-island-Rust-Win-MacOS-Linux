use crate::models::{DockerContainerInfo, ListeningPortInfo};
use std::collections::{HashMap, HashSet};
use std::process::Command;

fn cmd_hidden(bin: &str) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(bin);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    c
}

pub fn list_listening_ports() -> Vec<ListeningPortInfo> {
    #[cfg(target_os = "windows")]
    {
        let mut pid_names: HashMap<u32, String> = HashMap::new();
        if let Ok(out) = cmd_hidden("tasklist").args(["/FO", "CSV", "/NH"]).output() {
            let txt = String::from_utf8_lossy(&out.stdout);
            for line in txt.lines() {
                let cols: Vec<&str> = line.split("\",\"").collect();
                if cols.len() >= 2 {
                    let name = cols[0].trim_matches('"').to_string();
                    if let Ok(pid) = cols[1].trim_matches('"').parse::<u32>() {
                        pid_names.insert(pid, name);
                    }
                }
            }
        }
        let Ok(out) = cmd_hidden("netstat").args(["-ano", "-p", "TCP"]).output() else {
            return Vec::new();
        };
        parse_windows_netstat(&String::from_utf8_lossy(&out.stdout), &pid_names)
    }

    #[cfg(target_os = "macos")]
    {
        let Ok(out) = cmd_hidden("lsof")
            .args(["-iTCP", "-sTCP:LISTEN", "-n", "-P"])
            .output()
        else {
            return Vec::new();
        };
        let mut seen = HashSet::new();
        let mut list = Vec::new();
        for line in String::from_utf8_lossy(&out.stdout).lines().skip(1) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() < 9 {
                continue;
            }
            let pname = parts[0].to_string();
            let Ok(pid) = parts[1].parse::<u32>() else { continue };
            let addr = parts[8];
            let Some(port) = addr.rsplit(':').next().and_then(|p| p.parse::<u16>().ok()) else {
                continue;
            };
            if seen.insert((port, pid)) {
                list.push(ListeningPortInfo {
                    port,
                    pid,
                    process_name: pname,
                    address: addr.to_string(),
                });
            }
        }
        list.sort_by_key(|x| x.port);
        list
    }

    #[cfg(target_os = "linux")]
    {
        let Ok(out) = cmd_hidden("ss").args(["-ltnp"]).output() else {
            return Vec::new();
        };
        let mut list = Vec::new();
        for line in String::from_utf8_lossy(&out.stdout).lines().skip(1) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() < 5 {
                continue;
            }
            let addr = parts[3];
            let Some(port) = addr.rsplit(':').next().and_then(|p| p.parse::<u16>().ok()) else {
                continue;
            };
            let rest = parts[5..].join(" ");
            let pid = rest
                .split("pid=")
                .nth(1)
                .and_then(|s| s.split(|c: char| !c.is_ascii_digit()).next())
                .and_then(|n| n.parse::<u32>().ok())
                .unwrap_or(0);
            list.push(ListeningPortInfo {
                port,
                pid,
                process_name: "process".into(),
                address: addr.to_string(),
            });
        }
        list.sort_by_key(|x| x.port);
        list
    }
}

pub fn parse_windows_netstat(
    raw: &str,
    pid_names: &HashMap<u32, String>,
) -> Vec<ListeningPortInfo> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for line in raw.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 5 || !cols[3].eq_ignore_ascii_case("LISTENING") {
            continue;
        }
        let local = cols[1];
        let Some(port) = local.rsplit(':').next().and_then(|p| p.parse::<u16>().ok()) else {
            continue;
        };
        let Ok(pid) = cols[4].parse::<u32>() else { continue };
        if pid <= 4 || !seen.insert((port, pid)) {
            continue;
        }
        let process_name = pid_names
            .get(&pid)
            .cloned()
            .unwrap_or_else(|| format!("PID {pid}"));
        out.push(ListeningPortInfo {
            port,
            pid,
            process_name,
            address: local.to_string(),
        });
    }
    out.sort_by_key(|x| x.port);
    out.truncate(40);
    out
}

pub fn kill_pid(pid: u32) -> bool {
    if pid <= 4 || pid == std::process::id() {
        return false;
    }
    #[cfg(target_os = "windows")]
    {
        cmd_hidden("taskkill")
            .args(["/PID", &pid.to_string(), "/F"])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
    #[cfg(not(target_os = "windows"))]
    {
        cmd_hidden("kill")
            .args(["-TERM", &pid.to_string()])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
}

pub fn list_docker_containers() -> Vec<DockerContainerInfo> {
    let Ok(out) = cmd_hidden("docker")
        .args(["ps", "-a", "--format", "{{.ID}}|||{{.Names}}|||{{.Image}}|||{{.Status}}|||{{.State}}"])
        .output()
    else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    parse_docker_lines(&String::from_utf8_lossy(&out.stdout))
}

pub fn parse_docker_lines(raw: &str) -> Vec<DockerContainerInfo> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let parts: Vec<&str> = line.split("|||").collect();
        if parts.len() < 5 {
            continue;
        }
        out.push(DockerContainerInfo {
            id: parts[0].trim().to_string(),
            name: parts[1].trim().to_string(),
            image: parts[2].trim().to_string(),
            status: parts[3].trim().to_string(),
            running: parts[4].trim().eq_ignore_ascii_case("running"),
        });
    }
    out
}

pub fn docker_action(id: &str, action: &str) -> bool {
    if !matches!(action, "start" | "stop" | "restart") {
        return false;
    }
    if id.trim().is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return false;
    }
    cmd_hidden("docker")
        .args([action, id])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_netstat_and_docker() {
        let mut names = HashMap::new();
        names.insert(1234, "node.exe".to_string());
        let ns = "  TCP    127.0.0.1:5173         0.0.0.0:0              LISTENING       1234\r\n  TCP    0.0.0.0:445            0.0.0.0:0              LISTENING       4\r\n";
        let ports = parse_windows_netstat(ns, &names);
        assert_eq!(ports.len(), 1);
        assert_eq!(ports[0].port, 5173);
        assert_eq!(ports[0].process_name, "node.exe");

        let dk = "abc123|||postgres-dev|||postgres:16|||Up 2 hours|||running\n";
        let conts = parse_docker_lines(dk);
        assert_eq!(conts.len(), 1);
        assert!(conts[0].running);
    }
}
