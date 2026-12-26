//! One-click local model setup: detect an existing OpenAI-compatible
//! endpoint, or download the GGUF model + official llama.cpp runner and
//! launch it on 127.0.0.1.
//!
//! Nothing in this module runs on its own. Every download and every child
//! process starts only when the caller (the UI, after an explicit user
//! click) invokes [`ensure_model_and_runner`], [`download_resumable`], or
//! [`Runner::start`]. There is no background/auto download path.
//!
//! Layout under the caller-chosen setup directory:
//! ```text
//! <dir>/Huihui-Qwen3-8B-abliterated-v2-Q4_K_M.gguf   (model)
//! <dir>/Huihui-Qwen3-8B-abliterated-v2-Q4_K_M.gguf.part (in-progress)
//! <dir>/llama/llama-server.exe                        (runner, + DLLs)
//! <dir>/downloads/*.zip                               (runner archives)
//! ```

use std::fs::File;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use serde_json::Value;
use sha2::{Digest, Sha256};

/// Q4_K_M GGUF of Huihui-Qwen3-8B-abliterated-v2 (Apache-2.0 base model).
/// Filename and 5.49 GB size verified against the ggufvault model card's
/// "Recommended Quick Download" link on Hugging Face, 2026-12-21.
pub const MODEL_URL: &str = "https://huggingface.co/ggufvault/Huihui-Qwen3-8B-abliterated-v2-GGUF/resolve/main/Huihui-Qwen3-8B-abliterated-v2-Q4_K_M.gguf";
pub const MODEL_FILENAME: &str = "Huihui-Qwen3-8B-abliterated-v2-Q4_K_M.gguf";
/// Approximate download size (5.49 GB per the model card). Used only for
/// the free-disk pre-check and progress display before headers arrive;
/// the authoritative total comes from the HTTP response.
pub const MODEL_SIZE_BYTES: u64 = 5_490_000_000;
/// Official llama.cpp releases (ggml-org, MIT). The runner binary is
/// fetched from here at setup time; it is not redistributed by us.
pub const LLAMA_RELEASES_API: &str =
    "https://api.github.com/repos/ggml-org/llama.cpp/releases/latest";
pub const DEFAULT_RUNNER_PORT: u16 = 8080;

const USER_AGENT: &str = "RoventisAgent/1.0 (local model setup)";

// ---------------------------------------------------------------------------
// Endpoint detection
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndpointStatus {
    /// Display name, e.g. "LM Studio".
    pub name: String,
    /// OpenAI-compatible base URL, e.g. "http://127.0.0.1:1234/v1".
    /// Probing appends "/models" to this.
    pub url: String,
    pub reachable: bool,
    /// Number of models reported by GET {url}/models; `None` when the
    /// endpoint is unreachable or the response was not parseable.
    pub model_count: Option<usize>,
    /// Model ids reported by the endpoint (empty when unreachable).
    pub models: Vec<String>,
}

/// Probe LM Studio, KoboldCpp, and our own llama.cpp runner on loopback.
/// Each probe has a short timeout, so the whole call returns in ~1 s even
/// when nothing is running. Read-only; starts nothing.
pub async fn detect_endpoints() -> Vec<EndpointStatus> {
    let targets = [
        ("LM Studio", "http://127.0.0.1:1234/v1"),
        ("KoboldCpp", "http://127.0.0.1:5001/v1"),
        ("Roventis runner (llama.cpp)", "http://127.0.0.1:8080/v1"),
    ];
    let client = match reqwest::Client::builder()
        .timeout(Duration::from_millis(900))
        .user_agent(USER_AGENT)
        .build()
    {
        Ok(c) => c,
        Err(_) => {
            return targets
                .iter()
                .map(|(name, url)| EndpointStatus {
                    name: (*name).to_string(),
                    url: (*url).to_string(),
                    reachable: false,
                    model_count: None,
                    models: Vec::new(),
                })
                .collect()
        }
    };
    let probes = targets.iter().map(|(name, url)| {
        let client = client.clone();
        let (name, url) = ((*name).to_string(), (*url).to_string());
        async move {
            let mut status = EndpointStatus {
                name,
                url: url.clone(),
                reachable: false,
                model_count: None,
                models: Vec::new(),
            };
            if let Ok(resp) = client.get(format!("{url}/models")).send().await {
                if resp.status().is_success() {
                    status.reachable = true;
                    if let Ok(json) = resp.json::<Value>().await {
                        if let Some(data) = json.get("data").and_then(Value::as_array) {
                            status.models = data
                                .iter()
                                .filter_map(|m| {
                                    m.get("id").and_then(Value::as_str).map(str::to_string)
                                })
                                .collect();
                            status.model_count = Some(data.len());
                        }
                    }
                }
            }
            status
        }
    });
    futures_util::future::join_all(probes).await
}

// ---------------------------------------------------------------------------
// Free disk space
// ---------------------------------------------------------------------------

/// Free bytes available to the current user on the volume holding `path`
/// (nearest existing ancestor is used, so a not-yet-created setup dir is
/// fine). `None` when the platform query fails — callers must treat that
/// as "unknown", never as zero or infinite.
pub fn free_disk_bytes(path: &Path) -> Option<u64> {
    let mut probe = path.to_path_buf();
    while !probe.exists() {
        if !probe.pop() {
            break;
        }
    }
    free_disk_bytes_existing(&probe)
}

#[cfg(windows)]
fn free_disk_bytes_existing(path: &Path) -> Option<u64> {
    // Requires the `Win32_Storage_FileSystem` feature on the `windows`
    // crate (parent: add it to the existing windows dependency).
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut free_to_caller: u64 = 0;
    // SAFETY: `wide` is a valid NUL-terminated UTF-16 string that outlives
    // the call; the out-pointer is a live local. Null total pointers are
    // explicitly allowed by the API.
    let result = unsafe {
        GetDiskFreeSpaceExW(PCWSTR(wide.as_ptr()), Some(&mut free_to_caller), None, None)
    };
    result.ok().map(|_| free_to_caller)
}

#[cfg(unix)]
fn free_disk_bytes_existing(path: &Path) -> Option<u64> {
    // std has no statvfs; `df -Pk` is POSIX and present on Linux/macOS.
    // Columns: Filesystem 1024-blocks Used Available Capacity Mounted-on.
    let out = Command::new("df").arg("-Pk").arg(path).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let data_line = text.lines().nth(1)?;
    let available_kib: u64 = data_line.split_whitespace().nth(3)?.parse().ok()?;
    available_kib.checked_mul(1024)
}

#[cfg(not(any(windows, unix)))]
fn free_disk_bytes_existing(_path: &Path) -> Option<u64> {
    None
}

// ---------------------------------------------------------------------------
// Resumable download
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Progress {
    /// What is being downloaded: "model", "runner", or "download".
    pub phase: &'static str,
    /// Bytes on disk so far, including any resumed prefix.
    pub done: u64,
    /// Total bytes when the server reported it.
    pub total: Option<u64>,
    /// Smoothed transfer rate for this session (resumed bytes excluded).
    pub speed_bps: f64,
    /// 0.0..=100.0 when `total` is known.
    pub percent: Option<f64>,
}

impl Progress {
    fn new(phase: &'static str, done: u64, total: Option<u64>, speed_bps: f64) -> Self {
        let percent = total
            .filter(|t| *t > 0)
            .map(|t| (done as f64 / t as f64 * 100.0).min(100.0));
        Self {
            phase,
            done,
            total,
            speed_bps,
            percent,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadOutcome {
    /// File complete, verified, and renamed into place.
    Completed { bytes: u64 },
    /// Cancel flag was set; the `.part` file is kept for later resume.
    Paused { bytes: u64 },
}

/// `<dest>.part` — the in-progress file a download resumes from.
pub fn part_path(dest: &Path) -> PathBuf {
    let mut name = dest.as_os_str().to_os_string();
    name.push(".part");
    PathBuf::from(name)
}

/// Download `url` to `dest`, resuming from an existing `<dest>.part` via
/// an HTTP Range request. This is the only network-writing entry point and
/// it runs solely when the caller invokes it (UI click) — never on a
/// timer, never at startup.
///
/// - Setting `cancel` (the UI's Pause button) stops cleanly between
///   chunks and returns [`DownloadOutcome::Paused`], keeping `.part`.
/// - A server that ignores Range (200 instead of 206) restarts the file
///   from zero instead of corrupting it by appending.
/// - On completion the size is checked against the server-reported total
///   (when known) and, if `expected_sha256` is given, the SHA-256 of the
///   file must match before the rename into `dest`. A mismatch keeps
///   `.part` for inspection and returns an error; `dest` is untouched.
/// - If `dest` already exists and either no hash was given or it matches,
///   returns `Completed` without any network request.
pub async fn download_resumable<F>(
    url: &str,
    dest: &Path,
    cancel: Arc<AtomicBool>,
    expected_sha256: Option<&str>,
    progress: F,
) -> Result<DownloadOutcome, String>
where
    F: FnMut(Progress),
{
    download_resumable_phase(url, dest, cancel, expected_sha256, "download", progress).await
}

async fn download_resumable_phase<F>(
    url: &str,
    dest: &Path,
    cancel: Arc<AtomicBool>,
    expected_sha256: Option<&str>,
    phase: &'static str,
    mut progress: F,
) -> Result<DownloadOutcome, String>
where
    F: FnMut(Progress),
{
    if let Some(parent) = dest.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("create {}: {e}", parent.display()))?;
        }
    }
    let part = part_path(dest);

    if dest.is_file() {
        match expected_sha256 {
            None => {
                let bytes = file_len(dest);
                progress(Progress::new(phase, bytes, Some(bytes), 0.0));
                return Ok(DownloadOutcome::Completed { bytes });
            }
            Some(want) => {
                if sha256_file(dest).await? == want.to_ascii_lowercase() {
                    let bytes = file_len(dest);
                    progress(Progress::new(phase, bytes, Some(bytes), 0.0));
                    return Ok(DownloadOutcome::Completed { bytes });
                }
                // Wrong file in place: fall through and replace it only
                // after the fresh download verifies.
            }
        }
    }

    if cancel.load(Ordering::Relaxed) {
        return Ok(DownloadOutcome::Paused {
            bytes: file_len(&part),
        });
    }

    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(30))
        .user_agent(USER_AGENT)
        .build()
        .map_err(|e| format!("http client: {e}"))?;

    // At most two requests: the second only after a 416 told us the
    // .part is stale/oversized and we truncated it.
    for attempt in 0..2 {
        let offset = file_len(&part);
        let mut req = client.get(url);
        if offset > 0 {
            req = req.header(reqwest::header::RANGE, format!("bytes={offset}-"));
        }
        let resp = req
            .send()
            .await
            .map_err(|e| format!("download request failed: {e}"))?;
        let status = resp.status();

        if status == reqwest::StatusCode::RANGE_NOT_SATISFIABLE {
            let total = resp
                .headers()
                .get(reqwest::header::CONTENT_RANGE)
                .and_then(|v| v.to_str().ok())
                .and_then(parse_content_range_total);
            if let Some(total) = total {
                if offset == total && total > 0 {
                    // .part is already the whole file; just verify+rename.
                    progress(Progress::new(phase, offset, Some(total), 0.0));
                    return finalize(&part, dest, Some(total), expected_sha256).await;
                }
            }
            if attempt == 0 {
                // Stale/oversized .part (e.g. upstream file changed).
                let _ = std::fs::remove_file(&part);
                continue;
            }
            return Err("server rejected resume range (416)".to_string());
        }
        if !status.is_success() {
            return Err(format!("download failed: HTTP {status} for {url}"));
        }

        let resumed = offset > 0 && status == reqwest::StatusCode::PARTIAL_CONTENT;
        let mut done: u64 = if resumed { offset } else { 0 };
        let total: Option<u64> = if resumed {
            resp.headers()
                .get(reqwest::header::CONTENT_RANGE)
                .and_then(|v| v.to_str().ok())
                .and_then(parse_content_range_total)
                .or_else(|| resp.content_length().map(|n| offset + n))
        } else {
            resp.content_length()
        };

        let mut file = if resumed {
            std::fs::OpenOptions::new()
                .append(true)
                .open(&part)
                .map_err(|e| format!("open {}: {e}", part.display()))?
        } else {
            // Fresh start, or server ignored our Range: truncate rather
            // than append a full body onto a partial prefix.
            File::create(&part).map_err(|e| format!("create {}: {e}", part.display()))?
        };

        progress(Progress::new(phase, done, total, 0.0));
        let started = Instant::now();
        let mut session_bytes: u64 = 0;
        let mut speed_bps: f64 = 0.0;
        let mut last_report = Instant::now();
        let mut last_report_bytes: u64 = 0;
        let mut stream = resp.bytes_stream();

        while let Some(chunk) = stream.next().await {
            if cancel.load(Ordering::Relaxed) {
                let _ = file.flush();
                let _ = file.sync_all();
                progress(Progress::new(phase, done, total, speed_bps));
                return Ok(DownloadOutcome::Paused { bytes: done });
            }
            let chunk = chunk.map_err(|e| {
                format!("download interrupted at {done} bytes (kept .part for resume): {e}")
            })?;
            file.write_all(&chunk)
                .map_err(|e| format!("write {}: {e}", part.display()))?;
            done += chunk.len() as u64;
            session_bytes += chunk.len() as u64;

            if last_report.elapsed() >= Duration::from_millis(250) {
                let dt = last_report.elapsed().as_secs_f64();
                if dt > 0.0 {
                    let inst = (session_bytes - last_report_bytes) as f64 / dt;
                    speed_bps = if speed_bps == 0.0 {
                        inst
                    } else {
                        speed_bps * 0.7 + inst * 0.3
                    };
                }
                last_report = Instant::now();
                last_report_bytes = session_bytes;
                progress(Progress::new(phase, done, total, speed_bps));
            }
        }
        file.flush()
            .map_err(|e| format!("flush {}: {e}", part.display()))?;
        file.sync_all()
            .map_err(|e| format!("sync {}: {e}", part.display()))?;
        drop(file);

        if cancel.load(Ordering::Relaxed) && total.map(|t| done < t).unwrap_or(false) {
            return Ok(DownloadOutcome::Paused { bytes: done });
        }
        let elapsed = started.elapsed().as_secs_f64();
        if elapsed > 0.0 && session_bytes > 0 {
            speed_bps = session_bytes as f64 / elapsed;
        }
        progress(Progress::new(phase, done, total, speed_bps));
        return finalize(&part, dest, total, expected_sha256).await;
    }
    Err("download failed after resume retry".to_string())
}

/// Verify size/hash of a completed `.part`, then rename it onto `dest`.
async fn finalize(
    part: &Path,
    dest: &Path,
    total: Option<u64>,
    expected_sha256: Option<&str>,
) -> Result<DownloadOutcome, String> {
    let bytes = file_len(part);
    if let Some(total) = total {
        if bytes != total {
            return Err(format!(
                "incomplete download: {bytes} of {total} bytes (kept .part for resume)"
            ));
        }
    }
    if let Some(want) = expected_sha256 {
        let got = sha256_file(part).await?;
        if got != want.to_ascii_lowercase() {
            return Err(format!(
                "sha256 mismatch for {}: got {got}, expected {} (kept .part, not installed)",
                part.display(),
                want.to_ascii_lowercase()
            ));
        }
    }
    if dest.exists() {
        // Windows rename cannot replace an existing file.
        std::fs::remove_file(dest).map_err(|e| format!("replace {}: {e}", dest.display()))?;
    }
    std::fs::rename(part, dest)
        .map_err(|e| format!("rename {} -> {}: {e}", part.display(), dest.display()))?;
    Ok(DownloadOutcome::Completed { bytes })
}

fn file_len(path: &Path) -> u64 {
    std::fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

/// "bytes 40000-99999/100000" or "bytes */100000" -> Some(100000).
fn parse_content_range_total(value: &str) -> Option<u64> {
    let (_, total) = value.rsplit_once('/')?;
    total.trim().parse().ok()
}

/// SHA-256 (lowercase hex) of a file, hashed off the async runtime.
pub async fn sha256_file(path: &Path) -> Result<String, String> {
    let path = path.to_path_buf();
    tokio::task::spawn_blocking(move || sha256_file_sync(&path))
        .await
        .map_err(|e| format!("hash task: {e}"))?
}

fn sha256_file_sync(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| format!("open {}: {e}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("read {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

// ---------------------------------------------------------------------------
// llama.cpp release asset selection + install
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LlamaAsset {
    pub name: String,
    pub url: String,
    pub size: u64,
}

fn release_assets(release_json: &Value) -> Vec<LlamaAsset> {
    release_json
        .get("assets")
        .and_then(Value::as_array)
        .map(|assets| {
            assets
                .iter()
                .filter_map(|a| {
                    Some(LlamaAsset {
                        name: a.get("name")?.as_str()?.to_string(),
                        url: a.get("browser_download_url")?.as_str()?.to_string(),
                        size: a.get("size").and_then(Value::as_u64).unwrap_or(0),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Pick the Windows x64 llama.cpp zip from a GitHub release JSON payload:
/// CUDA build first (user GPU is an RTX 3050), then AVX2, then plain CPU.
/// The `cudart-*` companion archive (CUDA runtime DLLs only, no server)
/// is never picked as the main asset — see [`pick_cudart_asset`].
pub fn pick_llama_asset(release_json: &Value) -> Option<LlamaAsset> {
    fn score(name: &str) -> Option<u32> {
        let n = name.to_ascii_lowercase();
        if !n.ends_with(".zip") || n.contains("cudart") {
            return None;
        }
        if !n.contains("win") || !(n.contains("x64") || n.contains("amd64")) {
            return None;
        }
        if n.contains("arm64") {
            return None;
        }
        if n.contains("cuda") {
            Some(100)
        } else if n.contains("avx2") {
            Some(50)
        } else if n.contains("cpu") {
            Some(40)
        } else if n.contains("vulkan") {
            Some(30)
        } else {
            Some(10)
        }
    }
    release_assets(release_json)
        .into_iter()
        .filter_map(|a| score(&a.name).map(|s| (s, a)))
        // Highest score wins; name breaks ties so the newer CUDA
        // version (cuda-13.x over cuda-12.x) is preferred.
        .max_by(|(sa, a), (sb, b)| sa.cmp(sb).then_with(|| a.name.cmp(&b.name)))
        .map(|(_, a)| a)
}

/// The `cudart-*` companion zip (CUDA runtime DLLs) matching a CUDA main
/// asset, e.g. `llama-b1234-bin-win-cuda-12.4-x64.zip` pairs with
/// `cudart-llama-bin-win-cuda-12.4-x64.zip`. Without these DLLs next to
/// `llama-server.exe` the CUDA build will not start on a machine with no
/// CUDA toolkit installed. `None` for non-CUDA assets / no match.
pub fn pick_cudart_asset(release_json: &Value, main_asset_name: &str) -> Option<LlamaAsset> {
    let main = main_asset_name.to_ascii_lowercase();
    if !main.contains("cuda") {
        return None;
    }
    // Version token after "cuda-", e.g. "12.4" in "...-cuda-12.4-x64.zip".
    let version = main
        .split("cuda-")
        .nth(1)
        .and_then(|rest| rest.split('-').next())
        .unwrap_or("");
    release_assets(release_json).into_iter().find(|a| {
        let n = a.name.to_ascii_lowercase();
        n.contains("cudart")
            && n.ends_with(".zip")
            && (n.contains("x64") || n.contains("amd64"))
            && (version.is_empty() || n.contains(&format!("cuda-{version}")))
    })
}

/// Fetch the latest official llama.cpp release JSON from GitHub.
pub async fn fetch_latest_llama_release() -> Result<Value, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .user_agent(USER_AGENT)
        .build()
        .map_err(|e| format!("http client: {e}"))?;
    let resp = client
        .get(LLAMA_RELEASES_API)
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("llama.cpp release lookup failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!(
            "llama.cpp release lookup failed: HTTP {}",
            resp.status()
        ));
    }
    resp.json::<Value>()
        .await
        .map_err(|e| format!("llama.cpp release JSON: {e}"))
}

/// Join `entry` (a zip member name) under `dest_dir`, rejecting absolute
/// paths, drive prefixes, and any `..` traversal — including backslash
/// separators a Windows-made zip might carry.
fn safe_join(dest_dir: &Path, entry: &str) -> Option<PathBuf> {
    let normalized = entry.replace('\\', "/");
    if normalized.starts_with('/') || normalized.contains(':') {
        return None;
    }
    let mut out = dest_dir.to_path_buf();
    let mut any = false;
    for component in Path::new(&normalized).components() {
        match component {
            Component::Normal(part) => {
                out.push(part);
                any = true;
            }
            Component::CurDir => {}
            // ParentDir, RootDir, Prefix: traversal attempt.
            _ => return None,
        }
    }
    any.then_some(out)
}

/// Extract a zip into `dest_dir` with path-traversal and symlink
/// protection. Any unsafe entry aborts the whole extraction.
pub fn extract_zip(zip_path: &Path, dest_dir: &Path) -> Result<(), String> {
    let file = File::open(zip_path).map_err(|e| format!("open {}: {e}", zip_path.display()))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| format!("read {}: {e}", zip_path.display()))?;
    std::fs::create_dir_all(dest_dir).map_err(|e| format!("create {}: {e}", dest_dir.display()))?;

    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("zip entry {i}: {e}"))?;
        let name = entry.name().map(|n| n.into_owned()).unwrap_or_default();
        let Some(out_path) = safe_join(dest_dir, &name) else {
            return Err(format!("unsafe path in zip, refusing to extract: {name}"));
        };
        #[cfg(unix)]
        if let Some(mode) = entry.unix_mode() {
            // Reject symlinks: a later entry could write through one.
            if mode & 0o170000 == 0o120000 {
                return Err(format!("symlink in zip, refusing to extract: {name}"));
            }
        }
        if entry.is_dir() {
            std::fs::create_dir_all(&out_path)
                .map_err(|e| format!("create {}: {e}", out_path.display()))?;
            continue;
        }
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("create {}: {e}", parent.display()))?;
        }
        let mut out =
            File::create(&out_path).map_err(|e| format!("create {}: {e}", out_path.display()))?;
        std::io::copy(&mut entry, &mut out).map_err(|e| format!("extract {name}: {e}"))?;
        #[cfg(unix)]
        if let Some(mode) = entry.unix_mode() {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&out_path, std::fs::Permissions::from_mode(mode));
        }
    }
    Ok(())
}

/// Extract the llama.cpp zip into `dest_dir` and return the path of
/// `llama-server.exe` (or `llama-server`) inside it.
pub fn install_llama(zip_path: &Path, dest_dir: &Path) -> Result<PathBuf, String> {
    extract_zip(zip_path, dest_dir)?;
    find_llama_server(dest_dir).ok_or_else(|| {
        format!(
            "llama-server executable not found after extracting {} into {}",
            zip_path.display(),
            dest_dir.display()
        )
    })
}

/// Recursively (depth-bounded) find `llama-server.exe` / `llama-server`.
pub fn find_llama_server(dir: &Path) -> Option<PathBuf> {
    fn walk(dir: &Path, depth: usize) -> Option<PathBuf> {
        if depth > 4 {
            return None;
        }
        let entries = std::fs::read_dir(dir).ok()?;
        let mut subdirs = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                subdirs.push(path);
            } else if path
                .file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.eq_ignore_ascii_case("llama-server.exe") || n == "llama-server")
                .unwrap_or(false)
            {
                return Some(path);
            }
        }
        subdirs.iter().find_map(|d| walk(d, depth + 1))
    }
    walk(dir, 0)
}

// ---------------------------------------------------------------------------
// Runner process
// ---------------------------------------------------------------------------

/// A running `llama-server` child process bound to loopback only.
/// Call [`Runner::stop`] explicitly; dropping also kills the child as a
/// backstop so the model never outlives the app.
pub struct Runner {
    child: Option<Child>,
    pub port: u16,
    pub exe_path: PathBuf,
    pub gguf_path: PathBuf,
}

impl Runner {
    /// Spawn `llama-server -m <gguf> --host 127.0.0.1 --port <port>
    /// -ngl 99 -c 8192`. Returns as soon as the process is spawned;
    /// use [`Runner::wait_healthy`] before sending chat requests.
    pub fn start(llama_server_path: &Path, gguf_path: &Path, port: u16) -> Result<Runner, String> {
        Self::start_with(
            llama_server_path,
            gguf_path,
            port,
            &crate::models::LoadSettings::default(),
        )
    }
    pub fn start_with(
        llama_server_path: &Path,
        gguf_path: &Path,
        port: u16,
        load: &crate::models::LoadSettings,
    ) -> Result<Runner, String> {
        if !llama_server_path.is_file() {
            return Err(format!(
                "llama-server not found: {}",
                llama_server_path.display()
            ));
        }
        if !gguf_path.is_file() {
            return Err(format!("model file not found: {}", gguf_path.display()));
        }
        let mut cmd = Command::new(llama_server_path);
        cmd.arg("-m")
            .arg(gguf_path)
            .args(["--host", "127.0.0.1", "--port"])
            .arg(port.to_string())
            .args(load.runner_args())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Some(dir) = llama_server_path.parent() {
            // So the exe finds its sibling DLLs (incl. cudart) regardless
            // of the app's working directory.
            cmd.current_dir(dir);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let child = cmd
            .spawn()
            .map_err(|e| format!("start {}: {e}", llama_server_path.display()))?;
        Ok(Runner {
            child: Some(child),
            port,
            exe_path: llama_server_path.to_path_buf(),
            gguf_path: gguf_path.to_path_buf(),
        })
    }

    /// OpenAI-compatible base URL of this runner.
    pub fn base_url(&self) -> String {
        format!("http://127.0.0.1:{}/v1", self.port)
    }

    pub fn pid(&self) -> Option<u32> {
        self.child.as_ref().map(|c| c.id())
    }

    pub fn is_running(&mut self) -> bool {
        match self.child.as_mut() {
            Some(child) => matches!(child.try_wait(), Ok(None)),
            None => false,
        }
    }

    /// Kill the child and reap it. Idempotent.
    pub fn stop(&mut self) -> Result<(), String> {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            child
                .wait()
                .map_err(|e| format!("wait for llama-server exit: {e}"))?;
        }
        Ok(())
    }

    /// Poll until the server answers or `timeout` elapses. Fails fast
    /// if the child exits first (bad model, missing DLL, port taken).
    pub async fn wait_healthy(&mut self, timeout: Duration) -> Result<(), String> {
        let deadline = Instant::now() + timeout;
        loop {
            if !self.is_running() {
                return Err(
                    "llama-server exited before becoming healthy (check model file, DLLs, and that the port is free)"
                        .to_string(),
                );
            }
            if health_check(&self.base_url(), Duration::from_millis(700)).await {
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err(format!(
                    "llama-server did not become healthy within {}s",
                    timeout.as_secs()
                ));
            }
            tokio::time::sleep(Duration::from_millis(400)).await;
        }
    }
}

impl std::fmt::Debug for Runner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Runner")
            .field("port", &self.port)
            .field("pid", &self.pid())
            .field("exe_path", &self.exe_path)
            .field("gguf_path", &self.gguf_path)
            .finish()
    }
}

impl Drop for Runner {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

/// One health probe round against a runner base URL (with or without a
/// trailing `/v1`): tries `GET /health`, then `GET /v1/models`.
/// `timeout` bounds each individual request.
pub async fn health_check(base_url: &str, timeout: Duration) -> bool {
    let origin = base_url
        .trim_end_matches('/')
        .strip_suffix("/v1")
        .unwrap_or_else(|| base_url.trim_end_matches('/'));
    let client = match reqwest::Client::builder().timeout(timeout).build() {
        Ok(c) => c,
        Err(_) => return false,
    };
    for path in ["/health", "/v1/models"] {
        if let Ok(resp) = client.get(format!("{origin}{path}")).send().await {
            if resp.status().is_success() {
                return true;
            }
        }
    }
    false
}

// ---------------------------------------------------------------------------
// Setup state + one-click orchestration
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetupState {
    pub dir: PathBuf,
    pub model_path: PathBuf,
    pub model_present: bool,
    pub model_bytes: Option<u64>,
    /// Bytes of an in-progress model download waiting to resume.
    pub model_part_bytes: u64,
    pub runner_path: Option<PathBuf>,
    pub runner_present: bool,
    pub free_disk_bytes: Option<u64>,
}

impl SetupState {
    /// Model + runner both on disk; [`Runner::start`] can be called.
    pub fn ready(&self) -> bool {
        self.model_present && self.runner_present
    }
}

/// Inspect a setup directory without touching the network or processes.
pub fn setup_state(dir: &Path) -> SetupState {
    let model_path = dir.join(MODEL_FILENAME);
    let model_bytes = std::fs::metadata(&model_path).ok().map(|m| m.len());
    let runner_path = find_llama_server(&dir.join("llama")).or_else(|| find_llama_server(dir));
    SetupState {
        dir: dir.to_path_buf(),
        model_present: model_bytes.map(|b| b > 0).unwrap_or(false),
        model_part_bytes: file_len(&part_path(&model_path)),
        runner_present: runner_path.is_some(),
        runner_path,
        model_path,
        model_bytes,
        free_disk_bytes: free_disk_bytes(dir),
    }
}

/// The one-click flow, invoked only from an explicit UI action:
/// free-disk pre-check, download the model (resumable, pausable via
/// `cancel`), download + install the latest official llama.cpp Windows
/// build (plus its cudart companion for CUDA builds), and return the
/// resulting state. Already-installed pieces are skipped, so re-clicking
/// after a pause simply resumes. Does not start the runner — the caller
/// decides when via [`Runner::start`].
pub async fn ensure_model_and_runner<F>(
    dir: &Path,
    cancel: Arc<AtomicBool>,
    mut progress: F,
) -> Result<SetupState, String>
where
    F: FnMut(Progress),
{
    std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    let state = setup_state(dir);

    if !state.ready() {
        // Rough headroom: remaining model bytes + runner archives/DLLs.
        let model_remaining = if state.model_present {
            0
        } else {
            MODEL_SIZE_BYTES.saturating_sub(state.model_part_bytes)
        };
        let runner_allowance = if state.runner_present { 0 } else { 600_000_000 };
        let needed = model_remaining + runner_allowance;
        if let Some(free) = state.free_disk_bytes {
            if free < needed {
                return Err(format!(
                    "not enough free disk space in {}: need about {:.2} GB, have {:.2} GB",
                    dir.display(),
                    needed as f64 / 1e9,
                    free as f64 / 1e9
                ));
            }
        }
    }

    if !state.model_present {
        match download_resumable_phase(
            MODEL_URL,
            &state.model_path,
            cancel.clone(),
            None,
            "model",
            &mut progress,
        )
        .await?
        {
            DownloadOutcome::Completed { .. } => {}
            DownloadOutcome::Paused { .. } => return Ok(setup_state(dir)),
        }
    }

    if !state.runner_present {
        let release = fetch_latest_llama_release().await?;
        let asset = pick_llama_asset(&release)
            .ok_or_else(|| "no Windows x64 llama.cpp asset in latest release".to_string())?;
        let downloads = dir.join("downloads");
        let zip_dest = downloads.join(&asset.name);
        match download_resumable_phase(
            &asset.url,
            &zip_dest,
            cancel.clone(),
            None,
            "runner",
            &mut progress,
        )
        .await?
        {
            DownloadOutcome::Completed { .. } => {}
            DownloadOutcome::Paused { .. } => return Ok(setup_state(dir)),
        }
        let llama_dir = dir.join("llama");
        install_llama(&zip_dest, &llama_dir)?;

        if let Some(cudart) = pick_cudart_asset(&release, &asset.name) {
            let cudart_dest = downloads.join(&cudart.name);
            match download_resumable_phase(
                &cudart.url,
                &cudart_dest,
                cancel.clone(),
                None,
                "runner",
                &mut progress,
            )
            .await?
            {
                DownloadOutcome::Completed { .. } => {
                    // DLLs must sit next to llama-server.exe.
                    let exe_dir = find_llama_server(&llama_dir)
                        .and_then(|p| p.parent().map(Path::to_path_buf))
                        .unwrap_or_else(|| llama_dir.clone());
                    extract_zip(&cudart_dest, &exe_dir)?;
                }
                DownloadOutcome::Paused { .. } => return Ok(setup_state(dir)),
            }
        }
    }

    Ok(setup_state(dir))
}

// ---------------------------------------------------------------------------
// Tests (small mock payloads only — never the real 5.49 GB model)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::sync::Mutex;

    struct TempDir(PathBuf);
    impl TempDir {
        fn new(tag: &str) -> Self {
            static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let n = COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "roventis-setup-test-{}-{tag}-{n}",
                std::process::id()
            ));
            std::fs::create_dir_all(&path).unwrap();
            TempDir(path)
        }
        fn path(&self) -> &Path {
            &self.0
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn payload(len: usize) -> Vec<u8> {
        (0..len).map(|i| (i % 251) as u8).collect()
    }

    #[derive(Clone, Copy, PartialEq)]
    enum MockMode {
        HonorRange,
        IgnoreRange,
        Slow,
    }

    /// Minimal HTTP/1.1 file server on loopback recording Range headers.
    struct MockServer {
        url: String,
        ranges: Arc<Mutex<Vec<Option<String>>>>,
        stop: Arc<AtomicBool>,
    }

    impl MockServer {
        fn start(body: Vec<u8>, mode: MockMode) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            listener.set_nonblocking(true).unwrap();
            let url = format!("http://{}/file.bin", listener.local_addr().unwrap());
            let ranges = Arc::new(Mutex::new(Vec::new()));
            let stop = Arc::new(AtomicBool::new(false));
            let (ranges2, stop2) = (ranges.clone(), stop.clone());
            std::thread::spawn(move || {
                let body = Arc::new(body);
                while !stop2.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            let _ = stream.set_nonblocking(false);
                            let mut reader = BufReader::new(stream.try_clone().unwrap());
                            let mut range = None;
                            loop {
                                let mut line = String::new();
                                if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                                    break;
                                }
                                if let Some(v) = line.to_ascii_lowercase().strip_prefix("range:") {
                                    range = Some(v.trim().to_string());
                                }
                            }
                            ranges2.lock().unwrap().push(range.clone());
                            let start = match (&range, mode) {
                                (Some(r), m) if m != MockMode::IgnoreRange => r
                                    .strip_prefix("bytes=")
                                    .and_then(|s| s.trim_end_matches('-').parse::<usize>().ok())
                                    .unwrap_or(0),
                                _ => 0,
                            };
                            let slice = &body[start.min(body.len())..];
                            let header = if start > 0 {
                                format!(
                                    "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {}-{}/{}\r\nConnection: close\r\n\r\n",
                                    slice.len(),
                                    start,
                                    body.len() - 1,
                                    body.len()
                                )
                            } else {
                                format!(
                                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                    slice.len()
                                )
                            };
                            let _ = stream.write_all(header.as_bytes());
                            for chunk in slice.chunks(16 * 1024) {
                                if stream.write_all(chunk).is_err() {
                                    break;
                                }
                                let _ = stream.flush();
                                if mode == MockMode::Slow {
                                    std::thread::sleep(Duration::from_millis(3));
                                }
                            }
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            std::thread::sleep(Duration::from_millis(5));
                        }
                        Err(_) => break,
                    }
                }
            });
            MockServer { url, ranges, stop }
        }
    }
    impl Drop for MockServer {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Relaxed);
        }
    }

    fn sample_release() -> Value {
        serde_json::json!({
            "tag_name": "b9999",
            "assets": [
                {"name": "llama-b9999-bin-ubuntu-x64.zip", "browser_download_url": "https://example.test/ubuntu.zip", "size": 10},
                {"name": "llama-b9999-bin-win-cpu-x64.zip", "browser_download_url": "https://example.test/cpu.zip", "size": 20},
                {"name": "llama-b9999-bin-win-avx2-x64.zip", "browser_download_url": "https://example.test/avx2.zip", "size": 30},
                {"name": "cudart-llama-bin-win-cuda-12.4-x64.zip", "browser_download_url": "https://example.test/cudart.zip", "size": 40},
                {"name": "llama-b9999-bin-win-cuda-12.4-x64.zip", "browser_download_url": "https://example.test/cuda.zip", "size": 50},
                {"name": "llama-b9999-bin-win-arm64.zip", "browser_download_url": "https://example.test/arm.zip", "size": 60}
            ]
        })
    }

    #[test]
    fn constants_are_sane() {
        assert!(MODEL_URL.starts_with("https://huggingface.co/ggufvault/"));
        assert!(MODEL_URL.ends_with(MODEL_FILENAME));
        assert_eq!(MODEL_SIZE_BYTES, 5_490_000_000);
        assert!(LLAMA_RELEASES_API.contains("ggml-org/llama.cpp"));
    }

    #[test]
    fn pick_asset_prefers_cuda_and_skips_cudart() {
        let asset = pick_llama_asset(&sample_release()).unwrap();
        assert_eq!(asset.name, "llama-b9999-bin-win-cuda-12.4-x64.zip");
        assert_eq!(asset.size, 50);
        let cudart = pick_cudart_asset(&sample_release(), &asset.name).unwrap();
        assert_eq!(cudart.name, "cudart-llama-bin-win-cuda-12.4-x64.zip");
    }

    #[test]
    fn pick_asset_falls_back_to_avx2_then_cpu() {
        let mut release = sample_release();
        release["assets"]
            .as_array_mut()
            .unwrap()
            .retain(|a| !a["name"].as_str().unwrap().contains("cuda"));
        assert_eq!(
            pick_llama_asset(&release).unwrap().name,
            "llama-b9999-bin-win-avx2-x64.zip"
        );
        release["assets"]
            .as_array_mut()
            .unwrap()
            .retain(|a| !a["name"].as_str().unwrap().contains("avx2"));
        let cpu = pick_llama_asset(&release).unwrap();
        assert_eq!(cpu.name, "llama-b9999-bin-win-cpu-x64.zip");
        assert!(pick_cudart_asset(&release, &cpu.name).is_none());
    }

    #[test]
    fn pick_asset_none_without_windows_build() {
        let release = serde_json::json!({"assets": [
            {"name": "llama-b1-bin-macos-arm64.tar.gz", "browser_download_url": "https://example.test/m.tgz", "size": 1}
        ]});
        assert!(pick_llama_asset(&release).is_none());
        assert!(pick_llama_asset(&serde_json::json!({})).is_none());
    }

    #[test]
    fn safe_join_rejects_traversal() {
        let dest = Path::new("/tmp/dest");
        assert!(safe_join(dest, "../evil.txt").is_none());
        assert!(safe_join(dest, "a/../../evil.txt").is_none());
        assert!(safe_join(dest, "..\\evil.txt").is_none());
        assert!(safe_join(dest, "/etc/passwd").is_none());
        assert!(safe_join(dest, "C:\\evil.txt").is_none());
        assert_eq!(
            safe_join(dest, "build/bin/llama-server.exe").unwrap(),
            dest.join("build").join("bin").join("llama-server.exe")
        );
    }

    fn make_zip(path: &Path, entries: &[(&str, &[u8])]) {
        let mut writer = zip::ZipWriter::new(File::create(path).unwrap());
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for (name, bytes) in entries {
            writer.start_file(*name, options).unwrap();
            writer.write_all(bytes).unwrap();
        }
        writer.finish().unwrap();
    }

    #[test]
    fn install_llama_extracts_and_finds_exe() {
        let tmp = TempDir::new("install");
        let zip_path = tmp.path().join("llama.zip");
        make_zip(
            &zip_path,
            &[
                ("build/bin/llama-server.exe", b"fake-exe"),
                ("build/bin/ggml.dll", b"fake-dll"),
            ],
        );
        let dest = tmp.path().join("llama");
        let exe = install_llama(&zip_path, &dest).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"fake-exe");
        assert!(dest.join("build/bin/ggml.dll").is_file());
    }

    #[test]
    fn install_llama_rejects_traversal_entry() {
        let tmp = TempDir::new("traversal");
        let zip_path = tmp.path().join("evil.zip");
        make_zip(&zip_path, &[("../evil.txt", b"pwned")]);
        let dest = tmp.path().join("llama");
        assert!(install_llama(&zip_path, &dest).is_err());
        assert!(!tmp.path().join("evil.txt").exists());
    }

    #[test]
    fn free_disk_and_setup_state() {
        let tmp = TempDir::new("state");
        #[cfg(unix)]
        {
            assert!(free_disk_bytes(tmp.path()).map(|b| b > 0).unwrap_or(false));
            // Not-yet-created nested dir resolves via its ancestor.
            assert!(free_disk_bytes(&tmp.path().join("a/b/c")).is_some());
        }
        let state = setup_state(tmp.path());
        assert!(!state.model_present && !state.runner_present && !state.ready());
        assert_eq!(state.model_part_bytes, 0);

        std::fs::write(&state.model_path, b"gguf").unwrap();
        std::fs::write(part_path(&state.model_path), b"12345").unwrap();
        std::fs::create_dir_all(tmp.path().join("llama")).unwrap();
        std::fs::write(tmp.path().join("llama/llama-server.exe"), b"exe").unwrap();
        let state = setup_state(tmp.path());
        assert!(state.ready());
        assert_eq!(state.model_bytes, Some(4));
        assert_eq!(state.model_part_bytes, 5);
        assert!(state.runner_path.unwrap().ends_with("llama-server.exe"));
    }

    #[tokio::test]
    async fn download_resumes_from_part_with_progress() {
        let tmp = TempDir::new("resume");
        let body = payload(100_000);
        let server = MockServer::start(body.clone(), MockMode::HonorRange);
        let dest = tmp.path().join("model.gguf");
        std::fs::write(part_path(&dest), &body[..40_000]).unwrap();

        let seen = Arc::new(Mutex::new(Vec::new()));
        let seen2 = seen.clone();
        let outcome = download_resumable(
            &server.url,
            &dest,
            Arc::new(AtomicBool::new(false)),
            None,
            move |p| seen2.lock().unwrap().push(p),
        )
        .await
        .unwrap();

        assert_eq!(outcome, DownloadOutcome::Completed { bytes: 100_000 });
        assert_eq!(std::fs::read(&dest).unwrap(), body);
        assert!(!part_path(&dest).exists());
        assert_eq!(
            server.ranges.lock().unwrap().as_slice(),
            [Some("bytes=40000-".to_string())]
        );
        let seen = seen.lock().unwrap();
        assert_eq!(seen.first().unwrap().done, 40_000);
        let last = seen.last().unwrap();
        assert_eq!(last.done, 100_000);
        assert_eq!(last.total, Some(100_000));
        assert_eq!(last.percent, Some(100.0));
    }

    #[tokio::test]
    async fn download_restarts_when_server_ignores_range() {
        let tmp = TempDir::new("ignore-range");
        let body = payload(50_000);
        let server = MockServer::start(body.clone(), MockMode::IgnoreRange);
        let dest = tmp.path().join("model.gguf");
        std::fs::write(part_path(&dest), b"stale-garbage").unwrap();

        let outcome = download_resumable(
            &server.url,
            &dest,
            Arc::new(AtomicBool::new(false)),
            None,
            |_| {},
        )
        .await
        .unwrap();
        assert_eq!(outcome, DownloadOutcome::Completed { bytes: 50_000 });
        assert_eq!(std::fs::read(&dest).unwrap(), body);
    }

    #[tokio::test]
    async fn download_pause_keeps_part_and_no_dest() {
        let tmp = TempDir::new("pause");
        let body = payload(2_000_000);
        let server = MockServer::start(body, MockMode::Slow);
        let dest = tmp.path().join("model.gguf");
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel2 = cancel.clone();

        let outcome = download_resumable(&server.url, &dest, cancel, None, move |p| {
            if p.done > 0 {
                cancel2.store(true, Ordering::Relaxed);
            }
        })
        .await
        .unwrap();

        match outcome {
            DownloadOutcome::Paused { bytes } => {
                assert!(bytes > 0 && bytes < 2_000_000, "paused at {bytes}");
                assert_eq!(file_len(&part_path(&dest)), bytes);
            }
            other => panic!("expected Paused, got {other:?}"),
        }
        assert!(!dest.exists());
    }

    #[tokio::test]
    async fn download_cancelled_before_start_makes_no_request() {
        let tmp = TempDir::new("precancel");
        let server = MockServer::start(payload(1000), MockMode::HonorRange);
        let dest = tmp.path().join("model.gguf");
        let outcome = download_resumable(
            &server.url,
            &dest,
            Arc::new(AtomicBool::new(true)),
            None,
            |_| {},
        )
        .await
        .unwrap();
        assert_eq!(outcome, DownloadOutcome::Paused { bytes: 0 });
        assert!(server.ranges.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn download_sha256_verified_and_mismatch_rejected() {
        let tmp = TempDir::new("sha");
        let body = payload(30_000);
        let server = MockServer::start(body.clone(), MockMode::HonorRange);
        let mut hasher = Sha256::new();
        hasher.update(&body);
        let want: String = hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();

        let dest = tmp.path().join("ok.gguf");
        let outcome = download_resumable(
            &server.url,
            &dest,
            Arc::new(AtomicBool::new(false)),
            Some(&want),
            |_| {},
        )
        .await
        .unwrap();
        assert_eq!(outcome, DownloadOutcome::Completed { bytes: 30_000 });
        assert_eq!(sha256_file(&dest).await.unwrap(), want);

        let dest2 = tmp.path().join("bad.gguf");
        let err = download_resumable(
            &server.url,
            &dest2,
            Arc::new(AtomicBool::new(false)),
            Some(&"00".repeat(32)),
            |_| {},
        )
        .await
        .unwrap_err();
        assert!(err.contains("sha256 mismatch"), "{err}");
        assert!(!dest2.exists());
        assert!(part_path(&dest2).exists());
    }

    #[tokio::test]
    async fn detect_endpoints_and_health_check_shape() {
        let endpoints = detect_endpoints().await;
        assert_eq!(endpoints.len(), 3);
        assert_eq!(endpoints[0].name, "LM Studio");
        assert_eq!(endpoints[0].url, "http://127.0.0.1:1234/v1");
        assert_eq!(endpoints[1].url, "http://127.0.0.1:5001/v1");
        assert_eq!(endpoints[2].url, "http://127.0.0.1:8080/v1");
        // Nothing should be listening on the discard port.
        assert!(!health_check("http://127.0.0.1:9/v1", Duration::from_millis(300)).await);
    }

    #[test]
    fn runner_start_rejects_missing_files() {
        let tmp = TempDir::new("runner");
        let err = Runner::start(
            &tmp.path().join("llama-server.exe"),
            &tmp.path().join("model.gguf"),
            DEFAULT_RUNNER_PORT,
        )
        .unwrap_err();
        assert!(err.contains("llama-server not found"), "{err}");
    }
}
