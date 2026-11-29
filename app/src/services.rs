use crate::env_manager::MODULE_BIN_SPECS;
use crate::state::{AppState, RunningProcess, SiteHost};
use chrono::Local;
use std::collections::VecDeque;
use std::fs;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::thread;

fn find_running_pid(process_names: &[&str]) -> Option<u32> {
    for name in process_names {
        if let Ok(out) = Command::new("pgrep").args(["-x", name]).output() {
            if out.status.success() {
                if let Some(first) = String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .next()
                    .and_then(|s| s.trim().parse::<u32>().ok())
                {
                    return Some(first);
                }
            }
        }
    }
    None
}

pub fn start_managed_service(
    state: Arc<AppState>,
    module: String,
    custom_command: Option<String>,
) -> Result<String, String> {
    // Stop existing managed process for this module if any
    let _ = stop_managed_service(&state, &module);

    let cmd_str = custom_command
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| default_service_command(&module));

    let mut child = Command::new("sh")
        .args(["-c", &cmd_str])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to start {module}: {e}"))?;

    let pid = child.id();
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    {
        let mut procs = state.managed_processes.lock().map_err(|e| e.to_string())?;
        procs.insert(
            module.clone(),
            RunningProcess {
                pid,
                command: cmd_str.clone(),
                started_at: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
                log_lines: VecDeque::from([format!("[started pid={pid}] {cmd_str}")]),
            },
        );
    }

    state.push_log("INFO", &module, format!("Started process (PID {pid}): {cmd_str}"));

    let state_out = Arc::clone(&state);
    let mod_out = module.clone();
    if let Some(out) = stdout {
        thread::spawn(move || {
            let reader = BufReader::new(out);
            for line in reader.lines().map_while(Result::ok) {
                append_process_log(&state_out, &mod_out, line);
            }
        });
    }

    let state_err = Arc::clone(&state);
    let mod_err = module.clone();
    if let Some(err) = stderr {
        thread::spawn(move || {
            let reader = BufReader::new(err);
            for line in reader.lines().map_while(Result::ok) {
                append_process_log(&state_err, &mod_err, format!("[stderr] {line}"));
            }
        });
    }

    /// Startup crash detection window (`2000 ms`), matching `time.NewTimer(2000000000)`
    /// in `main.launchLinuxServiceWithBinary` (`0x5716c0`).
    const SERVICE_STARTUP_WAIT_MS: u64 = 2000;

    let started_instant = std::time::Instant::now();
    let state_wait = Arc::clone(&state);
    let mod_wait = module.clone();
    thread::spawn(move || {
        let status = child.wait();
        if let Ok(mut procs) = state_wait.managed_processes.lock() {
            if let Some(p) = procs.get(&mod_wait) {
                if p.pid == pid {
                    procs.remove(&mod_wait);
                }
            }
        }
        if let Ok(st) = status {
            let elapsed_ms = started_instant.elapsed().as_millis() as u64;
            if !st.success() && elapsed_ms <= SERVICE_STARTUP_WAIT_MS {
                state_wait.push_log(
                    "ERROR",
                    &mod_wait,
                    format!("Process PID {pid} exited during startup window ({elapsed_ms}ms <= {SERVICE_STARTUP_WAIT_MS}ms): {st}"),
                );
            } else {
                state_wait.push_log("INFO", &mod_wait, format!("Process PID {pid} exited ({st})"));
            }
        }
    });

    Ok(format!("Started {module} (PID {pid})"))
}

fn append_process_log(state: &AppState, module: &str, line: String) {
    if let Ok(mut procs) = state.managed_processes.lock() {
        if let Some(proc_info) = procs.get_mut(module) {
            if proc_info.log_lines.len() >= 200 {
                proc_info.log_lines.pop_front();
            }
            proc_info.log_lines.push_back(line);
        }
    }
}

pub fn stop_managed_service(state: &AppState, module: &str) -> Result<String, String> {
    let removed = {
        let mut procs = state.managed_processes.lock().map_err(|e| e.to_string())?;
        procs.remove(module)
    };
    if let Some(proc_info) = removed {
        let _ = Command::new("kill")
            .args(["-TERM", &proc_info.pid.to_string()])
            .output();
        state.push_log("INFO", module, format!("Stopped process PID {}", proc_info.pid));
        return Ok(format!("Stopped {module} (PID {})", proc_info.pid));
    }

    // Check if an unmanaged system process matches
    if let Some(spec) = MODULE_BIN_SPECS.iter().find(|s| s.module == module) {
        if let Some(pid) = find_running_pid(spec.process_names) {
            let out = Command::new("kill")
                .args(["-TERM", &pid.to_string()])
                .output()
                .map_err(|e| e.to_string())?;
            if out.status.success() {
                state.push_log("INFO", module, format!("Sent SIGTERM to PID {pid}"));
                return Ok(format!("Stopped {module} (PID {pid})"));
            }
            return Err(format!(
                "Process {module} (PID {pid}) requires elevated privileges to stop: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
    }

    Ok(format!("{module} is not running"))
}

pub fn default_service_command(module: &str) -> String {
    match module {
        "redis" => "redis-server --port 6379".to_string(),
        "memcached" => "memcached -p 11211".to_string(),
        "php" => "php -S 127.0.0.1:8090".to_string(),
        "python" => "python3 -m http.server 8091".to_string(),
        "ollama" => "ollama serve".to_string(),
        "mailpit" => "mailpit".to_string(),
        "caddy" => "caddy file-server --listen :8088".to_string(),
        "nginx" => "nginx -g 'daemon off;'".to_string(),
        other => format!("{other}"),
    }
}

pub fn read_service_logs(state: &AppState, module: &str) -> Vec<String> {
    if let Ok(procs) = state.managed_processes.lock() {
        if let Some(p) = procs.get(module) {
            let mut out = vec![format!(
                "[process pid={} started={} cmd={}]",
                p.pid, p.started_at, p.command
            )];
            out.extend(p.log_lines.iter().cloned());
            return out;
        }
    }
    vec![]
}

pub fn generate_vhost_preview(host: &SiteHost, server_type: &str) -> String {
    let aliases = if host.alias.trim().is_empty() {
        host.name.clone()
    } else {
        format!("{} {}", host.name, host.alias)
    };
    match server_type {
        "apache" => format!(
            "<VirtualHost *:{}>\n    ServerName {}\n    ServerAlias {}\n    DocumentRoot \"{}\"\n    <Directory \"{}\">\n        Options FollowSymLinks\n        AllowOverride All\n        Require all granted\n    </Directory>\n</VirtualHost>\n",
            host.port, host.name, aliases, host.root, host.root
        ),
        "caddy" => format!(
            "{}:{} {{\n    root * {}\n    file_server\n    encode gzip\n}}\n",
            host.name, host.port, host.root
        ),
        _ => {
            let ssl_block = if host.ssl {
                format!("    listen {} ssl;\n    # ssl_certificate /path/to/{}.crt;\n    # ssl_certificate_key /path/to/{}.key;\n", host.ssl_port, host.name, host.name)
            } else {
                String::new()
            };
            format!(
                "server {{\n    listen {};\n{}    server_name {};\n    index index.php index.html index.htm;\n    root \"{}\";\n\n    location ~ ^/(\\.user\\.ini|\\.htaccess|\\.git|\\.svn|\\.project|LICENSE|README\\.md) {{\n        return 404;\n    }}\n\n    location / {{\n        try_files $uri $uri/ /index.php?$query_string;\n    }}\n}}\n",
                host.port, ssl_block, aliases, host.root
            )
        }
    }
}

pub fn read_system_hosts_file() -> String {
    use std::io::Read;
    const HOSTS_MAX_BYTES: usize = 1_048_576; // 0x100000 (readHostsFile 0x100001 limit)
    let Ok(file) = fs::File::open("/etc/hosts") else {
        return "# Unable to read /etc/hosts".to_string();
    };
    let mut buf = Vec::new();
    let mut limited = file.take((HOSTS_MAX_BYTES + 1) as u64);
    if limited.read_to_end(&mut buf).is_err() {
        return "# Failed reading /etc/hosts".to_string();
    }
    if buf.len() > HOSTS_MAX_BYTES {
        return "# /etc/hosts exceeds 1 MiB size limit".to_string();
    }
    String::from_utf8_lossy(&buf).to_string()
}

pub fn merge_managed_hosts(content: &str, hosts: &[SiteHost]) -> Result<String, String> {
    const BEGIN: &str = "#X-HOSTS-BEGIN#";
    const END: &str = "#X-HOSTS-END#";

    let mut entries = String::new();
    for h in hosts.iter().filter(|h| h.enabled) {
        let mut names = vec![h.name.trim()];
        for alias in h.alias.split_whitespace() {
            if !alias.is_empty() {
                names.push(alias);
            }
        }
        for domain in names {
            if domain.contains(['\r', '\n', '\0']) {
                return Err("invalid hosts entry separators".to_string());
            }
            entries.push_str(&format!("127.0.0.1     {domain}\n"));
        }
    }

    let block = if entries.is_empty() {
        String::new()
    } else {
        let trimmed = entries.strip_suffix('\n').unwrap_or(&entries);
        format!("{BEGIN}\n{trimmed}\n{END}")
    };

    let first_begin = content.find(BEGIN);
    let first_end = content.find(END);

    if first_begin.is_none() && first_end.is_none() {
        if block.is_empty() {
            return Ok(content.to_string());
        }
        let sep = if content.is_empty() || content.ends_with('\n') {
            ""
        } else {
            "\n"
        };
        return Ok(format!("{content}{sep}{block}\n"));
    }

    let (Some(b_idx), Some(e_idx)) = (first_begin, first_end) else {
        return Err("ambiguous FlyEnv hosts markers; edit hosts manually".to_string());
    };
    if e_idx < b_idx || content[b_idx + BEGIN.len()..e_idx].contains(BEGIN) {
        return Err("ambiguous FlyEnv hosts markers; edit hosts manually".to_string());
    }
    let after_end = &content[e_idx + END.len()..];
    if after_end.contains(BEGIN) || after_end.contains(END) {
        return Err("ambiguous FlyEnv hosts markers; edit hosts manually".to_string());
    }

    let prefix = &content[..b_idx];
    let suffix = after_end.strip_prefix("\r\n").or_else(|| after_end.strip_prefix('\n')).unwrap_or(after_end);
    if block.is_empty() {
        Ok(format!("{prefix}{suffix}"))
    } else {
        Ok(format!("{prefix}{block}\n{suffix}"))
    }
}
