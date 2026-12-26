//! Instant commands (OpenUltron-style): parsed locally, no AI call, ~instant.
//! Windows actions use built-in PowerShell/media keys; non-Windows errors honestly.
use crate::tools::ToolRunner;

#[derive(Clone, Debug, PartialEq)]
pub enum Instant {
    Time,
    Date,
    VolumeUp,
    VolumeDown,
    Mute,
    MediaPlayPause,
    MediaNext,
    MediaPrev,
    Brightness(u32),
    Lock,
    OpenApp(String),
    Screenshot,
    Weather,
    MorningBrief,
    Reminder(i64, String),
    Remember(String),
    // v5
    News(Option<String>),
    Timer(u64, String),
    PcStatus,
    StartupApps,
    TempSize,
    /// Approval-gated in the UI; `execute` refuses these without it.
    ClearTemp,
    CloseApp(String),
    ScreenExplain,
    OrbDemo,
    SetEffort(String),
    SetLanguage(String),
    SetHud(String),
    RoutineCreate(String, String),
    RoutineList,
    RoutineDelete(String),
    AppUsage,
    ListModels,
    Templates,
    ExportSettings,
}

impl Instant {
    /// Actions the UI must put through the approval card first.
    pub fn needs_approval(&self) -> bool {
        matches!(self, Instant::ClearTemp | Instant::CloseApp(_))
    }
    pub fn approval_text(&self) -> String {
        match self {
            Instant::ClearTemp => {
                "Clear temp folder contents? Locked/in-use files are skipped.".into()
            }
            Instant::CloseApp(app) => {
                format!("Close app '{app}' (graceful, no force)?")
            }
            _ => String::new(),
        }
    }
}

pub fn parse(text: &str) -> Option<Instant> {
    let t = text.trim().to_lowercase();
    let t = t.trim_end_matches(['.', '!', '?']);
    let t = t.strip_prefix("please ").unwrap_or(t);
    match t {
        "what time is it" | "time" | "current time" => return Some(Instant::Time),
        "what is the date" | "date" | "today's date" | "what day is it" => {
            return Some(Instant::Date)
        }
        "volume up" | "increase volume" | "louder" => return Some(Instant::VolumeUp),
        "volume down" | "decrease volume" | "quieter" => return Some(Instant::VolumeDown),
        "mute" | "unmute" | "toggle mute" => return Some(Instant::Mute),
        "play" | "pause" | "play pause" | "resume music" | "pause music" => {
            return Some(Instant::MediaPlayPause)
        }
        "next song" | "next track" | "skip song" => return Some(Instant::MediaNext),
        "previous song" | "previous track" => return Some(Instant::MediaPrev),
        "lock" | "lock pc" | "lock computer" | "lock screen" => return Some(Instant::Lock),
        "screenshot" | "take screenshot" | "take a screenshot" => return Some(Instant::Screenshot),
        "weather" | "what is the weather" | "how is the weather" => return Some(Instant::Weather),
        "morning brief" | "brief me" | "good morning" => return Some(Instant::MorningBrief),
        _ => {}
    }
    // ---- v5 instant commands ----
    if let Some((trigger, action)) = crate::v5::parse_routine_create(t) {
        return Some(Instant::RoutineCreate(trigger, action));
    }
    match t {
        "news" | "headlines" | "top news" | "news headlines" | "latest news" => {
            return Some(Instant::News(None))
        }
        "pc status" | "system status" | "pc care" | "how is my pc" => {
            return Some(Instant::PcStatus)
        }
        "startup apps" | "startup programs" | "what starts with windows" => {
            return Some(Instant::StartupApps)
        }
        "temp files" | "temp size" | "how big is temp" | "temporary files" => {
            return Some(Instant::TempSize)
        }
        "clear temp" | "clear temp files" | "clean temp" | "delete temp files" => {
            return Some(Instant::ClearTemp)
        }
        "app usage" | "screen time" | "which app do i use most" => return Some(Instant::AppUsage),
        "explain screen"
        | "explain my screen"
        | "what is on my screen"
        | "what's on my screen"
        | "whats on my screen"
        | "describe my screen" => return Some(Instant::ScreenExplain),
        "orb demo" | "demo orb" | "orb tour" | "show orb states" => return Some(Instant::OrbDemo),
        "classic mode" | "orb mode" | "classic hud" => {
            return Some(Instant::SetHud("classic".into()))
        }
        "character mode" | "character hud" | "vex mode" => {
            return Some(Instant::SetHud("character".into()))
        }
        "models" | "list models" | "my models" | "select model" | "model picker" => {
            return Some(Instant::ListModels)
        }
        "templates" | "prompt templates" | "list templates" => return Some(Instant::Templates),
        "export settings" | "backup settings" => return Some(Instant::ExportSettings),
        "list routines" | "routines" | "show routines" | "my routines" => {
            return Some(Instant::RoutineList)
        }
        _ => {}
    }
    if let Some(topic) = t
        .strip_prefix("news about ")
        .or_else(|| t.strip_prefix("headlines about "))
    {
        if !topic.trim().is_empty() {
            return Some(Instant::News(Some(topic.trim().to_string())));
        }
    }
    if let Some((secs, label)) = crate::v5::parse_timer(t) {
        return Some(Instant::Timer(secs, label));
    }
    if let Some(app) = t.strip_prefix("close ") {
        let app = app.trim().strip_suffix(" app").unwrap_or(app.trim());
        if !app.is_empty() && app.len() < 64 {
            return Some(Instant::CloseApp(app.to_string()));
        }
    }
    for prefix in ["effort ", "thinking ", "set effort to ", "think "] {
        if let Some(rest) = t.strip_prefix(prefix) {
            if let Some(e) = crate::v5::Effort::parse(rest) {
                return Some(Instant::SetEffort(e.key().into()));
            }
        }
    }
    for prefix in [
        "language ",
        "set language to ",
        "reply in ",
        "speak in ",
        "answer in ",
    ] {
        if let Some(rest) = t.strip_prefix(prefix) {
            if let Some(l) = crate::v5::Language::parse(rest) {
                return Some(Instant::SetLanguage(l.code().into()));
            }
        }
    }
    if let Some(trigger) = t
        .strip_prefix("delete routine ")
        .or_else(|| t.strip_prefix("remove routine "))
    {
        if !trigger.trim().is_empty() {
            return Some(Instant::RoutineDelete(trigger.trim().to_string()));
        }
    }
    if let Some(rest) = t.strip_prefix("brightness ") {
        if let Ok(n) = rest.trim_end_matches('%').trim().parse::<u32>() {
            return Some(Instant::Brightness(n.min(100)));
        }
    }
    if let Some(rest) = t.strip_prefix("set brightness to ") {
        if let Ok(n) = rest.trim_end_matches('%').trim().parse::<u32>() {
            return Some(Instant::Brightness(n.min(100)));
        }
    }
    if let Some(app) = t.strip_prefix("open ") {
        let app = app.trim();
        if !app.is_empty() && app.len() < 60 {
            return Some(Instant::OpenApp(app.to_string()));
        }
    }
    if let Some(rest) = t.strip_prefix("remind me in ") {
        // "remind me in 10 minutes to drink water"
        let mut parts = rest.splitn(2, " to ");
        if let (Some(when), Some(what)) = (parts.next(), parts.next()) {
            let num: String = when.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(n) = num.parse::<i64>() {
                let mins = if when.contains("hour") { n * 60 } else { n };
                return Some(Instant::Reminder(mins, what.trim().to_string()));
            }
        }
    }
    if let Some(note) = t.strip_prefix("remember ") {
        if !note.is_empty() {
            return Some(Instant::Remember(note.trim().to_string()));
        }
    }
    None
}

fn ps(script: &str) -> Result<String, String> {
    if !cfg!(windows) {
        return Err("This instant action needs Windows (built-in PowerShell/media keys). Not faked on this OS.".into());
    }
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command", script])
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}
fn send_key(code: u32) -> Result<String, String> {
    ps(&format!(
        "$w=New-Object -ComObject WScript.Shell; $w.SendKeys([char]{code})"
    ))
}

const APP_ALLOWLIST: &[(&str, &str)] = &[
    ("chrome", "chrome"),
    ("google chrome", "chrome"),
    ("edge", "msedge"),
    ("notepad", "notepad"),
    ("calculator", "calc"),
    ("calc", "calc"),
    ("explorer", "explorer"),
    ("file explorer", "explorer"),
    ("files", "explorer"),
    ("terminal", "wt"),
    ("windows terminal", "wt"),
    ("cmd", "cmd"),
    ("powershell", "powershell"),
    ("settings", "ms-settings:"),
    ("paint", "mspaint"),
    ("wordpad", "write"),
    ("task manager", "taskmgr"),
    ("spotify", "spotify"),
    ("vs code", "code"),
    ("vscode", "code"),
    ("youtube", "https://www.youtube.com"),
    ("google", "https://www.google.com"),
    ("gmail", "https://mail.google.com"),
    ("github", "https://github.com"),
];

pub fn open_target(target: &str, runner: Option<&ToolRunner>) -> Result<(), String> {
    if target
        .chars()
        .any(|c| matches!(c, '"' | '&' | '|' | ';' | '`' | '$' | '\n' | '\r'))
    {
        return Err("Blocked: target contains shell metacharacters.".into());
    }
    if target.starts_with("http://") || target.starts_with("https://") || target.starts_with("ms-")
    {
        return open_with_os(target);
    }
    if let Some((_, cmd)) = APP_ALLOWLIST
        .iter()
        .find(|(n, _)| *n == target.to_lowercase())
    {
        return open_with_os(cmd);
    }
    // file path: must be inside workspace when a runner is given
    if let Some(r) = runner {
        let p = r.resolve(target)?;
        return open_with_os(&p.display().to_string());
    }
    Err(format!(
        "'{target}' is not in the app allowlist and not a URL/path. Ask in Computer mode instead."
    ))
}

fn open_with_os(target: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", target])
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let cmd = if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        std::process::Command::new(cmd)
            .arg(target)
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

pub async fn execute(cmd: &Instant, workspace: &str) -> Result<String, String> {
    Ok(match cmd {
        Instant::ListModels => {
            let cfg = crate::config::Config::load();
            let folders = crate::models::default_scan_folders(&cfg.model_folders);
            let models = crate::models::scan_models(&folders, &cfg.model_favourites, &cfg.gguf_path);
            if models.is_empty() {
                "No .gguf models found. Open Models (top bar) to download Qwen3-8B 5.49GB or add a folder/pendrive path.".into()
            } else {
                let mut out = format!("{} model(s). Click Models (top bar) to select easily:\n", models.len());
                for m in models.iter().take(20) { out.push_str(&m.row()); out.push('\n'); }
                out
            }
        }
        Instant::Templates => {
            let mut out = "Prompt templates (type the name in chat or use palette):\n".to_string();
            for (n, t) in crate::models::prompt_templates() { out.push_str(&format!("- {n}: {t}\n")); }
            out
        }
        Instant::ExportSettings => {
            let cfg = crate::config::Config::load();
            let dir = crate::config::app_data_dir().join("exports");
            let _ = std::fs::create_dir_all(&dir);
            let path = dir.join("roventis-settings.json");
            match std::fs::write(&path, crate::models::export_bundle(&cfg)) {
                Ok(()) => format!("Settings + profiles exported (API key removed): {}", path.display()),
                Err(e) => format!("Export failed: {e}"),
            }
        }
        Instant::Time => chrono::Local::now().format("It is %I:%M %p.").to_string(),
        Instant::Date => chrono::Local::now()
            .format("Today is %A, %d %B %Y.")
            .to_string(),
        Instant::VolumeUp => {
            send_key(175)?;
            "Volume up.".into()
        }
        Instant::VolumeDown => {
            send_key(174)?;
            "Volume down.".into()
        }
        Instant::Mute => {
            send_key(173)?;
            "Mute toggled.".into()
        }
        Instant::MediaPlayPause => {
            send_key(179)?;
            "Play/pause toggled.".into()
        }
        Instant::MediaNext => {
            send_key(176)?;
            "Next track.".into()
        }
        Instant::MediaPrev => {
            send_key(177)?;
            "Previous track.".into()
        }
        Instant::Brightness(n) => {
            ps(&format!("(Get-WmiObject -Namespace root/WMI -Class WmiMonitorBrightnessMethods).WmiSetBrightness(1,{n})"))?;
            format!("Brightness set to {n}%.")
        }
        Instant::Lock => {
            ps("rundll32.exe user32.dll,LockWorkStation")?;
            "Locking.".into()
        }
        Instant::OpenApp(app) => {
            open_target(app, None)?;
            format!("Opening {app}.")
        }
        Instant::Screenshot => {
            let p = std::path::Path::new(workspace).join("screenshot.png");
            crate::pilot::screenshot(&p)?;
            format!("Screenshot saved: {}", p.display())
        }
        Instant::Weather => crate::extras::weather("").await?,
        Instant::MorningBrief => crate::extras::morning_brief().await,
        Instant::Reminder(mins, text) => {
            crate::extras::add_reminder(*mins, text)?;
            format!("Reminder set in {mins} min: {text}")
        }
        Instant::Remember(note) => {
            crate::extras::remember(note)?;
            "Saved to memory.".into()
        }
        Instant::News(topic) => crate::v5::fetch_news(topic.as_deref()).await?,
        Instant::Timer(secs, label) => {
            crate::extras::add_reminder_seconds(*secs, &format!("{label} done"))?;
            format!(
                "Timer set: {label} in {} (fires while the app is open).",
                crate::v5::format_duration(*secs)
            )
        }
        Instant::PcStatus => {
            crate::v5::system_status_detail(std::path::Path::new(workspace))
        }
        Instant::StartupApps => crate::v5::startup_apps()?,
        Instant::TempSize => crate::v5::temp_size_report(),
        Instant::ClearTemp | Instant::CloseApp(_) => {
            return Err(
                "This action needs the approval card in the app UI first — not run.".into(),
            )
        }
        Instant::ScreenExplain => {
            return Err(
                "Use the Screen button / say it in the app so the screenshot + local                  vision flow runs with the orb HUD."
                    .into(),
            )
        }
        Instant::OrbDemo => {
            return Err("Orb demo runs in the app sidebar — say orb demo there.".into())
        }
        Instant::SetEffort(e) => {
            let mut cfg = crate::config::Config::load();
            cfg.effort = e.clone();
            cfg.save().map_err(|x| x.to_string())?;
            format!(
                "Thinking effort: {e} (max {} tokens).",
                crate::v5::Effort::from_config(e).max_tokens()
            )
        }
        Instant::SetLanguage(code) => {
            let mut cfg = crate::config::Config::load();
            cfg.language = code.clone();
            cfg.save().map_err(|x| x.to_string())?;
            format!(
                "Reply language: {}.",
                crate::v5::Language::from_config(code).label()
            )
        }
        Instant::SetHud(mode) => {
            let mut cfg = crate::config::Config::load();
            cfg.hud_mode = mode.clone();
            cfg.save().map_err(|x| x.to_string())?;
            format!("HUD mode: {mode} (sidebar panel applies on restart).")
        }
        Instant::RoutineCreate(trigger, action) => {
            let r = crate::v5::add_routine(trigger, action)?;
            format!(
                "Routine saved: say \"{}\" and I will run: {} (asks approval first).",
                r.trigger, r.action
            )
        }
        Instant::RoutineList => crate::v5::routines_summary(&crate::v5::load_routines()),
        Instant::RoutineDelete(trigger) => {
            if crate::v5::delete_routine(trigger)? {
                format!("Routine deleted: \"{trigger}\"")
            } else {
                format!("No routine named \"{trigger}\". Say \"list routines\".")
            }
        }
        Instant::AppUsage => {
            "App usage: unavailable (no real per-app usage source is wired; not faked)."
                .into()
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v5_instant_parse() {
        assert_eq!(parse("news"), Some(Instant::News(None)));
        assert_eq!(
            parse("news about gold"),
            Some(Instant::News(Some("gold".into())))
        );
        assert_eq!(
            parse("timer 5 minutes"),
            Some(Instant::Timer(300, "Timer".into()))
        );
        assert_eq!(parse("pc status"), Some(Instant::PcStatus));
        assert_eq!(parse("startup apps"), Some(Instant::StartupApps));
        assert_eq!(parse("clear temp files"), Some(Instant::ClearTemp));
        assert!(Instant::ClearTemp.needs_approval());
        assert_eq!(
            parse("close notepad"),
            Some(Instant::CloseApp("notepad".into()))
        );
        assert_eq!(parse("explain my screen"), Some(Instant::ScreenExplain));
        assert_eq!(parse("orb demo"), Some(Instant::OrbDemo));
        assert_eq!(
            parse("effort hard"),
            Some(Instant::SetEffort("hard".into()))
        );
        assert_eq!(
            parse("reply in hindi"),
            Some(Instant::SetLanguage("hi".into()))
        );
        assert_eq!(
            parse("language portuguese"),
            Some(Instant::SetLanguage("pt".into()))
        );
        assert_eq!(
            parse("classic mode"),
            Some(Instant::SetHud("classic".into()))
        );
        assert_eq!(
            parse("when i say movie time, do open youtube"),
            Some(Instant::RoutineCreate(
                "movie time".into(),
                "open youtube".into()
            ))
        );
        assert_eq!(parse("list routines"), Some(Instant::RoutineList));
        assert_eq!(
            parse("delete routine movie time"),
            Some(Instant::RoutineDelete("movie time".into()))
        );
        // pre-v5 commands still parse
        assert_eq!(
            parse("open chrome"),
            Some(Instant::OpenApp("chrome".into()))
        );
        assert_eq!(parse("what time is it"), Some(Instant::Time));
    }
}
