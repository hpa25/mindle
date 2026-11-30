use serde_json::{json, Value};
use std::io::{self, BufRead, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::time::Duration;

fn main() {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else {
            break;
        };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let request: Value = match serde_json::from_str(line) {
            Ok(value) => value,
            Err(err) => {
                let response = json!({
                    "jsonrpc": "2.0",
                    "id": Value::Null,
                    "error": { "code": -32700, "message": format!("Parse error: {err}") }
                });
                let _ = writeln!(stdout, "{response}");
                let _ = stdout.flush();
                continue;
            }
        };
        let id = request.get("id").cloned();
        let method = request
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let params = request
            .get("params")
            .cloned()
            .unwrap_or_else(|| json!({}));

        let response = match method {
            "initialize" => {
                let protocol = params
                    .get("protocolVersion")
                    .and_then(Value::as_str)
                    .unwrap_or("2024-11-05");
                Some(json!({
                    "jsonrpc": "2.0",
                    "id": id.clone().unwrap_or(Value::Null),
                    "result": {
                        "protocolVersion": protocol,
                        "capabilities": { "tools": {} },
                        "serverInfo": {
                            "name": "mindle",
                            "version": env!("CARGO_PKG_VERSION")
                        },
                        "instructions": "Mindle is the user's local project map. Call mindle_get_plan before making changes. Use mindle_get_notes for full note bodies. Use mindle_replace_plan to show a complete ideation map, task tree and notes, or add/update individual tasks, ideas and notes. Use mindle_focus to bring the relevant item to the user's screen."
                    }
                }))
            }
            "notifications/initialized" => None,
            "ping" => Some(json!({
                "jsonrpc": "2.0",
                "id": id.clone().unwrap_or(Value::Null),
                "result": {}
            })),
            "tools/list" => Some(json!({
                "jsonrpc": "2.0",
                "id": id.clone().unwrap_or(Value::Null),
                "result": { "tools": tools() }
            })),
            "tools/call" => {
                let name = params
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let args = params
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                let result = call_tool(name, args);
                let (text, is_error) = match result {
                    Ok(value) => (serde_json::to_string_pretty(&value).unwrap_or_default(), false),
                    Err(err) => (err, true),
                };
                Some(json!({
                    "jsonrpc": "2.0",
                    "id": id.clone().unwrap_or(Value::Null),
                    "result": {
                        "content": [{ "type": "text", "text": text }],
                        "isError": is_error
                    }
                }))
            }
            _ => Some(json!({
                "jsonrpc": "2.0",
                "id": id.clone().unwrap_or(Value::Null),
                "error": { "code": -32601, "message": format!("Unknown method: {method}") }
            })),
        };

        if let Some(response) = response {
            let _ = writeln!(stdout, "{response}");
            let _ = stdout.flush();
        }
    }
}

fn call_tool(name: &str, args: Value) -> Result<Value, String> {
    let action = name.strip_prefix("mindle_").unwrap_or(name);
    let response = bridge_command(action, args)?;
    if response.get("ok").and_then(Value::as_bool).unwrap_or(false) {
        Ok(response.get("result").cloned().unwrap_or(Value::Null))
    } else {
        Err(response
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("Mindle rejected the command.")
            .to_string())
    }
}

fn bridge_command(action: &str, args: Value) -> Result<Value, String> {
    let body = json!({ "action": action, "args": args }).to_string();
    bridge_request("POST", "/v1/command", Some(&body))
}

fn bridge_request(method: &str, path: &str, body: Option<&str>) -> Result<Value, String> {
    let base = bridge_url();
    let token = bridge_token();
    let authority = base
        .strip_prefix("http://")
        .ok_or_else(|| format!("Unsupported bridge URL: {base}"))?;
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) => (
            host.to_string(),
            port.parse::<u16>()
                .map_err(|_| format!("Invalid bridge port in {base}"))?,
        ),
        None => (authority.to_string(), 80),
    };
    let mut stream = TcpStream::connect((host.as_str(), port)).map_err(|_| {
        format!(
            "Could not reach Mindle at {base}. Open the Mindle desktop app first; the agent bridge starts with it."
        )
    })?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(15)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(15)));
    let body = body.unwrap_or("");
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: {host}:{port}\r\nContent-Type: application/json\r\nX-Mindle-Token: {token}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.as_bytes().len()
    );
    stream
        .write_all(request.as_bytes())
        .map_err(|e| format!("Could not send to Mindle: {e}"))?;
    stream.flush().ok();
    let mut raw = String::new();
    stream
        .read_to_string(&mut raw)
        .map_err(|e| format!("Could not read from Mindle: {e}"))?;
    let (headers, body) = raw
        .split_once("\r\n\r\n")
        .ok_or_else(|| "Mindle returned an invalid HTTP response.".to_string())?;
    let status = headers
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|code| code.parse::<u16>().ok())
        .unwrap_or(0);
    let value: Value = serde_json::from_str(body)
        .map_err(|e| format!("Mindle returned invalid JSON (HTTP {status}): {e}"))?;
    Ok(value)
}

fn bridge_url() -> String {
    if let Ok(url) = std::env::var("MINDLE_BRIDGE_URL") {
        if !url.trim().is_empty() {
            return url.trim().trim_end_matches('/').to_string();
        }
    }
    let path = app_data_dir().join("bridge.json");
    if let Ok(text) = std::fs::read_to_string(path) {
        if let Ok(value) = serde_json::from_str::<Value>(&text) {
            if let Some(url) = value.get("url").and_then(Value::as_str) {
                if !url.trim().is_empty() {
                    return url.trim().trim_end_matches('/').to_string();
                }
            }
        }
    }
    "http://127.0.0.1:21337".to_string()
}

fn bridge_token() -> String {
    if let Ok(token) = std::env::var("MINDLE_BRIDGE_TOKEN") {
        if !token.trim().is_empty() {
            return token.trim().to_string();
        }
    }
    let path = app_data_dir().join("bridge.json");
    if let Ok(text) = std::fs::read_to_string(path) {
        if let Ok(value) = serde_json::from_str::<Value>(&text) {
            if let Some(token) = value.get("token").and_then(Value::as_str) {
                return token.to_string();
            }
        }
    }
    String::new()
}

fn app_data_dir() -> PathBuf {
    if let Some(base) = std::env::var_os("APPDATA") {
        PathBuf::from(base).join("Mindle")
    } else {
        PathBuf::from(".mindle")
    }
}

fn tools() -> Vec<Value> {
    vec![
        json!({
            "name": "mindle_get_plan",
            "description": "Read the current Mindle project: project title, task tree with IDs, idea map with links, note summaries, and summary counts. Call this before changing anything.",
            "inputSchema": { "type": "object", "properties": {} }
        }),
        json!({
            "name": "mindle_get_notes",
            "description": "Read every Mindle note with its full body, title, pin state and timestamps.",
            "inputSchema": { "type": "object", "properties": {} }
        }),
        json!({
            "name": "mindle_status",
            "description": "Check whether the Mindle desktop bridge is reachable and return the current project summary.",
            "inputSchema": { "type": "object", "properties": {} }
        }),
        json!({
            "name": "mindle_set_project",
            "description": "Rename the current Mindle project root.",
            "inputSchema": {
                "type": "object",
                "properties": { "title": { "type": "string" } },
                "required": ["title"]
            }
        }),
        json!({
            "name": "mindle_add_task",
            "description": "Add a task under an existing task, or under the project root when parent_id is omitted.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "title": { "type": "string" },
                    "parent_id": { "type": "string" },
                    "done": { "type": "boolean" },
                    "color": { "type": "string", "description": "Optional #rrggbb color." }
                },
                "required": ["title"]
            }
        }),
        json!({
            "name": "mindle_update_task",
            "description": "Rename, color, or mark a task complete/incomplete. Completing a parent completes its subtree.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "string" },
                    "title": { "type": "string" },
                    "done": { "type": "boolean" },
                    "color": { "type": "string" }
                },
                "required": ["id"]
            }
        }),
        json!({
            "name": "mindle_delete_task",
            "description": "Delete a task and its subtree. The project root cannot be deleted.",
            "inputSchema": {
                "type": "object",
                "properties": { "id": { "type": "string" } },
                "required": ["id"]
            }
        }),
        json!({
            "name": "mindle_add_idea",
            "description": "Add an idea node with an optional note, color and links to existing idea IDs.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "title": { "type": "string" },
                    "note": { "type": "string" },
                    "color": { "type": "string" },
                    "links": { "type": "array", "items": { "type": "string" } }
                },
                "required": ["title"]
            }
        }),
        json!({
            "name": "mindle_update_idea",
            "description": "Update an idea's title, note, color, or replace its links with the supplied idea IDs.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "string" },
                    "title": { "type": "string" },
                    "note": { "type": "string" },
                    "color": { "type": "string" },
                    "links": { "type": "array", "items": { "type": "string" } }
                },
                "required": ["id"]
            }
        }),
        json!({
            "name": "mindle_link_ideas",
            "description": "Connect two idea nodes.",
            "inputSchema": {
                "type": "object",
                "properties": { "a": { "type": "string" }, "b": { "type": "string" } },
                "required": ["a", "b"]
            }
        }),
        json!({
            "name": "mindle_unlink_ideas",
            "description": "Remove the connection between two idea nodes.",
            "inputSchema": {
                "type": "object",
                "properties": { "a": { "type": "string" }, "b": { "type": "string" } },
                "required": ["a", "b"]
            }
        }),
        json!({
            "name": "mindle_delete_idea",
            "description": "Delete an idea node and all of its connections.",
            "inputSchema": {
                "type": "object",
                "properties": { "id": { "type": "string" } },
                "required": ["id"]
            }
        }),
        json!({
            "name": "mindle_add_note",
            "description": "Create a note with a title and optional body, color and pinned state.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "title": { "type": "string" },
                    "body": { "type": "string" },
                    "color": { "type": "string" },
                    "pinned": { "type": "boolean" }
                },
                "required": ["title"]
            }
        }),
        json!({
            "name": "mindle_update_note",
            "description": "Update a note's title, body, color or pinned state.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "string" },
                    "title": { "type": "string" },
                    "body": { "type": "string" },
                    "color": { "type": "string" },
                    "pinned": { "type": "boolean" }
                },
                "required": ["id"]
            }
        }),
        json!({
            "name": "mindle_delete_note",
            "description": "Delete a note.",
            "inputSchema": {
                "type": "object",
                "properties": { "id": { "type": "string" } },
                "required": ["id"]
            }
        }),
        json!({
            "name": "mindle_replace_plan",
            "description": "Replace both the task tree and idea map with a complete project plan, optionally replacing notes too. Best for showing a fresh ideation map plus actionable tasks. Task IDs and idea IDs are optional stable keys used by idea links.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project": { "type": "string" },
                    "tasks": {
                        "type": "array",
                        "items": { "$ref": "#/$defs/task" }
                    },
                    "ideas": {
                        "type": "array",
                        "items": { "$ref": "#/$defs/idea" }
                    },
                    "notes": {
                        "type": "array",
                        "items": { "$ref": "#/$defs/note" }
                    }
                },
                "$defs": {
                    "task": {
                        "type": "object",
                        "properties": {
                            "id": { "type": "string" },
                            "title": { "type": "string" },
                            "done": { "type": "boolean" },
                            "color": { "type": "string" },
                            "children": {
                                "type": "array",
                                "items": { "$ref": "#/$defs/task" }
                            }
                        },
                        "required": ["title"]
                    },
                    "idea": {
                        "type": "object",
                        "properties": {
                            "id": { "type": "string" },
                            "title": { "type": "string" },
                            "note": { "type": "string" },
                            "color": { "type": "string" },
                            "links": {
                                "type": "array",
                                "items": { "type": "string" }
                            }
                        },
                        "required": ["title"]
                    },
                    "note": {
                        "type": "object",
                        "properties": {
                            "id": { "type": "string" },
                            "title": { "type": "string" },
                            "body": { "type": "string" },
                            "color": { "type": "string" },
                            "pinned": { "type": "boolean" }
                        },
                        "required": ["title"]
                    }
                }
            }
        }),
        json!({
            "name": "mindle_focus",
            "description": "Bring Mindle to the foreground and focus a task, idea or note by ID. Use after creating or updating a plan so the user can see it.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "kind": { "type": "string", "enum": ["task", "idea", "note"] },
                    "id": { "type": "string" }
                },
                "required": ["kind"]
            }
        }),
    ]
}
