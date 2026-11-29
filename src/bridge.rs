use serde_json::{json, Value};
use std::collections::VecDeque;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const DEFAULT_PORT: u16 = 21337;
const PORT_TRIES: u16 = 12;

pub struct BridgeCommand {
    pub action: String,
    pub args: Value,
    pub reply: mpsc::Sender<Result<Value, String>>,
}

struct Shared {
    snapshot: Mutex<String>,
    commands: Mutex<VecDeque<BridgeCommand>>,
    token: String,
}

#[derive(Clone)]
pub struct BridgeHandle {
    url: String,
    shared: Arc<Shared>,
}

impl BridgeHandle {
    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn publish(&self, snapshot: String) {
        if let Ok(mut current) = self.shared.snapshot.lock() {
            *current = snapshot;
        }
    }

    pub fn drain(&self) -> Vec<BridgeCommand> {
        match self.shared.commands.lock() {
            Ok(mut queue) => queue.drain(..).collect(),
            Err(_) => Vec::new(),
        }
    }
}

pub fn start(config_path: &Path) -> Result<BridgeHandle, String> {
    let mut bound = None;
    for offset in 0..PORT_TRIES {
        let port = DEFAULT_PORT + offset;
        if let Ok(listener) = TcpListener::bind(("127.0.0.1", port)) {
            bound = Some((listener, port));
            break;
        }
    }
    let (listener, port) = bound.ok_or_else(|| {
        format!(
            "Could not bind the agent bridge on ports {DEFAULT_PORT}-{}.",
            DEFAULT_PORT + PORT_TRIES - 1
        )
    })?;
    let url = format!("http://127.0.0.1:{port}");
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let token = format!("{:x}{:x}", nanos, std::process::id());
    let shared = Arc::new(Shared {
        snapshot: Mutex::new("{}".to_string()),
        commands: Mutex::new(VecDeque::new()),
        token: token.clone(),
    });
    let handle = BridgeHandle {
        url: url.clone(),
        shared: Arc::clone(&shared),
    };
    let server_url = url.clone();

    if let Some(parent) = config_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let info = json!({
        "app": "Mindle",
        "version": env!("CARGO_PKG_VERSION"),
        "url": url,
        "token": token,
        "pid": std::process::id(),
    });
    let _ = fs::write(config_path, serde_json::to_string_pretty(&info).unwrap_or_default());

    thread::Builder::new()
        .name("mindle-bridge".into())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                let shared = Arc::clone(&shared);
                let url = server_url.clone();
                let _ = thread::Builder::new()
                    .name("mindle-bridge-request".into())
                    .spawn(move || handle_connection(stream, shared, url));
            }
        })
        .map_err(|e| format!("Could not start the agent bridge: {e}"))?;

    Ok(handle)
}

fn handle_connection(mut stream: TcpStream, shared: Arc<Shared>, url: String) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(12)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(12)));
    let request = match read_request(&mut stream) {
        Ok(request) => request,
        Err(err) => {
            let _ = write_json(&mut stream, 400, &json!({ "ok": false, "error": err }));
            return;
        }
    };

    if request.method == "OPTIONS" {
        let _ = write_response(&mut stream, 204, "No Content", "");
        return;
    }

    if request.token != shared.token {
        let _ = write_json(
            &mut stream,
            401,
            &json!({ "ok": false, "error": "Missing or invalid Mindle bridge token." }),
        );
        return;
    }

    match (request.method.as_str(), request.path.as_str()) {
        ("GET", "/v1/health") => {
            let _ = write_json(
                &mut stream,
                200,
                &json!({
                    "ok": true,
                    "app": "Mindle",
                    "version": env!("CARGO_PKG_VERSION"),
                    "url": url,
                }),
            );
        }
        ("GET", "/v1/plan") => {
            let snapshot = shared
                .snapshot
                .lock()
                .map(|s| s.clone())
                .unwrap_or_else(|_| "{}".to_string());
            let _ = write_response(&mut stream, 200, "OK", &snapshot);
        }
        ("POST", "/v1/command") => {
            let value: Value = match serde_json::from_slice(&request.body) {
                Ok(value) => value,
                Err(err) => {
                    let _ = write_json(
                        &mut stream,
                        400,
                        &json!({ "ok": false, "error": format!("Invalid JSON: {err}") }),
                    );
                    return;
                }
            };
            let action = value
                .get("action")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            if action.is_empty() {
                let _ = write_json(
                    &mut stream,
                    400,
                    &json!({ "ok": false, "error": "Missing action." }),
                );
                return;
            }
            let args = value.get("args").cloned().unwrap_or_else(|| json!({}));
            let (tx, rx) = mpsc::channel();
            if let Ok(mut queue) = shared.commands.lock() {
                queue.push_back(BridgeCommand {
                    action,
                    args,
                    reply: tx,
                });
            } else {
                let _ = write_json(
                    &mut stream,
                    503,
                    &json!({ "ok": false, "error": "Bridge queue is unavailable." }),
                );
                return;
            }
            match rx.recv_timeout(Duration::from_secs(10)) {
                Ok(Ok(result)) => {
                    let _ = write_json(&mut stream, 200, &json!({ "ok": true, "result": result }));
                }
                Ok(Err(err)) => {
                    let _ = write_json(&mut stream, 200, &json!({ "ok": false, "error": err }));
                }
                Err(_) => {
                    let _ = write_json(
                        &mut stream,
                        504,
                        &json!({
                            "ok": false,
                            "error": "Mindle did not respond. Is the desktop app open?"
                        }),
                    );
                }
            }
        }
        _ => {
            let _ = write_json(
                &mut stream,
                404,
                &json!({ "ok": false, "error": "Unknown bridge endpoint." }),
            );
        }
    }
}

struct Request {
    method: String,
    path: String,
    token: String,
    body: Vec<u8>,
}

fn read_request(stream: &mut TcpStream) -> Result<Request, String> {
    let mut data = Vec::new();
    let mut buffer = [0_u8; 4096];
    let header_end = loop {
        let read = stream
            .read(&mut buffer)
            .map_err(|e| format!("Could not read request: {e}"))?;
        if read == 0 {
            return Err("Connection closed before headers.".into());
        }
        data.extend_from_slice(&buffer[..read]);
        if data.len() > 1_048_576 {
            return Err("Request is too large.".into());
        }
        if let Some(pos) = data.windows(4).position(|window| window == b"\r\n\r\n") {
            break pos;
        }
    };

    let header_text = String::from_utf8_lossy(&data[..header_end]).to_string();
    let mut lines = header_text.lines();
    let request_line = lines.next().ok_or_else(|| "Missing request line.".to_string())?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_string();
    let path = parts.next().unwrap_or("/").to_string();
    let mut content_length = 0_usize;
    let mut token = String::new();
    for line in lines {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        match name.trim().to_ascii_lowercase().as_str() {
            "content-length" => content_length = value.trim().parse().unwrap_or(0),
            "x-mindle-token" => token = value.trim().to_string(),
            "authorization" => {
                token = value
                    .trim()
                    .strip_prefix("Bearer ")
                    .unwrap_or(value.trim())
                    .to_string();
            }
            _ => {}
        }
    }
    let body_start = header_end + 4;
    while data.len() < body_start + content_length {
        let read = stream
            .read(&mut buffer)
            .map_err(|e| format!("Could not read request body: {e}"))?;
        if read == 0 {
            break;
        }
        data.extend_from_slice(&buffer[..read]);
        if data.len() > 8 * 1_048_576 {
            return Err("Request body is too large.".into());
        }
    }
    let body = data[body_start..data.len().min(body_start + content_length)].to_vec();
    Ok(Request {
        method,
        path,
        token,
        body,
    })
}

fn write_json(stream: &mut TcpStream, status: u16, value: &Value) -> std::io::Result<()> {
    let body = serde_json::to_string(value).unwrap_or_else(|_| "{}".into());
    let reason = match status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        404 => "Not Found",
        503 => "Service Unavailable",
        504 => "Gateway Timeout",
        _ => "Error",
    };
    write_response(stream, status, reason, &body)
}

fn write_response(
    stream: &mut TcpStream,
    status: u16,
    reason: &str,
    body: &str,
) -> std::io::Result<()> {
    let response = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.as_bytes().len()
    );
    stream.write_all(response.as_bytes())?;
    stream.flush()
}
