mod cron;
mod env_manager;
mod http_serve;
mod screenshot;
mod services;
mod state;
mod tools;
mod versions;

use chrono::Local;
use env_manager::{
    get_cached_or_scan, poll_fast_status, rescan_all_versions, set_module_env, set_version_alias,
    unset_module_env, FastStatusSnapshot,
};
use http_serve::{HttpServeManager, HttpServerStatus};
use screenshot::{capture_screenshot_and_exit, create_main_window, parse_screenshot_arg, ScreenshotState};
use serde::Serialize;
use services::{
    default_service_command, generate_vhost_preview, merge_managed_hosts, read_service_logs,
    read_system_hosts_file, start_managed_service, stop_managed_service,
};
use state::{
    AppLogEntry, AppState, CronJob, DownloadTaskStatus, HttpServeEntry, InstalledVersion,
    LanguageProject, PersistedConfig, SetupConfig, SiteHost, StartupGroup,
};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, State};
use tools::{
    base64_decode_str, base64_encode_str, compute_hashes, generate_token, generate_uuids,
    inspect_file, kill_process_pid, list_listening_ports, query_port_pids_lsof,
    FileInspectorResult, HashOutput, ListeningPortInfo,
};
use uuid::Uuid;
use versions::{
    fetch_available_versions, start_download_and_install, uninstall_version, OnlineVersion,
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct LaunchOptions {
    screenshot_mode: bool,
    platform: String,
    config_path: String,
}

#[tauri::command]
fn get_launch_options(
    shot: State<'_, ScreenshotState>,
    app_state: State<'_, Arc<AppState>>,
) -> LaunchOptions {
    let screenshot_mode = shot
        .target_path
        .lock()
        .map(|g| g.is_some())
        .unwrap_or(false);
    LaunchOptions {
        screenshot_mode,
        platform: std::env::consts::OS.to_string(),
        config_path: app_state.config_path.to_string_lossy().to_string(),
    }
}

#[tauri::command]
fn get_app_state(app_state: State<'_, Arc<AppState>>) -> Result<PersistedConfig, String> {
    let cfg = app_state.config.lock().map_err(|e| e.to_string())?;
    Ok(cfg.clone())
}

#[tauri::command]
fn update_setup_config(
    setup: SetupConfig,
    app_state: State<'_, Arc<AppState>>,
) -> Result<SetupConfig, String> {
    {
        let mut cfg = app_state.config.lock().map_err(|e| e.to_string())?;
        cfg.setup = setup.clone();
    }
    app_state.save_config()?;
    app_state.push_log("INFO", "setup", "Updated application settings");
    Ok(setup)
}

#[tauri::command]
fn save_startup_groups(
    groups: Vec<StartupGroup>,
    app_state: State<'_, Arc<AppState>>,
) -> Result<Vec<StartupGroup>, String> {
    {
        let mut cfg = app_state.config.lock().map_err(|e| e.to_string())?;
        cfg.startup_groups = groups.clone();
    }
    app_state.save_config()?;
    Ok(groups)
}

#[tauri::command]
fn save_hosts(
    hosts: Vec<SiteHost>,
    app_state: State<'_, Arc<AppState>>,
) -> Result<Vec<SiteHost>, String> {
    {
        let mut cfg = app_state.config.lock().map_err(|e| e.to_string())?;
        cfg.hosts = hosts.clone();
    }
    app_state.save_config()?;
    app_state.push_log("INFO", "hosts", format!("Saved {} virtual host(s)", hosts.len()));
    Ok(hosts)
}

#[tauri::command]
fn preview_vhost(host: SiteHost, server_type: String) -> String {
    generate_vhost_preview(&host, &server_type)
}

#[tauri::command]
fn get_system_hosts() -> String {
    read_system_hosts_file()
}

#[tauri::command]
fn preview_merged_hosts(app_state: State<'_, Arc<AppState>>) -> Result<String, String> {
    let current = read_system_hosts_file();
    let hosts = {
        let cfg = app_state.config.lock().map_err(|e| e.to_string())?;
        cfg.hosts.clone()
    };
    merge_managed_hosts(&current, &hosts)
}

#[tauri::command]
async fn get_installed_versions(
    force_rescan: bool,
    app_state: State<'_, Arc<AppState>>,
) -> Result<Vec<InstalledVersion>, String> {
    let state = Arc::clone(&app_state);
    tauri::async_runtime::spawn_blocking(move || get_cached_or_scan(&state, force_rescan))
        .await
        .map_err(|e| format!("Failed to scan versions: {e}"))
}

#[tauri::command]
async fn rescan_versions(app_state: State<'_, Arc<AppState>>) -> Result<Vec<InstalledVersion>, String> {
    let state = Arc::clone(&app_state);
    tauri::async_runtime::spawn_blocking(move || rescan_all_versions(&state))
        .await
        .map_err(|e| format!("Failed to rescan versions: {e}"))
}

#[tauri::command]
fn poll_fast_status_cmd(app_state: State<'_, Arc<AppState>>) -> FastStatusSnapshot {
    poll_fast_status(&app_state)
}

#[tauri::command]
fn set_module_env_cmd(
    module: String,
    bin_path: String,
    version_dir: String,
    enable: bool,
    app_state: State<'_, Arc<AppState>>,
) -> Result<Vec<InstalledVersion>, String> {
    if enable {
        set_module_env(&app_state, &module, &bin_path, &version_dir)?;
    } else {
        unset_module_env(&app_state, &module)?;
    }
    Ok(get_cached_or_scan(&app_state, false))
}

#[tauri::command]
fn set_version_alias_cmd(
    bin_path: String,
    alias_name: String,
    app_state: State<'_, Arc<AppState>>,
) -> Result<Vec<InstalledVersion>, String> {
    set_version_alias(&app_state, &bin_path, &alias_name)?;
    Ok(get_cached_or_scan(&app_state, false))
}

#[tauri::command]
fn add_custom_dir(
    module: String,
    dir_path: String,
    app_state: State<'_, Arc<AppState>>,
) -> Result<Vec<InstalledVersion>, String> {
    let clean = dir_path.trim().to_string();
    if clean.is_empty() || !std::path::Path::new(&clean).is_dir() {
        return Err("Directory does not exist".to_string());
    }
    {
        let mut cfg = app_state.config.lock().map_err(|e| e.to_string())?;
        let entry = cfg.custom_dirs.entry(module).or_default();
        if !entry.contains(&clean) {
            entry.push(clean);
        }
    }
    app_state.save_config()?;
    Ok(rescan_all_versions(&app_state))
}

#[tauri::command]
async fn fetch_online_versions(
    module: String,
    app_state: State<'_, Arc<AppState>>,
) -> Result<Vec<OnlineVersion>, String> {
    Ok(fetch_available_versions(&app_state, &module))
}

#[tauri::command]
fn install_online_version(
    module: String,
    version: String,
    url: String,
    filename: String,
    app_state: State<'_, Arc<AppState>>,
) -> String {
    start_download_and_install(Arc::clone(&app_state), module, version, url, filename)
}

#[tauri::command]
fn get_download_tasks(app_state: State<'_, Arc<AppState>>) -> Vec<DownloadTaskStatus> {
    app_state
        .download_tasks
        .lock()
        .map(|m| m.values().cloned().collect())
        .unwrap_or_default()
}

#[tauri::command]
fn uninstall_downloaded_version(
    version_dir: String,
    app_state: State<'_, Arc<AppState>>,
) -> Result<Vec<InstalledVersion>, String> {
    uninstall_version(&app_state, &version_dir)?;
    Ok(get_cached_or_scan(&app_state, false))
}

#[tauri::command]
fn save_projects(
    projects: Vec<LanguageProject>,
    app_state: State<'_, Arc<AppState>>,
) -> Result<Vec<LanguageProject>, String> {
    {
        let mut cfg = app_state.config.lock().map_err(|e| e.to_string())?;
        cfg.projects = projects.clone();
    }
    app_state.save_config()?;
    Ok(projects)
}

#[tauri::command]
fn open_folder_path(path: String) -> Result<(), String> {
    Command::new("xdg-open")
        .arg(&path)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn open_in_terminal(path: String) -> Result<(), String> {
    for term in ["x-terminal-emulator", "gnome-terminal", "konsole", "xfce4-terminal", "alacritty", "kitty", "xterm"] {
        if Command::new(term).current_dir(&path).spawn().is_ok() {
            return Ok(());
        }
    }
    Err("No supported terminal emulator found".to_string())
}

#[tauri::command]
fn open_in_vscode(path: String) -> Result<(), String> {
    Command::new("code")
        .arg(&path)
        .spawn()
        .map_err(|e| format!("Failed to open VS Code: {e}"))?;
    Ok(())
}

#[tauri::command]
fn start_service(
    module: String,
    custom_command: Option<String>,
    app_state: State<'_, Arc<AppState>>,
) -> Result<String, String> {
    start_managed_service(Arc::clone(&app_state), module, custom_command)
}

#[tauri::command]
fn stop_service(module: String, app_state: State<'_, Arc<AppState>>) -> Result<String, String> {
    stop_managed_service(&app_state, &module)
}

#[tauri::command]
fn get_default_command(module: String) -> String {
    default_service_command(&module)
}

#[tauri::command]
fn get_service_logs(module: String, app_state: State<'_, Arc<AppState>>) -> Vec<String> {
    read_service_logs(&app_state, &module)
}

#[tauri::command]
fn get_app_logs(app_state: State<'_, Arc<AppState>>) -> Vec<AppLogEntry> {
    app_state
        .logs
        .lock()
        .map(|l| l.iter().cloned().collect())
        .unwrap_or_default()
}

#[tauri::command]
fn clear_app_logs(app_state: State<'_, Arc<AppState>>) {
    if let Ok(mut logs) = app_state.logs.lock() {
        logs.clear();
    }
}

#[tauri::command]
fn save_cron_jobs(
    jobs: Vec<CronJob>,
    app_state: State<'_, Arc<AppState>>,
) -> Result<Vec<CronJob>, String> {
    {
        let mut cfg = app_state.config.lock().map_err(|e| e.to_string())?;
        cfg.cron_jobs = jobs.clone();
    }
    app_state.save_config()?;
    Ok(jobs)
}

#[tauri::command]
fn validate_cron(expression: String) -> cron::CronValidation {
    cron::validate_and_preview(&expression)
}

#[tauri::command]
fn run_cron_job_now(
    job_id: String,
    app_state: State<'_, Arc<AppState>>,
) -> Result<CronJob, String> {
    let command = {
        let cfg = app_state.config.lock().map_err(|e| e.to_string())?;
        cfg.cron_jobs
            .iter()
            .find(|j| j.id == job_id)
            .map(|j| j.command.clone())
            .ok_or_else(|| "Cron job not found".to_string())?
    };

    let (ok, output) = cron::run_shell_command(&command);
    let now_str = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let status = if ok { "Success" } else { "Failed" }.to_string();

    let updated = {
        let mut cfg = app_state.config.lock().map_err(|e| e.to_string())?;
        let job = cfg
            .cron_jobs
            .iter_mut()
            .find(|j| j.id == job_id)
            .ok_or_else(|| "Cron job not found".to_string())?;
        job.last_run = Some(now_str);
        job.last_status = Some(status.clone());
        job.last_output = Some(output.clone());
        job.clone()
    };
    app_state.save_config()?;
    app_state.push_log("INFO", "cron", format!("Ran '{}': {status}", updated.name));
    Ok(updated)
}

#[tauri::command]
fn http_serve_add(
    path: String,
    port: u16,
    app_state: State<'_, Arc<AppState>>,
    http_mgr: State<'_, Arc<HttpServeManager>>,
) -> Result<HttpServerStatus, String> {
    let id = Uuid::new_v4().to_string();
    let status = http_mgr.start_server(id.clone(), path.clone(), port)?;
    {
        let mut cfg = app_state.config.lock().map_err(|e| e.to_string())?;
        cfg.http_serve_dirs.insert(
            0,
            HttpServeEntry {
                id,
                path,
                port: status.port,
            },
        );
    }
    app_state.save_config()?;
    app_state.push_log("INFO", "http-serve", format!("Serving {} at {}", status.path, status.url));
    Ok(status)
}

#[tauri::command]
fn http_serve_toggle(
    id: String,
    start: bool,
    app_state: State<'_, Arc<AppState>>,
    http_mgr: State<'_, Arc<HttpServeManager>>,
) -> Result<Vec<HttpServerStatus>, String> {
    if start {
        let entry = {
            let cfg = app_state.config.lock().map_err(|e| e.to_string())?;
            cfg.http_serve_dirs
                .iter()
                .find(|e| e.id == id)
                .cloned()
                .ok_or_else(|| "Entry not found".to_string())?
        };
        let status = http_mgr.start_server(entry.id, entry.path, entry.port)?;
        app_state.push_log("INFO", "http-serve", format!("Started {}", status.url));
    } else {
        http_mgr.stop_server(&id);
        app_state.push_log("INFO", "http-serve", format!("Stopped server {id}"));
    }
    Ok(http_mgr.statuses())
}

#[tauri::command]
fn http_serve_remove(
    id: String,
    app_state: State<'_, Arc<AppState>>,
    http_mgr: State<'_, Arc<HttpServeManager>>,
) -> Result<(), String> {
    http_mgr.stop_server(&id);
    {
        let mut cfg = app_state.config.lock().map_err(|e| e.to_string())?;
        cfg.http_serve_dirs.retain(|e| e.id != id);
    }
    app_state.save_config()?;
    Ok(())
}

#[tauri::command]
fn http_serve_statuses(http_mgr: State<'_, Arc<HttpServeManager>>) -> Vec<HttpServerStatus> {
    http_mgr.statuses()
}

#[tauri::command]
fn tool_hash(input: String) -> HashOutput {
    compute_hashes(&input)
}

#[tauri::command]
fn tool_base64_encode(input: String) -> String {
    base64_encode_str(&input)
}

#[tauri::command]
fn tool_base64_decode(input: String) -> Result<String, String> {
    base64_decode_str(&input)
}

#[tauri::command]
fn tool_uuids(count: usize) -> Vec<String> {
    generate_uuids(count)
}

#[tauri::command]
fn tool_token(length: usize, symbols: bool) -> String {
    generate_token(length, symbols)
}

#[tauri::command]
fn tool_file_info(path: String) -> Result<FileInspectorResult, String> {
    inspect_file(&path)
}

#[tauri::command]
fn tool_list_ports() -> Vec<ListeningPortInfo> {
    list_listening_ports()
}

#[tauri::command]
fn tool_query_port(port: String) -> Result<Vec<ListeningPortInfo>, String> {
    query_port_pids_lsof(&port)
}

#[tauri::command]
fn tool_kill_pid(pid: u32, app_state: State<'_, Arc<AppState>>) -> Result<String, String> {
    let res = kill_process_pid(pid)?;
    app_state.push_log("WARN", "port-inspector", &res);
    Ok(res)
}

#[tauri::command]
fn save_favorite_tools(
    favorites: Vec<String>,
    app_state: State<'_, Arc<AppState>>,
) -> Result<(), String> {
    {
        let mut cfg = app_state.config.lock().map_err(|e| e.to_string())?;
        cfg.favorite_tools = favorites;
    }
    app_state.save_config()
}

#[tauri::command]
fn exit_app(app: AppHandle, http_mgr: State<'_, Arc<HttpServeManager>>) {
    http_mgr.stop_all();
    app.exit(0);
}

pub fn run() {
    let screenshot_arg = parse_screenshot_arg();
    let is_screenshot = screenshot_arg.is_some();
    let shot_state = ScreenshotState {
        target_path: Arc::new(Mutex::new(screenshot_arg)),
    };
    let app_state = Arc::new(AppState::load());
    let http_mgr = Arc::new(HttpServeManager::new());

    tauri::Builder::default()
        .manage(shot_state)
        .manage(app_state)
        .manage(http_mgr)
        .invoke_handler(tauri::generate_handler![
            get_launch_options,
            capture_screenshot_and_exit,
            get_app_state,
            update_setup_config,
            save_startup_groups,
            save_hosts,
            preview_vhost,
            get_system_hosts,
            preview_merged_hosts,
            get_installed_versions,
            rescan_versions,
            poll_fast_status_cmd,
            set_module_env_cmd,
            set_version_alias_cmd,
            add_custom_dir,
            fetch_online_versions,
            install_online_version,
            get_download_tasks,
            uninstall_downloaded_version,
            save_projects,
            open_folder_path,
            open_in_terminal,
            open_in_vscode,
            start_service,
            stop_service,
            get_default_command,
            get_service_logs,
            get_app_logs,
            clear_app_logs,
            save_cron_jobs,
            validate_cron,
            run_cron_job_now,
            http_serve_add,
            http_serve_toggle,
            http_serve_remove,
            http_serve_statuses,
            tool_hash,
            tool_base64_encode,
            tool_base64_decode,
            tool_uuids,
            tool_token,
            tool_file_info,
            tool_list_ports,
            tool_query_port,
            tool_kill_pid,
            save_favorite_tools,
            exit_app,
        ])
        .setup(move |app| {
            create_main_window(app.handle(), is_screenshot)?;

            if is_screenshot {
                let handle = app.handle().clone();
                thread::spawn(move || {
                    thread::sleep(Duration::from_secs(20));
                    eprintln!("Screenshot timeout reached; exiting.");
                    handle.exit(1);
                });
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
