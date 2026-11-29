use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HttpServerStatus {
    pub id: String,
    pub path: String,
    pub port: u16,
    pub running: bool,
    pub url: String,
}

struct ServerHandle {
    path: String,
    port: u16,
    stop_flag: Arc<AtomicBool>,
}

pub struct HttpServeManager {
    servers: Mutex<HashMap<String, ServerHandle>>,
}

impl HttpServeManager {
    pub fn new() -> Self {
        Self {
            servers: Mutex::new(HashMap::new()),
        }
    }

    pub fn start_server(&self, id: String, dir_path: String, preferred_port: u16) -> Result<HttpServerStatus, String> {
        let root = PathBuf::from(&dir_path);
        if !root.is_dir() {
            return Err(format!("Directory does not exist: {dir_path}"));
        }

        self.stop_server(&id);

        let start_port = if preferred_port == 0 { 8080 } else { preferred_port };
        let mut bound = None;
        let mut actual_port = start_port;

        for offset in 0..50u16 {
            let candidate = start_port.saturating_add(offset);
            if let Ok(listener) = TcpListener::bind(("127.0.0.1", candidate)) {
                actual_port = candidate;
                bound = Some(listener);
                break;
            }
        }

        let listener = bound.ok_or_else(|| "No available local port found".to_string())?;
        let _ = listener.set_nonblocking(true);
        let stop_flag = Arc::new(AtomicBool::new(false));
        let thread_stop = Arc::clone(&stop_flag);
        let serve_root = root.clone();

        thread::spawn(move || {
            while !thread_stop.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let req_root = serve_root.clone();
                        thread::spawn(move || handle_client(stream, &req_root));
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(50));
                    }
                    Err(_) => break,
                }
            }
        });

        let mut servers = self.servers.lock().map_err(|e| e.to_string())?;
        servers.insert(
            id.clone(),
            ServerHandle {
                path: dir_path.clone(),
                port: actual_port,
                stop_flag,
            },
        );

        Ok(HttpServerStatus {
            id,
            path: dir_path,
            port: actual_port,
            running: true,
            url: format!("http://127.0.0.1:{actual_port}"),
        })
    }

    pub fn stop_server(&self, id: &str) {
        if let Ok(mut servers) = self.servers.lock() {
            if let Some(handle) = servers.remove(id) {
                handle.stop_flag.store(true, Ordering::Relaxed);
            }
        }
    }

    pub fn stop_all(&self) {
        if let Ok(mut servers) = self.servers.lock() {
            for (_, handle) in servers.drain() {
                handle.stop_flag.store(true, Ordering::Relaxed);
            }
        }
    }

    pub fn statuses(&self) -> Vec<HttpServerStatus> {
        let Ok(servers) = self.servers.lock() else {
            return vec![];
        };
        servers
            .iter()
            .map(|(id, h)| HttpServerStatus {
                id: id.clone(),
                path: h.path.clone(),
                port: h.port,
                running: true,
                url: format!("http://127.0.0.1:{}", h.port),
            })
            .collect()
    }
}

fn handle_client(mut stream: TcpStream, root: &Path) {
    let mut buf = [0u8; 4096];
    let Ok(n) = stream.read(&mut buf) else {
        return;
    };
    if n == 0 {
        return;
    }

    let req = String::from_utf8_lossy(&buf[..n]);
    let first_line = req.lines().next().unwrap_or("");
    let raw_target = first_line.split_whitespace().nth(1).unwrap_or("/");
    let clean_target = raw_target.split('?').next().unwrap_or("/");

    let mut rel = PathBuf::new();
    for comp in Path::new(clean_target.trim_start_matches('/')).components() {
        if let Component::Normal(part) = comp {
            rel.push(part);
        }
    }

    let mut full = root.join(&rel);
    if full.is_dir() {
        let index = full.join("index.html");
        if index.is_file() {
            full = index;
        } else {
            let listing = render_dir_listing(clean_target, &full);
            let _ = write_response(&mut stream, "200 OK", "text/html; charset=utf-8", listing.as_bytes());
            return;
        }
    }

    if full.is_file() {
        if let Ok(bytes) = fs::read(&full) {
            let mime = guess_mime(&full);
            let _ = write_response(&mut stream, "200 OK", mime, &bytes);
            return;
        }
    }

    let body = b"404 Not Found";
    let _ = write_response(&mut stream, "404 Not Found", "text/plain; charset=utf-8", body);
}

fn write_response(stream: &mut TcpStream, status: &str, content_type: &str, body: &[u8]) -> std::io::Result<()> {
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(body)?;
    Ok(())
}

fn render_dir_listing(url_path: &str, dir: &Path) -> String {
    let mut items = String::new();
    if let Ok(entries) = fs::read_dir(dir) {
        let mut names: Vec<(String, bool)> = entries
            .flatten()
            .map(|e| {
                let name = e.file_name().to_string_lossy().to_string();
                let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
                (name, is_dir)
            })
            .collect();
        names.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

        let base = url_path.trim_end_matches('/');
        for (name, is_dir) in names {
            let suffix = if is_dir { "/" } else { "" };
            items.push_str(&format!(
                "<li><a href=\"{base}/{name}{suffix}\">{name}{suffix}</a></li>"
            ));
        }
    }
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>Index of {url_path}</title><style>body{{font-family:system-ui,sans-serif;padding:24px;background:#f4f8fd;color:#193252}}ul{{line-height:1.8}}a{{color:#1573e6;text-decoration:none}}</style></head><body><h2>Index of {url_path}</h2><ul>{items}</ul></body></html>"
    )
}

fn guess_mime(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase().as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "application/javascript; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "txt" | "md" | "log" => "text/plain; charset=utf-8",
        "wasm" => "application/wasm",
        _ => "application/octet-stream",
    }
}
