use base64::{engine::general_purpose, Engine as _};
use md5::{Digest as _, Md5};
use rand::Rng;
use serde::Serialize;
use sha2::{Sha256, Sha512};
use std::fs;
use std::process::Command;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HashOutput {
    pub md5: String,
    pub sha256: String,
    pub sha512: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListeningPortInfo {
    pub protocol: String,
    pub local_address: String,
    pub port: String,
    pub pid: String,
    pub process: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileInspectorResult {
    pub path: String,
    pub size_bytes: u64,
    pub is_dir: bool,
    pub readonly: bool,
    pub md5: String,
    pub sha256: String,
}

pub fn compute_hashes(input: &str) -> HashOutput {
    let mut md5 = Md5::new();
    md5.update(input.as_bytes());
    let md5_hex = format!("{:x}", md5.finalize());

    let mut sha256 = Sha256::new();
    sha256.update(input.as_bytes());
    let sha256_hex = format!("{:x}", sha256.finalize());

    let mut sha512 = Sha512::new();
    sha512.update(input.as_bytes());
    let sha512_hex = format!("{:x}", sha512.finalize());

    HashOutput {
        md5: md5_hex,
        sha256: sha256_hex,
        sha512: sha512_hex,
    }
}

pub fn base64_encode_str(input: &str) -> String {
    general_purpose::STANDARD.encode(input.as_bytes())
}

pub fn base64_decode_str(input: &str) -> Result<String, String> {
    let bytes = general_purpose::STANDARD
        .decode(input.trim())
        .map_err(|e| format!("Invalid Base64: {e}"))?;
    String::from_utf8(bytes).map_err(|e| format!("Decoded bytes are not UTF-8: {e}"))
}

pub fn generate_uuids(count: usize) -> Vec<String> {
    let clamped = count.clamp(1, 50);
    (0..clamped).map(|_| Uuid::new_v4().to_string()).collect()
}

pub fn generate_token(length: usize, include_symbols: bool) -> String {
    let len = length.clamp(6, 128);
    let base_chars = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    let sym_chars = b"!@#$%^&*-_=+?";
    let mut pool = base_chars.to_vec();
    if include_symbols {
        pool.extend_from_slice(sym_chars);
    }
    let mut rng = rand::thread_rng();
    (0..len)
        .map(|_| {
            let idx = rng.gen_range(0..pool.len());
            pool[idx] as char
        })
        .collect()
}

/// Maximum bytes captured from a fixed helper/tool invocation (`0x100000` = 1 MiB),
/// matching `main.(*boundedToolOutput).Write` (`0x580a40`) in `flyenv-helper`.
const BOUNDED_TOOL_OUTPUT_MAX_BYTES: usize = 1_048_576;

/// Validates an absolute Unix path without control characters, matching
/// `main.canonicalUnixPath` (`0x57dae0`).
pub fn validate_absolute_unix_path(raw: &str) -> Result<String, String> {
    if !raw.starts_with('/') || raw.contains(['\0', '\r', '\n']) {
        return Err("expected absolute Unix path".to_string());
    }
    Ok(raw.to_string())
}

pub fn inspect_file(path: &str) -> Result<FileInspectorResult, String> {
    let valid_path = validate_absolute_unix_path(path.trim())?;
    let meta = fs::metadata(&valid_path).map_err(|e| e.to_string())?;
    let is_dir = meta.is_dir();
    let (md5_hex, sha256_hex) = if !is_dir && meta.len() <= 64 * 1024 * 1024 {
        let bytes = fs::read(&valid_path).map_err(|e| e.to_string())?;
        let mut m = Md5::new();
        m.update(&bytes);
        let mut s = Sha256::new();
        s.update(&bytes);
        (format!("{:x}", m.finalize()), format!("{:x}", s.finalize()))
    } else {
        ("-".to_string(), "-".to_string())
    };

    Ok(FileInspectorResult {
        path: valid_path,
        size_bytes: meta.len(),
        is_dir,
        readonly: meta.permissions().readonly(),
        md5: md5_hex,
        sha256: sha256_hex,
    })
}

pub fn list_listening_ports() -> Vec<ListeningPortInfo> {
    let output = Command::new("ss").args(["-tulnpH"]).output();
    let Ok(out) = output else {
        return vec![];
    };
    let slice = if out.stdout.len() > BOUNDED_TOOL_OUTPUT_MAX_BYTES {
        &out.stdout[..BOUNDED_TOOL_OUTPUT_MAX_BYTES]
    } else {
        &out.stdout[..]
    };
    let stdout = String::from_utf8_lossy(slice);
    let mut rows = Vec::new();
    for line in stdout.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 5 {
            continue;
        }
        let proto = parts[0].to_string();
        let local = parts[4].to_string();
        let port = local
            .rsplit(':')
            .next()
            .unwrap_or("")
            .to_string();
        let proc_col = if parts.len() > 6 { parts[6..].join(" ") } else { String::new() };
        let (pid, process) = parse_ss_users(&proc_col);
        rows.push(ListeningPortInfo {
            protocol: proto,
            local_address: local,
            port,
            pid,
            process,
        });
    }
    rows
}

fn parse_ss_users(raw: &str) -> (String, String) {
    // Format: users:(("nginx",pid=1234,fd=6))
    let proc_name = raw
        .split('"')
        .nth(1)
        .unwrap_or("-")
        .to_string();
    let pid = raw
        .split("pid=")
        .nth(1)
        .and_then(|s| s.split(|c: char| !c.is_ascii_digit()).next())
        .unwrap_or("-")
        .to_string();
    (pid, proc_name)
}

pub fn validate_pid_str(raw: &str) -> Result<u32, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains(['\0', '\r', '\n']) {
        return Err("invalid pid".to_string());
    }
    let pid: u32 = trimmed
        .parse()
        .map_err(|_| format!("invalid pid: {trimmed}"))?;
    if pid <= 1 {
        return Err(format!("invalid pid: {pid} (must be > 1)"));
    }
    Ok(pid)
}

pub fn validate_port_str(raw: &str) -> Result<u16, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains(['\0', '\r', '\n']) {
        return Err("invalid port".to_string());
    }
    let port: u32 = trimmed
        .parse()
        .map_err(|_| format!("invalid port: {trimmed}"))?;
    if !(1..=65535).contains(&port) {
        return Err(format!("invalid port: {trimmed}"));
    }
    Ok(port as u16)
}

pub fn kill_process_pid(pid: u32) -> Result<String, String> {
    let validated = validate_pid_str(&pid.to_string())?;
    let out = Command::new("kill")
        .args(["-TERM", &validated.to_string()])
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(format!("Sent SIGTERM to PID {validated}"))
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

pub fn query_port_pids_lsof(port: &str) -> Result<Vec<ListeningPortInfo>, String> {
    let valid_port = validate_port_str(port)?;
    let out = Command::new("/usr/bin/lsof")
        .args(["-nP", &format!("-i:{valid_port}")])
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        if out.status.code() == Some(1) && out.stdout.is_empty() && out.stderr.is_empty() {
            return Ok(vec![]);
        }
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    if out.stdout.len() > BOUNDED_TOOL_OUTPUT_MAX_BYTES {
        return Err("lsof output exceeded limit".to_string());
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let mut rows = Vec::new();
    for line in stdout.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 3 {
            continue;
        }
        if parts[0].eq_ignore_ascii_case("COMMAND") && parts[1].eq_ignore_ascii_case("PID") {
            continue;
        }
        if validate_pid_str(parts[1]).is_err() {
            continue;
        }
        rows.push(ListeningPortInfo {
            protocol: "tcp/udp".to_string(),
            local_address: format!("*:{valid_port}"),
            port: valid_port.to_string(),
            pid: parts[1].to_string(),
            process: parts[0].to_string(),
        });
    }
    Ok(rows)
}
