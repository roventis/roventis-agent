//! Auto-update core (no UI): check GitHub Releases, download with progress,
//! verify SHA-256, stage the new exe, swap on next startup, roll back.
//!
//! Nothing here is silent or automatic: [`check_latest`] only reads,
//! [`download_with_progress`] only writes the file it is told to, and
//! [`apply_update`] / [`rollback`] must only be called after the user has
//! explicitly confirmed the update/rollback in the UI. The running exe is
//! never overwritten in place — the new build is staged as `<exe>.new`
//! with a pending-update marker, and [`apply_pending_on_startup`] performs
//! the rename swap (keeping `<exe>.bak`) before the app proper starts.

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::cmp::Ordering;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// Version of this build, from Cargo.toml.
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Default release feed. The repo is not pushed yet, so this currently
/// returns 404 — [`check_latest`] maps that to `Ok(None)` ("no releases
/// yet"), not an error.
pub const DEFAULT_UPDATE_ENDPOINT: &str =
    "https://api.github.com/repos/roventis/roventis-agent/releases/latest";

const USER_AGENT: &str = concat!("roventis-agent/", env!("CARGO_PKG_VERSION"));

/// One downloadable release, parsed from GitHub Releases JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseInfo {
    /// Version without the leading `v` (e.g. `1.2.0`).
    pub version: String,
    /// Release notes / changelog (the release `body`).
    pub notes: String,
    /// Direct download URL of the `.exe` asset.
    pub asset_url: String,
    /// File name of the `.exe` asset.
    pub asset_name: String,
    /// Expected SHA-256 (lowercase hex) when known: from a checksum line in
    /// the release body, or fetched from the `.sha256` asset by
    /// [`check_latest`]. `None` means unverifiable — the UI should warn and
    /// let the user decide; never treat it as verified.
    pub sha256: Option<String>,
    /// Download URL of a `.sha256` checksum asset, when the release has one.
    pub sha256_url: Option<String>,
}

// ---------------------------------------------------------------------------
// Versions
// ---------------------------------------------------------------------------

/// Parse a semver-ish version (`v1.2.3`, `1.2`, `1.2.3-beta.1+build`) into
/// `(major, minor, patch)`. Pre-release/build suffixes are ignored for
/// ordering. Returns `None` for anything non-numeric.
pub fn parse_version(text: &str) -> Option<(u64, u64, u64)> {
    let text = text.trim();
    let text = text
        .strip_prefix('v')
        .or_else(|| text.strip_prefix('V'))
        .unwrap_or(text);
    let core = text.split(['-', '+']).next().unwrap_or("");
    if core.is_empty() {
        return None;
    }
    let mut parts = [0u64; 3];
    for (i, part) in core.split('.').enumerate() {
        if i >= 3 || part.is_empty() || !part.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        parts[i] = part.parse().ok()?;
    }
    Some((parts[0], parts[1], parts[2]))
}

/// Compare two version strings. `None` when either is unparseable.
pub fn compare_versions(a: &str, b: &str) -> Option<Ordering> {
    Some(parse_version(a)?.cmp(&parse_version(b)?))
}

/// True when `candidate` is strictly newer than `current`.
/// Unparseable versions are never "newer" (fail closed).
pub fn is_newer(candidate: &str, current: &str) -> bool {
    compare_versions(candidate, current) == Some(Ordering::Greater)
}

// ---------------------------------------------------------------------------
// Release parsing
// ---------------------------------------------------------------------------

/// First standalone 64-char hex token in `text`, lowercased. Prefers a line
/// mentioning sha256/checksum when one carries a hash.
pub fn extract_sha256(text: &str) -> Option<String> {
    fn scan(line: &str) -> Option<String> {
        let bytes = line.as_bytes();
        let mut i = 0;
        while i + 64 <= bytes.len() {
            let window = &line[i..i + 64];
            let boundary_before = i == 0 || !bytes[i - 1].is_ascii_hexdigit();
            let boundary_after = i + 64 == bytes.len() || !bytes[i + 64].is_ascii_hexdigit();
            if boundary_before && boundary_after && window.chars().all(|c| c.is_ascii_hexdigit()) {
                return Some(window.to_lowercase());
            }
            i += 1;
        }
        None
    }
    for line in text.lines() {
        let lower = line.to_lowercase();
        if lower.contains("sha256") || lower.contains("sha-256") || lower.contains("checksum") {
            if let Some(hash) = scan(line) {
                return Some(hash);
            }
        }
    }
    text.lines().find_map(scan)
}

/// Parse a GitHub Releases API object (`tag_name`, `body`, `assets[]`).
/// Picks the `.exe` asset (preferring names mentioning roventis/windows/
/// x64 when several exist) and a `.sha256` asset / body checksum if present.
pub fn parse_release_json(json: &str) -> Result<ReleaseInfo, String> {
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("invalid release JSON: {e}"))?;
    parse_release_value(&value)
}

/// [`parse_release_json`] for an already-parsed JSON value.
pub fn parse_release_value(value: &serde_json::Value) -> Result<ReleaseInfo, String> {
    let tag = value
        .get("tag_name")
        .and_then(|v| v.as_str())
        .ok_or("release JSON has no tag_name")?;
    let version = tag.trim().trim_start_matches(['v', 'V']).to_string();
    if parse_version(&version).is_none() {
        return Err(format!("unparseable release version `{tag}`"));
    }
    let notes = value
        .get("body")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let assets = value
        .get("assets")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let asset_field = |asset: &serde_json::Value, key: &str| -> String {
        asset
            .get(key)
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string()
    };

    let mut exe_assets: Vec<(String, String)> = Vec::new(); // (name, url)
    let mut sha256_url: Option<String> = None;
    for asset in &assets {
        let name = asset_field(asset, "name");
        let url = asset_field(asset, "browser_download_url");
        if name.is_empty() || url.is_empty() {
            continue;
        }
        let lower = name.to_lowercase();
        if lower.ends_with(".sha256") || lower.ends_with(".sha256.txt") {
            if sha256_url.is_none() {
                sha256_url = Some(url);
            }
        } else if lower.ends_with(".exe") {
            exe_assets.push((name, url));
        }
    }
    if exe_assets.is_empty() {
        return Err(format!("release {version} has no .exe asset"));
    }
    // Prefer the most obviously-ours exe when a release ships several.
    exe_assets.sort_by_key(|(name, _)| {
        let lower = name.to_lowercase();
        let mut rank = 0;
        if lower.contains("roventis") {
            rank -= 4;
        }
        if lower.contains("windows") || lower.contains("win") {
            rank -= 2;
        }
        if lower.contains("x64") || lower.contains("amd64") {
            rank -= 1;
        }
        rank
    });
    let (asset_name, asset_url) = exe_assets.into_iter().next().unwrap();

    Ok(ReleaseInfo {
        version,
        sha256: extract_sha256(&notes),
        notes,
        asset_url,
        asset_name,
        sha256_url,
    })
}

// ---------------------------------------------------------------------------
// Checking / downloading (network)
// ---------------------------------------------------------------------------

fn http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .build()
        .map_err(|e| e.to_string())
}

/// Fetch the latest release from `endpoint_url` (a GitHub Releases API URL;
/// see [`DEFAULT_UPDATE_ENDPOINT`]).
///
/// `Ok(None)` means "no releases yet" (HTTP 404 — expected until the repo
/// is pushed and a first release published). When the release carries a
/// `.sha256` asset but no checksum in its notes, the checksum file is
/// fetched (best effort) so [`ReleaseInfo::sha256`] is populated.
pub async fn check_latest(endpoint_url: &str) -> Result<Option<ReleaseInfo>, String> {
    let client = http_client()?;
    let response = client
        .get(endpoint_url)
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("update check failed: {e}"))?;
    let status = response.status();
    if status == reqwest::StatusCode::NOT_FOUND {
        return Ok(None); // no releases yet
    }
    if !status.is_success() {
        return Err(format!("update check failed: HTTP {status}"));
    }
    let text = response
        .text()
        .await
        .map_err(|e| format!("update check failed: {e}"))?;
    let mut release = parse_release_json(&text)?;
    if release.sha256.is_none() {
        if let Some(url) = &release.sha256_url {
            if let Ok(resp) = client.get(url).send().await {
                if resp.status().is_success() {
                    if let Ok(body) = resp.text().await {
                        release.sha256 = extract_sha256(&body);
                    }
                }
            }
        }
    }
    Ok(Some(release))
}

/// Like [`check_latest`], but returns the release only when it is newer
/// than [`CURRENT_VERSION`].
pub async fn check_for_update(endpoint_url: &str) -> Result<Option<ReleaseInfo>, String> {
    match check_latest(endpoint_url).await? {
        Some(release) if is_newer(&release.version, CURRENT_VERSION) => Ok(Some(release)),
        _ => Ok(None),
    }
}

/// Download `url` to `dest`, streaming via `dest` + `.part` and renaming
/// into place only on success (a failed download removes the `.part`).
/// `on_progress(downloaded_bytes, total_bytes)` is called per chunk;
/// total is 0 when the server sends no Content-Length.
pub async fn download_with_progress<F: FnMut(u64, u64)>(
    url: &str,
    dest: &Path,
    mut on_progress: F,
) -> Result<PathBuf, String> {
    if let Some(parent) = dest.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
    }
    let client = http_client()?;
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("download failed: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("download failed: HTTP {}", response.status()));
    }
    let total = response.content_length().unwrap_or(0);
    let part = suffixed(dest, ".part");
    let result = async {
        let mut file = std::fs::File::create(&part)
            .map_err(|e| format!("cannot create {}: {e}", part.display()))?;
        let mut downloaded: u64 = 0;
        let mut stream = response.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|e| format!("download failed: {e}"))?;
            file.write_all(&chunk)
                .map_err(|e| format!("cannot write {}: {e}", part.display()))?;
            downloaded += chunk.len() as u64;
            on_progress(downloaded, total);
        }
        file.flush()
            .map_err(|e| format!("cannot write {}: {e}", part.display()))?;
        drop(file);
        if total > 0 && downloaded != total {
            return Err(format!(
                "download incomplete: {downloaded} of {total} bytes"
            ));
        }
        if dest.exists() {
            std::fs::remove_file(dest)
                .map_err(|e| format!("cannot replace {}: {e}", dest.display()))?;
        }
        std::fs::rename(&part, dest)
            .map_err(|e| format!("cannot move download to {}: {e}", dest.display()))?;
        Ok(dest.to_path_buf())
    }
    .await;
    if result.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    result
}

/// Download then verify. With `expected_sha256 = Some(..)` a mismatch
/// deletes the download and errors (see [`verify_sha256`]). With `None`
/// the file is left unverified — the caller must have warned the user.
pub async fn download_and_verify<F: FnMut(u64, u64)>(
    url: &str,
    dest: &Path,
    expected_sha256: Option<&str>,
    on_progress: F,
) -> Result<PathBuf, String> {
    let path = download_with_progress(url, dest, on_progress).await?;
    if let Some(expected) = expected_sha256 {
        verify_sha256(&path, expected)?;
    }
    Ok(path)
}

// ---------------------------------------------------------------------------
// Checksums
// ---------------------------------------------------------------------------

/// SHA-256 of a file, lowercase hex, streamed (no whole-file load).
pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let n = file
            .read(&mut buffer)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

/// Verify a *downloaded update candidate* against its expected SHA-256
/// (`expected` may be a bare hash or a `hash  filename` checksum line).
///
/// Fail-closed: on mismatch — or a malformed expected hash — the candidate
/// file is deleted and an error returned, so a tampered/corrupt download
/// can never be staged. Only call this on the downloaded candidate, never
/// on the installed exe.
pub fn verify_sha256(path: &Path, expected: &str) -> Result<(), String> {
    let Some(expected) = extract_sha256(expected) else {
        let _ = std::fs::remove_file(path);
        return Err("expected SHA-256 is malformed; download discarded".to_string());
    };
    let actual = sha256_file(path)?;
    if actual != expected {
        let _ = std::fs::remove_file(path);
        return Err(format!(
            "SHA-256 mismatch (expected {expected}, got {actual}); download discarded"
        ));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Staging / swap / rollback (all path-parameterised, testable)
// ---------------------------------------------------------------------------

fn suffixed(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

/// Backup of the previous exe: `<exe>.bak`.
pub fn backup_path(current_exe: &Path) -> PathBuf {
    suffixed(current_exe, ".bak")
}
/// Staged new exe awaiting the startup swap: `<exe>.new`.
pub fn staged_path(current_exe: &Path) -> PathBuf {
    suffixed(current_exe, ".new")
}
/// Marker written by [`apply_update`]: `<exe>.pending-update.json`.
pub fn marker_path(current_exe: &Path) -> PathBuf {
    suffixed(current_exe, ".pending-update.json")
}
fn old_path(current_exe: &Path) -> PathBuf {
    suffixed(current_exe, ".old")
}

/// A staged update recorded in the pending-update marker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingUpdate {
    pub staged_path: PathBuf,
    pub backup_path: PathBuf,
    /// SHA-256 of the staged exe, re-verified before the swap.
    pub sha256: String,
    /// Unix seconds when the update was staged.
    pub staged_at_unix: u64,
}

/// Read the pending-update marker, if one exists and parses.
pub fn pending_update(current_exe: &Path) -> Option<PendingUpdate> {
    let text = std::fs::read_to_string(marker_path(current_exe)).ok()?;
    serde_json::from_str(&text).ok()
}

fn copy_via_part(src: &Path, dest: &Path) -> Result<(), String> {
    let part = suffixed(dest, ".part");
    std::fs::copy(src, &part)
        .map_err(|e| format!("cannot copy {} to {}: {e}", src.display(), part.display()))?;
    if dest.exists() {
        std::fs::remove_file(dest)
            .map_err(|e| format!("cannot replace {}: {e}", dest.display()))?;
    }
    std::fs::rename(&part, dest)
        .map_err(|e| format!("cannot move {} into place: {e}", dest.display()))
}

/// Stage a verified new exe for installation on next startup: back the
/// current exe up to `<exe>.bak`, copy `new_exe` to `<exe>.new`, and write
/// the pending-update marker (with the staged file's SHA-256). Returns the
/// marker path. The running exe is not touched.
///
/// **Never silent:** only call this after the user has explicitly confirmed
/// the update, and after [`verify_sha256`] has passed on `new_exe`.
pub fn apply_update(new_exe: &Path, current_exe: &Path) -> Result<PathBuf, String> {
    let meta =
        std::fs::metadata(new_exe).map_err(|e| format!("new exe {}: {e}", new_exe.display()))?;
    if !meta.is_file() || meta.len() == 0 {
        return Err(format!("new exe {} is missing or empty", new_exe.display()));
    }
    if !current_exe.is_file() {
        return Err(format!("current exe {} not found", current_exe.display()));
    }
    if new_exe == current_exe {
        return Err("new exe and current exe are the same file".to_string());
    }
    copy_via_part(current_exe, &backup_path(current_exe))?;
    copy_via_part(new_exe, &staged_path(current_exe))?;
    let pending = PendingUpdate {
        staged_path: staged_path(current_exe),
        backup_path: backup_path(current_exe),
        sha256: sha256_file(&staged_path(current_exe))?,
        staged_at_unix: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
    };
    let marker = marker_path(current_exe);
    let text = serde_json::to_string_pretty(&pending).map_err(|e| e.to_string())?;
    std::fs::write(&marker, text).map_err(|e| format!("cannot write {}: {e}", marker.display()))?;
    Ok(marker)
}

/// Perform a staged swap at startup, before the app proper runs.
///
/// Returns `Ok(false)` when no update is pending. When one is, the staged
/// exe's SHA-256 is re-verified against the marker (a mismatch discards
/// the staged file and marker and errors — the current exe stays), the
/// current exe is refreshed into `<exe>.bak`, then renames swap the new
/// exe in (`<exe>` -> `<exe>.old`, `<exe>.new` -> `<exe>`), which also
/// works while the old exe is the running process on Windows. On failure
/// the old exe is renamed back.
pub fn apply_pending_on_startup(current_exe: &Path) -> Result<bool, String> {
    let marker = marker_path(current_exe);
    if !marker.exists() {
        return Ok(false);
    }
    let Some(pending) = pending_update(current_exe) else {
        let _ = std::fs::remove_file(&marker);
        return Err("pending-update marker was unreadable; discarded".to_string());
    };
    // Never trust paths inside the marker: the staged file must be exactly
    // the expected sibling of the current exe.
    let staged = staged_path(current_exe);
    if pending.staged_path != staged || !staged.is_file() {
        let _ = std::fs::remove_file(&marker);
        return Err("staged update file missing; pending update discarded".to_string());
    }
    let actual = sha256_file(&staged)?;
    if actual != pending.sha256.to_lowercase() {
        let _ = std::fs::remove_file(&staged);
        let _ = std::fs::remove_file(&marker);
        return Err(
            "staged update failed SHA-256 re-verification; discarded, current version kept"
                .to_string(),
        );
    }
    // Refresh the backup to the version being replaced, then rename-swap.
    copy_via_part(current_exe, &backup_path(current_exe))?;
    let old = old_path(current_exe);
    if old.exists() {
        std::fs::remove_file(&old).map_err(|e| format!("cannot remove {}: {e}", old.display()))?;
    }
    std::fs::rename(current_exe, &old)
        .map_err(|e| format!("cannot move current exe aside: {e}"))?;
    if let Err(e) = std::fs::rename(&staged, current_exe) {
        let _ = std::fs::rename(&old, current_exe); // put the old exe back
        return Err(format!("cannot move new exe into place: {e}"));
    }
    let _ = std::fs::remove_file(&old);
    let _ = std::fs::remove_file(&marker);
    Ok(true)
}

/// Restore `<exe>.bak` over the current exe (rename-swap, backup kept so
/// rollback can be repeated). Also clears any pending update.
///
/// **Never silent:** only call after the user explicitly confirms rollback.
pub fn rollback(current_exe: &Path) -> Result<(), String> {
    let backup = backup_path(current_exe);
    if !backup.is_file() {
        return Err(format!("no backup at {} to roll back to", backup.display()));
    }
    // Stage the backup beside the exe, then rename-swap like the update.
    let staged = suffixed(current_exe, ".rollback");
    copy_via_part(&backup, &staged)?;
    let old = old_path(current_exe);
    if old.exists() {
        let _ = std::fs::remove_file(&old);
    }
    if current_exe.exists() {
        std::fs::rename(current_exe, &old)
            .map_err(|e| format!("cannot move current exe aside: {e}"))?;
    }
    if let Err(e) = std::fs::rename(&staged, current_exe) {
        let _ = std::fs::rename(&old, current_exe);
        return Err(format!("cannot restore backup exe: {e}"));
    }
    let _ = std::fs::remove_file(&old);
    let _ = std::fs::remove_file(marker_path(current_exe));
    let _ = std::fs::remove_file(staged_path(current_exe));
    Ok(())
}

pub fn update_banner(version: &str, changelog: &str) -> String {
    let first = changelog
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("");
    format!("Update {version} available - {first}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);
    impl TempDir {
        fn new(tag: &str) -> Self {
            let n = COUNTER.fetch_add(1, AtomicOrdering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "roventis-update-test-{tag}-{}-{n}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            TempDir(dir)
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

    #[test]
    fn version_parse_and_compare() {
        assert_eq!(parse_version("v1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse_version("1.2"), Some((1, 2, 0)));
        assert_eq!(parse_version("2"), Some((2, 0, 0)));
        assert_eq!(parse_version("v1.2.3-beta.1+build"), Some((1, 2, 3)));
        assert_eq!(parse_version(""), None);
        assert_eq!(parse_version("v"), None);
        assert_eq!(parse_version("1.x.0"), None);
        assert_eq!(parse_version("1.2.3.4"), None);
        assert_eq!(
            compare_versions("v1.10.0", "1.9.9"),
            Some(Ordering::Greater)
        );
        assert_eq!(compare_versions("1.0.0", "1.0.0"), Some(Ordering::Equal));
        assert!(is_newer("1.0.1", "1.0.0"));
        assert!(!is_newer("1.0.0", "1.0.0"));
        assert!(!is_newer("garbage", "1.0.0"));
        assert!(parse_version(CURRENT_VERSION).is_some());
    }

    #[test]
    fn release_json_parse() {
        let hash = "a".repeat(64);
        let json = format!(
            r###"{{
              "tag_name": "v1.2.0",
              "body": "## Changes\n- Faster\nSHA256: {hash}\n",
              "assets": [
                {{"name": "notes.txt", "browser_download_url": "https://example.com/notes.txt"}},
                {{"name": "other-tool.exe", "browser_download_url": "https://example.com/other.exe"}},
                {{"name": "RoventisAgent.exe", "browser_download_url": "https://example.com/RoventisAgent.exe"}},
                {{"name": "RoventisAgent.exe.sha256", "browser_download_url": "https://example.com/RoventisAgent.exe.sha256"}}
              ]
            }}"###
        );
        let release = parse_release_json(&json).unwrap();
        assert_eq!(release.version, "1.2.0");
        assert_eq!(release.asset_name, "RoventisAgent.exe");
        assert_eq!(release.asset_url, "https://example.com/RoventisAgent.exe");
        assert_eq!(release.sha256.as_deref(), Some(hash.as_str()));
        assert_eq!(
            release.sha256_url.as_deref(),
            Some("https://example.com/RoventisAgent.exe.sha256")
        );
        assert!(release.notes.contains("Faster"));
        // No exe asset / bad tag are errors, not panics.
        assert!(parse_release_json(r#"{"tag_name":"v1.0.0","assets":[]}"#).is_err());
        assert!(parse_release_json(r#"{"tag_name":"nightly","assets":[]}"#).is_err());
        assert!(parse_release_json("not json").is_err());
    }

    #[test]
    fn checksum_verify_and_mismatch_refusal() {
        let tmp = TempDir::new("sha");
        let file = tmp.path().join("candidate.exe");
        std::fs::write(&file, b"hello update").unwrap();
        let hash = sha256_file(&file).unwrap();
        assert_eq!(hash.len(), 64);
        // Bare hash, upper-case, and `hash  filename` forms all verify.
        verify_sha256(&file, &hash).unwrap();
        verify_sha256(&file, &hash.to_uppercase()).unwrap();
        verify_sha256(&file, &format!("{hash}  candidate.exe")).unwrap();
        assert!(file.exists());
        // Mismatch: refused and the candidate is deleted.
        let wrong = "0".repeat(64);
        assert!(verify_sha256(&file, &wrong).is_err());
        assert!(!file.exists(), "mismatched download must be discarded");
    }

    #[test]
    fn backup_apply_rollback_roundtrip() {
        let tmp = TempDir::new("roundtrip");
        let current = tmp.path().join("RoventisAgent.exe");
        let downloaded = tmp.path().join("download.exe");
        std::fs::write(&current, b"version one").unwrap();
        std::fs::write(&downloaded, b"version two").unwrap();

        // Nothing pending yet.
        assert!(!apply_pending_on_startup(&current).unwrap());
        assert!(rollback(&current).is_err(), "no backup yet");

        // Stage: current untouched, backup + .new + marker written.
        let marker = apply_update(&downloaded, &current).unwrap();
        assert!(marker.is_file());
        assert_eq!(std::fs::read(&current).unwrap(), b"version one");
        assert_eq!(
            std::fs::read(backup_path(&current)).unwrap(),
            b"version one"
        );
        assert_eq!(
            std::fs::read(staged_path(&current)).unwrap(),
            b"version two"
        );
        assert!(pending_update(&current).is_some());

        // Startup swap installs v2, keeps .bak = v1, clears the marker.
        assert!(apply_pending_on_startup(&current).unwrap());
        assert_eq!(std::fs::read(&current).unwrap(), b"version two");
        assert_eq!(
            std::fs::read(backup_path(&current)).unwrap(),
            b"version one"
        );
        assert!(!marker_path(&current).exists());
        assert!(!staged_path(&current).exists());

        // Rollback restores v1 and keeps the backup.
        rollback(&current).unwrap();
        assert_eq!(std::fs::read(&current).unwrap(), b"version one");
        assert!(backup_path(&current).is_file());
    }

    #[test]
    fn tampered_staged_update_is_discarded() {
        let tmp = TempDir::new("tamper");
        let current = tmp.path().join("RoventisAgent.exe");
        let downloaded = tmp.path().join("download.exe");
        std::fs::write(&current, b"version one").unwrap();
        std::fs::write(&downloaded, b"version two").unwrap();
        apply_update(&downloaded, &current).unwrap();
        // Tamper with the staged exe after staging.
        std::fs::write(staged_path(&current), b"evil").unwrap();
        assert!(apply_pending_on_startup(&current).is_err());
        assert_eq!(std::fs::read(&current).unwrap(), b"version one");
        assert!(!staged_path(&current).exists());
        assert!(!marker_path(&current).exists());
    }
}
