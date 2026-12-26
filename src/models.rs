//! v6: easy LLM model selection + advanced agent helpers.
//! Pure, testable logic: GGUF scan/parse/fit, catalog, profiles,
//! load presets, context meter, templates, branching, per-mode models.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModelInfo {
    pub path: String,
    pub name: String,
    pub size_bytes: u64,
    pub quant: String,
    pub params_b: Option<f32>,
    pub fit: String, // fits | tight | too-big
    pub favourite: bool,
    pub current: bool,
}

pub fn parse_quant(name: &str) -> String {
    let u = name.to_uppercase();
    for q in [
        "Q2_K", "Q3_K_S", "Q3_K_M", "Q3_K_L", "Q4_0", "Q4_K_S", "Q4_K_M", "Q5_0", "Q5_K_S",
        "Q5_K_M", "Q6_K", "Q8_0", "IQ2_XS", "IQ3_XS", "IQ4_XS", "F16", "BF16", "F32",
    ] {
        if u.contains(q) {
            return q.into();
        }
    }
    "unknown".into()
}
pub fn parse_params_b(name: &str) -> Option<f32> {
    // find patterns like 8B, 1.5B, 70b, 0.5B (not Q4, not v2)
    let chars: Vec<char> = name.chars().collect();
    for i in 0..chars.len() {
        if (chars[i] == 'B' || chars[i] == 'b') && i > 0 && chars[i - 1].is_ascii_digit() {
            let mut j = i;
            while j > 0 && (chars[j - 1].is_ascii_digit() || chars[j - 1] == '.') {
                j -= 1;
            }
            if let Ok(v) = name[j..i].parse::<f32>() {
                if (0.1..=500.0).contains(&v) {
                    return Some(v);
                }
            }
        }
    }
    None
}
/// Fit for 16 GB RAM + RTX 3050 (4-8 GB VRAM): model + KV + overhead.
pub fn fit_badge(size_bytes: u64, ram_gb: f32) -> &'static str {
    let gb = size_bytes as f32 / 1e9;
    if gb <= ram_gb * 0.45 {
        "fits"
    } else if gb <= ram_gb * 0.70 {
        "tight"
    } else {
        "too-big"
    }
}
pub fn context_estimate(size_bytes: u64) -> u32 {
    let gb = size_bytes as f32 / 1e9;
    if gb <= 2.0 {
        32768
    } else if gb <= 6.0 {
        16384
    } else if gb <= 10.0 {
        8192
    } else {
        4096
    }
}
pub fn model_info(path: &Path, favourites: &[String], current: &str) -> Option<ModelInfo> {
    let md = std::fs::metadata(path).ok()?;
    if !path
        .extension()
        .map(|e| e.eq_ignore_ascii_case("gguf"))
        .unwrap_or(false)
    {
        return None;
    }
    let name = path.file_stem()?.to_string_lossy().into_owned();
    Some(ModelInfo {
        path: path.to_string_lossy().into_owned(),
        quant: parse_quant(&name),
        params_b: parse_params_b(&name),
        fit: fit_badge(md.len(), 16.0).into(),
        favourite: favourites.iter().any(|f| f == &path.to_string_lossy()),
        current: current == path.to_string_lossy(),
        name,
        size_bytes: md.len(),
    })
}
/// Scan folders (depth 3, bounded) for .gguf. Skips unreadable dirs.
pub fn scan_models(folders: &[PathBuf], favourites: &[String], current: &str) -> Vec<ModelInfo> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for f in folders {
        scan_dir(f, 0, favourites, current, &mut out, &mut seen);
    }
    sort_models(&mut out, "favourite");
    out
}
fn scan_dir(
    dir: &Path,
    depth: usize,
    fav: &[String],
    cur: &str,
    out: &mut Vec<ModelInfo>,
    seen: &mut std::collections::HashSet<String>,
) {
    if depth > 3 || out.len() >= 500 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            scan_dir(&p, depth + 1, fav, cur, out, seen);
        } else if seen.insert(p.to_string_lossy().into_owned()) {
            if let Some(m) = model_info(&p, fav, cur) {
                out.push(m);
            }
        }
    }
}
pub fn sort_models(models: &mut [ModelInfo], by: &str) {
    match by {
        "size" => models.sort_by_key(|m| m.size_bytes),
        "size-desc" => models.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes)),
        "name" => models.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
        _ => models.sort_by(|a, b| {
            b.current
                .cmp(&a.current)
                .then(b.favourite.cmp(&a.favourite))
                .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        }),
    }
}
pub fn filter_models<'a>(models: &'a [ModelInfo], query: &str) -> Vec<&'a ModelInfo> {
    let q = query.to_lowercase();
    models
        .iter()
        .filter(|m| {
            q.is_empty()
                || m.name.to_lowercase().contains(&q)
                || m.quant.to_lowercase().contains(&q)
        })
        .collect()
}
/// Common model folders + removable drives (Windows D:-Z:, pendrive).
pub fn default_scan_folders(extra: &[String]) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = extra.iter().map(PathBuf::from).collect();
    if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        let h = PathBuf::from(home);
        for sub in [
            "Downloads",
            "Documents",
            ".cache/lm-studio/models",
            ".lmstudio/models",
            "models",
            "RoventisAgent/models",
        ] {
            v.push(h.join(sub));
        }
    }
    v.push(crate::config::app_data_dir().join("models"));
    #[cfg(windows)]
    for c in b'D'..=b'Z' {
        let root = PathBuf::from(format!("{}:\\", c as char));
        if root.exists() {
            v.push(root.join("models"));
            v.push(root);
        }
    }
    v.retain(|p| p.exists());
    v.dedup();
    v
}
impl ModelInfo {
    pub fn row(&self) -> String {
        let star = if self.favourite { "★ " } else { "" };
        let cur = if self.current { " ● CURRENT" } else { "" };
        let params = self
            .params_b
            .map(|p| format!("{p}B"))
            .unwrap_or_else(|| "?B".into());
        format!(
            "{star}{}  ·  {:.2} GB  ·  {}  ·  {}  ·  ctx ~{}  ·  [{}]{cur}",
            self.name,
            self.size_bytes as f32 / 1e9,
            self.quant,
            params,
            context_estimate(self.size_bytes),
            self.fit
        )
    }
}

// ---------- Download catalog (free GGUF, explicit click only) ----------
#[derive(Clone, Debug, Serialize)]
pub struct CatalogEntry {
    pub name: &'static str,
    pub url: &'static str,
    pub filename: &'static str,
    pub size_gb: f32,
    pub license: &'static str,
    pub note: &'static str,
}
pub fn catalog() -> Vec<CatalogEntry> {
    vec![
        CatalogEntry {
            name: "Qwen3-8B abliterated Q4_K_M (default)",
            url: crate::setup::MODEL_URL,
            filename: crate::setup::MODEL_FILENAME,
            size_gb: 5.49,
            license: "Apache-2.0 base",
            note: "Evil Vex default, fits 16GB+3050",
        },
        CatalogEntry {
            name: "Qwen3-4B Q4_K_M (fast)",
            url: "https://huggingface.co/Qwen/Qwen3-4B-GGUF/resolve/main/Qwen3-4B-Q4_K_M.gguf",
            filename: "Qwen3-4B-Q4_K_M.gguf",
            size_gb: 2.50,
            license: "Apache-2.0",
            note: "Faster, lighter RAM",
        },
        CatalogEntry {
            name: "Qwen3-1.7B Q4_K_M (tiny)",
            url: "https://huggingface.co/Qwen/Qwen3-1.7B-GGUF/resolve/main/Qwen3-1.7B-Q4_K_M.gguf",
            filename: "Qwen3-1.7B-Q4_K_M.gguf",
            size_gb: 1.28,
            license: "Apache-2.0",
            note: "Pendrive / low RAM",
        },
        CatalogEntry {
            name: "Qwen3-14B Q4_K_M (smart, tight)",
            url: "https://huggingface.co/Qwen/Qwen3-14B-GGUF/resolve/main/Qwen3-14B-Q4_K_M.gguf",
            filename: "Qwen3-14B-Q4_K_M.gguf",
            size_gb: 9.00,
            license: "Apache-2.0",
            note: "Tight on 16GB, slower",
        },
    ]
}

// ---------- Load settings + profiles ----------
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LoadSettings {
    pub gpu_layers: i32, // -1 auto (99), 0 CPU
    pub context: u32,
    pub temperature: f32,
    pub top_p: f32,
    pub threads: u32,   // 0 auto
    pub preset: String, // precise|balanced|creative
}
impl Default for LoadSettings {
    fn default() -> Self {
        Self {
            gpu_layers: -1,
            context: 8192,
            temperature: 0.7,
            top_p: 0.9,
            threads: 0,
            preset: "balanced".into(),
        }
    }
}
impl LoadSettings {
    pub fn preset(name: &str) -> Self {
        match name {
            "precise" => Self {
                temperature: 0.2,
                top_p: 0.85,
                preset: "precise".into(),
                ..Self::default()
            },
            "creative" => Self {
                temperature: 1.0,
                top_p: 0.97,
                preset: "creative".into(),
                ..Self::default()
            },
            _ => Self::default(),
        }
    }
    pub fn runner_args(&self) -> Vec<String> {
        let ngl = if self.gpu_layers < 0 {
            99
        } else {
            self.gpu_layers
        };
        let mut a = vec![
            "-ngl".into(),
            ngl.to_string(),
            "-c".into(),
            self.context.to_string(),
        ];
        if self.threads > 0 {
            a.push("-t".into());
            a.push(self.threads.to_string());
        }
        a
    }
    pub fn validate(&self) -> Vec<String> {
        let mut e = Vec::new();
        if !(512..=131072).contains(&self.context) {
            e.push("context 512..131072".into());
        }
        if !(0.0..=2.0).contains(&self.temperature) {
            e.push("temperature 0..2".into());
        }
        if !(0.0..=1.0).contains(&self.top_p) {
            e.push("top_p 0..1".into());
        }
        e
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub gguf_path: String,
    pub model: String,
    pub load: LoadSettings,
}
pub fn profiles_path() -> PathBuf {
    crate::config::app_data_dir().join("profiles.json")
}
pub fn load_profiles() -> Vec<Profile> {
    std::fs::read_to_string(profiles_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}
pub fn save_profiles(p: &[Profile]) -> std::io::Result<()> {
    crate::v5::write_atomic_retry(
        &profiles_path(),
        serde_json::to_string_pretty(p).unwrap().as_bytes(),
    )
}
pub fn upsert_profile(mut list: Vec<Profile>, p: Profile) -> Vec<Profile> {
    list.retain(|x| x.name != p.name);
    list.push(p);
    list
}

// ---------- Advanced helpers ----------
pub fn context_meter(used_tokens: usize, context: u32) -> (f32, String) {
    let pct = if context == 0 {
        0.0
    } else {
        (used_tokens as f32 / context as f32).min(1.0)
    };
    (
        pct,
        format!("ctx {used_tokens}/{context} ({:.0}%)", pct * 100.0),
    )
}
pub fn prompt_templates() -> Vec<(&'static str, &'static str)> {
    vec![
        ("Explain simply", "Explain like I am smart but new: "),
        (
            "Code review",
            "Review this code for bugs, security, performance. Be direct:\n",
        ),
        ("Write code", "Write clean production code with tests for: "),
        ("Summarize", "Summarize in 5 bullets, keep numbers exact:\n"),
        ("Plan", "Make a step-by-step plan with risks for: "),
        ("Debug", "Find root cause, then fix. Error:\n"),
        (
            "YouTube script",
            "Write a 60s Shorts script, shock hook first 2s, loop ending, topic: ",
        ),
        (
            "Trading research",
            "Signal-only research, no trade advice promise, gold/BTC: ",
        ),
    ]
}
/// Branch: keep messages up to index, return new list (original untouched).
pub fn branch_at<T: Clone>(messages: &[T], index: usize) -> Vec<T> {
    messages
        .iter()
        .take(index.saturating_add(1).min(messages.len()))
        .cloned()
        .collect()
}
/// Per-mode model assignment map mode->gguf_path, fallback global.
pub fn model_for_mode<'a>(
    map: &'a std::collections::HashMap<String, String>,
    mode: &str,
    global: &'a str,
) -> &'a str {
    map.get(&mode.to_lowercase())
        .map(|s| s.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(global)
}
pub fn perf_overlay(ram_used_gb: f32, ram_total_gb: f32, tok_s: f32, ctx_label: &str) -> String {
    format!("RAM {ram_used_gb:.1}/{ram_total_gb:.0} GB · {tok_s:.1} tok/s · {ctx_label}")
}
#[derive(Serialize, Deserialize)]
pub struct SettingsBundle {
    pub config: crate::config::Config,
    pub profiles: Vec<Profile>,
}
pub fn export_bundle(cfg: &crate::config::Config) -> String {
    let mut c = cfg.clone();
    c.api_key.clear(); // never export secrets
    serde_json::to_string_pretty(&SettingsBundle {
        config: c,
        profiles: load_profiles(),
    })
    .unwrap_or_default()
}
pub fn import_bundle(json: &str) -> Result<SettingsBundle, String> {
    let b: SettingsBundle = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let errs = b.config.validate();
    if errs.is_empty() {
        Ok(b)
    } else {
        Err(errs.join("; "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse_name() {
        assert_eq!(
            parse_quant("Huihui-Qwen3-8B-abliterated-v2-Q4_K_M"),
            "Q4_K_M"
        );
        assert_eq!(parse_params_b("Qwen3-8B-Q4_K_M"), Some(8.0));
        assert_eq!(parse_params_b("model-1.5B-Q8_0"), Some(1.5));
        assert_eq!(parse_params_b("no-size-Q4_K_M"), None);
    }
    #[test]
    fn fit_badges() {
        assert_eq!(fit_badge(5_490_000_000, 16.0), "fits");
        assert_eq!(fit_badge(9_000_000_000, 16.0), "tight");
        assert_eq!(fit_badge(40_000_000_000, 16.0), "too-big");
    }
    #[test]
    fn scan_and_filter() {
        let dir = std::env::temp_dir().join(format!("ra-models-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("Qwen3-8B-Q4_K_M.gguf"), vec![0u8; 2048]).unwrap();
        std::fs::write(dir.join("sub/Tiny-1.7B-Q8_0.gguf"), vec![0u8; 512]).unwrap();
        std::fs::write(dir.join("notes.txt"), b"x").unwrap();
        let m = scan_models(std::slice::from_ref(&dir), &[], "");
        assert_eq!(m.len(), 2);
        assert_eq!(filter_models(&m, "tiny").len(), 1);
        assert!(m[0].row().contains("GB"));
        std::fs::remove_dir_all(dir).ok();
    }
    #[test]
    fn catalog_and_presets() {
        assert_eq!(catalog()[0].size_gb, 5.49);
        assert!(catalog().iter().all(|c| c.url.starts_with("https://")));
        assert_eq!(LoadSettings::preset("precise").temperature, 0.2);
        assert!(LoadSettings::default()
            .runner_args()
            .contains(&"99".to_string()));
        assert!(
            LoadSettings {
                context: 10,
                ..Default::default()
            }
            .validate()
            .len()
                == 1
        );
    }
    #[test]
    fn profiles_branch_meter() {
        let l = upsert_profile(
            vec![],
            Profile {
                name: "fast".into(),
                gguf_path: "a.gguf".into(),
                model: "m".into(),
                load: LoadSettings::default(),
            },
        );
        assert_eq!(l.len(), 1);
        assert_eq!(branch_at(&[1, 2, 3], 1), vec![1, 2]);
        let (pct, label) = context_meter(4096, 8192);
        assert!((pct - 0.5).abs() < 0.01 && label.contains("50%"));
        let mut map = std::collections::HashMap::new();
        map.insert("coding".into(), "code.gguf".into());
        assert_eq!(model_for_mode(&map, "Coding", "global.gguf"), "code.gguf");
        assert_eq!(model_for_mode(&map, "Chat", "global.gguf"), "global.gguf");
    }
    #[test]
    fn export_no_secret() {
        let cfg = crate::config::Config {
            api_key: "secret123".into(),
            ..Default::default()
        };
        assert!(!export_bundle(&cfg).contains("secret123"));
    }
}
