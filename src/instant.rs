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
    })
}
