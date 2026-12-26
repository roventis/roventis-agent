use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const DEFAULT_MODEL: &str = "Huihui-Qwen3-8B-abliterated-v2-Q4_K_M";

pub fn app_data_dir() -> PathBuf {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default())
                    .join("AppData/Roaming")
            })
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config")
            })
    };
    let d = base.join("RoventisAgent");
    let _ = std::fs::create_dir_all(&d);
    d
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// lmstudio | koboldcpp | custom | gguf (interface; see README for why engine not bundled)
    pub backend: String,
    pub endpoint: String,
    pub model: String,
    pub api_key: String, // local only, stored in config.json on this PC
    pub gguf_path: String,
    pub workspace_root: String,
    pub auto_approve: bool,
    pub temperature: f32,
    pub max_steps: usize,
    pub mode: String,
    pub tts_enabled: bool,
    pub wake_word_enabled: bool,
    pub vision_enabled: bool,
    pub reduced_motion: bool,
    pub pet_enabled: bool,
    pub pet_x: i32,
    pub pet_y: i32,
    pub auto_update_check: bool,
    pub update_endpoint: String,
    pub skill_pick: String,
    pub setup_done: bool,
    pub memory_enabled: bool,
    pub intensity: String,
    pub voice_pitch: i32,
    pub voice_rate: i32,
    pub voice_name: String,
    pub muted: bool,
    pub hotkey: String,
    pub start_with_windows: bool,
    pub minimize_to_tray: bool,
    pub browser_port: u16,
    /// v5: thinking effort easy|normal|hard
    pub effort: String,
    /// v5: reply language en|hi|pt
    pub language: String,
    /// v5: sidebar HUD classic (neural orb) | character (Vex panel, untouched)
    pub hud_mode: String,
    /// v6 easy model selection
    pub model_folders: Vec<String>,
    pub model_favourites: Vec<String>,
    pub recent_models: Vec<String>,
    pub load: crate::models::LoadSettings,
    pub mode_models: std::collections::HashMap<String, String>,
    pub active_profile: String,
    pub update_last_checked: String,
    /// v8 browser engine: auto | chrome | obscura
    pub browser_engine: String,
    pub obscura_path: String,
    pub obscura_stealth: bool,
    pub obscura_proxy: String,
    /// v8 appearance / advanced options
    pub theme_variant: String, // midnight|graphite|abyss|ember
    pub accent: String,     // crimson|violet|emerald|gold|frost
    pub density: String,    // comfortable|compact
    pub font_size: String,  // small|medium|large
    pub anim_speed: String, // off|reduced|normal|lively
    pub sidebar_collapsed: bool,
    pub orb_style: String, // classic|rings|minimal
    pub performance_mode: bool,
    pub ui_language: String, // en|hi|kn|pt
}

impl Default for Config {
    fn default() -> Self {
        Self {
            backend: "lmstudio".into(),
            endpoint: "http://127.0.0.1:1234/v1".into(),
            model: DEFAULT_MODEL.into(),
            api_key: String::new(),
            gguf_path: String::new(),
            workspace_root: std::env::var("USERPROFILE")
                .or_else(|_| std::env::var("HOME"))
                .unwrap_or_else(|_| ".".into()),
            auto_approve: false,
            temperature: 0.7,
            max_steps: 12,
            mode: "chat".into(),
            tts_enabled: false,
            wake_word_enabled: false,
            vision_enabled: false,
            reduced_motion: false,
            pet_enabled: false,
            pet_x: -1,
            pet_y: -1,
            auto_update_check: true,
            update_endpoint: "https://api.github.com/repos/roventis/roventis-agent/releases/latest"
                .into(),
            skill_pick: "Auto skill".into(),
            setup_done: false,
            memory_enabled: true,
            intensity: "evil".into(),
            voice_pitch: -30,
            voice_rate: -1,
            voice_name: String::new(),
            muted: false,
            hotkey: "alt+space".into(),
            start_with_windows: false,
            minimize_to_tray: false,
            browser_port: 9222,
            effort: "normal".into(),
            language: "en".into(),
            hud_mode: "classic".into(),
            model_folders: Vec::new(),
            model_favourites: Vec::new(),
            recent_models: Vec::new(),
            load: crate::models::LoadSettings::default(),
            mode_models: std::collections::HashMap::new(),
            active_profile: String::new(),
            update_last_checked: String::new(),
            browser_engine: "auto".into(),
            obscura_path: String::new(),
            obscura_stealth: false,
            obscura_proxy: String::new(),
            theme_variant: "midnight".into(),
            accent: "crimson".into(),
            density: "comfortable".into(),
            font_size: "medium".into(),
            anim_speed: "normal".into(),
            sidebar_collapsed: false,
            orb_style: "classic".into(),
            performance_mode: false,
            ui_language: "en".into(),
        }
    }
}

impl Config {
    pub fn endpoint_for(backend: &str) -> &'static str {
        match backend {
            "koboldcpp" => "http://127.0.0.1:5001/v1",
            _ => "http://127.0.0.1:1234/v1",
        }
    }
    pub fn validate(&self) -> Vec<String> {
        let mut e = Vec::new();
        if !matches!(
            self.backend.as_str(),
            "lmstudio" | "koboldcpp" | "custom" | "gguf"
        ) {
            e.push(format!("Unknown backend {}", self.backend));
        }
        if self.backend != "gguf" && !self.endpoint.starts_with("http") {
            e.push("Endpoint must start with http:// or https://".into());
        }
        if self.backend == "gguf"
            && !self.gguf_path.is_empty()
            && !self.gguf_path.to_lowercase().ends_with(".gguf")
        {
            e.push("GGUF path must point to a .gguf file".into());
        }
        if !self.api_key.is_empty()
            && self.endpoint.starts_with("http://")
            && !self.endpoint.contains("127.0.0.1")
            && !self.endpoint.contains("localhost")
        {
            e.push("API key would be sent over plain HTTP to a non-local endpoint. Use https or clear the key.".into());
        }
        if crate::v5::Effort::parse(&self.effort).is_none() {
            e.push("effort must be easy, normal or hard".into());
        }
        if crate::v5::Language::parse(&self.language).is_none() {
            e.push("language must be en, hi or pt".into());
        }
        if !matches!(self.browser_engine.as_str(), "auto" | "chrome" | "obscura") {
            e.push("browser_engine must be auto, chrome or obscura".into());
        }
        if !matches!(self.hud_mode.as_str(), "classic" | "character") {
            e.push("hud_mode must be classic or character".into());
        }
        e.extend(self.load.validate());
        if !(1..=50).contains(&self.max_steps) {
            e.push("max_steps 1..50".into());
        }
        e
    }
    pub fn load() -> Self {
        let p = app_data_dir().join("config.json");
        std::fs::read_to_string(p)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }
    pub fn save(&self) -> std::io::Result<()> {
        let p = app_data_dir().join("config.json");
        crate::v5::write_atomic_retry(&p, serde_json::to_string_pretty(self).unwrap().as_bytes())
    }
}
