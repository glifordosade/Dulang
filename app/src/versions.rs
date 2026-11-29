use crate::env_manager::rescan_all_versions;
use crate::state::{AppState, DownloadTaskStatus};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::thread;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OnlineVersion {
    pub version: String,
    pub name: String,
    pub url: String,
    pub filename: String,
    pub source: String,
    pub downloaded: bool,
    pub installed: bool,
    pub app_dir: String,
}

fn host_arch_slug() -> (&'static str, &'static str) {
    match std::env::consts::ARCH {
        "aarch64" => ("arm64", "arm"),
        _ => ("x64", "x86"),
    }
}

pub fn fetch_available_versions(state: &AppState, module: &str) -> Vec<OnlineVersion> {
    let (arch_64, arch_short) = host_arch_slug();
    let mut items = try_fetch_flyenv_catalog(module, arch_short)
        .filter(|v| !v.is_empty())
        .or_else(|| try_fetch_upstream_official(module, arch_64))
        .unwrap_or_else(|| curated_fallback_versions(module, arch_64));

    if items.is_empty() {
        items = curated_fallback_versions(module, arch_64);
    }

    for item in &mut items {
        let cache_file = state.cache_dir.join(&item.filename);
        let install_dir = state.app_dir.join(format!("{module}-{}", item.version));
        item.downloaded = cache_file.is_file();
        item.installed = install_dir.is_dir()
            && fs::read_dir(&install_dir)
                .map(|mut d| d.next().is_some())
                .unwrap_or(false);
        item.app_dir = install_dir.to_string_lossy().to_string();
    }

    items
}

fn try_fetch_flyenv_catalog(module: &str, arch_short: &str) -> Option<Vec<OnlineVersion>> {
    let payload = serde_json::json!({
        "app": module,
        "os": "linux",
        "arch": arch_short
    })
    .to_string();

    let out = Command::new("curl")
        .args([
            "-sS",
            "--max-time",
            "4",
            "-X",
            "POST",
            "-H",
            "Content-Type: application/json",
            "-d",
            &payload,
            "https://api.one-env.com/api/version/fetch",
        ])
        .output()
        .ok()?;

    if !out.status.success() {
        return None;
    }

    let val: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    let arr = val.get("data")?.as_array()?;
    let mut list = Vec::new();
    for entry in arr.iter().take(30) {
        let version = entry.get("version")?.as_str()?.trim().to_string();
        let url = entry.get("url")?.as_str()?.trim().to_string();
        if version.is_empty() || url.is_empty() {
            continue;
        }
        let filename = url
            .split('/')
            .next_back()
            .filter(|s| !s.is_empty())
            .unwrap_or(&format!("{module}-{version}.tar.gz"))
            .split('?')
            .next()
            .unwrap_or("archive.tar.gz")
            .to_string();
        list.push(OnlineVersion {
            name: format!("{module}-{version}"),
            version,
            url,
            filename,
            source: "Official / Mirror".to_string(),
            downloaded: false,
            installed: false,
            app_dir: String::new(),
        });
    }
    Some(list)
}

fn try_fetch_upstream_official(module: &str, arch_64: &str) -> Option<Vec<OnlineVersion>> {
    match module {
        "node" => {
            let out = Command::new("curl")
                .args(["-sS", "--max-time", "4", "https://nodejs.org/dist/index.json"])
                .output()
                .ok()?;
            if !out.status.success() {
                return None;
            }
            let arr: Vec<serde_json::Value> = serde_json::from_slice(&out.stdout).ok()?;
            let mut list = Vec::new();
            for item in arr.iter().take(24) {
                let raw_v = item.get("version")?.as_str()?;
                let ver = raw_v.trim_start_matches('v').to_string();
                let lts = item
                    .get("lts")
                    .and_then(|v| v.as_str())
                    .map(|s| format!(" (LTS {s})"))
                    .unwrap_or_default();
                let filename = format!("node-v{ver}-linux-{arch_64}.tar.xz");
                let url = format!("https://nodejs.org/dist/v{ver}/{filename}");
                list.push(OnlineVersion {
                    version: ver.clone(),
                    name: format!("Node.js v{ver}{lts}"),
                    url,
                    filename,
                    source: "nodejs.org".to_string(),
                    downloaded: false,
                    installed: false,
                    app_dir: String::new(),
                });
            }
            Some(list)
        }
        "golang" => {
            let out = Command::new("curl")
                .args(["-sS", "--max-time", "4", "https://go.dev/dl/?mode=json"])
                .output()
                .ok()?;
            if !out.status.success() {
                return None;
            }
            let arr: Vec<serde_json::Value> = serde_json::from_slice(&out.stdout).ok()?;
            let go_arch = if arch_64 == "arm64" { "arm64" } else { "amd64" };
            let mut list = Vec::new();
            for item in arr.iter().take(15) {
                let ver_raw = item.get("version")?.as_str()?;
                let ver = ver_raw.trim_start_matches("go").to_string();
                let filename = format!("go{ver}.linux-{go_arch}.tar.gz");
                let url = format!("https://go.dev/dl/{filename}");
                list.push(OnlineVersion {
                    version: ver.clone(),
                    name: format!("Go {ver}"),
                    url,
                    filename,
                    source: "go.dev".to_string(),
                    downloaded: false,
                    installed: false,
                    app_dir: String::new(),
                });
            }
            Some(list)
        }
        _ => None,
    }
}

fn curated_fallback_versions(module: &str, arch_64: &str) -> Vec<OnlineVersion> {
    let go_arch = if arch_64 == "arm64" { "arm64" } else { "amd64" };
    let x_arch = if arch_64 == "arm64" { "aarch64" } else { "x86_64" };

    let rows: Vec<(&str, &str, String, String, &str)> = match module {
        "node" => vec![
            ("22.14.0", "Node.js 22.14.0 (LTS)", format!("https://nodejs.org/dist/v22.14.0/node-v22.14.0-linux-{arch_64}.tar.xz"), format!("node-v22.14.0-linux-{arch_64}.tar.xz"), "nodejs.org"),
            ("20.19.0", "Node.js 20.19.0 (LTS)", format!("https://nodejs.org/dist/v20.19.0/node-v20.19.0-linux-{arch_64}.tar.xz"), format!("node-v20.19.0-linux-{arch_64}.tar.xz"), "nodejs.org"),
            ("18.20.7", "Node.js 18.20.7 (LTS)", format!("https://nodejs.org/dist/v18.20.7/node-v18.20.7-linux-{arch_64}.tar.xz"), format!("node-v18.20.7-linux-{arch_64}.tar.xz"), "nodejs.org"),
        ],
        "golang" => vec![
            ("1.24.1", "Go 1.24.1", format!("https://go.dev/dl/go1.24.1.linux-{go_arch}.tar.gz"), format!("go1.24.1.linux-{go_arch}.tar.gz"), "go.dev"),
            ("1.23.7", "Go 1.23.7", format!("https://go.dev/dl/go1.23.7.linux-{go_arch}.tar.gz"), format!("go1.23.7.linux-{go_arch}.tar.gz"), "go.dev"),
            ("1.22.12", "Go 1.22.12", format!("https://go.dev/dl/go1.22.12.linux-{go_arch}.tar.gz"), format!("go1.22.12.linux-{go_arch}.tar.gz"), "go.dev"),
        ],
        "php" | "php-fpm" => vec![
            ("8.4.5", "PHP 8.4.5 (Static CLI/FPM)", format!("https://dl.static-php.dev/static-php-cli/common/php-8.4.5-cli-linux-{x_arch}.tar.gz"), format!("php-8.4.5-cli-linux-{x_arch}.tar.gz"), "static-php.dev"),
            ("8.3.19", "PHP 8.3.19 (Static CLI/FPM)", format!("https://dl.static-php.dev/static-php-cli/common/php-8.3.19-cli-linux-{x_arch}.tar.gz"), format!("php-8.3.19-cli-linux-{x_arch}.tar.gz"), "static-php.dev"),
            ("8.2.28", "PHP 8.2.28 (Static CLI/FPM)", format!("https://dl.static-php.dev/static-php-cli/common/php-8.2.28-cli-linux-{x_arch}.tar.gz"), format!("php-8.2.28-cli-linux-{x_arch}.tar.gz"), "static-php.dev"),
            ("8.1.32", "PHP 8.1.32 (Static CLI/FPM)", format!("https://dl.static-php.dev/static-php-cli/common/php-8.1.32-cli-linux-{x_arch}.tar.gz"), format!("php-8.1.32-cli-linux-{x_arch}.tar.gz"), "static-php.dev"),
        ],
        "python" => vec![
            ("3.13.2", "Python 3.13.2 (Standalone)", format!("https://github.com/astral-sh/python-build-standalone/releases/download/20250317/cpython-3.13.2+20250317-{x_arch}-unknown-linux-gnu-install_only.tar.gz"), format!("python-3.13.2-linux-{x_arch}.tar.gz"), "python-build-standalone"),
            ("3.12.9", "Python 3.12.9 (Standalone)", format!("https://github.com/astral-sh/python-build-standalone/releases/download/20250317/cpython-3.12.9+20250317-{x_arch}-unknown-linux-gnu-install_only.tar.gz"), format!("python-3.12.9-linux-{x_arch}.tar.gz"), "python-build-standalone"),
            ("3.11.11", "Python 3.11.11 (Standalone)", format!("https://github.com/astral-sh/python-build-standalone/releases/download/20250317/cpython-3.11.11+20250317-{x_arch}-unknown-linux-gnu-install_only.tar.gz"), format!("python-3.11.11-linux-{x_arch}.tar.gz"), "python-build-standalone"),
        ],
        "bun" => vec![
            ("1.2.5", "Bun 1.2.5", format!("https://github.com/oven-sh/bun/releases/download/bun-v1.2.5/bun-linux-{arch_64}.zip"), format!("bun-1.2.5-linux-{arch_64}.zip"), "github.com/oven-sh/bun"),
            ("1.1.45", "Bun 1.1.45", format!("https://github.com/oven-sh/bun/releases/download/bun-v1.1.45/bun-linux-{arch_64}.zip"), format!("bun-1.1.45-linux-{arch_64}.zip"), "github.com/oven-sh/bun"),
        ],
        "deno" => vec![
            ("2.2.4", "Deno 2.2.4", format!("https://github.com/denoland/deno/releases/download/v2.2.4/deno-{x_arch}-unknown-linux-gnu.zip"), format!("deno-2.2.4-{x_arch}.zip"), "github.com/denoland/deno"),
            ("2.1.10", "Deno 2.1.10", format!("https://github.com/denoland/deno/releases/download/v2.1.10/deno-{x_arch}-unknown-linux-gnu.zip"), format!("deno-2.1.10-{x_arch}.zip"), "github.com/denoland/deno"),
        ],
        "java" => vec![
            ("21.0.6", "Temurin JDK 21.0.6 (LTS)", format!("https://api.adoptium.net/v3/binary/version/jdk-21.0.6+7/linux/{arch_64}/jdk/hotspot/normal/eclipse"), format!("temurin-21.0.6-linux-{arch_64}.tar.gz"), "adoptium.net"),
            ("17.0.14", "Temurin JDK 17.0.14 (LTS)", format!("https://api.adoptium.net/v3/binary/version/jdk-17.0.14+7/linux/{arch_64}/jdk/hotspot/normal/eclipse"), format!("temurin-17.0.14-linux-{arch_64}.tar.gz"), "adoptium.net"),
        ],
        "caddy" => vec![
            ("2.9.1", "Caddy 2.9.1", format!("https://github.com/caddyserver/caddy/releases/download/v2.9.1/caddy_2.9.1_linux_{go_arch}.tar.gz"), format!("caddy-2.9.1-linux-{go_arch}.tar.gz"), "github.com/caddyserver/caddy"),
            ("2.8.4", "Caddy 2.8.4", format!("https://github.com/caddyserver/caddy/releases/download/v2.8.4/caddy_2.8.4_linux_{go_arch}.tar.gz"), format!("caddy-2.8.4-linux-{go_arch}.tar.gz"), "github.com/caddyserver/caddy"),
        ],
        "frankenphp" => vec![
            ("1.5.0", "FrankenPHP 1.5.0", format!("https://github.com/dunglas/frankenphp/releases/download/v1.5.0/frankenphp-linux-{x_arch}"), format!("frankenphp-1.5.0-linux-{x_arch}"), "github.com/dunglas/frankenphp"),
        ],
        "mailpit" => vec![
            ("1.24.0", "Mailpit 1.24.0", format!("https://github.com/axllent/mailpit/releases/download/v1.24.0/mailpit-linux-{go_arch}.tar.gz"), format!("mailpit-1.24.0-linux-{go_arch}.tar.gz"), "github.com/axllent/mailpit"),
        ],
        "meilisearch" => vec![
            ("1.13.3", "Meilisearch 1.13.3", format!("https://github.com/meilisearch/meilisearch/releases/download/v1.13.3/meilisearch-linux-{go_arch}"), format!("meilisearch-1.13.3-linux-{go_arch}"), "github.com/meilisearch"),
        ],
        _ => vec![],
    };

    rows.into_iter()
        .map(|(version, name, url, filename, source)| OnlineVersion {
            version: version.to_string(),
            name: name.to_string(),
            url,
            filename,
            source: source.to_string(),
            downloaded: false,
            installed: false,
            app_dir: String::new(),
        })
        .collect()
}

pub fn start_download_and_install(
    state: Arc<AppState>,
    module: String,
    version: String,
    url: String,
    filename: String,
) -> String {
    let key = format!("{module}:{version}");
    set_task(&state, &key, "downloading", 10, format!("Downloading {filename}..."));

    let state_bg = Arc::clone(&state);
    let key_bg = key.clone();
    thread::spawn(move || {
        let res = perform_download_and_install(&state_bg, &key_bg, &module, &version, &url, &filename);
        match res {
            Ok(msg) => {
                set_task(&state_bg, &key_bg, "done", 100, msg.clone());
                state_bg.push_log("INFO", &module, msg);
                rescan_all_versions(&state_bg);
            }
            Err(err) => {
                set_task(&state_bg, &key_bg, "error", 0, err.clone());
                state_bg.push_log("ERROR", &module, err);
            }
        }
    });

    key
}

fn set_task(state: &AppState, key: &str, status: &str, progress: u8, message: String) {
    if let Ok(mut map) = state.download_tasks.lock() {
        map.insert(
            key.to_string(),
            DownloadTaskStatus {
                key: key.to_string(),
                state: status.to_string(),
                progress,
                message,
            },
        );
    }
}

fn perform_download_and_install(
    state: &AppState,
    key: &str,
    module: &str,
    version: &str,
    url: &str,
    filename: &str,
) -> Result<String, String> {
    fs::create_dir_all(&state.cache_dir).map_err(|e| e.to_string())?;
    fs::create_dir_all(&state.app_dir).map_err(|e| e.to_string())?;

    let cache_path = state.cache_dir.join(filename);
    let temp_path = state.cache_dir.join(format!("{filename}.part"));

    if !cache_path.is_file() {
        let out = Command::new("curl")
            .args([
                "-fSL",
                "--connect-timeout",
                "15",
                "-o",
                &temp_path.to_string_lossy(),
                url,
            ])
            .output()
            .map_err(|e| format!("Failed to invoke curl: {e}"))?;

        if !out.status.success() {
            let _ = fs::remove_file(&temp_path);
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(if err.is_empty() {
                "Download failed".to_string()
            } else {
                err
            });
        }
        fs::rename(&temp_path, &cache_path).map_err(|e| e.to_string())?;
    }

    set_task(state, key, "extracting", 75, format!("Installing {module} {version}..."));

    let install_dir = state.app_dir.join(format!("{module}-{version}"));
    if install_dir.exists() {
        let _ = fs::remove_dir_all(&install_dir);
    }
    fs::create_dir_all(&install_dir).map_err(|e| e.to_string())?;

    extract_archive(&cache_path, &install_dir, module)?;
    Ok(format!("Installed {module} {version}"))
}

fn extract_archive(archive: &PathBuf, dest: &PathBuf, module: &str) -> Result<(), String> {
    let fname = archive
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_lowercase();

    if fname.ends_with(".zip") {
        let out = Command::new("unzip")
            .args(["-o", "-q", &archive.to_string_lossy(), "-d", &dest.to_string_lossy()])
            .output()
            .map_err(|e| format!("Failed to run unzip: {e}"))?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).to_string());
        }
    } else if fname.ends_with(".tar.gz") || fname.ends_with(".tgz") || fname.ends_with(".tar.xz") || fname.ends_with(".tar.bz2") {
        // Inspect top-level directory to flatten if archive wraps everything in 1 folder
        let list_out = Command::new("tar")
            .args(["-tf", &archive.to_string_lossy()])
            .output()
            .ok();
        let strip_one = list_out
            .map(|o| {
                let text = String::from_utf8_lossy(&o.stdout);
                let roots: std::collections::HashSet<&str> = text
                    .lines()
                    .filter_map(|l| l.trim_start_matches("./").split('/').next())
                    .filter(|s| !s.is_empty())
                    .collect();
                roots.len() == 1
            })
            .unwrap_or(false);

        let mut cmd = Command::new("tar");
        cmd.arg("-xf").arg(archive).arg("-C").arg(dest);
        if strip_one {
            cmd.arg("--strip-components=1");
        }
        let out = cmd.output().map_err(|e| format!("Failed to run tar: {e}"))?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).to_string());
        }
    } else {
        // Standalone executable binary (e.g., frankenphp / meilisearch)
        let bin_dir = dest.join("bin");
        fs::create_dir_all(&bin_dir).map_err(|e| e.to_string())?;
        let target_bin = bin_dir.join(module);
        fs::copy(archive, &target_bin).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&target_bin, fs::Permissions::from_mode(0o755));
        }
    }

    // Flatten nested single folder from zip (e.g. bun-linux-x64/bun) if bin/ doesn't exist
    if !dest.join("bin").is_dir() {
        if let Ok(entries) = fs::read_dir(dest) {
            let subdirs: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
            if subdirs.len() == 1 {
                let inner = &subdirs[0];
                if let Ok(inner_ents) = fs::read_dir(inner) {
                    for ent in inner_ents.flatten() {
                        let target = dest.join(ent.file_name());
                        let _ = fs::rename(ent.path(), target);
                    }
                    let _ = fs::remove_dir_all(inner);
                }
            }
        }
    }

    Ok(())
}

pub fn uninstall_version(state: &AppState, version_dir: &str) -> Result<String, String> {
    let pb = PathBuf::from(version_dir);
    let canon_app = fs::canonicalize(&state.app_dir).unwrap_or_else(|_| state.app_dir.clone());
    let canon_target = fs::canonicalize(&pb).map_err(|e| e.to_string())?;
    if !canon_target.starts_with(&canon_app) || canon_target == canon_app {
        return Err("Only versions installed inside MyEnv app folder can be uninstalled".to_string());
    }
    fs::remove_dir_all(&canon_target).map_err(|e| e.to_string())?;
    rescan_all_versions(state);
    Ok(format!("Uninstalled {}", pb.display()))
}
