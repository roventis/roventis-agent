//! Deterministic tool layer: allowlist, sandbox, approvals, audit log, truncated outputs.
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const MAX_OUT: usize = 6000;
pub fn truncate(s: &str) -> String {
    if s.len() <= MAX_OUT {
        s.to_string()
    } else {
        format!(
            "{}\n…[truncated {} chars]",
            &s[..s.floor_char_boundary(MAX_OUT)],
            s.len() - MAX_OUT
        )
    }
}

pub struct ToolDef {
    pub name: &'static str,
    pub approval: bool,
    pub desc: &'static str,
    pub params: &'static str,
}
pub const TOOL_DEFS: &[ToolDef] = &[
    ToolDef {
        name: "shell",
        approval: true,
        desc: "Run shell command (PowerShell on Windows).",
        params: r#"{"command":{"type":"string"},"timeout":{"type":"integer"}}"#,
    },
    ToolDef {
        name: "read_file",
        approval: false,
        desc: "Read text file in workspace.",
        params: r#"{"path":{"type":"string"}}"#,
    },
    ToolDef {
        name: "write_file",
        approval: true,
        desc: "Write/overwrite text file in workspace.",
        params: r#"{"path":{"type":"string"},"content":{"type":"string"}}"#,
    },
    ToolDef {
        name: "patch_file",
        approval: true,
        desc: "Replace exact old_text (once) with new_text.",
        params: r#"{"path":{"type":"string"},"old_text":{"type":"string"},"new_text":{"type":"string"}}"#,
    },
    ToolDef {
        name: "list_files",
        approval: false,
        desc: "List workspace files (capped).",
        params: r#"{"path":{"type":"string"},"recursive":{"type":"boolean"}}"#,
    },
    ToolDef {
        name: "search_files",
        approval: false,
        desc: "Search text in workspace files.",
        params: r#"{"query":{"type":"string"}}"#,
    },
    ToolDef {
        name: "git",
        approval: false,
        desc: "Git status/diff (read-only).",
        params: r#"{"action":{"type":"string","enum":["status","diff"]}}"#,
    },
    ToolDef {
        name: "web_fetch",
        approval: false,
        desc: "Fetch URL as readable text.",
        params: r#"{"url":{"type":"string"}}"#,
    },
    ToolDef {
        name: "web_search",
        approval: false,
        desc: "Web search (DuckDuckGo), titles+URLs.",
        params: r#"{"query":{"type":"string"}}"#,
    },
    ToolDef {
        name: "open_target",
        approval: true,
        desc: "Open URL/file/app with OS handler.",
        params: r#"{"target":{"type":"string"}}"#,
    },
    ToolDef {
        name: "clipboard_read",
        approval: true,
        desc: "Read clipboard text.",
        params: "{}",
    },
    ToolDef {
        name: "clipboard_write",
        approval: true,
        desc: "Write clipboard text.",
        params: r#"{"text":{"type":"string"}}"#,
    },
    ToolDef {
        name: "remember",
        approval: true,
        desc: "Save a memory note (local).",
        params: r#"{"note":{"type":"string"}}"#,
    },
    ToolDef {
        name: "recall",
        approval: false,
        desc: "Read memory notes.",
        params: "{}",
    },
    ToolDef {
        name: "set_reminder",
        approval: false,
        desc: "Reminder in N minutes.",
        params: r#"{"minutes":{"type":"integer"},"text":{"type":"string"}}"#,
    },
    ToolDef {
        name: "weather",
        approval: false,
        desc: "Current weather (wttr.in, needs internet).",
        params: r#"{"place":{"type":"string"}}"#,
    },
    ToolDef {
        name: "pilot_tree",
        approval: false,
        desc: "Pilot: list visible UI elements by name (Windows UIA).",
        params: "{}",
    },
    ToolDef {
        name: "pilot_click",
        approval: true,
        desc: "Pilot: click UI element by exact name.",
        params: r#"{"name":{"type":"string"}}"#,
    },
    ToolDef {
        name: "pilot_type",
        approval: true,
        desc: "Pilot: type into UI element by name. Never passwords/cards.",
        params: r#"{"name":{"type":"string"},"text":{"type":"string"}}"#,
    },
    ToolDef {
        name: "pilot_key",
        approval: true,
        desc: "Pilot: press key (enter, tab, esc, ctrl+s...).",
        params: r#"{"key":{"type":"string"}}"#,
    },
    ToolDef {
        name: "screenshot",
        approval: true,
        desc: "Save screenshot PNG to workspace.",
        params: "{}",
    },
    ToolDef {
        name: "browser_open",
        approval: true,
        desc: "Open visible Chrome/Edge (CDP) and navigate to URL. User can watch/take over.",
        params: r#"{"url":{"type":"string"}}"#,
    },
    ToolDef {
        name: "browser_snapshot",
        approval: false,
        desc: "Snapshot current page: title, URL, clickable elements, text.",
        params: "{}",
    },
    ToolDef {
        name: "browser_click",
        approval: true,
        desc: "Click element by visible text or CSS selector in controlled browser.",
        params: r#"{"text":{"type":"string"},"selector":{"type":"string"}}"#,
    },
    ToolDef {
        name: "browser_type",
        approval: true,
        desc: "Type into field by CSS selector. Refuses password/card/OTP fields.",
        params: r#"{"selector":{"type":"string"},"text":{"type":"string"}}"#,
    },
    ToolDef {
        name: "browser_scroll",
        approval: false,
        desc: "Scroll controlled browser by dy pixels.",
        params: r#"{"dy":{"type":"number"}}"#,
    },
    ToolDef {
        name: "browser_key",
        approval: true,
        desc: "Press key in controlled browser (Enter, Tab, Escape...).",
        params: r#"{"key":{"type":"string"}}"#,
    },
    ToolDef {
        name: "browser_nav",
        approval: false,
        desc: "Browser back/forward/reload/tabs.",
        params: r#"{"action":{"type":"string","enum":["back","forward","reload","tabs"]}}"#,
    },

    ToolDef { name: "obscura_markdown", approval: false,
        desc: "Obscura headless: current page as clean markdown (fast, light pages). Falls back to Chrome snapshot.",
        params: "{}" },
    ToolDef { name: "obscura_links", approval: false,
        desc: "Obscura headless: list links on current page.",
        params: r#"{"limit":{"type":"integer"}}"# },
    ToolDef { name: "obscura_evaluate", approval: true,
        desc: "Obscura headless: run JS expression in page. Approval always.",
        params: r#"{"expression":{"type":"string"}}"# },
    ToolDef { name: "obscura_screenshot", approval: true,
        desc: "Obscura headless: screenshot current page PNG to app-data/screenshots.",
        params: "{}" },
    ToolDef { name: "obscura_pdf", approval: true,
        desc: "Obscura headless: save current page as PDF to app-data/screenshots.",
        params: "{}" },
    ToolDef { name: "obscura_cookies", approval: true,
        desc: "Obscura headless: list cookies for current domain. Approval always; values may be session tokens.",
        params: r#"{"domain":{"type":"string"}}"# },
    ToolDef { name: "obscura_tabs", approval: false,
        desc: "Obscura headless: list/new/switch/close tabs.",
        params: r#"{"action":{"type":"string","enum":["list","new","switch","close"]},"url":{"type":"string"},"tab_id":{"type":"string"}}"# },
    ToolDef { name: "obscura_fill", approval: true,
        desc: "Obscura headless: fill field by selector. Refuses password/card/OTP fields.",
        params: r#"{"selector":{"type":"string"},"value":{"type":"string"}}"# },
    ToolDef { name: "python_plugin", approval: true,
        desc: "Run optional Python plugin from workspace/plugins/<name>.py (JSON stdin). Only if user has Python; approval always.",
        params: r#"{"name":{"type":"string"},"input":{"type":"object"}}"# },
    ToolDef {
        name: "news",
        approval: false,
        desc: "Top news headlines, free RSS no API key. Optional topic.",
        params: r#"{"topic":{"type":"string"}}"#,
    },
    ToolDef {
        name: "pc_status",
        approval: false,
        desc: "PC status detail: CPU/RAM/disk/GPU/uptime/OS/cores. App usage labelled unavailable.",
        params: "{}",
    },
    ToolDef {
        name: "startup_apps",
        approval: false,
        desc: "List startup apps (Windows registry Run keys, read-only).",
        params: "{}",
    },
    ToolDef {
        name: "temp_size",
        approval: false,
        desc: "Temp folder size and file count.",
        params: "{}",
    },
    ToolDef {
        name: "clear_temp",
        approval: true,
        desc: "Delete temp folder contents (locked files skipped). Always asks approval.",
        params: "{}",
    },
    ToolDef {
        name: "close_app",
        approval: true,
        desc: "Close an app by process name, graceful. Always asks approval.",
        params: r#"{"name":{"type":"string"}}"#,
    },
    ToolDef {
        name: "screen_explain",
        approval: true,
        desc: "Screenshot + explain via LOCAL vision endpoint only; labelled unavailable otherwise, never cloud.",
        params: r#"{"prompt":{"type":"string"}}"#,
    },
    ToolDef {
        name: "set_timer",
        approval: false,
        desc: "Set a timer/alarm in N seconds with a label.",
        params: r#"{"seconds":{"type":"integer"},"label":{"type":"string"}}"#,
    },
    ToolDef {
        name: "list_routines",
        approval: false,
        desc: "List routines (when I say X, do Y).",
        params: "{}",
    },
    ToolDef {
        name: "add_routine",
        approval: true,
        desc: "Add routine: trigger phrase -> action.",
        params: r#"{"trigger":{"type":"string"},"action":{"type":"string"}}"#,
    },
    ToolDef {
        name: "delete_routine",
        approval: true,
        desc: "Delete a routine by trigger phrase. Always asks approval.",
        params: r#"{"trigger":{"type":"string"}}"#,
    },
];

pub fn tool_def(name: &str) -> Option<&'static ToolDef> {
    TOOL_DEFS.iter().find(|t| t.name == name)
}
pub fn needs_approval(name: &str, auto_approve: bool) -> bool {
    !auto_approve && tool_def(name).map(|t| t.approval).unwrap_or(true)
}
pub fn tool_schemas(allowed: &[&str]) -> Vec<Value> {
    allowed
        .iter()
        .filter_map(|n| tool_def(n))
        .map(|t| {
            json!({
                "type": "function",
                "function": {"name": t.name, "description": t.desc,
                    "parameters": {"type": "object",
                        "properties": serde_json::from_str::<Value>(t.params).unwrap_or(json!({}))}}
            })
        })
        .collect()
}
pub fn describe_call(name: &str, args: &Value) -> String {
    match name {
        "shell" => format!("Run command:\n{}", args["command"].as_str().unwrap_or("")),
        "write_file" | "patch_file" => format!(
            "{name}: {}\n---\n{}",
            args["path"].as_str().unwrap_or(""),
            args["content"]
                .as_str()
                .or_else(|| args["new_text"].as_str())
                .unwrap_or("")
                .chars()
                .take(2000)
                .collect::<String>()
        ),
        "open_target" => format!("Open: {}", args["target"].as_str().unwrap_or("")),
        "pilot_click" => format!("Pilot click: {}", args["name"].as_str().unwrap_or("")),
        "close_app" => format!(
            "Close app (graceful, no force): {}",
            args["name"].as_str().unwrap_or("")
        ),
        "clear_temp" => "Clear temp folder contents (locked/in-use files are skipped)".to_string(),
        "add_routine" => format!(
            "Add routine: when you say \"{}\", do: {}",
            args["trigger"].as_str().unwrap_or(""),
            args["action"].as_str().unwrap_or("")
        ),
        "delete_routine" => format!(
            "Delete routine: \"{}\"",
            args["trigger"].as_str().unwrap_or("")
        ),
        "screen_explain" => {
            "Screenshot + explain via local vision endpoint (never cloud)".to_string()
        }
        "pilot_type" => format!(
            "Pilot type into {}:\n{}",
            args["name"].as_str().unwrap_or(""),
            args["text"].as_str().unwrap_or("")
        ),
        _ => format!(
            "{name}({})",
            serde_json::to_string(args)
                .unwrap_or_default()
                .chars()
                .take(1000)
                .collect::<String>()
        ),
    }
}

/// Sensitive actions always need approval even if auto-approve is on.
pub fn is_sensitive(name: &str, args: &Value) -> bool {
    if matches!(
        name,
        "clear_temp" | "close_app" | "delete_routine" | "obscura_evaluate" | "obscura_cookies"
    ) {
        return true;
    }
    let hay = format!("{name} {}", serde_json::to_string(args).unwrap_or_default()).to_lowercase();
    if name.starts_with("pilot") {
        return [
            "delete",
            "send",
            "buy",
            "install",
            "pay",
            "purchase",
            "uninstall",
            "format ",
        ]
        .iter()
        .any(|w| hay.contains(w));
    }
    if name.starts_with("browser") {
        let url = args["url"].as_str().unwrap_or("");
        return crate::browser::is_sensitive_action(&hay, url);
    }
    if name == "shell" {
        return [
            "remove-item",
            "del ",
            "rm -",
            "rmdir",
            "format ",
            "shutdown",
            "restart-computer",
            "reg delete",
            "net user",
            "invoke-expression",
            "iex ",
            "downloadstring",
        ]
        .iter()
        .any(|w| hay.contains(w));
    }
    false
}

/// SSRF guard: web tools must not reach loopback/private/link-local/metadata hosts.
pub fn is_private_host(host: &str) -> bool {
    let h = host.trim_matches(|c| c == '[' || c == ']').to_lowercase();
    if h == "localhost" || h.ends_with(".local") || h.ends_with(".internal") {
        return true;
    }
    if let Ok(ip) = h.parse::<std::net::IpAddr>() {
        return match ip {
            std::net::IpAddr::V4(v4) => {
                v4.is_private()
                    || v4.is_loopback()
                    || v4.is_link_local()
                    || v4.is_unspecified()
                    || v4.is_broadcast()
            }
            std::net::IpAddr::V6(v6) => {
                v6.is_loopback()
                    || v6.is_unspecified()
                    || (v6.segments()[0] & 0xfe00) == 0xfc00
                    || (v6.segments()[0] & 0xffc0) == 0xfe80
            }
        };
    }
    false
}
pub fn validate_public_url(url: &str) -> Result<(), String> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .ok_or("URL must start with http:// or https://")?;
    let hostport = rest.split('/').next().unwrap_or("");
    let host = hostport
        .rsplit('@')
        .next()
        .unwrap_or(hostport)
        .split(':')
        .next()
        .unwrap_or("");
    if host.is_empty() || is_private_host(host) {
        return Err(format!(
            "Blocked: web tools cannot fetch private/local host '{host}' (SSRF guard)."
        ));
    }
    Ok(())
}
/// Pilot must never type passwords or card numbers.
pub fn looks_like_secret(text: &str) -> bool {
    let digits: String = text.chars().filter(|c| c.is_ascii_digit()).collect();
    let card_like = (13..=19).contains(&digits.len())
        && text
            .chars()
            .all(|c| c.is_ascii_digit() || c == ' ' || c == '-');
    card_like
}

pub struct ToolResult {
    pub ok: bool,
    pub output: String,
}
impl ToolResult {
    fn ok(s: impl Into<String>) -> Self {
        Self {
            ok: true,
            output: s.into(),
        }
    }
    fn err(s: impl Into<String>) -> Self {
        Self {
            ok: false,
            output: s.into(),
        }
    }
    pub fn to_model(&self) -> String {
        truncate(&format!(
            "{}\n{}",
            if self.ok { "OK" } else { "ERROR" },
            self.output
        ))
    }
}

pub fn audit_log(entry: &str) {
    let p = crate::config::app_data_dir().join("audit.log");
    let line = format!(
        "{} {entry}\n",
        chrono::Local::now().format("%Y-%m-%d %H:%M:%S")
    );
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(p)
    {
        let _ = f.write_all(line.as_bytes());
    }
}

pub struct ToolRunner {
    pub root: PathBuf,
    pub cfg: Option<crate::config::Config>,
}

/// Per-tool wall-clock budget. Enforced in `run`: a tool that overruns is
/// cut off and reported as timed out instead of hanging the agent loop.
/// (v1.1.0-notes fix: tool timeouts were advisory only.)
pub fn tool_timeout_secs(name: &str, args: &Value) -> u64 {
    match name {
        // shell carries its own timeout arg; outer budget is that + grace
        "shell" => args["timeout"].as_u64().unwrap_or(120).clamp(1, 900) + 10,
        "web_fetch" | "web_search" | "news" | "weather" => 30,
        n if n.starts_with("browser") => 60,
        n if n.starts_with("obscura") => 90,
        n if n.starts_with("pilot") => 30,
        "clear_temp" | "temp_size" => 120,
        "screen_explain" | "screenshot" => 90,
        _ => 30,
    }
}

impl ToolRunner {
    pub fn new(root: &str) -> Self {
        let root = PathBuf::from(root);
        let root = std::fs::canonicalize(&root).unwrap_or(root);
        Self { root, cfg: None }
    }
    pub fn with_config(cfg: &crate::config::Config) -> Self {
        let mut r = Self::new(&cfg.workspace_root);
        r.cfg = Some(cfg.clone());
        r
    }
    pub fn resolve(&self, path: &str) -> Result<PathBuf, String> {
        let p = Path::new(path);
        let joined = if p.is_absolute() {
            p.to_path_buf()
        } else {
            self.root.join(p)
        };
        // canonicalize existing part to defeat .. and symlinks
        let mut existing = joined.clone();
        let mut suffix = Vec::new();
        while !existing.exists() {
            match existing.file_name() {
                Some(f) => {
                    suffix.push(f.to_os_string());
                    existing.pop();
                }
                None => break,
            }
        }
        let mut resolved = std::fs::canonicalize(&existing).unwrap_or(existing);
        for part in suffix.iter().rev() {
            resolved.push(part);
        }
        if resolved != self.root && !resolved.starts_with(&self.root) {
            return Err(format!(
                "Path outside workspace root ({}): {}. Change workspace root in Settings.",
                self.root.display(),
                resolved.display()
            ));
        }
        Ok(resolved)
    }

    pub async fn run(&self, name: &str, args: &Value) -> ToolResult {
        if tool_def(name).is_none() {
            return ToolResult::err(format!(
                "Unknown tool '{name}'. Available: {}",
                TOOL_DEFS
                    .iter()
                    .map(|t| t.name)
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        if let Some(raw) = args.get("_raw") {
            return ToolResult::err(format!(
                "Malformed tool arguments (not JSON): {}. Re-emit valid JSON.",
                raw.as_str()
                    .unwrap_or("")
                    .chars()
                    .take(300)
                    .collect::<String>()
            ));
        }
        let logged = if matches!(name, "clipboard_write" | "pilot_type" | "remember") {
            "[redacted]".to_string()
        } else {
            serde_json::to_string(args)
                .unwrap_or_default()
                .chars()
                .take(300)
                .collect::<String>()
        };
        audit_log(&format!("tool={name} args={logged}"));
        let budget = std::time::Duration::from_secs(tool_timeout_secs(name, args));
        self.run_with_timeout(name, args, budget).await
    }

    /// Dispatch under a hard deadline. On expiry the dispatch future is
    /// dropped (child processes are kill-on-drop) and a timeout error is
    /// returned to the model instead of hanging.
    pub async fn run_with_timeout(
        &self,
        name: &str,
        args: &Value,
        budget: std::time::Duration,
    ) -> ToolResult {
        match tokio::time::timeout(budget, self.dispatch(name, args)).await {
            Ok(Ok(r)) => r,
            Ok(Err(e)) => ToolResult::err(e),
            Err(_) => {
                audit_log(&format!("tool={name} TIMEOUT after {}s", budget.as_secs()));
                ToolResult::err(format!(
                    "Tool '{name}' timed out after {}s (enforced) and was cut off. \
                     Do not retry the same call unchanged; simplify or ask the user.",
                    budget.as_secs()
                ))
            }
        }
    }

    async fn dispatch(&self, name: &str, a: &Value) -> Result<ToolResult, String> {
        let s = |k: &str| {
            a[k].as_str()
                .map(String::from)
                .ok_or_else(|| format!("Missing required string argument '{k}' for {name}"))
        };
        Ok(match name {
            "shell" => {
                let cmd = s("command")?;
                let timeout = a["timeout"].as_u64().unwrap_or(120).clamp(1, 900);
                let mut c = if cfg!(windows) {
                    let mut c = tokio::process::Command::new("powershell");
                    c.args(["-NoProfile", "-Command", &cmd]);
                    c
                } else {
                    let mut c = tokio::process::Command::new("bash");
                    c.args(["-lc", &cmd]);
                    c
                };
                c.kill_on_drop(true);
                let out = tokio::time::timeout(
                    std::time::Duration::from_secs(timeout),
                    c.current_dir(&self.root).output(),
                )
                .await
                .map_err(|_| format!("Command timed out after {timeout}s"))?
                .map_err(|e| e.to_string())?;
                let mut text = String::from_utf8_lossy(&out.stdout).to_string();
                let err = String::from_utf8_lossy(&out.stderr);
                if !err.trim().is_empty() {
                    text.push_str(&format!("\n[stderr]\n{err}"));
                }
                let code = out.status.code().unwrap_or(-1);
                if code == 0 {
                    ToolResult::ok(format!("exit=0\n{}", text.trim()))
                } else {
                    ToolResult::err(format!("exit={code}\n{}", text.trim()))
                }
            }
            "read_file" => {
                let p = self.resolve(&s("path")?)?;
                ToolResult::ok(std::fs::read_to_string(&p).map_err(|e| e.to_string())?)
            }
            "write_file" => {
                let p = self.resolve(&s("path")?)?;
                if let Some(parent) = p.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                let content = s("content")?;
                std::fs::write(&p, &content).map_err(|e| e.to_string())?;
                ToolResult::ok(format!("Wrote {} ({} chars)", p.display(), content.len()))
            }
            "patch_file" => {
                let p = self.resolve(&s("path")?)?;
                let text = std::fs::read_to_string(&p).map_err(|e| e.to_string())?;
                let (old, new) = (s("old_text")?, s("new_text")?);
                let n = text.matches(&old).count();
                if n != 1 {
                    return Ok(ToolResult::err(format!(
                        "old_text occurs {n} times (need exactly 1); no change."
                    )));
                }
                std::fs::write(&p, text.replacen(&old, &new, 1)).map_err(|e| e.to_string())?;
                ToolResult::ok(format!("Patched {}", p.display()))
            }
            "list_files" => {
                let p = self.resolve(a["path"].as_str().unwrap_or("."))?;
                let recursive = a["recursive"].as_bool().unwrap_or(false);
                let mut items = Vec::new();
                fn walk(dir: &Path, root: &Path, rec: bool, items: &mut Vec<String>) {
                    let Ok(rd) = std::fs::read_dir(dir) else {
                        return;
                    };
                    for e in rd.flatten() {
                        let path = e.path();
                        let fname = e.file_name().to_string_lossy().to_string();
                        if matches!(fname.as_str(), ".git" | ".venv" | "node_modules" | "target") {
                            continue;
                        }
                        let rel = path
                            .strip_prefix(root)
                            .unwrap_or(&path)
                            .display()
                            .to_string();
                        items.push(if path.is_dir() {
                            format!("{rel}/")
                        } else {
                            rel
                        });
                        if items.len() >= 300 {
                            return;
                        }
                        if rec && path.is_dir() {
                            walk(&path, root, rec, items);
                        }
                    }
                }
                walk(&p, &self.root, recursive, &mut items);
                items.sort();
                ToolResult::ok(if items.is_empty() {
                    "(empty)".into()
                } else {
                    items.join("\n")
                })
            }
            "search_files" => {
                let q = s("query")?;
                let mut hits = Vec::new();
                fn search(dir: &Path, root: &Path, q: &str, hits: &mut Vec<String>) {
                    let Ok(rd) = std::fs::read_dir(dir) else {
                        return;
                    };
                    for e in rd.flatten() {
                        if hits.len() >= 60 {
                            return;
                        }
                        let path = e.path();
                        let fname = e.file_name().to_string_lossy().to_string();
                        if matches!(fname.as_str(), ".git" | ".venv" | "node_modules" | "target") {
                            continue;
                        }
                        if path.is_dir() {
                            search(&path, root, q, hits);
                            continue;
                        }
                        if path.metadata().map(|m| m.len()).unwrap_or(0) > 1_000_000 {
                            continue;
                        }
                        if let Ok(text) = std::fs::read_to_string(&path) {
                            for (i, line) in text.lines().enumerate() {
                                if line.contains(q) {
                                    hits.push(format!(
                                        "{}:{}: {}",
                                        path.strip_prefix(root).unwrap_or(&path).display(),
                                        i + 1,
                                        line.trim().chars().take(160).collect::<String>()
                                    ));
                                    if hits.len() >= 60 {
                                        return;
                                    }
                                }
                            }
                        }
                    }
                }
                search(&self.root.clone(), &self.root, &q, &mut hits);
                ToolResult::ok(if hits.is_empty() {
                    "No matches.".into()
                } else {
                    hits.join("\n")
                })
            }
            "git" => {
                let action = s("action")?;
                let args: &[&str] = if action == "diff" {
                    &["diff", "--stat"]
                } else {
                    &["status", "--short", "--branch"]
                };
                let out = tokio::process::Command::new("git")
                    .kill_on_drop(true)
                    .arg("-C")
                    .arg(&self.root)
                    .args(args)
                    .output()
                    .await
                    .map_err(|e| e.to_string())?;
                let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if out.status.success() {
                    ToolResult::ok(if text.is_empty() {
                        "(clean)".into()
                    } else {
                        text
                    })
                } else {
                    ToolResult::err(String::from_utf8_lossy(&out.stderr).trim().to_string())
                }
            }
            "web_fetch" => {
                let url = s("url")?;
                validate_public_url(&url)?;
                let client = reqwest::Client::builder()
                    .redirect(reqwest::redirect::Policy::custom(|attempt| {
                        if attempt
                            .url()
                            .host_str()
                            .map(is_private_host)
                            .unwrap_or(true)
                        {
                            attempt.error("redirect to private host blocked")
                        } else if attempt.previous().len() > 5 {
                            attempt.error("too many redirects")
                        } else {
                            attempt.follow()
                        }
                    }))
                    .build()
                    .map_err(|e| e.to_string())?;
                let resp = client.get(&url).send().await.map_err(|e| e.to_string())?;
                if resp
                    .content_length()
                    .map(|n| n > 2_000_000)
                    .unwrap_or(false)
                {
                    return Ok(ToolResult::err("Response too large (>2MB)."));
                }
                let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
                let html =
                    String::from_utf8_lossy(&bytes[..bytes.len().min(2_000_000)]).to_string();
                ToolResult::ok(html_to_text(&html))
            }
            "web_search" => {
                let q = s("query")?;
                let url = format!("https://html.duckduckgo.com/html/?q={}", url_encode(&q));
                let html = reqwest::Client::new()
                    .get(&url)
                    .header("User-Agent", "RoventisAgent/1.0")
                    .send()
                    .await
                    .map_err(|e| e.to_string())?
                    .text()
                    .await
                    .map_err(|e| e.to_string())?;
                let results = parse_ddg(&html);
                if results.is_empty() {
                    ToolResult::err("No results (search may be rate-limiting).")
                } else {
                    ToolResult::ok(results.join("\n"))
                }
            }
            "open_target" => {
                let target = s("target")?;
                crate::instant::open_target(&target, Some(self))?;
                ToolResult::ok(format!("Opened: {target}"))
            }
            "clipboard_read" => {
                let mut cb = arboard::Clipboard::new().map_err(|e| e.to_string())?;
                ToolResult::ok(cb.get_text().map_err(|e| e.to_string())?)
            }
            "clipboard_write" => {
                let mut cb = arboard::Clipboard::new().map_err(|e| e.to_string())?;
                cb.set_text(s("text")?).map_err(|e| e.to_string())?;
                ToolResult::ok("Clipboard updated.")
            }
            "remember" => {
                crate::extras::remember(&s("note")?)?;
                ToolResult::ok("Saved to memory.")
            }
            "recall" => ToolResult::ok(crate::extras::recall()),
            "set_reminder" => {
                let mins = a["minutes"].as_i64().ok_or("Missing 'minutes'")?;
                crate::extras::add_reminder(mins, &s("text")?)?;
                ToolResult::ok(format!("Reminder set in {mins} min."))
            }
            "weather" => {
                ToolResult::ok(crate::extras::weather(a["place"].as_str().unwrap_or("")).await?)
            }
            "pilot_tree" => ToolResult::ok(crate::pilot::tree()?),
            "pilot_click" => {
                crate::pilot::click(&s("name")?)?;
                ToolResult::ok("Clicked.")
            }
            "pilot_type" => {
                let (n, t) = (s("name")?, s("text")?);
                if ["password", "cvv", "cvc", "pin", "card"]
                    .iter()
                    .any(|w| n.to_lowercase().contains(w))
                    || looks_like_secret(&t)
                {
                    return Ok(ToolResult::err(
                        "Refused: Pilot never types passwords or card numbers. Type it yourself.",
                    ));
                }
                crate::pilot::type_text(&n, &t)?;
                ToolResult::ok("Typed.")
            }
            "pilot_key" => {
                crate::pilot::key(&s("key")?)?;
                ToolResult::ok("Key sent.")
            }
            "screenshot" => {
                let p = self.root.join("screenshot.png");
                crate::pilot::screenshot(&p)?;
                ToolResult::ok(format!("Saved {}", p.display()))
            }

            "news" => ToolResult::ok(crate::v5::fetch_news(a["topic"].as_str()).await?),
            "pc_status" => ToolResult::ok(crate::v5::system_status_detail(&self.root)),
            "startup_apps" => ToolResult::ok(crate::v5::startup_apps()?),
            "temp_size" => ToolResult::ok(crate::v5::temp_size_report()),
            "clear_temp" => ToolResult::ok(crate::v5::clear_temp()?),
            "close_app" => ToolResult::ok(crate::v5::close_app(&s("name")?)?),
            "screen_explain" => {
                let p = self.root.join("screenshot.png");
                crate::pilot::screenshot(&p)?;
                match &self.cfg {
                    None => ToolResult::ok(format!(
                        "Screen explain unavailable: no model config in this context. Screenshot saved: {}",
                        p.display()
                    )),
                    Some(cfg) => match crate::v5::screen_explain_blocker(cfg) {
                        Some(why) => {
                            ToolResult::ok(format!("{why} ({})", p.display()))
                        }
                        None => {
                            let bytes = std::fs::read(&p).map_err(|e| e.to_string())?;
                            let prompt = a["prompt"].as_str().unwrap_or(
                                "Describe what is on this screen, briefly and accurately.",
                            );
                            match crate::llm::LlmClient::new(cfg)
                                .chat_vision(prompt, &crate::llm::base64_encode(&bytes))
                                .await
                            {
                                Ok(text) if !text.trim().is_empty() => {
                                    ToolResult::ok(text)
                                }
                                Ok(_) => ToolResult::ok(format!(
                                    "Screen explain unavailable: local vision endpoint returned nothing (model may not support images). Screenshot saved: {}",
                                    p.display()
                                )),
                                Err(e) => ToolResult::ok(format!(
                                    "Screen explain unavailable: local vision endpoint failed (model may not support images): {e}. Screenshot saved: {}",
                                    p.display()
                                )),
                            }
                        }
                    },
                }
            }
            "set_timer" => {
                let secs = a["seconds"]
                    .as_u64()
                    .filter(|n| *n > 0 && *n <= 7 * 24 * 3600)
                    .ok_or("Missing/invalid 'seconds' (1..604800)")?;
                let label = a["label"].as_str().unwrap_or("Timer");
                crate::extras::add_reminder_seconds(secs, &format!("{label} done"))?;
                ToolResult::ok(format!(
                    "Timer set: {label} in {}.",
                    crate::v5::format_duration(secs)
                ))
            }
            "list_routines" => {
                ToolResult::ok(crate::v5::routines_summary(&crate::v5::load_routines()))
            }
            "add_routine" => {
                let r = crate::v5::add_routine(&s("trigger")?, &s("action")?)?;
                ToolResult::ok(format!(
                    "Routine saved: say \"{}\" to run: {}",
                    r.trigger, r.action
                ))
            }
            "delete_routine" => {
                if crate::v5::delete_routine(&s("trigger")?)? {
                    ToolResult::ok("Routine deleted.")
                } else {
                    ToolResult::err("No routine with that trigger.")
                }
            }
            "browser_open" | "browser_snapshot" | "browser_click" | "browser_type"
            | "browser_scroll" | "browser_key" | "browser_nav" => {
                ToolResult::ok(browser_tool(name, a).await?)
            }
            n if n.starts_with("obscura_") => ToolResult::ok(obscura_tool(name, a).await?),
            "python_plugin" => {
                let cfg = crate::config::Config::load();
                let ws = std::path::PathBuf::from(&cfg.workspace_root);
                let input = serde_json::to_string(&a["input"]).unwrap_or_else(|_| "{}".into());
                ToolResult::ok(
                    crate::plugins::run_plugin(
                        &ws,
                        a["name"].as_str().ok_or("missing name")?,
                        &input,
                    )
                    .await?,
                )
            }
            _ => ToolResult::err(format!("Tool {name} not implemented")),
        })
    }
}

pub fn html_to_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len() / 2);
    let mut in_tag = false;
    let lower = html.to_lowercase();
    let mut skip_until: Option<usize> = None;
    for (i, c) in html.char_indices() {
        if let Some(end) = skip_until {
            if i < end {
                continue;
            } else {
                skip_until = None;
            }
        }
        if c == '<' {
            if lower[i..].starts_with("<script") {
                if let Some(e) = lower[i..].find("</script>") {
                    skip_until = Some(i + e + 9);
                    continue;
                }
            }
            if lower[i..].starts_with("<style") {
                if let Some(e) = lower[i..].find("</style>") {
                    skip_until = Some(i + e + 8);
                    continue;
                }
            }
            in_tag = true;
            out.push(' ');
        } else if c == '>' {
            in_tag = false;
        } else if !in_tag {
            out.push(c);
        }
    }
    let decoded = out
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ");
    decoded.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn url_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            b' ' => "+".into(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

pub fn parse_ddg(html: &str) -> Vec<String> {
    let mut results = Vec::new();
    let mut rest = html;
    while results.len() < 8 {
        let Some(pos) = rest.find("result__a\" href=\"") else {
            break;
        };
        rest = &rest[pos + 17..];
        let Some(end) = rest.find('"') else { break };
        let mut href = rest[..end].replace("&amp;", "&");
        if let Some(u) = href.split("uddg=").nth(1) {
            href = percent_decode(u.split('&').next().unwrap_or(u));
        }
        let Some(gt) = rest.find('>') else { break };
        let Some(lt) = rest[gt..].find("</a>") else {
            break;
        };
        let title = html_to_text(&rest[gt + 1..gt + lt]);
        if !title.is_empty() {
            results.push(format!("- {title}\n  {href}"));
        }
        rest = &rest[gt + lt..];
    }
    results
}
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(n) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(n);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

/// Fallback text protocol for local 8B models without native tool_calls. Never panics.
pub fn parse_text_tool_calls(content: &str) -> (Vec<(String, Value)>, Vec<String>) {
    let mut calls = Vec::new();
    let mut errors = Vec::new();
    let mut candidates: Vec<String> = Vec::new();
    for (open, close) in [
        ("<tool_call>", "</tool_call>"),
        ("```tool", "```"),
        ("```json", "```"),
    ] {
        let mut rest = content;
        while let Some(p) = rest.find(open) {
            rest = &rest[p + open.len()..];
            if let Some(e) = rest.find(close) {
                candidates.push(rest[..e].trim().to_string());
                rest = &rest[e + close.len()..];
            } else {
                break;
            }
        }
    }
    if candidates.is_empty() {
        let t = content.trim();
        if t.starts_with('{') && t.contains("\"tool\"") {
            candidates.push(t.to_string());
        }
    }
    for cand in candidates {
        if !cand.contains("\"tool\"") && !cand.contains("\"name\"") {
            continue;
        }
        let obj: Value = match serde_json::from_str(&cand) {
            Ok(v) => v,
            Err(e) => {
                errors.push(format!(
                    "Malformed tool JSON ({e}): {}",
                    cand.chars().take(200).collect::<String>()
                ));
                continue;
            }
        };
        let name = obj["tool"]
            .as_str()
            .or_else(|| obj["name"].as_str())
            .unwrap_or("");
        let mut args = obj
            .get("arguments")
            .or_else(|| obj.get("args"))
            .or_else(|| obj.get("parameters"))
            .cloned()
            .unwrap_or(json!({}));
        if let Some(s) = args.as_str() {
            match serde_json::from_str::<Value>(s) {
                Ok(v) => args = v,
                Err(_) => {
                    errors.push(format!("Malformed arguments for {name}"));
                    continue;
                }
            }
        }
        if tool_def(name).is_none() {
            errors.push(format!("Unknown tool '{name}'"));
            continue;
        }
        if !args.is_object() {
            errors.push(format!("Arguments for {name} must be a JSON object"));
            continue;
        }
        calls.push((name.to_string(), args));
    }
    (calls, errors)
}

pub const TOOL_PROTOCOL: &str = "To use a tool, emit exactly one block:\n```tool\n{\"tool\": \"<name>\", \"arguments\": { ... }}\n```\nThen stop and wait for the tool result. One tool call per reply. Never invent tool results.";

static BROWSER: tokio::sync::Mutex<Option<crate::browser::Browser>> =
    tokio::sync::Mutex::const_new(None);

static OBSCURA: tokio::sync::Mutex<Option<crate::obscura::Obscura>> =
    tokio::sync::Mutex::const_new(None);

async fn obscura_session(
) -> Result<tokio::sync::MutexGuard<'static, Option<crate::obscura::Obscura>>, String> {
    let cfg = crate::config::Config::load();
    let path = crate::obscura::detect(&cfg.obscura_path).ok_or_else(|| {
        "Obscura not installed (Settings > Browser > Download Obscura)".to_string()
    })?;
    let key = format!(
        "{}|{}|{}",
        path.display(),
        cfg.obscura_stealth,
        cfg.obscura_proxy.trim()
    );
    let mut guard = OBSCURA.lock().await;
    if guard.as_ref().map(|o| o.key.as_str()) != Some(key.as_str()) {
        *guard = Some(
            crate::obscura::Obscura::launch(&path, cfg.obscura_stealth, &cfg.obscura_proxy).await?,
        );
    }
    Ok(guard)
}

async fn obscura_call(tool: &str, args: Value) -> Result<String, String> {
    let mut guard = obscura_session().await?;
    let o = guard.as_mut().unwrap();
    match o.call(tool, args).await {
        Ok(r) => Ok(r),
        Err(e) => {
            *guard = None;
            Err(e)
        } // dead session: next call relaunches
    }
}

async fn obscura_tool(name: &str, a: &Value) -> Result<String, String> {
    let out = match name {
        "obscura_markdown" => obscura_call("browser_markdown", json!({"max_chars": 20000})).await?,
        "obscura_links" => {
            obscura_call(
                "browser_links",
                json!({"limit": a["limit"].as_u64().unwrap_or(100)}),
            )
            .await?
        }
        "obscura_evaluate" => {
            obscura_call(
                "browser_evaluate",
                json!({"expression": a["expression"].as_str().ok_or("missing expression")?}),
            )
            .await?
        }
        "obscura_screenshot" => obscura_call("browser_screenshot", json!({})).await?,
        "obscura_pdf" => obscura_call("browser_pdf", json!({})).await?,
        "obscura_cookies" => {
            obscura_call(
                "browser_get_cookies",
                json!({"domain": a["domain"].as_str().unwrap_or("")}),
            )
            .await?
        }
        "obscura_fill" => {
            let sel = a["selector"].as_str().ok_or("missing selector")?;
            let val = a["value"].as_str().ok_or("missing value")?;
            crate::obscura::guard_fill(sel, val)?;
            obscura_call("browser_fill", json!({"selector": sel, "value": val})).await?
        }
        "obscura_tabs" => match a["action"].as_str().unwrap_or("list") {
            "new" => {
                obscura_call(
                    "browser_tab_new",
                    json!({"url": a["url"].as_str().unwrap_or("about:blank")}),
                )
                .await?
            }
            "switch" => {
                obscura_call(
                    "browser_tab_switch",
                    json!({"tab_id": a["tab_id"].as_str().ok_or("missing tab_id")?}),
                )
                .await?
            }
            "close" => {
                obscura_call(
                    "browser_tab_close",
                    json!({"tab_id": a["tab_id"].as_str().ok_or("missing tab_id")?}),
                )
                .await?
            }
            _ => obscura_call("browser_tab_list", json!({})).await?,
        },
        _ => return Err("unknown obscura tool".into()),
    };
    audit_log(&format!("obscura {name} ok"));
    Ok(truncate(&out))
}

/// Browser tools route by engine setting: auto/obscura try Obscura headless
/// first, fall back to visible Chrome/Edge and SAY SO. chrome = visible only.
async fn browser_tool(name: &str, a: &Value) -> Result<String, String> {
    let cfg = crate::config::Config::load();
    if cfg.browser_engine != "chrome" {
        match obscura_browser_tool(name, a).await {
            Ok(out) => return Ok(out),
            Err(e) => {
                audit_log(&format!("obscura fallback to chrome: {e}"));
                let out = chrome_browser_tool(name, a).await?;
                return Ok(format!(
                    "[Obscura unavailable/failed: {e} — fell back to visible Chrome/Edge]\n{out}"
                ));
            }
        }
    }
    chrome_browser_tool(name, a).await
}

async fn obscura_browser_tool(name: &str, a: &Value) -> Result<String, String> {
    let out = match name {
        "browser_open" => {
            let url = a["url"].as_str().ok_or("missing url")?;
            let nav = obscura_call("browser_navigate", json!({"url": url})).await?;
            let md = obscura_call("browser_markdown", json!({"max_chars": 12000}))
                .await
                .unwrap_or_default();
            if crate::browser::captcha_detected(&md) {
                return Ok("CAPTCHA detected in Obscura — stopped. Switch engine to Chrome and solve it in the visible window.".into());
            }
            format!("[engine: Obscura headless]\n{nav}\n{md}")
        }
        "browser_snapshot" => format!(
            "[engine: Obscura headless]\n{}",
            obscura_call("browser_snapshot", json!({})).await?
        ),
        "browser_click" => {
            if let Some(sel) = a["selector"].as_str() {
                obscura_call("browser_click", json!({"selector": sel})).await?
            } else if let Some(t) = a["text"].as_str() {
                // click by visible text via JS, exact-ish match
                let expr = format!("(()=>{{const els=[...document.querySelectorAll('a,button,[role=button],input[type=submit]')];const el=els.find(e=>(e.innerText||e.value||'').trim().toLowerCase().includes({}));if(!el)return 'not found';el.click();return 'clicked: '+(el.innerText||el.value||el.tagName);}})()",
                    serde_json::to_string(&t.to_lowercase()).unwrap());
                obscura_call("browser_evaluate", json!({"expression": expr})).await?
            } else {
                return Err("browser_click needs text or selector".into());
            }
        }
        "browser_type" => {
            let sel = a["selector"].as_str().ok_or("missing selector")?;
            let text = a["text"].as_str().ok_or("missing text")?;
            crate::obscura::guard_fill(sel, text)?;
            if looks_like_secret(text) {
                return Err(
                    "Refused: text looks like a password/card/OTP. User types secrets.".into(),
                );
            }
            obscura_call("browser_type", json!({"selector": sel, "text": text})).await?
        }
        "browser_scroll" => {
            obscura_call(
                "browser_scroll",
                json!({"direction": if a["dy"].as_f64().unwrap_or(600.0) < 0.0 {"up"} else {"down"},
                   "amount": a["dy"].as_f64().unwrap_or(600.0).abs() as u64}),
            )
            .await?
        }
        "browser_key" => {
            obscura_call(
                "browser_press_key",
                json!({"key": a["key"].as_str().ok_or("missing key")?}),
            )
            .await?
        }
        "browser_nav" => match a["action"].as_str().unwrap_or("tabs") {
            "back" => obscura_call("browser_back", json!({})).await?,
            "forward" => obscura_call("browser_forward", json!({})).await?,
            "reload" => obscura_call("browser_reload", json!({})).await?,
            _ => obscura_call("browser_tab_list", json!({})).await?,
        },
        _ => return Err("unknown browser tool".into()),
    };
    audit_log(&format!("obscura browser {name} ok"));
    Ok(truncate(&out))
}

async fn chrome_browser_tool(name: &str, a: &Value) -> Result<String, String> {
    let mut guard = BROWSER.lock().await;
    if guard.is_none() {
        *guard = Some(crate::browser::Browser::launch().await?);
    }
    let b = guard.as_mut().unwrap();
    let out = match name {
        "browser_open" => {
            let url = a["url"].as_str().ok_or("missing url")?;
            b.navigate(url).await?;
            let snap = b.snapshot().await?;
            if crate::browser::captcha_detected(&snap.to_prompt_text()) {
                return Ok(
                    "CAPTCHA detected — stopped. User must solve it in the visible browser window."
                        .into(),
                );
            }
            snap.to_prompt_text()
        }
        "browser_snapshot" => {
            let snap = b.snapshot().await?;
            if crate::browser::captcha_detected(&snap.to_prompt_text()) {
                return Ok(
                    "CAPTCHA detected — stopped. User must solve it in the visible browser window."
                        .into(),
                );
            }
            snap.to_prompt_text()
        }
        "browser_click" => {
            if let Some(t) = a["text"].as_str() {
                b.click_text(t).await?
            } else if let Some(sel) = a["selector"].as_str() {
                b.click_selector(sel).await?
            } else {
                return Err("browser_click needs text or selector".into());
            }
        }
        "browser_type" => {
            let sel = a["selector"].as_str().ok_or("missing selector")?;
            let text = a["text"].as_str().ok_or("missing text")?;
            if looks_like_secret(text) {
                return Err(
                    "Refused: text looks like a password/card/OTP. User types secrets.".into(),
                );
            }
            b.type_text(sel, text).await?
        }
        "browser_scroll" => b.scroll(a["dy"].as_f64().unwrap_or(600.0)).await?,
        "browser_key" => b.press_key(a["key"].as_str().ok_or("missing key")?).await?,
        "browser_nav" => match a["action"].as_str().unwrap_or("tabs") {
            "back" => b.back().await?,
            "forward" => b.forward().await?,
            "reload" => b.reload().await?,
            _ => b
                .tabs()
                .await?
                .iter()
                .map(|t| format!("{} — {}", t.title, t.url))
                .collect::<Vec<_>>()
                .join("\n"),
        },
        _ => return Err("unknown browser tool".into()),
    };
    audit_log(&format!("browser {name} ok"));
    Ok(truncate(&out))
}

#[cfg(test)]
mod timeout_tests {
    use super::*;

    #[test]
    fn tool_timeout_budgets() {
        assert_eq!(tool_timeout_secs("news", &json!({})), 30);
        assert_eq!(tool_timeout_secs("clear_temp", &json!({})), 120);
        assert_eq!(tool_timeout_secs("shell", &json!({"timeout": 5})), 15);
        assert!(is_sensitive("clear_temp", &json!({})));
        assert!(is_sensitive("close_app", &json!({"name": "notepad"})));
        assert!(tool_def("screen_explain").unwrap().approval);
        assert!(!tool_def("news").unwrap().approval);
    }

    #[cfg(not(windows))]
    #[tokio::test]
    async fn tool_timeout_enforced() {
        let runner = ToolRunner::new(".");
        let res = runner
            .run_with_timeout(
                "shell",
                &json!({"command": "sleep 5"}),
                std::time::Duration::from_millis(150),
            )
            .await;
        assert!(!res.ok);
        assert!(res.output.contains("timed out"), "{}", res.output);
    }
}
