use crate::state::{AppState, InstalledVersion};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone)]
pub struct ModuleBinSpec {
    pub module: &'static str,
    pub binaries: &'static [&'static str],
    pub version_flag: &'static str,
    pub process_names: &'static [&'static str],
}

pub const MODULE_BIN_SPECS: &[ModuleBinSpec] = &[
    ModuleBinSpec { module: "nginx", binaries: &["nginx"], version_flag: "-v", process_names: &["nginx"] },
    ModuleBinSpec { module: "apache", binaries: &["apache2", "httpd"], version_flag: "-v", process_names: &["apache2", "httpd"] },
    ModuleBinSpec { module: "caddy", binaries: &["caddy"], version_flag: "version", process_names: &["caddy"] },
    ModuleBinSpec { module: "frankenphp", binaries: &["frankenphp"], version_flag: "version", process_names: &["frankenphp"] },
    ModuleBinSpec { module: "php", binaries: &["php"], version_flag: "-v", process_names: &["php"] },
    ModuleBinSpec { module: "php-fpm", binaries: &["php-fpm", "php-fpm8.4", "php-fpm8.3", "php-fpm8.2", "php-fpm8.1"], version_flag: "-v", process_names: &["php-fpm"] },
    ModuleBinSpec { module: "node", binaries: &["node"], version_flag: "-v", process_names: &["node"] },
    ModuleBinSpec { module: "bun", binaries: &["bun"], version_flag: "--version", process_names: &["bun"] },
    ModuleBinSpec { module: "deno", binaries: &["deno"], version_flag: "--version", process_names: &["deno"] },
    ModuleBinSpec { module: "python", binaries: &["python3", "python"], version_flag: "--version", process_names: &["python3", "python"] },
    ModuleBinSpec { module: "golang", binaries: &["go"], version_flag: "version", process_names: &["go"] },
    ModuleBinSpec { module: "rust", binaries: &["rustc"], version_flag: "--version", process_names: &["rustc"] },
    ModuleBinSpec { module: "java", binaries: &["java"], version_flag: "-version", process_names: &["java"] },
    ModuleBinSpec { module: "gradle", binaries: &["gradle"], version_flag: "--version", process_names: &["gradle"] },
    ModuleBinSpec { module: "ruby", binaries: &["ruby"], version_flag: "-v", process_names: &["ruby"] },
    ModuleBinSpec { module: "perl", binaries: &["perl"], version_flag: "-v", process_names: &["perl"] },
    ModuleBinSpec { module: "erlang", binaries: &["erl"], version_flag: "", process_names: &["beam.smp"] },
    ModuleBinSpec { module: "flutter", binaries: &["flutter"], version_flag: "--version", process_names: &["flutter"] },
    ModuleBinSpec { module: "dotnet", binaries: &["dotnet"], version_flag: "--version", process_names: &["dotnet"] },
    ModuleBinSpec { module: "zig", binaries: &["zig"], version_flag: "version", process_names: &["zig"] },
    ModuleBinSpec { module: "mysql", binaries: &["mysqld", "mysql"], version_flag: "--version", process_names: &["mysqld"] },
    ModuleBinSpec { module: "mariadb", binaries: &["mariadbd", "mariadb"], version_flag: "--version", process_names: &["mariadbd"] },
    ModuleBinSpec { module: "postgresql", binaries: &["postgres", "psql"], version_flag: "--version", process_names: &["postgres"] },
    ModuleBinSpec { module: "mongodb", binaries: &["mongod", "mongosh"], version_flag: "--version", process_names: &["mongod"] },
    ModuleBinSpec { module: "redis", binaries: &["redis-server"], version_flag: "--version", process_names: &["redis-server"] },
    ModuleBinSpec { module: "memcached", binaries: &["memcached"], version_flag: "-h", process_names: &["memcached"] },
    ModuleBinSpec { module: "rabbitmq", binaries: &["rabbitmq-server"], version_flag: "version", process_names: &["beam.smp"] },
    ModuleBinSpec { module: "podman", binaries: &["podman"], version_flag: "--version", process_names: &["podman"] },
    ModuleBinSpec { module: "ollama", binaries: &["ollama"], version_flag: "--version", process_names: &["ollama"] },
    ModuleBinSpec { module: "mailpit", binaries: &["mailpit"], version_flag: "version", process_names: &["mailpit"] },
    ModuleBinSpec { module: "meilisearch", binaries: &["meilisearch"], version_flag: "--version", process_names: &["meilisearch"] },
    ModuleBinSpec { module: "minio", binaries: &["minio"], version_flag: "--version", process_names: &["minio"] },
    ModuleBinSpec { module: "qdrant", binaries: &["qdrant"], version_flag: "--version", process_names: &["qdrant"] },
    ModuleBinSpec { module: "git", binaries: &["git"], version_flag: "--version", process_names: &["git"] },
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FastStatusSnapshot {
    pub running_modules: Vec<String>,
    pub module_pids: HashMap<String, u32>,
}

/// Fast O(1) process check using ONE `ps` invocation + managed process map.
pub fn poll_fast_status(state: &AppState) -> FastStatusSnapshot {
    let mut running_modules = HashSet::new();
    let mut module_pids = HashMap::new();

    if let Ok(managed) = state.managed_processes.lock() {
        for (module, proc_info) in managed.iter() {
            running_modules.insert(module.clone());
            module_pids.insert(module.clone(), proc_info.pid);
        }
    }

    // One lightweight `ps -eo pid=,comm=` call instead of 36 subprocess spawns!
    if let Ok(out) = Command::new("ps").args(["-eo", "pid=,comm="]).output() {
        let stdout = String::from_utf8_lossy(&out.stdout);
        let mut comm_pids: HashMap<String, u32> = HashMap::new();
        for line in stdout.lines() {
            let mut parts = line.split_whitespace();
            if let (Some(pid_s), Some(comm)) = (parts.next(), parts.next()) {
                if let Ok(pid) = pid_s.parse::<u32>() {
                    comm_pids.entry(comm.to_string()).or_insert(pid);
                }
            }
        }
        for spec in MODULE_BIN_SPECS {
            if running_modules.contains(spec.module) {
                continue;
            }
            for pname in spec.process_names {
                if let Some(&pid) = comm_pids.get(*pname) {
                    running_modules.insert(spec.module.to_string());
                    module_pids.insert(spec.module.to_string(), pid);
                    break;
                }
            }
        }
    }

    // Also update cached_versions running flags in place
    if let Ok(mut cached) = state.cached_versions.lock() {
        for row in cached.iter_mut() {
            if let Some(&pid) = module_pids.get(&row.module) {
                row.running = true;
                row.pid = Some(pid);
            } else {
                row.running = false;
                row.pid = None;
            }
        }
    }

    FastStatusSnapshot {
        running_modules: running_modules.into_iter().collect(),
        module_pids,
    }
}

pub fn get_cached_or_scan(state: &AppState, force_rescan: bool) -> Vec<InstalledVersion> {
    if !force_rescan {
        if let Ok(cached) = state.cached_versions.lock() {
            if !cached.is_empty() {
                return cached.clone();
            }
        }
    }
    rescan_all_versions(state)
}

pub fn rescan_all_versions(state: &AppState) -> Vec<InstalledVersion> {
    let (custom_dirs, aliases) = state
        .config
        .lock()
        .map(|c| (c.custom_dirs.clone(), c.aliases.clone()))
        .unwrap_or_default();

    let active_env = read_active_env_targets(&state.env_dir);
    let fast = poll_fast_status(state);
    let home = std::env::var("HOME").unwrap_or_default();

    let mut results = Vec::new();

    for spec in MODULE_BIN_SPECS {
        let mut candidate_dirs: Vec<(PathBuf, String, bool)> = Vec::new();

        // 1. Downloaded versions inside ~/.config/myenv/app/<module>-*
        if let Ok(entries) = fs::read_dir(&state.app_dir) {
            for ent in entries.flatten() {
                let name = ent.file_name().to_string_lossy().to_string();
                let prefix = format!("{}-", spec.module);
                if name.starts_with(&prefix) && ent.path().is_dir() {
                    candidate_dirs.push((ent.path(), "Downloaded".to_string(), true));
                }
            }
        }

        // 2. Existing ~/.config/FlyEnv/app/<module>-* if present
        if !home.is_empty() {
            let flyenv_app = PathBuf::from(&home).join(".config/FlyEnv/app");
            if let Ok(entries) = fs::read_dir(&flyenv_app) {
                for ent in entries.flatten() {
                    let name = ent.file_name().to_string_lossy().to_string();
                    if name.to_lowercase().contains(spec.module) && ent.path().is_dir() {
                        candidate_dirs.push((ent.path(), "MyEnv/FlyEnv".to_string(), false));
                    }
                }
            }
        }

        // 3. Custom user directories
        if let Some(dirs) = custom_dirs.get(spec.module) {
            for d in dirs {
                let pb = PathBuf::from(d);
                if pb.is_dir() {
                    candidate_dirs.push((pb, "Custom".to_string(), false));
                }
            }
        }

        // 4. Version-manager roots (nvm, pyenv, rustup, jvm, homebrew cellar)
        if spec.module == "node" && !home.is_empty() {
            collect_subdirs(&PathBuf::from(&home).join(".nvm/versions/node"), "NVM", &mut candidate_dirs);
            collect_subdirs(&PathBuf::from(&home).join(".volta/tools/image/node"), "Volta", &mut candidate_dirs);
        }
        if spec.module == "python" && !home.is_empty() {
            collect_subdirs(&PathBuf::from(&home).join(".pyenv/versions"), "Pyenv", &mut candidate_dirs);
        }
        if spec.module == "rust" && !home.is_empty() {
            collect_subdirs(&PathBuf::from(&home).join(".rustup/toolchains"), "Rustup", &mut candidate_dirs);
        }
        if spec.module == "java" {
            collect_subdirs(Path::new("/usr/lib/jvm"), "JVM", &mut candidate_dirs);
        }

        // Homebrew Cellar
        let brew_cellar = Path::new("/home/linuxbrew/.linuxbrew/Cellar");
        if brew_cellar.is_dir() {
            if let Ok(entries) = fs::read_dir(brew_cellar) {
                for ent in entries.flatten() {
                    let pkg = ent.file_name().to_string_lossy().to_lowercase();
                    if pkg == spec.module || pkg.starts_with(&format!("{}@", spec.module)) {
                        collect_subdirs(&ent.path(), "Homebrew", &mut candidate_dirs);
                    }
                }
            }
        }

        // 5. System PATH & standard directories
        if let Ok(path_env) = std::env::var("PATH") {
            for p in path_env.split(':') {
                let pb = PathBuf::from(p);
                // Skip our own env shim folder so we don't duplicate the symlinked active target
                if pb.starts_with(&state.env_dir) || pb.starts_with(&state.alias_dir) {
                    continue;
                }
                if pb.is_dir() {
                    let src = if p.contains("linuxbrew") {
                        "Homebrew"
                    } else if p.contains(".cargo") {
                        "Cargo"
                    } else {
                        "System"
                    };
                    candidate_dirs.push((pb, src.to_string(), false));
                }
            }
        }
        for extra in ["/usr/local/bin", "/usr/local/sbin", "/usr/bin", "/usr/sbin"] {
            candidate_dirs.push((PathBuf::from(extra), "System".to_string(), false));
        }

        let mut seen_bins: HashSet<PathBuf> = HashSet::new();

        for (dir, source, downloaded) in candidate_dirs {
            for bin_name in spec.binaries {
                let candidates = [
                    dir.join(bin_name),
                    dir.join("bin").join(bin_name),
                    dir.join("sbin").join(bin_name),
                ];
                for cand in candidates {
                    if !cand.is_file() {
                        continue;
                    }
                    let Ok(canon) = fs::canonicalize(&cand) else {
                        continue;
                    };
                    if !seen_bins.insert(canon.clone()) {
                        continue;
                    }
                    let version_dir = infer_version_root(&canon);
                    let version = parse_clean_version(spec.module, &canon, spec.version_flag);
                    let bin_str = canon.to_string_lossy().to_string();
                    let dir_str = version_dir.to_string_lossy().to_string();

                    let in_env = active_env
                        .get(spec.module)
                        .map(|t| t == &dir_str || t == &bin_str)
                        .unwrap_or(false);

                    let alias = aliases.get(&bin_str).cloned().unwrap_or_default();
                    let pid = fast.module_pids.get(spec.module).copied();
                    let running = pid.is_some();

                    results.push(InstalledVersion {
                        id: format!("{}:{}", spec.module, bin_str),
                        module: spec.module.to_string(),
                        binary: (*bin_name).to_string(),
                        bin_path: bin_str,
                        version_dir: dir_str,
                        version,
                        source: source.clone(),
                        in_env,
                        alias,
                        running,
                        pid,
                        managed: false,
                        downloaded,
                    });
                }
            }
        }
    }

    if let Ok(mut cached) = state.cached_versions.lock() {
        *cached = results.clone();
    }
    results
}

fn collect_subdirs(root: &Path, source: &str, out: &mut Vec<(PathBuf, String, bool)>) {
    if let Ok(entries) = fs::read_dir(root) {
        for ent in entries.flatten() {
            if ent.path().is_dir() {
                out.push((ent.path(), source.to_string(), false));
            }
        }
    }
}

fn infer_version_root(canon_bin: &Path) -> PathBuf {
    if let Some(parent) = canon_bin.parent() {
        let name = parent.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name == "bin" || name == "sbin" {
            if let Some(root) = parent.parent() {
                return root.to_path_buf();
            }
        }
        return parent.to_path_buf();
    }
    canon_bin.to_path_buf()
}

fn parse_clean_version(module: &str, bin: &Path, flag: &str) -> String {
    if flag.is_empty() {
        return "installed".to_string();
    }
    let Ok(out) = Command::new(bin).arg(flag).output() else {
        return "installed".to_string();
    };
    let raw = if !out.stdout.is_empty() {
        String::from_utf8_lossy(&out.stdout).to_string()
    } else {
        String::from_utf8_lossy(&out.stderr).to_string()
    };
    let first = raw.lines().next().unwrap_or("").trim();
    if first.is_empty() {
        return "installed".to_string();
    }
    // Extract semantic version token cleanly (e.g., "8.3.15", "22.14.0", "1.24.0")
    for token in first.split(|c: char| c.is_whitespace() || c == '/' || c == ',' || c == ';') {
        let trimmed = token.trim_start_matches(['v', 'V', '"']).trim_end_matches('"');
        if trimmed.chars().next().is_some_and(|c| c.is_ascii_digit()) && trimmed.contains('.') {
            return trimmed.to_string();
        }
    }
    let _ = module;
    if first.len() > 36 {
        first[..36].to_string()
    } else {
        first.to_string()
    }
}

pub fn read_active_env_targets(env_dir: &Path) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Ok(entries) = fs::read_dir(env_dir) else {
        return map;
    };
    for ent in entries.flatten() {
        let mod_name = ent.file_name().to_string_lossy().to_string();
        let mod_path = ent.path();
        if let Ok(target) = fs::read_link(&mod_path) {
            map.insert(mod_name, target.to_string_lossy().to_string());
        } else if mod_path.join("bin").is_dir() {
            // Shim directory (e.g. for /usr/bin/python3 or single binary): read first symlink target
            if let Ok(bin_ents) = fs::read_dir(mod_path.join("bin")) {
                for b in bin_ents.flatten() {
                    if let Ok(t) = fs::read_link(b.path()) {
                        map.insert(mod_name, t.to_string_lossy().to_string());
                        break;
                    }
                }
            }
        }
    }
    map
}

pub fn set_module_env(
    state: &AppState,
    module: &str,
    bin_path: &str,
    version_dir: &str,
) -> Result<(), String> {
    fs::create_dir_all(&state.env_dir).map_err(|e| e.to_string())?;
    let mod_env = state.env_dir.join(module);
    if mod_env.exists() || fs::symlink_metadata(&mod_env).is_ok() {
        if fs::symlink_metadata(&mod_env)
            .map(|m| m.file_type().is_symlink())
            .unwrap_or(false)
        {
            let _ = fs::remove_file(&mod_env);
        } else {
            let _ = fs::remove_dir_all(&mod_env);
        }
    }

    let bin_pb = PathBuf::from(bin_path);
    let dir_pb = PathBuf::from(version_dir);
    let is_shared_system_dir = matches!(
        version_dir,
        "/usr" | "/usr/local" | "/usr/bin" | "/usr/sbin" | "/usr/local/bin" | "/bin"
    );

    if !is_shared_system_dir && dir_pb.join("bin").is_dir() {
        symlink(&dir_pb, &mod_env).map_err(|e| format!("Failed to link env dir: {e}"))?;
    } else {
        // Isolated bin/ shim so selecting /usr/bin/python3 or /usr/bin/php8.3 only links that tool
        let shim_bin = mod_env.join("bin");
        fs::create_dir_all(&shim_bin).map_err(|e| e.to_string())?;
        let bin_name = bin_pb
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(module);
        symlink(&bin_pb, shim_bin.join(bin_name)).map_err(|e| e.to_string())?;
        if module == "python" {
            let _ = symlink(&bin_pb, shim_bin.join("python"));
            let _ = symlink(&bin_pb, shim_bin.join("python3"));
        } else if module == "php" {
            let _ = symlink(&bin_pb, shim_bin.join("php"));
        } else if module == "golang" {
            let _ = symlink(&bin_pb, shim_bin.join("go"));
        }
    }

    sync_shell_profiles(state)?;

    // Update cached_versions in_env flags
    if let Ok(mut cached) = state.cached_versions.lock() {
        for row in cached.iter_mut() {
            if row.module == module {
                row.in_env = row.bin_path == bin_path || row.version_dir == version_dir;
            }
        }
    }
    state.push_log("INFO", module, format!("Set active Env PATH -> {bin_path}"));
    Ok(())
}

pub fn unset_module_env(state: &AppState, module: &str) -> Result<(), String> {
    let mod_env = state.env_dir.join(module);
    if fs::symlink_metadata(&mod_env).is_ok() {
        if fs::symlink_metadata(&mod_env)
            .map(|m| m.file_type().is_symlink())
            .unwrap_or(false)
        {
            let _ = fs::remove_file(&mod_env);
        } else {
            let _ = fs::remove_dir_all(&mod_env);
        }
    }
    sync_shell_profiles(state)?;
    if let Ok(mut cached) = state.cached_versions.lock() {
        for row in cached.iter_mut() {
            if row.module == module {
                row.in_env = false;
            }
        }
    }
    state.push_log("INFO", module, "Removed from active Env PATH");
    Ok(())
}

pub fn set_version_alias(state: &AppState, bin_path: &str, alias_name: &str) -> Result<(), String> {
    let clean = alias_name.trim();
    fs::create_dir_all(&state.alias_dir).map_err(|e| e.to_string())?;

    let old_alias = {
        let mut cfg = state.config.lock().map_err(|e| e.to_string())?;
        let prev = cfg.aliases.get(bin_path).cloned();
        if clean.is_empty() {
            cfg.aliases.remove(bin_path);
        } else {
            if clean.contains(['/', ' ', '\n', '\r', '\0']) {
                return Err("Invalid alias name".to_string());
            }
            cfg.aliases.insert(bin_path.to_string(), clean.to_string());
        }
        prev
    };

    if let Some(prev) = old_alias {
        let old_file = state.alias_dir.join(prev);
        if old_file.exists() {
            let _ = fs::remove_file(old_file);
        }
    }

    if !clean.is_empty() {
        let alias_file = state.alias_dir.join(clean);
        let script = format!("#!/bin/sh\nexec \"{bin_path}\" \"$@\"\n");
        fs::write(&alias_file, script).map_err(|e| e.to_string())?;
        fs::set_permissions(&alias_file, fs::Permissions::from_mode(0o755))
            .map_err(|e| e.to_string())?;
    }

    state.save_config()?;
    sync_shell_profiles(state)?;

    if let Ok(mut cached) = state.cached_versions.lock() {
        for row in cached.iter_mut() {
            if row.bin_path == bin_path {
                row.alias = clean.to_string();
            }
        }
    }
    Ok(())
}

fn sync_shell_profiles(state: &AppState) -> Result<(), String> {
    let mut path_parts = vec![state.alias_dir.to_string_lossy().to_string()];
    let mut extra_exports = Vec::new();

    if let Ok(entries) = fs::read_dir(&state.env_dir) {
        let mut dirs: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        dirs.sort();
        for dir in dirs {
            let bin_sub = dir.join("bin");
            if bin_sub.is_dir() {
                path_parts.push(bin_sub.to_string_lossy().to_string());
            } else if dir.is_dir() {
                path_parts.push(dir.to_string_lossy().to_string());
            }
            if dir.file_name().and_then(|n| n.to_str()) == Some("java") {
                if let Ok(real) = fs::canonicalize(&dir) {
                    extra_exports.push(format!("export JAVA_HOME=\"{}\"", real.display()));
                }
            }
            if dir.file_name().and_then(|n| n.to_str()) == Some("golang") {
                if let Ok(real) = fs::canonicalize(&dir) {
                    extra_exports.push(format!("export GOROOT=\"{}\"", real.display()));
                }
            }
        }
    }

    let begin = "# >>> MyEnv PATH >>>";
    let end = "# <<< MyEnv PATH <<<";
    let mut block = format!("{begin}\nexport PATH=\"{}:$PATH\"\n", path_parts.join(":"));
    for ex in extra_exports {
        block.push_str(&ex);
        block.push('\n');
    }
    block.push_str(end);

    let Ok(home) = std::env::var("HOME") else {
        return Ok(());
    };

    for rc in [".bashrc", ".zshrc", ".profile"] {
        let rc_path = PathBuf::from(&home).join(rc);
        let existing = if rc_path.exists() {
            fs::read_to_string(&rc_path).unwrap_or_default()
        } else if rc == ".bashrc" {
            String::new()
        } else {
            continue;
        };

        let updated = if let (Some(b), Some(e)) = (existing.find(begin), existing.find(end)) {
            let after = &existing[e + end.len()..];
            let suffix = after.strip_prefix('\n').unwrap_or(after);
            format!("{}{}{}", &existing[..b], block, if suffix.is_empty() { "\n".to_string() } else { format!("\n{suffix}") })
        } else {
            let sep = if existing.is_empty() || existing.ends_with('\n') { "" } else { "\n" };
            format!("{existing}{sep}{block}\n")
        };

        let _ = fs::write(&rc_path, updated);
    }
    Ok(())
}
