use chrono::Local;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupConfig {
    pub theme: String,
    pub lang: String,
    pub auto_start_service: bool,
    pub hosts_write: bool,
    pub editor_font_size: u32,
    pub show_item: HashMap<String, bool>,
}

impl Default for SetupConfig {
    fn default() -> Self {
        let mut show_item = HashMap::new();
        for key in [
            "startup-group",
            "hosts",
            "mkcert",
            "apache",
            "nginx",
            "caddy",
            "frankenphp",
            "httpserver",
            "php",
            "php-fpm",
            "node",
            "python",
            "golang",
            "rust",
            "java",
            "bun",
            "deno",
            "ruby",
            "mysql",
            "mariadb",
            "postgresql",
            "mongodb",
            "redis",
            "memcached",
            "rabbitmq",
            "ollama",
            "mailpit",
            "meilisearch",
            "minio",
            "podman",
            "git",
            "tools",
            "cron",
        ] {
            show_item.insert(key.to_string(), true);
        }
        Self {
            theme: "light".to_string(),
            lang: "en".to_string(),
            auto_start_service: false,
            hosts_write: true,
            editor_font_size: 14,
            show_item,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupMember {
    pub id: String,
    pub module: String,
    pub label: String,
    pub path: String,
    pub command: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupGroup {
    pub id: String,
    pub name: String,
    pub description: String,
    pub color: String,
    pub is_default: bool,
    pub items: Vec<GroupMember>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteHost {
    pub id: String,
    pub name: String,
    pub alias: String,
    pub root: String,
    pub php_version: String,
    pub port: u16,
    pub ssl: bool,
    pub ssl_port: u16,
    pub enabled: bool,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CronJob {
    pub id: String,
    pub name: String,
    pub schedule: String,
    pub command: String,
    pub description: String,
    pub enabled: bool,
    pub last_run: Option<String>,
    pub last_status: Option<String>,
    pub last_output: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HttpServeEntry {
    pub id: String,
    pub path: String,
    pub port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LanguageProject {
    pub id: String,
    pub module: String,
    pub path: String,
    pub version: String,
    pub comment: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersistedConfig {
    #[serde(default)]
    pub setup: SetupConfig,
    #[serde(default)]
    pub startup_groups: Vec<StartupGroup>,
    #[serde(default)]
    pub hosts: Vec<SiteHost>,
    #[serde(default)]
    pub cron_jobs: Vec<CronJob>,
    #[serde(default)]
    pub http_serve_dirs: Vec<HttpServeEntry>,
    #[serde(default)]
    pub favorite_tools: Vec<String>,
    #[serde(default)]
    pub custom_dirs: HashMap<String, Vec<String>>,
    #[serde(default)]
    pub aliases: HashMap<String, String>,
    #[serde(default)]
    pub projects: Vec<LanguageProject>,
}

impl Default for PersistedConfig {
    fn default() -> Self {
        let default_group = StartupGroup {
            id: Uuid::new_v4().to_string(),
            name: "Default Web Stack".to_string(),
            description: "Local web server, runtime, and cache services".to_string(),
            color: "#1573e6".to_string(),
            is_default: true,
            items: vec![
                GroupMember {
                    id: Uuid::new_v4().to_string(),
                    module: "nginx".to_string(),
                    label: "Nginx Web Server".to_string(),
                    path: "/usr/sbin/nginx".to_string(),
                    command: "nginx".to_string(),
                },
                GroupMember {
                    id: Uuid::new_v4().to_string(),
                    module: "php".to_string(),
                    label: "PHP Runtime".to_string(),
                    path: "/usr/bin/php".to_string(),
                    command: "php-fpm".to_string(),
                },
                GroupMember {
                    id: Uuid::new_v4().to_string(),
                    module: "redis".to_string(),
                    label: "Redis Cache".to_string(),
                    path: "/usr/bin/redis-server".to_string(),
                    command: "redis-server --port 6379".to_string(),
                },
            ],
        };

        let sample_host = SiteHost {
            id: Uuid::new_v4().to_string(),
            name: "app.local.test".to_string(),
            alias: "www.app.local.test".to_string(),
            root: "/var/www/html".to_string(),
            php_version: "Static / System".to_string(),
            port: 8080,
            ssl: false,
            ssl_port: 8443,
            enabled: true,
            note: "Local development site".to_string(),
        };

        let sample_cron = CronJob {
            id: Uuid::new_v4().to_string(),
            name: "Workspace Health Check".to_string(),
            schedule: "*/15 * * * *".to_string(),
            command: "echo \"Environment healthy at $(date)\"".to_string(),
            description: "Periodic check of local services and disk space".to_string(),
            enabled: true,
            last_run: None,
            last_status: None,
            last_output: None,
        };

        Self {
            setup: SetupConfig::default(),
            startup_groups: vec![default_group],
            hosts: vec![sample_host],
            cron_jobs: vec![sample_cron],
            http_serve_dirs: vec![],
            favorite_tools: vec![
                "json-parse".to_string(),
                "base64-string".to_string(),
                "hash-gen".to_string(),
                "port-kill".to_string(),
            ],
            custom_dirs: HashMap::new(),
            aliases: HashMap::new(),
            projects: vec![],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppLogEntry {
    pub timestamp: String,
    pub level: String,
    pub source: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledVersion {
    pub id: String,
    pub module: String,
    pub binary: String,
    pub bin_path: String,
    pub version_dir: String,
    pub version: String,
    pub source: String,
    pub in_env: bool,
    pub alias: String,
    pub running: bool,
    pub pid: Option<u32>,
    pub managed: bool,
    pub downloaded: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadTaskStatus {
    pub key: String,
    pub state: String, // downloading | extracting | done | error
    pub progress: u8,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct RunningProcess {
    pub pid: u32,
    pub command: String,
    pub started_at: String,
    pub log_lines: VecDeque<String>,
}

pub struct AppState {
    #[allow(dead_code)]
    pub base_dir: PathBuf,
    pub app_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub env_dir: PathBuf,
    pub alias_dir: PathBuf,
    pub config_path: PathBuf,
    pub config: Mutex<PersistedConfig>,
    pub logs: Mutex<VecDeque<AppLogEntry>>,
    pub managed_processes: Mutex<HashMap<String, RunningProcess>>,
    pub cached_versions: Mutex<Vec<InstalledVersion>>,
    pub download_tasks: Mutex<HashMap<String, DownloadTaskStatus>>,
}

impl AppState {
    pub fn load() -> Self {
        let base_dir = Self::resolve_config_dir();
        let app_dir = base_dir.join("app");
        let cache_dir = base_dir.join("cache");
        let env_dir = base_dir.join("env");
        let alias_dir = base_dir.join("alias");
        let _ = fs::create_dir_all(&base_dir);
        let _ = fs::create_dir_all(&app_dir);
        let _ = fs::create_dir_all(&cache_dir);
        let _ = fs::create_dir_all(&env_dir);
        let _ = fs::create_dir_all(&alias_dir);

        let config_path = base_dir.join("config.json");

        let config = if config_path.exists() {
            fs::read_to_string(&config_path)
                .ok()
                .and_then(|s| serde_json::from_str::<PersistedConfig>(&s).ok())
                .unwrap_or_default()
        } else {
            let def = PersistedConfig::default();
            if let Ok(json) = serde_json::to_string_pretty(&def) {
                let _ = fs::write(&config_path, json);
            }
            def
        };

        let mut logs = VecDeque::with_capacity(200);
        logs.push_back(AppLogEntry {
            timestamp: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            level: "INFO".to_string(),
            source: "core".to_string(),
            message: "MyEnv initialized (Vue 3 + Tauri + Rust · No license key required)."
                .to_string(),
        });

        Self {
            base_dir,
            app_dir,
            cache_dir,
            env_dir,
            alias_dir,
            config_path,
            config: Mutex::new(config),
            logs: Mutex::new(logs),
            managed_processes: Mutex::new(HashMap::new()),
            cached_versions: Mutex::new(Vec::new()),
            download_tasks: Mutex::new(HashMap::new()),
        }
    }

    fn resolve_config_dir() -> PathBuf {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
            if !xdg.trim().is_empty() {
                return PathBuf::from(xdg).join("myenv");
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            if !home.trim().is_empty() {
                return PathBuf::from(home).join(".config").join("myenv");
            }
        }
        std::env::temp_dir().join("myenv")
    }

    pub fn save_config(&self) -> Result<(), String> {
        let cfg = self.config.lock().map_err(|e| e.to_string())?;
        let json = serde_json::to_string_pretty(&*cfg).map_err(|e| e.to_string())?;
        if let Some(parent) = self.config_path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(&self.config_path, json).map_err(|e| e.to_string())
    }

    pub fn push_log(&self, level: &str, source: &str, message: impl Into<String>) {
        if let Ok(mut logs) = self.logs.lock() {
            if logs.len() >= 300 {
                logs.pop_front();
            }
            logs.push_back(AppLogEntry {
                timestamp: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
                level: level.to_string(),
                source: source.to_string(),
                message: message.into(),
            });
        }
    }
}
