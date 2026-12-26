//! Optional Python plugin bridge — ONLY if the user already has Python.
//! Never required, never bundled. Plugins live in <workspace>/plugins/*.py,
//! receive JSON on stdin, print JSON/text on stdout, run with approval,
//! timeout, and workspace cwd (sandbox). No plugin = feature labelled off.
use std::path::{Path, PathBuf};
use std::time::Duration;

pub fn detect_python() -> Option<PathBuf> {
    for name in ["python", "python3", "py"] {
        let exe = if cfg!(windows) {
            format!("{name}.exe")
        } else {
            name.into()
        };
        if let Some(p) = std::env::var_os("PATH") {
            for d in std::env::split_paths(&p) {
                let c = d.join(&exe);
                if c.is_file() {
                    return Some(c);
                }
            }
        }
    }
    None
}

pub fn list_plugins(workspace: &Path) -> Vec<String> {
    let dir = workspace.join("plugins");
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().map(|x| x == "py").unwrap_or(false) {
                if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                    out.push(stem.to_string());
                }
            }
        }
    }
    out.sort();
    out
}

pub fn status_line(workspace: &Path) -> String {
    match detect_python() {
        Some(p) => format!(
            "Python bridge ready: {} · plugins in workspace/plugins: {}",
            p.display(),
            list_plugins(workspace).join(", ")
        ),
        None => "Python bridge off — Python not found on PATH (optional, never required).".into(),
    }
}

/// Run one plugin by stem name. Name is sanitised (no path traversal).
pub async fn run_plugin(workspace: &Path, name: &str, input_json: &str) -> Result<String, String> {
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("invalid plugin name".into());
    }
    let python = detect_python().ok_or("Python not found — bridge is optional and off")?;
    let script = workspace.join("plugins").join(format!("{name}.py"));
    if !script.is_file() {
        return Err(format!("plugin not found: {}", script.display()));
    }
    let mut child = tokio::process::Command::new(python)
        .arg(&script)
        .current_dir(workspace)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| e.to_string())?;
    use tokio::io::AsyncWriteExt;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(input_json.as_bytes()).await;
    }
    let out = tokio::time::timeout(Duration::from_secs(30), child.wait_with_output())
        .await
        .map_err(|_| "plugin timed out (30s)".to_string())?
        .map_err(|e| e.to_string())?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if out.status.success() {
        Ok(stdout)
    } else {
        Err(format!(
            "plugin failed: {}",
            String::from_utf8_lossy(&out.stderr)
                .chars()
                .take(400)
                .collect::<String>()
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn name_sanitised() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        assert!(rt
            .block_on(run_plugin(Path::new("/tmp"), "../evil", "{}"))
            .is_err());
        assert!(rt
            .block_on(run_plugin(Path::new("/tmp"), "a/b", "{}"))
            .is_err());
    }
    #[test]
    fn list_empty_dir() {
        assert!(list_plugins(Path::new("/nonexistent-roventis")).is_empty());
    }
}
