//! Detail surfaces: system stats, document search (RAG-lite), chat export,
//! reply stats, scheduled tasks, diagnostics, audit/gallery readers, GGUF
//! model listing, and command-palette data.
//!
//! Pure and mock-free: every value comes from the OS, the filesystem, or
//! `nvidia-smi`. Anything that cannot be measured on this platform/machine
//! is reported as unavailable (`None`, `0.0` totals, or an explicit
//! "unavailable: ..." label) — never invented.
//!
//! Cross-platform: Linux reads `/proc`; Windows calls kernel32 directly
//! (`GlobalMemoryStatusEx`, `GetDiskFreeSpaceExW`, `GetTickCount64`) so no
//! extra crate features are needed. Other platforms get disk via `df` and
//! labelled-unavailable CPU/RAM/uptime.
//!
//! Skills applied: dashboard-design (labelled stat lines),
//! implementing-command-palettes (fuzzy-filtered command data),
//! agent-self-scheduling (persisted interval tasks, no catch-up storm).

use crate::config::{app_data_dir, Config};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const GIB: f64 = 1024.0 * 1024.0 * 1024.0;

// ---------------------------------------------------------------------------
// System stats
// ---------------------------------------------------------------------------

/// Snapshot of machine stats. `ram_*`/`disk_*` are GiB (labelled GB in UI);
/// a `0.0` total means "unavailable on this platform", not a real zero.
#[derive(Clone, Debug, PartialEq)]
pub struct SysStats {
    /// `None` = unavailable (first Linux sample is taken with a short
    /// delta window, so this is normally `Some` on Linux; `None` on
    /// Windows/other platforms where no cheap delta source is wired).
    pub cpu_percent: Option<f32>,
    pub ram_used_gb: f64,
    pub ram_total_gb: f64,
    pub disk_free_gb: f64,
    pub disk_total_gb: f64,
    /// e.g. `"RTX 3050 · 1.2/8.0 GB · 45%"`; `None` = no NVIDIA GPU /
    /// `nvidia-smi` absent.
    pub gpu: Option<String>,
    pub uptime_secs: Option<u64>,
}

impl SysStats {
    /// Dashboard-ready labelled lines; unavailable values say so.
    pub fn summary_lines(&self) -> Vec<(String, String)> {
        vec![
            (
                "CPU".into(),
                self.cpu_percent
                    .map(|c| format!("{c:.1}%"))
                    .unwrap_or_else(|| "unavailable".into()),
            ),
            (
                "RAM".into(),
                if self.ram_total_gb > 0.0 {
                    format!("{:.1} / {:.1} GB", self.ram_used_gb, self.ram_total_gb)
                } else {
                    "unavailable".into()
                },
            ),
            (
                "Disk free".into(),
                if self.disk_total_gb > 0.0 {
                    format!(
                        "{:.1} / {:.1} GB free",
                        self.disk_free_gb, self.disk_total_gb
                    )
                } else {
                    "unavailable".into()
                },
            ),
            (
                "GPU".into(),
                self.gpu
                    .clone()
                    .unwrap_or_else(|| "unavailable (no NVIDIA GPU / nvidia-smi)".into()),
            ),
            (
                "Uptime".into(),
                self.uptime_secs
                    .map(format_uptime)
                    .unwrap_or_else(|| "unavailable".into()),
            ),
        ]
    }
}

pub fn format_uptime(secs: u64) -> String {
    let (d, h, m) = (secs / 86_400, (secs % 86_400) / 3_600, (secs % 3_600) / 60);
    if d > 0 {
        format!("{d}d {h}h {m}m")
    } else if h > 0 {
        format!("{h}h {m}m")
    } else {
        format!("{m}m {}s", secs % 60)
    }
}

/// Measure current stats; disk figures are for the volume holding
/// `workspace` (nearest existing ancestor if it does not exist yet).
/// GPU probing is cached for 5s; still poll at >= 1s intervals.
pub fn sys_stats(workspace: &Path) -> SysStats {
    let (ram_used_gb, ram_total_gb) = ram_gb();
    let (disk_free_gb, disk_total_gb) = disk_gb(workspace);
    SysStats {
        cpu_percent: cpu_percent(),
        ram_used_gb,
        ram_total_gb,
        disk_free_gb,
        disk_total_gb,
        gpu: gpu_string(),
        uptime_secs: uptime_secs(),
    }
}

#[cfg(target_os = "linux")]
fn cpu_sample() -> Option<(u64, u64)> {
    // (total jiffies, idle+iowait jiffies) from the aggregate "cpu" line.
    let stat = std::fs::read_to_string("/proc/stat").ok()?;
    let line = stat.lines().next()?;
    let mut fields = line.split_whitespace();
    if fields.next()? != "cpu" {
        return None;
    }
    let vals: Vec<u64> = fields.filter_map(|f| f.parse().ok()).collect();
    if vals.len() < 5 {
        return None;
    }
    let total: u64 = vals.iter().sum();
    let idle = vals[3] + vals[4];
    Some((total, idle))
}

#[cfg(target_os = "linux")]
fn cpu_percent() -> Option<f32> {
    static PREV: Mutex<Option<(u64, u64)>> = Mutex::new(None);
    static LAST: Mutex<Option<f32>> = Mutex::new(None);
    let mut prev = PREV.lock().ok()?;
    if prev.is_none() {
        // First call: take a short delta window so the dashboard shows a
        // real number immediately instead of "unavailable" until poll #2.
        // Lock is held across the sleep (first call only, 30ms) so a
        // concurrent caller cannot observe a half-initialised sample.
        *prev = cpu_sample();
        std::thread::sleep(Duration::from_millis(30));
    }
    let now = cpu_sample()?;
    let (pt, pi) = (*prev)?;
    *prev = Some(now);
    let dt = now.0.checked_sub(pt)?;
    let di = now.1.checked_sub(pi)?;
    if dt == 0 {
        // Polled faster than the jiffy clock ticks: repeat last reading.
        return LAST.lock().ok().and_then(|l| *l);
    }
    let pct = ((dt - di) as f64 / dt as f64 * 100.0).clamp(0.0, 100.0) as f32;
    if let Ok(mut last) = LAST.lock() {
        *last = Some(pct);
    }
    Some(pct)
}

#[cfg(not(target_os = "linux"))]
fn cpu_percent() -> Option<f32> {
    // Labelled unavailable: no delta source wired on this platform.
    None
}

#[cfg(target_os = "linux")]
fn ram_gb() -> (f64, f64) {
    let Ok(info) = std::fs::read_to_string("/proc/meminfo") else {
        return (0.0, 0.0);
    };
    let kb = |key: &str| -> Option<f64> {
        info.lines()
            .find(|l| l.starts_with(key))?
            .split_whitespace()
            .nth(1)?
            .parse::<f64>()
            .ok()
    };
    match (kb("MemTotal:"), kb("MemAvailable:")) {
        (Some(total), Some(avail)) if total > 0.0 => {
            ((total - avail) * 1024.0 / GIB, total * 1024.0 / GIB)
        }
        _ => (0.0, 0.0),
    }
}

#[cfg(windows)]
fn ram_gb() -> (f64, f64) {
    match win::memory_status() {
        Some((total, avail)) if total > 0 => ((total - avail) as f64 / GIB, total as f64 / GIB),
        _ => (0.0, 0.0),
    }
}

#[cfg(not(any(target_os = "linux", windows)))]
fn ram_gb() -> (f64, f64) {
    (0.0, 0.0)
}

#[cfg(target_os = "linux")]
fn uptime_secs() -> Option<u64> {
    std::fs::read_to_string("/proc/uptime")
        .ok()?
        .split_whitespace()
        .next()?
        .parse::<f64>()
        .ok()
        .map(|s| s as u64)
}

#[cfg(windows)]
fn uptime_secs() -> Option<u64> {
    Some(win::tick_count64() / 1000)
}

#[cfg(not(any(target_os = "linux", windows)))]
fn uptime_secs() -> Option<u64> {
    None
}

fn existing_ancestor(path: &Path) -> PathBuf {
    let mut p = if path.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        path.to_path_buf()
    };
    loop {
        if p.exists() {
            return p;
        }
        if !p.pop() {
            return PathBuf::from(".");
        }
    }
}

#[cfg(windows)]
fn disk_gb(workspace: &Path) -> (f64, f64) {
    let dir = existing_ancestor(workspace);
    match win::disk_free_space(&dir) {
        Some((free, total)) if total > 0 => (free as f64 / GIB, total as f64 / GIB),
        _ => (0.0, 0.0),
    }
}

#[cfg(not(windows))]
fn disk_gb(workspace: &Path) -> (f64, f64) {
    // `df -kP <path>`: POSIX one-line format, 1024-byte blocks.
    let dir = existing_ancestor(workspace);
    let Ok(out) = std::process::Command::new("df")
        .arg("-kP")
        .arg(&dir)
        .output()
    else {
        return (0.0, 0.0);
    };
    if !out.status.success() {
        return (0.0, 0.0);
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let Some(line) = text.lines().last() else {
        return (0.0, 0.0);
    };
    let f: Vec<&str> = line.split_whitespace().collect();
    // Filesystem 1024-blocks Used Available Capacity Mounted-on
    if f.len() < 4 {
        return (0.0, 0.0);
    }
    let total_kb: f64 = f[1].parse().unwrap_or(0.0);
    let avail_kb: f64 = f[3].parse().unwrap_or(0.0);
    if total_kb <= 0.0 {
        return (0.0, 0.0);
    }
    (avail_kb * 1024.0 / GIB, total_kb * 1024.0 / GIB)
}

fn gpu_string() -> Option<String> {
    static CACHE: Mutex<Option<(Instant, Option<String>)>> = Mutex::new(None);
    if let Ok(cache) = CACHE.lock() {
        if let Some((at, val)) = &*cache {
            if at.elapsed() < Duration::from_secs(5) {
                return val.clone();
            }
        }
    }
    let val = probe_gpu();
    if let Ok(mut cache) = CACHE.lock() {
        *cache = Some((Instant::now(), val.clone()));
    }
    val
}

fn probe_gpu() -> Option<String> {
    let out = std::process::Command::new("nvidia-smi")
        .args([
            "--query-gpu=name,memory.used,memory.total,utilization.gpu",
            "--format=csv,noheader,nounits",
        ])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().next()?.trim();
    if line.is_empty() {
        return None;
    }
    // "NVIDIA GeForce RTX 3050, 1234, 8192, 45" (MiB, %)
    let parts: Vec<&str> = line.split(',').map(str::trim).collect();
    if parts.len() < 4 {
        return Some(line.to_string());
    }
    let used_mb: f64 = parts[1].parse().unwrap_or(0.0);
    let total_mb: f64 = parts[2].parse().unwrap_or(0.0);
    let util: f64 = parts[3].parse().unwrap_or(0.0);
    Some(format!(
        "{} · {:.1}/{:.1} GB · {:.0}%",
        parts[0],
        used_mb / 1024.0,
        total_mb / 1024.0,
        util
    ))
}

#[cfg(windows)]
mod win {
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    #[repr(C)]
    struct MemoryStatusEx {
        dw_length: u32,
        dw_memory_load: u32,
        ull_total_phys: u64,
        ull_avail_phys: u64,
        ull_total_page_file: u64,
        ull_avail_page_file: u64,
        ull_total_virtual: u64,
        ull_avail_virtual: u64,
        ull_avail_extended_virtual: u64,
    }

    extern "system" {
        fn GlobalMemoryStatusEx(lp_buffer: *mut MemoryStatusEx) -> i32;
        fn GetDiskFreeSpaceExW(
            lp_directory_name: *const u16,
            lp_free_bytes_available: *mut u64,
            lp_total_number_of_bytes: *mut u64,
            lp_total_number_of_free_bytes: *mut u64,
        ) -> i32;
        fn GetTickCount64() -> u64;
    }

    /// (total_phys, avail_phys) in bytes.
    pub fn memory_status() -> Option<(u64, u64)> {
        let mut st = MemoryStatusEx {
            dw_length: std::mem::size_of::<MemoryStatusEx>() as u32,
            dw_memory_load: 0,
            ull_total_phys: 0,
            ull_avail_phys: 0,
            ull_total_page_file: 0,
            ull_avail_page_file: 0,
            ull_total_virtual: 0,
            ull_avail_virtual: 0,
            ull_avail_extended_virtual: 0,
        };
        // SAFETY: st is a correctly-sized, initialised MEMORYSTATUSEX.
        let ok = unsafe { GlobalMemoryStatusEx(&mut st) };
        (ok != 0).then_some((st.ull_total_phys, st.ull_avail_phys))
    }

    /// (free_bytes_for_caller, total_bytes) for the volume holding `dir`.
    pub fn disk_free_space(dir: &Path) -> Option<(u64, u64)> {
        let wide: Vec<u16> = dir
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let (mut free, mut total, mut total_free) = (0u64, 0u64, 0u64);
        // SAFETY: wide is NUL-terminated; out-params are valid u64 slots.
        let ok =
            unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, &mut total, &mut total_free) };
        (ok != 0).then_some((free, total))
    }

    pub fn tick_count64() -> u64 {
        // SAFETY: no arguments, no preconditions.
        unsafe { GetTickCount64() }
    }
}

// ---------------------------------------------------------------------------
// Document search (RAG-lite)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocChunk {
    pub path: PathBuf,
    pub chunk: String,
}

const DOC_EXTS: &[&str] = &["txt", "md", "rs", "py", "js", "ts", "json", "csv", "html"];
const SKIP_DIRS: &[&str] = &[".git", "target", "node_modules"];
const MAX_DOC_BYTES: u64 = 1024 * 1024;
pub const DOC_CHUNK_CHARS: usize = 800;

/// Recursively index text files under `root` into 800-char chunks.
/// Skips `.git`/`target`/`node_modules`, files > 1 MiB, binary files
/// (NUL byte or invalid UTF-8), symlinked directories, and extensions
/// outside txt/md/rs/py/js/ts/json/csv/html. At most `max_files` files
/// are indexed (0 = none). Deterministic (sorted) traversal.
pub fn index_folder(root: &Path, max_files: usize) -> Vec<DocChunk> {
    let mut chunks = Vec::new();
    if max_files == 0 || !root.is_dir() {
        return chunks;
    }
    let mut files_indexed = 0usize;
    let mut stack: Vec<PathBuf> = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut entries: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).collect();
        entries.sort();
        // Push dirs reversed so traversal pops them in sorted order.
        let mut subdirs = Vec::new();
        for path in entries {
            if files_indexed >= max_files {
                break;
            }
            let Ok(ft) = std::fs::symlink_metadata(&path).map(|m| m.file_type()) else {
                continue;
            };
            if ft.is_dir() {
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if !SKIP_DIRS.contains(&name) {
                    subdirs.push(path);
                }
            } else if ft.is_file() && is_doc_file(&path) {
                if let Some(file_chunks) = index_file(&path) {
                    files_indexed += 1;
                    chunks.extend(file_chunks);
                }
            }
        }
        for d in subdirs.into_iter().rev() {
            stack.push(d);
        }
        if files_indexed >= max_files {
            break;
        }
    }
    chunks
}

fn is_doc_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| DOC_EXTS.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

fn index_file(path: &Path) -> Option<Vec<DocChunk>> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.len() > MAX_DOC_BYTES {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    if bytes.iter().take(8192).any(|&b| b == 0) {
        return None; // binary
    }
    let text = String::from_utf8(bytes).ok()?;
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    for window in chars.chunks(DOC_CHUNK_CHARS) {
        let chunk: String = window.iter().collect();
        if !chunk.trim().is_empty() {
            out.push(DocChunk {
                path: path.to_path_buf(),
                chunk,
            });
        }
    }
    Some(out)
}

fn tokenize(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.chars().count() >= 2)
        .map(str::to_string)
        .collect()
}

/// TF-IDF-ish search over indexed chunks. Returns up to `top`
/// `(score, path, snippet)` sorted by score descending; snippet is a
/// ~200-char window around the first matching term. Empty query / `top`
/// of 0 / no chunks yields an empty vec.
pub fn search_docs(chunks: &[DocChunk], query: &str, top: usize) -> Vec<(f32, PathBuf, String)> {
    if top == 0 || chunks.is_empty() {
        return Vec::new();
    }
    let mut terms: Vec<String> = tokenize(query);
    terms.sort();
    terms.dedup();
    if terms.is_empty() {
        return Vec::new();
    }
    let n = chunks.len() as f64;
    let chunk_tokens: Vec<Vec<String>> = chunks.iter().map(|c| tokenize(&c.chunk)).collect();
    let mut df: HashMap<&str, usize> = HashMap::new();
    for tokens in &chunk_tokens {
        let uniq: HashSet<&str> = tokens.iter().map(String::as_str).collect();
        for t in &terms {
            if uniq.contains(t.as_str()) {
                *df.entry(t.as_str()).or_insert(0) += 1;
            }
        }
    }
    let phrase = query.trim().to_lowercase();
    let mut scored: Vec<(f32, PathBuf, String)> = Vec::new();
    for (i, chunk) in chunks.iter().enumerate() {
        let tokens = &chunk_tokens[i];
        if tokens.is_empty() {
            continue;
        }
        let mut counts: HashMap<&str, usize> = HashMap::new();
        for t in tokens {
            *counts.entry(t.as_str()).or_insert(0) += 1;
        }
        let mut score = 0.0f64;
        for t in &terms {
            if let Some(&count) = counts.get(t.as_str()) {
                let idf = ((n + 1.0) / (*df.get(t.as_str()).unwrap_or(&0) as f64 + 1.0)).ln() + 1.0;
                // Sublinear TF, length-normalised so long chunks don't win
                // purely by volume.
                score += (1.0 + (count as f64).ln()) * idf / (tokens.len() as f64).sqrt().max(1.0)
                    * 10.0;
            }
        }
        if score <= 0.0 {
            continue;
        }
        if phrase.chars().count() >= 4 && chunk.chunk.to_lowercase().contains(&phrase) {
            score += 1.5; // exact-phrase bonus
        }
        scored.push((
            score as f32,
            chunk.path.clone(),
            snippet(&chunk.chunk, &terms),
        ));
    }
    scored.sort_by(|a, b| {
        b.0.partial_cmp(&a.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.1.cmp(&b.1))
    });
    scored.truncate(top);
    scored
}

fn snippet(chunk: &str, terms: &[String]) -> String {
    let lower = chunk.to_lowercase();
    let mut hit: Option<usize> = None;
    for t in terms {
        if let Some(pos) = lower.find(t.as_str()) {
            hit = Some(hit.map_or(pos, |h: usize| h.min(pos)));
        }
    }
    let center = hit.unwrap_or(0);
    let mut start = center.saturating_sub(80);
    while start > 0 && !chunk.is_char_boundary(start) {
        start -= 1;
    }
    let mut end = (center + 120).min(chunk.len());
    while end < chunk.len() && !chunk.is_char_boundary(end) {
        end += 1;
    }
    let body = chunk[start..end].replace('\n', " ");
    let body = body.trim();
    format!(
        "{}{}{}",
        if start > 0 { "…" } else { "" },
        body,
        if end < chunk.len() { "…" } else { "" }
    )
}

// ---------------------------------------------------------------------------
// Chat export
// ---------------------------------------------------------------------------

fn one_line(s: &str) -> String {
    s.lines().next().unwrap_or("").trim().to_string()
}

/// Export `(role, content)` messages as Markdown.
pub fn export_chat_md(title: &str, messages: &[(String, String)]) -> String {
    let title = one_line(title);
    let mut out = format!("# {}\n\n", if title.is_empty() { "Chat" } else { &title });
    if messages.is_empty() {
        out.push_str("_No messages._\n");
        return out;
    }
    for (role, content) in messages {
        let role = one_line(role);
        out.push_str(&format!(
            "## {}\n\n{}\n\n",
            if role.is_empty() { "message" } else { &role },
            content.trim()
        ));
    }
    out
}

pub fn escape_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// Export `(role, content)` messages as a standalone HTML document.
/// All title/role/content text is HTML-escaped.
pub fn export_chat_html(title: &str, messages: &[(String, String)]) -> String {
    let title = one_line(title);
    let title = if title.is_empty() { "Chat" } else { &title };
    let mut out = String::new();
    out.push_str("<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n");
    out.push_str(&format!("<title>{}</title>\n", escape_html(title)));
    out.push_str(
        "<style>body{font-family:system-ui,sans-serif;background:#12172b;color:#f2f2f2;\
         max-width:820px;margin:2rem auto;padding:0 1rem;line-height:1.55}\
         h1{color:#ffd43b}.msg{border:1px solid #2a3357;border-radius:10px;\
         padding:.8rem 1rem;margin:.8rem 0;background:#171e38}\
         .role{font-weight:700;color:#ffd43b;text-transform:capitalize;margin-bottom:.4rem}\
         .content{white-space:pre-wrap;word-break:break-word}</style>\n</head>\n<body>\n",
    );
    out.push_str(&format!("<h1>{}</h1>\n", escape_html(title)));
    if messages.is_empty() {
        out.push_str("<p><em>No messages.</em></p>\n");
    }
    for (role, content) in messages {
        let role = one_line(role);
        let role = if role.is_empty() { "message" } else { &role };
        let class: String = role
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        out.push_str(&format!(
            "<div class=\"msg {class}\"><div class=\"role\">{}</div>\
             <div class=\"content\">{}</div></div>\n",
            escape_html(role),
            escape_html(content.trim())
        ));
    }
    out.push_str("</body>\n</html>\n");
    out
}

// ---------------------------------------------------------------------------
// Reply stats
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReplyStats {
    pub tokens_est: usize,
    pub elapsed_ms: u64,
    pub tok_per_sec: f32,
}

impl ReplyStats {
    pub fn new(text: &str, elapsed_ms: u64) -> Self {
        let tokens_est = estimate_tokens(text);
        let tok_per_sec = if elapsed_ms > 0 {
            tokens_est as f32 / (elapsed_ms as f32 / 1000.0)
        } else {
            0.0
        };
        Self {
            tokens_est,
            elapsed_ms,
            tok_per_sec,
        }
    }

    /// e.g. `"~128 tok · 2.4s · 53 tok/s"` (estimate, labelled with `~`).
    pub fn label(&self) -> String {
        format!(
            "~{} tok · {:.1}s · {:.0} tok/s",
            self.tokens_est,
            self.elapsed_ms as f64 / 1000.0,
            self.tok_per_sec
        )
    }
}

pub fn reply_stats(text: &str, elapsed_ms: u64) -> ReplyStats {
    ReplyStats::new(text, elapsed_ms)
}

/// Rough token estimate (no tokenizer dependency): max of chars/4 and
/// words*1.33, at least 1 for non-empty text, 0 for empty/whitespace.
pub fn estimate_tokens(text: &str) -> usize {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return 0;
    }
    let chars = trimmed.chars().count() as f64;
    let words = trimmed.split_whitespace().count() as f64;
    ((chars / 4.0).max(words * 1.33).round() as usize).max(1)
}

// ---------------------------------------------------------------------------
// Scheduled tasks (agent self-scheduling)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScheduledTask {
    pub id: String,
    pub title: String,
    pub prompt: String,
    pub every_minutes: u64,
    pub enabled: bool,
    pub next_run_unix: i64,
    pub last_run_unix: i64,
}

impl Default for ScheduledTask {
    fn default() -> Self {
        Self {
            id: String::new(),
            title: String::new(),
            prompt: String::new(),
            every_minutes: 60,
            enabled: true,
            next_run_unix: 0,
            last_run_unix: 0,
        }
    }
}

pub fn scheduled_path() -> PathBuf {
    app_data_dir().join("scheduled.json")
}

/// Load tasks from the app-data `scheduled.json` (empty if absent/corrupt).
pub fn load_scheduled() -> Vec<ScheduledTask> {
    load_scheduled_from(&scheduled_path())
}

/// Load tasks from `path`; missing or corrupt file yields an empty vec.
pub fn load_scheduled_from(path: &Path) -> Vec<ScheduledTask> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_scheduled(tasks: &[ScheduledTask]) -> std::io::Result<()> {
    save_scheduled_to(&scheduled_path(), tasks)
}

/// Atomically save tasks to `path` (tmp file + rename), creating parents.
pub fn save_scheduled_to(path: &Path, tasks: &[ScheduledTask]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
    std::fs::write(
        &tmp,
        serde_json::to_string_pretty(tasks).unwrap_or_else(|_| "[]".into()),
    )?;
    std::fs::rename(&tmp, path)
}

/// Add a task to `tasks`, returning its unique id. Interval is clamped to
/// at least 1 minute; first run is `now + interval`.
pub fn add_task(
    tasks: &mut Vec<ScheduledTask>,
    title: &str,
    prompt: &str,
    every_minutes: u64,
    now_unix: i64,
) -> String {
    let every = every_minutes.max(1);
    let base = format!("task-{now_unix}-{}", tasks.len() + 1);
    let mut id = base.clone();
    let mut n = 2;
    while tasks.iter().any(|t| t.id == id) {
        id = format!("{base}-{n}");
        n += 1;
    }
    tasks.push(ScheduledTask {
        id: id.clone(),
        title: title.to_string(),
        prompt: prompt.to_string(),
        every_minutes: every,
        enabled: true,
        next_run_unix: now_unix + (every as i64) * 60,
        last_run_unix: 0,
    });
    id
}

pub fn delete_task(tasks: &mut Vec<ScheduledTask>, id: &str) -> bool {
    let before = tasks.len();
    tasks.retain(|t| t.id != id);
    tasks.len() != before
}

/// Flip `enabled`; returns false if no task has `id`.
pub fn toggle_task(tasks: &mut [ScheduledTask], id: &str) -> bool {
    match tasks.iter_mut().find(|t| t.id == id) {
        Some(t) => {
            t.enabled = !t.enabled;
            true
        }
        None => false,
    }
}

/// Enabled tasks whose next run is at or before `now_unix`.
pub fn due_tasks(tasks: &[ScheduledTask], now_unix: i64) -> Vec<ScheduledTask> {
    tasks
        .iter()
        .filter(|t| t.enabled && t.next_run_unix <= now_unix)
        .cloned()
        .collect()
}

/// Record a run at `now_unix` and schedule the next one interval after
/// *now* (missed intervals are skipped, never replayed as a catch-up
/// storm). Returns false if no task has `id`.
pub fn mark_run(tasks: &mut [ScheduledTask], id: &str, now_unix: i64) -> bool {
    match tasks.iter_mut().find(|t| t.id == id) {
        Some(t) => {
            t.last_run_unix = now_unix;
            t.next_run_unix = now_unix + (t.every_minutes.max(1) as i64) * 60;
            true
        }
        None => false,
    }
}

/// Seconds until the next enabled task is due (`None` if none enabled;
/// negative/zero means already due).
pub fn next_due_in_secs(tasks: &[ScheduledTask], now_unix: i64) -> Option<i64> {
    tasks
        .iter()
        .filter(|t| t.enabled)
        .map(|t| t.next_run_unix - now_unix)
        .min()
}

/// Persisted convenience wrappers over the app-data file.
pub fn add_scheduled_task(
    title: &str,
    prompt: &str,
    every_minutes: u64,
    now_unix: i64,
) -> std::io::Result<ScheduledTask> {
    let mut tasks = load_scheduled();
    let id = add_task(&mut tasks, title, prompt, every_minutes, now_unix);
    save_scheduled(&tasks)?;
    Ok(tasks.into_iter().find(|t| t.id == id).unwrap())
}

pub fn delete_scheduled_task(id: &str) -> std::io::Result<bool> {
    let mut tasks = load_scheduled();
    let removed = delete_task(&mut tasks, id);
    if removed {
        save_scheduled(&tasks)?;
    }
    Ok(removed)
}

pub fn toggle_scheduled_task(id: &str) -> std::io::Result<bool> {
    let mut tasks = load_scheduled();
    let found = toggle_task(&mut tasks, id);
    if found {
        save_scheduled(&tasks)?;
    }
    Ok(found)
}

// ---------------------------------------------------------------------------
// Diagnostics (no network)
// ---------------------------------------------------------------------------

/// True if `endpoint` looks like `http(s)://host[:port][/path]` with a
/// non-empty host and a valid port when present. Format only — no network.
pub fn endpoint_format_ok(endpoint: &str) -> bool {
    let e = endpoint.trim();
    let Some(rest) = e
        .strip_prefix("http://")
        .or_else(|| e.strip_prefix("https://"))
    else {
        return false;
    };
    if rest.is_empty() || rest.chars().any(char::is_whitespace) {
        return false;
    }
    let authority = rest.split('/').next().unwrap_or("");
    // Strip optional userinfo.
    let authority = authority.rsplit('@').next().unwrap_or("");
    if authority.is_empty() {
        return false;
    }
    // Host may be [ipv6]:port; otherwise host[:port].
    let (host, port) = if authority.starts_with('[') {
        let Some(end) = authority.find(']') else {
            return false;
        };
        let after = &authority[end + 1..];
        let port = if after.is_empty() {
            None
        } else if let Some(p) = after.strip_prefix(':') {
            Some(p)
        } else {
            return false;
        };
        (&authority[..=end], port)
    } else {
        match authority.rsplit_once(':') {
            Some((h, p)) => (h, Some(p)),
            None => (authority, None),
        }
    };
    if host.is_empty() {
        return false;
    }
    match port {
        None => true,
        Some(p) => p
            .parse::<u32>()
            .map(|v| (1..=65535).contains(&v))
            .unwrap_or(false),
    }
}

fn writable_probe(dir: &Path) -> Result<(), String> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let probe = dir.join(format!(
        ".roventis-diagnostic-probe-{}-{n}",
        std::process::id()
    ));
    std::fs::write(&probe, b"ok").map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&probe);
    Ok(())
}

fn file_check(name: &str, path: &Path, missing_hint: &str) -> (String, bool, String) {
    match std::fs::metadata(path) {
        Ok(m) if m.is_file() => (
            name.into(),
            true,
            format!("{} ({} bytes)", path.display(), m.len()),
        ),
        _ => (
            name.into(),
            false,
            format!("unavailable: {} not found — {missing_hint}", path.display()),
        ),
    }
}

/// Local-only health checks: `(name, ok, detail)`. No network access.
/// Missing optional files are reported as unavailable with a reason.
pub fn run_diagnostics(cfg: &Config) -> Vec<(String, bool, String)> {
    let mut checks: Vec<(String, bool, String)> = Vec::new();

    let errors = cfg.validate();
    checks.push((
        "Config".into(),
        errors.is_empty(),
        if errors.is_empty() {
            format!("valid (backend={}, model={})", cfg.backend, cfg.model)
        } else {
            errors.join("; ")
        },
    ));

    let workspace = PathBuf::from(&cfg.workspace_root);
    let ws_exists = workspace.is_dir();
    checks.push((
        "Workspace exists".into(),
        ws_exists,
        if ws_exists {
            workspace.display().to_string()
        } else {
            format!("unavailable: {} is not a directory", workspace.display())
        },
    ));
    checks.push(if ws_exists {
        match writable_probe(&workspace) {
            Ok(()) => (
                "Workspace writable".into(),
                true,
                "probe write/remove succeeded".into(),
            ),
            Err(e) => (
                "Workspace writable".into(),
                false,
                format!("probe failed: {e}"),
            ),
        }
    } else {
        (
            "Workspace writable".into(),
            false,
            "unavailable: workspace missing, probe skipped".into(),
        )
    });

    let data = app_data_dir();
    checks.push(match writable_probe(&data) {
        Ok(()) => (
            "App data".into(),
            true,
            format!("{} (writable)", data.display()),
        ),
        Err(e) => (
            "App data".into(),
            false,
            format!("{} not writable: {e}", data.display()),
        ),
    });

    if cfg.gguf_path.trim().is_empty() {
        let required = cfg.backend == "gguf";
        checks.push((
            "GGUF model".into(),
            !required,
            if required {
                "unavailable: backend=gguf but no gguf_path configured".into()
            } else {
                format!(
                    "not configured (backend={} does not require it)",
                    cfg.backend
                )
            },
        ));
    } else {
        let p = PathBuf::from(&cfg.gguf_path);
        checks.push(match std::fs::metadata(&p) {
            Ok(m) if m.is_file() && m.len() > 0 => (
                "GGUF model".into(),
                true,
                format!("{} ({:.2} GB)", p.display(), m.len() as f64 / GIB),
            ),
            Ok(_) => (
                "GGUF model".into(),
                false,
                format!("{} exists but is empty/not a file", p.display()),
            ),
            Err(_) => (
                "GGUF model".into(),
                false,
                format!("unavailable: {} not found", p.display()),
            ),
        });
    }

    let ep_ok = endpoint_format_ok(&cfg.endpoint);
    checks.push((
        "Endpoint format".into(),
        ep_ok,
        if ep_ok {
            format!("{} (format only, not contacted)", cfg.endpoint)
        } else {
            format!("invalid endpoint format: {:?}", cfg.endpoint)
        },
    ));

    checks.push(file_check(
        "Sessions file",
        &data.join("sessions.json"),
        "no sessions saved yet",
    ));
    checks.push(file_check(
        "Memory file",
        &data.join("memory.md"),
        "memory brain not created yet",
    ));
    checks.push(file_check(
        "Audit log",
        &data.join("audit.log"),
        "no tool activity audited yet",
    ));

    let stats = sys_stats(&workspace);
    checks.push((
        "Disk free".into(),
        stats.disk_total_gb > 0.0 && stats.disk_free_gb >= 1.0,
        if stats.disk_total_gb > 0.0 {
            format!(
                "{:.1} GB free of {:.1} GB on workspace volume{}",
                stats.disk_free_gb,
                stats.disk_total_gb,
                if stats.disk_free_gb < 1.0 {
                    " (below 1 GB)"
                } else {
                    ""
                }
            )
        } else {
            "unavailable: could not measure workspace volume".into()
        },
    ));

    checks
}

// ---------------------------------------------------------------------------
// Audit log + screenshot gallery
// ---------------------------------------------------------------------------

pub fn audit_path() -> PathBuf {
    app_data_dir().join("audit.log")
}

/// Last `n` lines of the app-data audit log (empty if absent).
pub fn read_audit_tail(n: usize) -> Vec<String> {
    read_audit_tail_from(&audit_path(), n)
}

pub fn read_audit_tail_from(path: &Path, n: usize) -> Vec<String> {
    if n == 0 {
        return Vec::new();
    }
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(n);
    lines[start..].iter().map(|l| l.to_string()).collect()
}

pub fn screenshots_dir() -> PathBuf {
    app_data_dir().join("screenshots")
}

/// PNG/JPG screenshots in app-data, newest first.
pub fn screenshot_gallery() -> Vec<PathBuf> {
    screenshot_gallery_in(&screenshots_dir())
}

pub fn screenshot_gallery_in(dir: &Path) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut items: Vec<(std::time::SystemTime, PathBuf)> = rd
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .map(|e| matches!(e.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg"))
                .unwrap_or(false)
        })
        .filter_map(|p| {
            let m = std::fs::metadata(&p).ok()?;
            if !m.is_file() {
                return None;
            }
            Some((m.modified().unwrap_or(std::time::UNIX_EPOCH), p))
        })
        .collect();
    items.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    items.into_iter().map(|(_, p)| p).collect()
}

// ---------------------------------------------------------------------------
// GGUF model switcher
// ---------------------------------------------------------------------------

/// Scan `dir` and its parent (non-recursive) for `.gguf` files.
/// Returns `(name, path, size_gb)` sorted by name; name is the file stem.
/// If `dir` is a file, its parent is scanned. Empty if nothing found.
pub fn list_gguf_models(dir: &Path) -> Vec<(String, PathBuf, f64)> {
    let base: PathBuf = if dir.is_file() {
        dir.parent().map(Path::to_path_buf).unwrap_or_default()
    } else {
        dir.to_path_buf()
    };
    if base.as_os_str().is_empty() {
        return Vec::new();
    }
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut models: Vec<(String, PathBuf, f64)> = Vec::new();
    let mut dirs = vec![base.clone()];
    if let Some(parent) = base.parent() {
        if parent != base {
            dirs.push(parent.to_path_buf());
        }
    }
    for d in dirs {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for entry in rd.filter_map(|e| e.ok()) {
            let path = entry.path();
            let is_gguf = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("gguf"))
                .unwrap_or(false);
            if !is_gguf || !seen.insert(path.clone()) {
                continue;
            }
            let Ok(meta) = std::fs::metadata(&path) else {
                continue;
            };
            if !meta.is_file() {
                continue;
            }
            let name = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("model")
                .to_string();
            models.push((name, path, meta.len() as f64 / GIB));
        }
    }
    models.sort_by(|a, b| {
        a.0.to_lowercase()
            .cmp(&b.0.to_lowercase())
            .then_with(|| a.1.cmp(&b.1))
    });
    models
}

// ---------------------------------------------------------------------------
// Command palette
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaletteCmd {
    pub label: String,
    pub hint: String,
    /// Stable action id the UI dispatches on, e.g. `"new_chat"`, `"mode:chat"`.
    pub action: String,
}

fn cmd(label: &str, hint: &str, action: &str) -> PaletteCmd {
    PaletteCmd {
        label: label.into(),
        hint: hint.into(),
        action: action.into(),
    }
}

pub fn palette_commands() -> Vec<PaletteCmd> {
    vec![
        cmd("New chat", "Start a fresh conversation", "new_chat"),
        cmd("Mode: Chat", "Plain conversation", "mode:chat"),
        cmd("Mode: Computer", "Control this PC", "mode:computer"),
        cmd("Mode: Coding", "Edit code in the workspace", "mode:coding"),
        cmd("Mode: Browser", "Drive the browser", "mode:browser"),
        cmd("Mode: Pilot", "Autonomous multi-step runs", "mode:pilot"),
        cmd("Mode: Multi-Agent", "Planner + workers", "mode:multi"),
        cmd(
            "Open settings",
            "Backend, model, workspace",
            "open_settings",
        ),
        cmd("Switch model", "Pick a GGUF model file", "switch_model"),
        cmd(
            "Model picker",
            "Scan, fit badge, one-click select",
            "open_models",
        ),
        cmd(
            "Download model catalog",
            "Free GGUF sizes + license",
            "open_models",
        ),
        cmd(
            "Prompt templates",
            "Explain/code/debug/script starters",
            "templates",
        ),
        cmd(
            "Export settings",
            "Settings + profiles JSON, no secrets",
            "export_settings",
        ),
        cmd("Regenerate reply", "Re-run last prompt", "regenerate"),
        cmd(
            "System stats",
            "CPU, RAM, disk, GPU, uptime",
            "system_stats",
        ),
        cmd(
            "Run diagnostics",
            "Local health checks, no network",
            "diagnostics",
        ),
        cmd(
            "Search documents",
            "RAG-lite over the workspace",
            "search_docs",
        ),
        cmd(
            "Export chat as Markdown",
            "Save this conversation .md",
            "export_md",
        ),
        cmd(
            "Export chat as HTML",
            "Save this conversation .html",
            "export_html",
        ),
        cmd(
            "Scheduled tasks",
            "Interval tasks the agent runs itself",
            "scheduled_tasks",
        ),
        cmd(
            "Screenshot gallery",
            "Captured screenshots, newest first",
            "screenshot_gallery",
        ),
        cmd("Audit log", "Recent tool activity", "audit_log"),
        cmd("Memory", "Durable facts the agent remembers", "memory"),
        cmd("Skills", "Installed skills", "skills"),
        cmd("Toggle voice", "Text-to-speech on/off", "toggle_voice"),
        cmd("Toggle desktop pet", "Show/hide the pet", "toggle_pet"),
        cmd(
            "Check for updates",
            "Look for a newer release",
            "check_updates",
        ),
        // v5 feature base
        cmd("Orb demo tour", "Cycle every neural-orb state", "orb_demo"),
        cmd("News headlines", "Free RSS, no API key", "news"),
        cmd("PC status", "CPU/RAM/disk/GPU/uptime detail", "pc_status"),
        cmd(
            "Startup apps",
            "Registry Run keys, read-only",
            "startup_apps",
        ),
        cmd(
            "Temp files size",
            "How much temp junk is sitting there",
            "temp_size",
        ),
        cmd(
            "Clear temp files",
            "Asks approval; locked files skipped",
            "clear_temp",
        ),
        cmd(
            "Explain my screen",
            "Screenshot + local vision only",
            "screen_explain",
        ),
        cmd("List routines", "When I say X, do Y", "list_routines"),
        cmd(
            "Timer 5 minutes",
            "Quick timer (or type your own)",
            "timer_5",
        ),
        cmd(
            "Effort: easy",
            "Short answers, 512 max tokens",
            "effort:easy",
        ),
        cmd(
            "Effort: normal",
            "Balanced, 1536 max tokens",
            "effort:normal",
        ),
        cmd(
            "Effort: hard",
            "Deep thinking, 4096 max tokens",
            "effort:hard",
        ),
        cmd("Language: English", "Reply in English", "language:en"),
        cmd("Language: Hindi", "Reply in Hindi", "language:hi"),
        cmd("Language: Portuguese", "Reply in Portuguese", "language:pt"),
        cmd(
            "HUD: classic orb",
            "Neural orb sidebar (restart panel)",
            "hud:classic",
        ),
        cmd(
            "HUD: character",
            "Vex character sidebar (restart panel)",
            "hud:character",
        ),
    ]
}

/// Fuzzy-filter the built-in palette. Empty query returns everything.
pub fn filter_palette(query: &str) -> Vec<PaletteCmd> {
    filter_palette_in(&palette_commands(), query)
}

/// Fuzzy-filter `commands`: substring matches rank above subsequence
/// matches; label matches rank above hint/action matches. Stable order
/// within equal scores.
pub fn filter_palette_in(commands: &[PaletteCmd], query: &str) -> Vec<PaletteCmd> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return commands.to_vec();
    }
    let mut scored: Vec<(i64, usize, PaletteCmd)> = commands
        .iter()
        .enumerate()
        .filter_map(|(i, c)| palette_score(c, &q).map(|s| (s, i, c.clone())))
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    scored.into_iter().map(|(_, _, c)| c).collect()
}

fn palette_score(c: &PaletteCmd, q: &str) -> Option<i64> {
    let label = c.label.to_lowercase();
    if let Some(pos) = label.find(q) {
        // Earlier substring = better; word-start matches get a bonus.
        let mut score = 1000 - pos as i64;
        if pos == 0 || label.as_bytes().get(pos - 1) == Some(&b' ') {
            score += 100;
        }
        return Some(score);
    }
    if let Some(s) = subsequence_score(&label, q) {
        return Some(500 + s);
    }
    if c.hint.to_lowercase().contains(q) || c.action.to_lowercase().contains(q) {
        return Some(100);
    }
    None
}

/// Score if every char of `q` appears in `text` in order; tighter and
/// earlier matches score higher.
fn subsequence_score(text: &str, q: &str) -> Option<i64> {
    let mut chars = text.char_indices();
    let mut first: Option<usize> = None;
    let mut last = 0usize;
    for qc in q.chars() {
        if qc == ' ' {
            continue;
        }
        let mut found = false;
        for (i, tc) in chars.by_ref() {
            if tc == qc {
                first.get_or_insert(i);
                last = i;
                found = true;
                break;
            }
        }
        if !found {
            return None;
        }
    }
    let span = last - first.unwrap_or(0);
    Some((200 - span as i64).max(0))
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn temp_dir(tag: &str) -> PathBuf {
        static N: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "roventis-detail-test-{}-{tag}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn sys_stats_sane() {
        let dir = temp_dir("stats");
        let s = sys_stats(&dir);
        #[cfg(target_os = "linux")]
        {
            assert!(s.ram_total_gb > 0.0, "ram total {s:?}");
            assert!(s.ram_used_gb >= 0.0 && s.ram_used_gb <= s.ram_total_gb);
            assert!(s.uptime_secs.is_some());
            let cpu = s.cpu_percent.expect("linux cpu delta");
            assert!((0.0..=100.0).contains(&cpu), "cpu {cpu}");
        }
        #[cfg(not(windows))]
        assert!(s.disk_total_gb > 0.0, "disk total {s:?}");
        assert!(s.disk_free_gb <= s.disk_total_gb + 0.001);
        let lines = s.summary_lines();
        assert_eq!(lines.len(), 5);
        assert!(lines.iter().all(|(_, v)| !v.is_empty()));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn uptime_format() {
        assert_eq!(format_uptime(45), "0m 45s");
        assert_eq!(format_uptime(3_660), "1h 1m");
        assert_eq!(format_uptime(90_061), "1d 1h 1m");
    }

    #[test]
    fn index_and_search_docs() {
        let dir = temp_dir("docs");
        std::fs::write(
            dir.join("notes.md"),
            "The rover battery lasts nine hours. Battery swaps are quick.",
        )
        .unwrap();
        std::fs::write(dir.join("code.rs"), "fn main() { println!(\"battery\"); }").unwrap();
        std::fs::write(dir.join("skip.exe"), "battery battery battery").unwrap();
        std::fs::write(dir.join("binary.txt"), [0x62u8, 0x00, 0x62]).unwrap();
        std::fs::create_dir_all(dir.join("node_modules")).unwrap();
        std::fs::write(dir.join("node_modules/dep.md"), "battery ".repeat(50)).unwrap();
        std::fs::create_dir_all(dir.join(".git")).unwrap();
        std::fs::write(dir.join(".git/log.md"), "battery ".repeat(50)).unwrap();
        std::fs::write(dir.join("big.md"), "x".repeat(1024 * 1024 + 1)).unwrap();

        let chunks = index_folder(&dir, 100);
        assert_eq!(chunks.len(), 2, "chunks: {chunks:?}");
        assert!(chunks.iter().all(|c| c.chunk.chars().count() <= 800));

        let hits = search_docs(&chunks, "rover battery", 5);
        assert!(!hits.is_empty());
        assert!(hits[0].1.ends_with("notes.md"), "hits {hits:?}");
        assert!(hits[0].0 > 0.0);
        assert!(hits[0].2.to_lowercase().contains("battery"));
        assert!(search_docs(&chunks, "", 5).is_empty());
        assert!(search_docs(&chunks, "battery", 0).is_empty());
        assert!(search_docs(&chunks, "nonexistentterm", 5).is_empty());
        assert_eq!(index_folder(&dir, 1).len(), 1);
        assert!(index_folder(&dir, 0).is_empty());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn chunking_800_chars() {
        let dir = temp_dir("chunk");
        std::fs::write(dir.join("a.txt"), "a".repeat(2000)).unwrap();
        let chunks = index_folder(&dir, 10);
        assert_eq!(chunks.len(), 3);
        assert_eq!(chunks[0].chunk.chars().count(), 800);
        assert_eq!(chunks[2].chunk.chars().count(), 400);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn export_md_and_html_escaped() {
        let msgs = vec![
            (
                "user".to_string(),
                "hi <script>alert(1)</script>".to_string(),
            ),
            ("assistant".to_string(), "a & b \"quoted\"".to_string()),
        ];
        let md = export_chat_md("My <Chat>", &msgs);
        assert!(md.starts_with("# My <Chat>"));
        assert!(md.contains("## user"));
        assert!(md.contains("hi <script>")); // md is not escaped
        let html = export_chat_html("My <Chat>", &msgs);
        assert!(html.contains("<title>My &lt;Chat&gt;</title>"));
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(!html.contains("<script>alert"));
        assert!(html.contains("a &amp; b &quot;quoted&quot;"));
        assert!(export_chat_md("", &[]).contains("_No messages._"));
        assert!(export_chat_html("", &[]).contains("No messages."));
    }

    #[test]
    fn tokens_and_reply_stats() {
        assert_eq!(estimate_tokens(""), 0);
        assert_eq!(estimate_tokens("   \n "), 0);
        assert_eq!(estimate_tokens("hi"), 1);
        let t = estimate_tokens("the quick brown fox jumps over the lazy dog");
        assert!((8..=16).contains(&t), "tokens {t}");
        let r = reply_stats("hello world this is a reply", 2000);
        assert!(r.tokens_est > 0);
        assert_eq!(r.elapsed_ms, 2000);
        assert!((r.tok_per_sec - r.tokens_est as f32 / 2.0).abs() < 0.01);
        assert_eq!(reply_stats("x", 0).tok_per_sec, 0.0);
        assert!(r.label().contains("tok/s"));
    }

    #[test]
    fn scheduled_crud_due_and_persist() {
        let dir = temp_dir("sched");
        let path = dir.join("sub/scheduled.json");
        let mut tasks: Vec<ScheduledTask> = Vec::new();
        let id1 = add_task(&mut tasks, "Check mail", "summarise inbox", 30, 1_000);
        let id2 = add_task(&mut tasks, "Backup", "run backup", 0, 1_000); // clamped to 1m
        assert_ne!(id1, id2);
        assert_eq!(tasks[0].next_run_unix, 1_000 + 30 * 60);
        assert_eq!(tasks[1].every_minutes, 1);

        assert!(due_tasks(&tasks, 1_000).is_empty());
        assert_eq!(due_tasks(&tasks, 1_000 + 60).len(), 1);
        assert_eq!(next_due_in_secs(&tasks, 1_000), Some(60));

        assert!(toggle_task(&mut tasks, &id2));
        assert!(due_tasks(&tasks, 1_000 + 60).is_empty());
        assert!(toggle_task(&mut tasks, &id2));
        assert!(!toggle_task(&mut tasks, "nope"));

        // mark_run skips missed intervals: next is now+interval.
        assert!(mark_run(&mut tasks, &id1, 100_000));
        assert_eq!(tasks[0].last_run_unix, 100_000);
        assert_eq!(tasks[0].next_run_unix, 100_000 + 30 * 60);
        assert!(!mark_run(&mut tasks, "nope", 0));

        save_scheduled_to(&path, &tasks).unwrap();
        let loaded = load_scheduled_from(&path);
        assert_eq!(loaded, tasks);
        assert!(load_scheduled_from(&dir.join("missing.json")).is_empty());
        std::fs::write(dir.join("corrupt.json"), "{not json").unwrap();
        assert!(load_scheduled_from(&dir.join("corrupt.json")).is_empty());

        assert!(delete_task(&mut tasks, &id1));
        assert!(!delete_task(&mut tasks, &id1));
        assert_eq!(tasks.len(), 1);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn endpoint_formats() {
        assert!(endpoint_format_ok("http://127.0.0.1:1234/v1"));
        assert!(endpoint_format_ok("https://api.example.com/v1"));
        assert!(endpoint_format_ok("http://localhost:5001"));
        assert!(endpoint_format_ok("http://[::1]:1234/v1"));
        assert!(!endpoint_format_ok(""));
        assert!(!endpoint_format_ok("127.0.0.1:1234"));
        assert!(!endpoint_format_ok("ftp://example.com"));
        assert!(!endpoint_format_ok("http://"));
        assert!(!endpoint_format_ok("http://host:99999"));
        assert!(!endpoint_format_ok("http://host:abc"));
        assert!(!endpoint_format_ok("http://exa mple.com"));
    }

    #[test]
    fn diagnostics_shape() {
        let dir = temp_dir("diag");
        let gguf = dir.join("model.gguf");
        std::fs::write(&gguf, vec![0u8; 2048]).unwrap();
        let cfg = Config {
            workspace_root: dir.to_string_lossy().into_owned(),
            gguf_path: gguf.to_string_lossy().into_owned(),
            ..Config::default()
        };
        let checks = run_diagnostics(&cfg);
        assert_eq!(checks.len(), 10, "checks {checks:?}");
        let get = |name: &str| checks.iter().find(|(n, _, _)| n == name).unwrap();
        assert!(get("Config").1, "{:?}", get("Config"));
        assert!(get("Workspace exists").1);
        assert!(get("Workspace writable").1);
        assert!(get("App data").1);
        assert!(get("GGUF model").1, "{:?}", get("GGUF model"));
        assert!(get("Endpoint format").1);
        // Probe file cleaned up.
        assert!(!std::fs::read_dir(&dir).unwrap().any(|e| e
            .unwrap()
            .file_name()
            .to_string_lossy()
            .contains("probe")));

        let bad = Config {
            workspace_root: dir.join("nope").to_string_lossy().into_owned(),
            backend: "gguf".into(),
            gguf_path: String::new(),
            endpoint: "not a url".into(),
            ..Config::default()
        };
        let checks = run_diagnostics(&bad);
        let get = |name: &str| checks.iter().find(|(n, _, _)| n == name).unwrap();
        assert!(!get("Workspace exists").1);
        assert!(!get("Workspace writable").1);
        assert!(!get("GGUF model").1);
        assert!(get("GGUF model").2.contains("unavailable"));
        assert!(!get("Endpoint format").1);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn audit_tail_and_gallery() {
        let dir = temp_dir("audit");
        let log = dir.join("audit.log");
        std::fs::write(&log, "one\ntwo\nthree\nfour\n").unwrap();
        assert_eq!(read_audit_tail_from(&log, 2), vec!["three", "four"]);
        assert_eq!(read_audit_tail_from(&log, 99).len(), 4);
        assert!(read_audit_tail_from(&log, 0).is_empty());
        assert!(read_audit_tail_from(&dir.join("missing.log"), 5).is_empty());

        let shots = dir.join("screenshots");
        std::fs::create_dir_all(&shots).unwrap();
        std::fs::write(shots.join("old.png"), b"x").unwrap();
        std::thread::sleep(Duration::from_millis(15));
        std::fs::write(shots.join("new.jpg"), b"x").unwrap();
        std::fs::write(shots.join("notes.txt"), b"x").unwrap();
        let gallery = screenshot_gallery_in(&shots);
        assert_eq!(gallery.len(), 2);
        assert!(gallery[0].ends_with("new.jpg"), "gallery {gallery:?}");
        assert!(gallery[1].ends_with("old.png"));
        assert!(screenshot_gallery_in(&dir.join("missing")).is_empty());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn gguf_listing_scans_dir_and_parent() {
        let dir = temp_dir("gguf");
        let sub = dir.join("models");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(sub.join("beta.gguf"), vec![0u8; 1024]).unwrap();
        std::fs::write(dir.join("alpha.GGUF"), vec![0u8; 2048]).unwrap();
        std::fs::write(sub.join("readme.md"), b"x").unwrap();
        let models = list_gguf_models(&sub);
        assert_eq!(models.len(), 2, "models {models:?}");
        assert_eq!(models[0].0, "alpha");
        assert_eq!(models[1].0, "beta");
        assert!(models[0].2 > models[1].2 && models[1].2 > 0.0);
        // Passing a file scans its parent (+ grandparent).
        assert_eq!(list_gguf_models(&sub.join("beta.gguf")).len(), 2);
        assert!(list_gguf_models(Path::new("")).is_empty());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn palette_filtering() {
        let all = palette_commands();
        assert!(all.len() >= 15);
        assert!(all
            .iter()
            .all(|c| !c.label.is_empty() && !c.action.is_empty()));
        assert_eq!(filter_palette("").len(), all.len());
        let hits = filter_palette("export");
        assert_eq!(hits.len(), 3);
        assert!(hits.iter().all(|c| c.action.starts_with("export_")));
        // Subsequence fuzzy: "sysstat" -> System stats first.
        let hits = filter_palette("sysstat");
        assert_eq!(hits[0].action, "system_stats", "hits {hits:?}");
        // Hint match.
        assert!(filter_palette("RAG-lite")
            .iter()
            .any(|c| c.action == "search_docs"));
        assert!(filter_palette("zzzzqqqq").is_empty());
    }
}
