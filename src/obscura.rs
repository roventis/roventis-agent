//! Obscura headless browser engine (Apache-2.0, h4ckf0r0day/obscura).
//! Wired over MCP stdio, not CDP: MCP gives a stateful session (tabs,
//! cookies, click/fill) with 38 typed tools over a local pipe — no
//! WebSocket CDP plumbing, nothing listening on a network port.
//! Honest limits (verified v0.2.9): fast on light pages (1-4s), heavy
//! pages can be slow/partial (YouTube ~30s partial, Wikipedia shot 42s).
//! Callers must fall back to the visible Chrome/Edge engine on failure.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};

pub const OBSCURA_VERSION: &str = "0.2.9";
pub const WIN_ASSET: &str = "obscura-x86_64-windows.zip";
pub const WIN_ASSET_SIZE: u64 = 72_908_826;
pub const WIN_ASSET_SHA256: &str =
    "3f0b770e5eee4aa2f3de8c0fff871cab47f5ec3c315312f7659b420acc9554e9";
pub const WIN_ASSET_URL: &str =
    "https://github.com/h4ckf0r0day/obscura/releases/download/v0.2.9/obscura-x86_64-windows.zip";

fn exe_name() -> &'static str {
    if cfg!(windows) {
        "obscura.exe"
    } else {
        "obscura"
    }
}

/// Candidate locations, in order: user path, beside exe, beside exe in
/// obscura/ subfolder, app-data download dir, PATH.
pub fn candidates(user_path: &str) -> Vec<PathBuf> {
    let mut v = Vec::new();
    if !user_path.trim().is_empty() {
        v.push(PathBuf::from(user_path.trim()));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            v.push(dir.join(exe_name()));
            v.push(dir.join("obscura").join(exe_name()));
        }
    }
    v.push(
        crate::config::app_data_dir()
            .join("obscura")
            .join(exe_name()),
    );
    if let Some(p) = std::env::var_os("PATH") {
        for d in std::env::split_paths(&p) {
            v.push(d.join(exe_name()));
        }
    }
    v
}

pub fn detect(user_path: &str) -> Option<PathBuf> {
    candidates(user_path).into_iter().find(|p| p.is_file())
}

pub fn version_of(path: &Path) -> Option<String> {
    let out = std::process::Command::new(path)
        .arg("--version")
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

pub fn status_line(user_path: &str) -> String {
    match detect(user_path) {
        Some(p) => format!(
            "Obscura found: {} · {}",
            p.display(),
            version_of(&p).unwrap_or_else(|| "version unknown".into())
        ),
        None => format!(
            "Obscura not installed. One-click download: {WIN_ASSET} ({:.1} MB, v{OBSCURA_VERSION}, Apache-2.0) — or place {} beside RoventisAgent.exe.",
            WIN_ASSET_SIZE as f64 / 1_048_576.0,
            exe_name()
        ),
    }
}

/// Download + SHA256-verify + unzip the Windows build into app-data/obscura/
/// (exe + worker + DLLs stay together). Explicit user click only.
pub async fn download_windows(progress: impl Fn(u64, u64)) -> Result<PathBuf, String> {
    let dir = crate::config::app_data_dir().join("obscura");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let part = dir.join("obscura.zip.part");
    let client = reqwest::Client::new();
    let mut resp = client
        .get(WIN_ASSET_URL)
        .send()
        .await
        .map_err(|e| format!("download failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("download HTTP {}", resp.status()));
    }
    let mut file = std::fs::File::create(&part).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut done: u64 = 0;
    use std::io::Write;
    while let Some(chunk) = resp.chunk().await.map_err(|e| e.to_string())? {
        hasher.update(&chunk);
        file.write_all(&chunk).map_err(|e| e.to_string())?;
        done += chunk.len() as u64;
        progress(done, WIN_ASSET_SIZE);
    }
    drop(file);
    let digest: String = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if digest != WIN_ASSET_SHA256 {
        let _ = std::fs::remove_file(&part);
        return Err(format!(
            "SHA256 mismatch — refused. got {digest}, expected {WIN_ASSET_SHA256}"
        ));
    }
    let f = std::fs::File::open(&part).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
        let Some(name) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            continue; // traversal-safe: skip anything escaping the dir
        };
        let out = dir.join(name);
        if entry.is_dir() {
            std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
        } else {
            if let Some(parent) = out.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut o = std::fs::File::create(&out).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry, &mut o).map_err(|e| e.to_string())?;
        }
    }
    let _ = std::fs::remove_file(&part);
    // Flatten one level if zip nested everything in a folder.
    let direct = dir.join(exe_name());
    if !direct.is_file() {
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                let nested = e.path().join(exe_name());
                if nested.is_file() {
                    if let Ok(rd2) = std::fs::read_dir(e.path()) {
                        for f2 in rd2.flatten() {
                            let _ = std::fs::rename(f2.path(), dir.join(f2.file_name()));
                        }
                    }
                    break;
                }
            }
        }
    }
    if direct.is_file() {
        Ok(direct)
    } else {
        Err("zip extracted but obscura.exe not found inside".into())
    }
}

/// Real fetch test with timing (example.com markdown via CLI fetch).
pub async fn test_fetch(path: &Path, stealth: bool, proxy: &str) -> Result<String, String> {
    let t = Instant::now();
    let mut cmd = Command::new(path);
    if stealth {
        cmd.arg("--stealth");
    }
    if !proxy.trim().is_empty() {
        cmd.args(["--proxy", proxy.trim()]);
    }
    cmd.args([
        "fetch",
        "https://example.com",
        "--dump",
        "markdown",
        "--timeout",
        "30",
    ]);
    let out = tokio::time::timeout(Duration::from_secs(45), cmd.output())
        .await
        .map_err(|_| "test fetch timed out after 45s".to_string())?
        .map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&out.stdout);
    if text.to_lowercase().contains("example domain") {
        Ok(format!(
            "Obscura test PASS in {:.1}s — fetched example.com ({} chars markdown). Heavy pages may still be slow/partial; Chrome fallback stays on.",
            t.elapsed().as_secs_f32(),
            text.len()
        ))
    } else {
        Err(format!(
            "test fetch unexpected output ({} chars): {}",
            text.len(),
            text.chars().take(200).collect::<String>()
        ))
    }
}

pub struct Obscura {
    _child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    next_id: u64,
    pub key: String,
}

impl Obscura {
    pub async fn launch(path: &Path, stealth: bool, proxy: &str) -> Result<Self, String> {
        let mut cmd = Command::new(path);
        if stealth {
            cmd.arg("--stealth");
        }
        if !proxy.trim().is_empty() {
            cmd.args(["--proxy", proxy.trim()]);
        }
        cmd.arg("mcp")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true);
        let mut child = cmd.spawn().map_err(|e| format!("obscura spawn: {e}"))?;
        let stdin = child.stdin.take().ok_or("no stdin")?;
        let stdout = BufReader::new(child.stdout.take().ok_or("no stdout")?);
        let mut s = Self {
            _child: child,
            stdin,
            stdout,
            next_id: 1,
            key: format!("{}|{stealth}|{}", path.display(), proxy.trim()),
        };
        s.rpc(
            "initialize",
            json!({"protocolVersion":"2024-11-05","capabilities":{},
            "clientInfo":{"name":"roventis-agent","version":env!("CARGO_PKG_VERSION")}}),
        )
        .await?;
        s.notify("notifications/initialized").await?;
        Ok(s)
    }

    async fn send(&mut self, v: &Value) -> Result<(), String> {
        let line = serde_json::to_string(v).map_err(|e| e.to_string())?;
        self.stdin
            .write_all(line.as_bytes())
            .await
            .map_err(|e| e.to_string())?;
        self.stdin
            .write_all(b"\n")
            .await
            .map_err(|e| e.to_string())?;
        self.stdin.flush().await.map_err(|e| e.to_string())
    }

    async fn notify(&mut self, method: &str) -> Result<(), String> {
        self.send(&json!({"jsonrpc":"2.0","method":method})).await
    }

    async fn rpc(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next_id;
        self.next_id += 1;
        self.send(&json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}))
            .await?;
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            let mut line = String::new();
            let n = tokio::time::timeout(
                deadline.saturating_duration_since(Instant::now()),
                self.stdout.read_line(&mut line),
            )
            .await
            .map_err(|_| "obscura MCP timeout (60s) — heavy page?".to_string())?
            .map_err(|e| e.to_string())?;
            if n == 0 {
                return Err("obscura MCP exited".into());
            }
            let v: Value = match serde_json::from_str(line.trim()) {
                Ok(v) => v,
                Err(_) => continue,
            };
            if v["id"].as_u64() == Some(id) {
                if let Some(err) = v.get("error") {
                    return Err(format!("obscura error: {err}"));
                }
                return Ok(v["result"].clone());
            }
        }
    }

    /// Call an MCP tool; returns joined text content (base64 image/pdf
    /// payloads are saved to app-data/screenshots and path returned).
    pub async fn call(&mut self, tool: &str, args: Value) -> Result<String, String> {
        let r = self
            .rpc("tools/call", json!({"name":tool,"arguments":args}))
            .await?;
        if r["isError"].as_bool() == Some(true) {
            return Err(format!("obscura {tool}: {}", extract_text(&r)));
        }
        Ok(extract_text(&r))
    }
}

fn extract_text(r: &Value) -> String {
    let mut parts = Vec::new();
    if let Some(items) = r["content"].as_array() {
        for it in items {
            match it["type"].as_str() {
                Some("text") => parts.push(it["text"].as_str().unwrap_or_default().to_string()),
                Some("image") => {
                    if let Some(p) = save_b64(it["data"].as_str().unwrap_or_default(), "png") {
                        parts.push(format!("screenshot saved: {}", p.display()));
                    }
                }
                _ => {
                    if let Some(d) = it["data"].as_str() {
                        if d.len() > 200 {
                            if let Some(p) = save_b64(d, "pdf") {
                                parts.push(format!("file saved: {}", p.display()));
                            }
                            continue;
                        }
                    }
                    parts.push(it.to_string());
                }
            }
        }
    }
    if parts.is_empty() {
        if let Some(sc) = r.get("structuredContent") {
            return sc.to_string();
        }
        return r.to_string();
    }
    parts.join("\n")
}

fn save_b64(data: &str, ext: &str) -> Option<PathBuf> {
    let bytes = b64_decode(data)?;
    let dir = crate::config::app_data_dir().join("screenshots");
    std::fs::create_dir_all(&dir).ok()?;
    let p = dir.join(format!(
        "obscura-{}.{}",
        chrono::Local::now().format("%Y%m%d-%H%M%S"),
        ext
    ));
    std::fs::write(&p, bytes).ok()?;
    Some(p)
}

pub fn b64_decode(s: &str) -> Option<Vec<u8>> {
    let mut table = [255u8; 256];
    for (i, c) in b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
        .iter()
        .enumerate()
    {
        table[*c as usize] = i as u8;
    }
    let clean: Vec<u8> = s.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    let mut out = Vec::with_capacity(clean.len() * 3 / 4);
    for chunk in clean.chunks(4) {
        if chunk.len() < 2 {
            return None;
        }
        let mut vals = [0u8; 4];
        let mut pad = 0;
        for (i, b) in chunk.iter().enumerate() {
            if *b == b'=' {
                pad += 1;
            } else {
                vals[i] = table[*b as usize];
                if vals[i] == 255 {
                    return None;
                }
            }
        }
        let n = ((vals[0] as u32) << 18)
            | ((vals[1] as u32) << 12)
            | ((vals[2] as u32) << 6)
            | vals[3] as u32;
        out.push((n >> 16) as u8);
        if pad < 2 {
            out.push((n >> 8) as u8);
        }
        if pad < 1 {
            out.push(n as u8);
        }
    }
    Some(out)
}

/// Refuse password/card/OTP fields — same rule as Chrome engine.
pub fn guard_fill(selector: &str, value: &str) -> Result<(), String> {
    let hay = selector.to_lowercase();
    for w in [
        "password", "passwd", "card", "cc-", "credit", "cvv", "cvc", "otp", "one-time", "pin",
    ] {
        if hay.contains(w) {
            return Err(format!(
                "Refused: field looks like {w}. User types passwords/cards/OTP themselves."
            ));
        }
    }
    let digits: String = value.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() >= 13
        && value
            .chars()
            .all(|c| c.is_ascii_digit() || c == ' ' || c == '-')
    {
        return Err("Refused: value looks like a card number.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn b64_roundtrip() {
        assert_eq!(b64_decode("aGVsbG8=").unwrap(), b"hello");
        assert_eq!(b64_decode("aGk=").unwrap(), b"hi");
        assert!(b64_decode("!!").is_none());
    }
    #[test]
    fn guard_refuses_secrets() {
        assert!(guard_fill("#password", "x").is_err());
        assert!(guard_fill("input[name=cc-number]", "x").is_err());
        assert!(guard_fill("#otp-code", "123456").is_err());
        assert!(guard_fill("#q", "4111 1111 1111 1111").is_err());
        assert!(guard_fill("#q", "hello world").is_ok());
    }
    #[test]
    fn pinned_asset() {
        assert_eq!(WIN_ASSET_SIZE, 72_908_826);
        assert_eq!(WIN_ASSET_SHA256.len(), 64);
        assert!(WIN_ASSET_URL.contains("v0.2.9"));
    }
    #[test]
    fn candidates_user_first() {
        let c = candidates("/tmp/my-obscura");
        assert_eq!(c[0], PathBuf::from("/tmp/my-obscura"));
    }
}
