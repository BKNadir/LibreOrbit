//! `panel.py`'s `/api/ports`: the ports the panel's servers use when another process holds them (`processes.py`'s
//! `foreign_ports`). The owner comes from `/proc/net/tcp` (inode) and `/proc/<pid>/fd`; `ps` gives the name and the
//! command line.

use serde_json::{Value, json};
use std::collections::HashMap;

/// `processes.PORT_NAMES`, in its order.
const PORT_NAMES: [(u16, &str); 5] = [
    (8090, "Web login"),
    (80, "Web API"),
    (8081, "Game"),
    (7771, "Chat"),
    (8099, "Control channel"),
];

/// Listening sockets -> inode, from `/proc/net/tcp` and `tcp6`.
fn inodes() -> HashMap<u16, u64> {
    let mut out = HashMap::new();
    for f in ["/proc/net/tcp", "/proc/net/tcp6"] {
        let Ok(text) = std::fs::read_to_string(f) else {
            continue;
        };
        for line in text.lines().skip(1) {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() < 10 || cols[3] != "0A" {
                continue;
            }
            let Some(port_hex) = cols[1].rsplit(':').next() else {
                continue;
            };
            let Ok(port) = u16::from_str_radix(port_hex, 16) else {
                continue;
            };
            if let Ok(inode) = cols[9].parse::<u64>() {
                out.insert(port, inode);
            }
        }
    }
    out
}

/// The pid holding a socket inode, from `/proc/<pid>/fd`.
fn owner(inode: u64) -> Option<u32> {
    let target = format!("socket:[{inode}]");
    let rd = std::fs::read_dir("/proc").ok()?;
    for e in rd.filter_map(Result::ok) {
        let Some(pid) = e.file_name().to_str().and_then(|s| s.parse::<u32>().ok()) else {
            continue;
        };
        let Ok(fds) = std::fs::read_dir(e.path().join("fd")) else {
            continue;
        };
        for fd in fds.filter_map(Result::ok) {
            if std::fs::read_link(fd.path())
                .ok()
                .and_then(|p| p.to_str().map(str::to_string))
                .as_deref()
                == Some(target.as_str())
            {
                return Some(pid);
            }
        }
    }
    None
}

/// `process_info`: `(name, command)`.
pub(crate) fn process_info(pid: u32) -> (String, String) {
    let ps = |k: &str| {
        std::process::Command::new("ps")
            .args(["-p", &pid.to_string(), "-o", k])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_default()
    };
    let name = ps("comm=");
    let name = name.rsplit('/').next().unwrap_or("").to_string();
    (if name.is_empty() { "?".into() } else { name }, ps("args="))
}

fn ours(name: &str, command: &str) -> bool {
    let c = command.to_lowercase();
    name.to_lowercase().contains("python")
        && (c.contains("/web.py")
            || c.contains("/game.py")
            || c.contains("\\server\\web.py")
            || c.contains("\\server\\game.py"))
}

/// `/api/ports/close`: closes the panel's own old server (or the game client), after letting it save when it has a
/// stop file; other processes are refused.
pub fn close(body: &Value) -> Result<Value, String> {
    let pid = match body.get("pid") {
        Some(Value::Number(n)) => n.as_u64().unwrap_or(0) as u32,
        Some(Value::String(s)) => s.parse().unwrap_or(0),
        _ => 0,
    };
    let (name, command) = process_info(pid);
    let is_ours = ours(&name, &command) || name.to_lowercase() == "darkorbit.exe";
    if !is_ours {
        return Err(format!(
            "This process ({name}) is not the panel's server; the panel won't close it. Close it yourself if needed."
        ));
    }
    // `--stop-file=…`: let the previous panel's game server save and exit on its own.
    let stop = command
        .split_whitespace()
        .find_map(|w| w.trim_matches('"').strip_prefix("--stop-file="))
        .map(str::to_string);
    if let Some(f) = &stop {
        let _ = std::fs::File::create(f);
        let end = std::time::Instant::now() + std::time::Duration::from_secs(6);
        while std::time::Instant::now() < end && crate::status_api::listening(8099) {
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
    }
    if stop.is_none() || crate::status_api::listening(8099) {
        let _ = std::process::Command::new("kill")
            .args(["-9", &pid.to_string()])
            .status();
    }
    std::thread::sleep(std::time::Duration::from_millis(500));
    Ok(ports())
}

/// `/api/ports`.
pub fn ports() -> Value {
    let inodes = inodes();
    let mut out = Vec::new();
    for (port, name) in PORT_NAMES {
        if !crate::status_api::listening(port) {
            continue;
        }
        let pid = inodes.get(&port).copied().and_then(owner);
        let (process, command) = pid.map_or(("?".to_string(), String::new()), process_info);
        let command: String = command.chars().take(300).collect();
        out.push(json!({"port": port, "name": name, "pid": pid,
                        "process": process, "command": command,
                        "ours": ours(&process, &command)}));
    }
    Value::Array(out)
}
