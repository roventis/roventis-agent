//! v5.0.0 feature base — clean-room reimplementation of feature *ideas*
//! described in OpenUltron's public README / ultron-v1.1.0 release notes
//! (Apache-2.0, codeWithNitish01; built on OpenJarvis upstream — see NOTICE).
//! No OpenUltron code was run, built, imported or copied. Everything here is
//! original Rust written for Roventis Agent.
//!
//! Contents: neural-orb HUD state model, thinking-effort selector, reply
//! language, routines ("when I say X, do Y"), PC care (system status,
//! startup apps, temp files, close app), free no-key RSS news, timers /
//! alarms, screen-explain gating, and Windows-safe file replace with retry.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------------------
// Neural orb HUD state
// ---------------------------------------------------------------------------

/// Orb visual state. `Thinking*` variants encode the effort level so the
/// orb can spin faster / burn hotter the harder the model is working.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrbState {
    Idle,
    Wake,
    Listening,
    ThinkingEasy,
    ThinkingNormal,
    ThinkingHard,
    Tool,
    Speaking,
    Done,
    Error,
}

impl OrbState {
    pub const ALL: [OrbState; 10] = [
        OrbState::Idle,
        OrbState::Wake,
        OrbState::Listening,
        OrbState::ThinkingEasy,
        OrbState::ThinkingNormal,
        OrbState::ThinkingHard,
        OrbState::Tool,
        OrbState::Speaking,
        OrbState::Done,
        OrbState::Error,
    ];

    pub fn key(&self) -> &'static str {
        match self {
            OrbState::Idle => "idle",
            OrbState::Wake => "wake",
            OrbState::Listening => "listening",
            OrbState::ThinkingEasy => "thinking-easy",
            OrbState::ThinkingNormal => "thinking-normal",
            OrbState::ThinkingHard => "thinking-hard",
            OrbState::Tool => "tool",
            OrbState::Speaking => "speaking",
            OrbState::Done => "done",
            OrbState::Error => "error",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            OrbState::Idle => "Idle",
            OrbState::Wake => "Wake",
            OrbState::Listening => "Listening",
            OrbState::ThinkingEasy => "Thinking · easy",
            OrbState::ThinkingNormal => "Thinking · normal",
            OrbState::ThinkingHard => "Thinking · hard",
            OrbState::Tool => "Running tool",
            OrbState::Speaking => "Speaking",
            OrbState::Done => "Done",
            OrbState::Error => "Error",
        }
    }

    pub fn parse(s: &str) -> Option<OrbState> {
        let s = s.trim().to_lowercase();
        OrbState::ALL.iter().copied().find(|o| o.key() == s)
    }

    /// Map the legacy character-panel state strings onto orb states.
    /// `thinking` picks up the current effort level.
    pub fn from_vex_state(state: &str, effort: Effort) -> OrbState {
        match state {
            "idle" => OrbState::Idle,
            "wake" => OrbState::Wake,
            "listening" => OrbState::Listening,
            "thinking" => effort.orb_state(),
            "tool" | "pilot" | "approval" => OrbState::Tool,
            "speaking" => OrbState::Speaking,
            "done" => OrbState::Done,
            "error" => OrbState::Error,
            other => OrbState::parse(other).unwrap_or(OrbState::Idle),
        }
    }

    /// Dust-dot rotation speed, degrees per 50ms tick.
    pub fn spin_deg_per_tick(&self) -> f32 {
        match self {
            OrbState::Idle => 0.6,
            OrbState::Wake => 3.0,
            OrbState::Listening => 1.8,
            OrbState::ThinkingEasy => 1.6,
            OrbState::ThinkingNormal => 3.2,
            OrbState::ThinkingHard => 6.0,
            OrbState::Tool => 4.5,
            OrbState::Speaking => 2.4,
            OrbState::Done => 1.0,
            OrbState::Error => 0.4,
        }
    }

    /// Core colour (design v4 slate + red; state tints stay in family).
    pub fn color_hex(&self) -> &'static str {
        match self {
            OrbState::Idle => "#E5484D",
            OrbState::Wake => "#F2555A",
            OrbState::Listening => "#3FB68B",
            OrbState::ThinkingEasy => "#A79DF5",
            OrbState::ThinkingNormal => "#7C6CF0",
            OrbState::ThinkingHard => "#E5484D",
            OrbState::Tool => "#E8A33D",
            OrbState::Speaking => "#F08A8E",
            OrbState::Done => "#3FB68B",
            OrbState::Error => "#8E2B33",
        }
    }

    /// Orb radius as a fraction of its container (breathing room per state).
    pub fn radius_factor(&self) -> f32 {
        match self {
            OrbState::Idle => 0.62,
            OrbState::Wake => 0.86,
            OrbState::Listening => 0.78,
            OrbState::ThinkingEasy => 0.66,
            OrbState::ThinkingNormal => 0.74,
            OrbState::ThinkingHard => 0.88,
            OrbState::Tool => 0.80,
            OrbState::Speaking => 0.76,
            OrbState::Done => 0.70,
            OrbState::Error => 0.54,
        }
    }
}

/// Order the orb demo tour cycles through.
pub fn orb_demo_tour() -> Vec<OrbState> {
    vec![
        OrbState::Wake,
        OrbState::Listening,
        OrbState::ThinkingEasy,
        OrbState::ThinkingNormal,
        OrbState::ThinkingHard,
        OrbState::Tool,
        OrbState::Speaking,
        OrbState::Done,
        OrbState::Error,
        OrbState::Idle,
    ]
}

// ---------------------------------------------------------------------------
// Thinking effort + reply language
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effort {
    Easy,
    Normal,
    Hard,
}

impl Effort {
    pub fn parse(s: &str) -> Option<Effort> {
        match s.trim().to_lowercase().as_str() {
            "easy" | "low" | "fast" => Some(Effort::Easy),
            "normal" | "medium" | "balanced" => Some(Effort::Normal),
            "hard" | "high" | "deep" => Some(Effort::Hard),
            _ => None,
        }
    }
    pub fn key(&self) -> &'static str {
        match self {
            Effort::Easy => "easy",
            Effort::Normal => "normal",
            Effort::Hard => "hard",
        }
    }
    pub fn from_config(s: &str) -> Effort {
        Effort::parse(s).unwrap_or(Effort::Normal)
    }
    /// Hard cap sent to the local endpoint as `max_tokens`.
    pub fn max_tokens(&self) -> u32 {
        match self {
            Effort::Easy => 512,
            Effort::Normal => 1536,
            Effort::Hard => 4096,
        }
    }
    pub fn orb_state(&self) -> OrbState {
        match self {
            Effort::Easy => OrbState::ThinkingEasy,
            Effort::Normal => OrbState::ThinkingNormal,
            Effort::Hard => OrbState::ThinkingHard,
        }
    }
    pub fn prompt_instruction(&self) -> &'static str {
        match self {
            Effort::Easy => {
                "Thinking effort: EASY. Answer directly and briefly. \
                 Skip deep analysis; one short paragraph or a tight list."
            }
            Effort::Normal => {
                "Thinking effort: NORMAL. Reason step by step where it helps, \
                 then give a clear, complete answer."
            }
            Effort::Hard => {
                "Thinking effort: HARD. Think deeply before answering: break the \
                 problem down, consider alternatives and edge cases, verify your \
                 reasoning, then give the full answer with the key steps shown."
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    English,
    Hindi,
    Portuguese,
}

impl Language {
    pub fn parse(s: &str) -> Option<Language> {
        match s.trim().to_lowercase().as_str() {
            "en" | "english" => Some(Language::English),
            "hi" | "hindi" | "हिंदी" => Some(Language::Hindi),
            "pt" | "portuguese" | "português" | "portugues" => Some(Language::Portuguese),
            _ => None,
        }
    }
    pub fn code(&self) -> &'static str {
        match self {
            Language::English => "en",
            Language::Hindi => "hi",
            Language::Portuguese => "pt",
        }
    }
    pub fn label(&self) -> &'static str {
        match self {
            Language::English => "English",
            Language::Hindi => "Hindi",
            Language::Portuguese => "Portuguese",
        }
    }
    pub fn from_config(s: &str) -> Language {
        Language::parse(s).unwrap_or(Language::English)
    }
    pub fn reply_instruction(&self) -> &'static str {
        match self {
            Language::English => "Reply in English.",
            Language::Hindi => {
                "Reply in Hindi (Devanagari script). Keep technical terms, \
                 file paths and code as-is."
            }
            Language::Portuguese => {
                "Reply in Portuguese. Keep technical terms, file paths and \
                 code as-is."
            }
        }
    }
}

/// One line of the in-chat status timeline (thinking / tool frames).
pub fn status_frame(kind: &str, detail: &str) -> String {
    let glyph = match kind {
        "thinking" => "◐",
        "tool" => "⚙",
        "tool-result" => "✓",
        "denied" => "✕",
        "done" => "●",
        "error" => "▲",
        _ => "·",
    };
    if detail.is_empty() {
        format!("{glyph} {kind}")
    } else {
        format!("{glyph} {kind} — {detail}")
    }
}

// ---------------------------------------------------------------------------
// Routines: "when I say X, do Y"
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Routine {
    pub trigger: String,
    pub action: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}
fn default_true() -> bool {
    true
}

pub fn routines_path() -> PathBuf {
    crate::config::app_data_dir().join("routines.json")
}

/// Normalize a spoken/typed phrase for trigger matching.
pub fn normalize_phrase(s: &str) -> String {
    s.trim()
        .to_lowercase()
        .trim_end_matches(['.', '!', '?'])
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn load_routines_from(path: &Path) -> Vec<Routine> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}
pub fn load_routines() -> Vec<Routine> {
    load_routines_from(&routines_path())
}
pub fn save_routines_to(path: &Path, routines: &[Routine]) -> Result<(), String> {
    let body = serde_json::to_string_pretty(routines).map_err(|e| e.to_string())?;
    write_atomic_retry(path, body.as_bytes()).map_err(|e| e.to_string())
}
pub fn save_routines(routines: &[Routine]) -> Result<(), String> {
    save_routines_to(&routines_path(), routines)
}

/// Add or replace (same normalized trigger) a routine. Returns the stored one.
pub fn add_routine_to(path: &Path, trigger: &str, action: &str) -> Result<Routine, String> {
    let trigger = normalize_phrase(trigger);
    let action = action.trim().to_string();
    if trigger.is_empty() || action.is_empty() {
        return Err("Routine needs both a trigger phrase and an action.".into());
    }
    if normalize_phrase(&action) == trigger {
        return Err("Routine action cannot be its own trigger (would loop).".into());
    }
    let mut all = load_routines_from(path);
    all.retain(|r| normalize_phrase(&r.trigger) != trigger);
    let routine = Routine {
        trigger,
        action,
        enabled: true,
    };
    all.push(routine.clone());
    save_routines_to(path, &all)?;
    Ok(routine)
}
pub fn add_routine(trigger: &str, action: &str) -> Result<Routine, String> {
    add_routine_to(&routines_path(), trigger, action)
}

pub fn delete_routine_from(path: &Path, trigger: &str) -> Result<bool, String> {
    let needle = normalize_phrase(trigger);
    let mut all = load_routines_from(path);
    let before = all.len();
    all.retain(|r| normalize_phrase(&r.trigger) != needle);
    if all.len() == before {
        return Ok(false);
    }
    save_routines_to(path, &all)?;
    Ok(true)
}
pub fn delete_routine(trigger: &str) -> Result<bool, String> {
    delete_routine_from(&routines_path(), trigger)
}

/// Exact-phrase match (normalized) against enabled routines.
pub fn find_routine<'a>(routines: &'a [Routine], text: &str) -> Option<&'a Routine> {
    let needle = normalize_phrase(text);
    routines
        .iter()
        .find(|r| r.enabled && normalize_phrase(&r.trigger) == needle)
}

pub fn routines_summary(routines: &[Routine]) -> String {
    if routines.is_empty() {
        return "No routines yet. Say: when I say movie time, do open youtube".into();
    }
    let mut out = format!(
        "Routines ({}) — say the trigger phrase to run:\n",
        routines.len()
    );
    for r in routines {
        out.push_str(&format!(
            "- \"{}\" → {}{}\n",
            r.trigger,
            r.action,
            if r.enabled { "" } else { " (disabled)" }
        ));
    }
    out.push_str("Delete with: delete routine <trigger>");
    out
}

/// Parse `when I say X, do Y` / `when i say X do Y`.
pub fn parse_routine_create(text: &str) -> Option<(String, String)> {
    let t = text.trim().trim_end_matches(['.', '!']);
    let lower = t.to_lowercase();
    let rest = lower
        .strip_prefix("when i say ")
        .or_else(|| lower.strip_prefix("whenever i say "))?;
    // Prefer the ", do " split; fall back to " do ".
    let (trigger, action) = match rest.find(", do ") {
        Some(pos) => (&rest[..pos], &rest[pos + 5..]),
        None => {
            let pos = rest.find(" do ")?;
            (&rest[..pos], &rest[pos + 4..])
        }
    };
    let trigger = normalize_phrase(trigger.trim_matches('"'));
    let action = action.trim().trim_matches('"').to_string();
    if trigger.is_empty() || action.is_empty() {
        return None;
    }
    Some((trigger, action))
}

// ---------------------------------------------------------------------------
// Timers / alarms
// ---------------------------------------------------------------------------

/// Parse timer/alarm phrases. Returns (seconds_from_now, label).
/// Accepts: "timer 5 minutes", "set a timer for 90 seconds",
/// "timer 1 hour 30 minutes for tea", "alarm in 10 minutes",
/// "alarm 7:30 am wake up" (next occurrence of that clock time).
pub fn parse_timer(text: &str) -> Option<(u64, String)> {
    let t = normalize_phrase(text);
    let rest = t
        .strip_prefix("set a timer for ")
        .or_else(|| t.strip_prefix("set timer for "))
        .or_else(|| t.strip_prefix("timer for "))
        .or_else(|| t.strip_prefix("timer "))
        .or_else(|| t.strip_prefix("set an alarm for "))
        .or_else(|| t.strip_prefix("set alarm for "))
        .or_else(|| t.strip_prefix("alarm in "))
        .or_else(|| t.strip_prefix("alarm "))?;
    let is_alarm = t.contains("alarm");
    // Clock-time alarm: "7:30 am wake up" / "19:45"
    if is_alarm {
        if let Some((secs, label)) = parse_clock_alarm(rest) {
            return Some((secs, label));
        }
    }
    // Duration: sequence of "<n> <unit>" pairs, optional label after
    // "for"/"called"/"named" once at least one pair was consumed.
    let words: Vec<&str> = rest.split_whitespace().collect();
    let mut total: u64 = 0;
    let mut i = 0;
    let mut label = String::new();
    while i < words.len() {
        let w = words[i];
        if (w == "for" || w == "called" || w == "named") && total > 0 {
            label = words[i + 1..].join(" ");
            break;
        }
        if w == "and" {
            i += 1;
            continue;
        }
        // "5minutes" glued form
        let (num, unit) = split_number_unit(w);
        let Some(n) = num else {
            if total > 0 {
                label = words[i..].join(" ");
            }
            break;
        };
        let mult = if let Some(u) = unit {
            unit_seconds(u)?
        } else if i + 1 < words.len() {
            match unit_seconds(words[i + 1]) {
                Some(m) => {
                    i += 1;
                    m
                }
                None => 60, // bare number = minutes ("timer 5")
            }
        } else {
            60
        };
        total = total.saturating_add(n.saturating_mul(mult));
        i += 1;
    }
    if total == 0 || total > 7 * 24 * 3600 {
        return None;
    }
    let label = if label.is_empty() {
        if is_alarm {
            "Alarm".to_string()
        } else {
            "Timer".to_string()
        }
    } else {
        label
    };
    Some((total, label))
}

fn split_number_unit(w: &str) -> (Option<u64>, Option<&str>) {
    let digits: usize = w.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits == 0 {
        // word numbers for the common cases
        let n = match w {
            "one" => Some(1),
            "two" => Some(2),
            "three" => Some(3),
            "five" => Some(5),
            "ten" => Some(10),
            "fifteen" => Some(15),
            "twenty" => Some(20),
            "thirty" => Some(30),
            _ => None,
        };
        return (n, None);
    }
    let (num, unit) = w.split_at(digits);
    (
        num.parse().ok(),
        if unit.is_empty() { None } else { Some(unit) },
    )
}

fn unit_seconds(u: &str) -> Option<u64> {
    match u {
        "s" | "sec" | "secs" | "second" | "seconds" => Some(1),
        "m" | "min" | "mins" | "minute" | "minutes" => Some(60),
        "h" | "hr" | "hrs" | "hour" | "hours" => Some(3600),
        _ => None,
    }
}

fn parse_clock_alarm(rest: &str) -> Option<(u64, String)> {
    let mut parts = rest.splitn(2, char::is_whitespace);
    let clock = parts.next()?;
    let (h, m) = clock.split_once(':')?;
    let mut hour: i64 = h.parse().ok()?;
    let min: i64 = m.parse().ok()?;
    if !(0..=23).contains(&hour) || !(0..=59).contains(&min) {
        return None;
    }
    let tail = parts.next().unwrap_or("").trim();
    let (ampm, label) = if let Some(l) = tail.strip_prefix("am") {
        (Some("am"), l.trim())
    } else if let Some(l) = tail.strip_prefix("pm") {
        (Some("pm"), l.trim())
    } else {
        (None, tail)
    };
    match ampm {
        Some("pm") if hour < 12 => hour += 12,
        Some("am") if hour == 12 => hour = 0,
        _ => {}
    }
    let now = chrono::Local::now();
    use chrono::Timelike;
    let now_secs = (now.hour() as i64) * 3600 + (now.minute() as i64) * 60 + now.second() as i64;
    let target = hour * 3600 + min * 60;
    let mut diff = target - now_secs;
    if diff <= 0 {
        diff += 24 * 3600;
    }
    Some((
        diff as u64,
        if label.is_empty() {
            "Alarm".to_string()
        } else {
            label.to_string()
        },
    ))
}

pub fn format_duration(secs: u64) -> String {
    let (h, m, s) = (secs / 3600, (secs % 3600) / 60, secs % 60);
    let mut parts = Vec::new();
    if h > 0 {
        parts.push(format!("{h}h"));
    }
    if m > 0 {
        parts.push(format!("{m}m"));
    }
    if s > 0 || parts.is_empty() {
        parts.push(format!("{s}s"));
    }
    parts.join(" ")
}

// ---------------------------------------------------------------------------
// News headlines — free, no API key (public RSS)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Headline {
    pub title: String,
    pub link: String,
    pub source: String,
}

pub fn news_feed_url(topic: Option<&str>) -> String {
    match topic.map(str::trim).filter(|t| !t.is_empty()) {
        Some(t) => format!(
            "https://news.google.com/rss/search?q={}&hl=en-IN&gl=IN&ceid=IN:en",
            crate::tools::url_encode(t)
        ),
        None => "https://feeds.bbci.co.uk/news/world/rss.xml".to_string(),
    }
}

/// Minimal RSS 2.0 `<item>` parser: title/link/source, CDATA + entities.
/// The channel-level title is ignored (only items count).
pub fn parse_rss(xml: &str, limit: usize) -> Vec<Headline> {
    let mut out = Vec::new();
    let mut rest = xml;
    while out.len() < limit {
        let Some(start) = rest.find("<item") else {
            break;
        };
        let after = &rest[start..];
        let Some(end) = after.find("</item>") else {
            break;
        };
        let item = &after[..end];
        rest = &after[end + 7..];
        let title = xml_tag_text(item, "title").unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        out.push(Headline {
            title,
            link: xml_tag_text(item, "link").unwrap_or_default(),
            source: xml_tag_text(item, "source").unwrap_or_default(),
        });
    }
    out
}

fn xml_tag_text(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}");
    let start = xml.find(&open)?;
    let gt = xml[start..].find('>')? + start + 1;
    let close = format!("</{tag}>");
    let end = xml[gt..].find(&close)? + gt;
    let raw = xml[gt..end].trim();
    let raw = raw
        .strip_prefix("<![CDATA[")
        .and_then(|r| r.strip_suffix("]]>"))
        .unwrap_or(raw)
        .trim();
    Some(decode_entities(raw))
}

pub fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(pos) = rest.find('&') {
        out.push_str(&rest[..pos]);
        let tail = &rest[pos..];
        let Some(semi) = tail.find(';').filter(|&i| i <= 10) else {
            out.push('&');
            rest = &tail[1..];
            continue;
        };
        let ent = &tail[1..semi];
        let decoded = match ent {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => ent
                .strip_prefix("#x")
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| ent.strip_prefix('#').and_then(|d| d.parse().ok()))
                .and_then(char::from_u32),
        };
        match decoded {
            Some(c) => {
                out.push(c);
                rest = &tail[semi + 1..];
            }
            None => {
                out.push('&');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub async fn fetch_news(topic: Option<&str>) -> Result<String, String> {
    let url = news_feed_url(topic);
    let xml = reqwest::Client::new()
        .get(&url)
        .header("User-Agent", "RoventisAgent/5.0")
        .timeout(std::time::Duration::from_secs(12))
        .send()
        .await
        .map_err(|e| format!("News needs internet (free RSS, no key): {e}"))?
        .text()
        .await
        .map_err(|e| e.to_string())?;
    let headlines = parse_rss(&xml, 8);
    if headlines.is_empty() {
        return Err("News feed returned no headlines.".into());
    }
    let mut out = match topic {
        Some(t) if !t.trim().is_empty() => format!("Top headlines — {t}:\n"),
        _ => "Top world headlines (BBC RSS):\n".to_string(),
    };
    for (i, h) in headlines.iter().enumerate() {
        out.push_str(&format!("{}. {}", i + 1, h.title));
        if !h.source.is_empty() {
            out.push_str(&format!(" — {}", h.source));
        }
        if !h.link.is_empty() {
            out.push_str(&format!("\n   {}", h.link));
        }
        out.push('\n');
    }
    Ok(out.trim_end().to_string())
}

// ---------------------------------------------------------------------------
// PC care
// ---------------------------------------------------------------------------

pub fn system_status_detail(workspace: &Path) -> String {
    let stats = crate::detail::sys_stats(workspace);
    let mut out = String::from("PC status (live, local):\n");
    for (k, v) in stats.summary_lines() {
        out.push_str(&format!("{k}: {v}\n"));
    }
    out.push_str(&format!(
        "OS: {} ({})\nCPU cores: {}\n",
        std::env::consts::OS,
        std::env::consts::ARCH,
        std::thread::available_parallelism()
            .map(|n| n.get().to_string())
            .unwrap_or_else(|_| "unavailable".into())
    ));
    if let Ok(host) = std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")) {
        if !host.is_empty() {
            out.push_str(&format!("Host: {host}\n"));
        }
    }
    out.push_str(&format!(
        "Temp folder: {}\n",
        std::env::temp_dir().display()
    ));
    out.push_str("App usage: unavailable (no real per-app usage source is wired; not faked).");
    out
}

/// Startup apps. Windows: reads the HKCU/HKLM `Run` registry keys (read-only,
/// via built-in PowerShell). Linux: `~/.config/autostart/*.desktop` names.
pub fn startup_apps() -> Result<String, String> {
    #[cfg(windows)]
    {
        let script = "$keys=@('HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run',\
                      'HKLM:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run'); \
                      foreach($k in $keys){ if(Test-Path $k){ $p=Get-ItemProperty $k; \
                      $p.PSObject.Properties | Where-Object { $_.Name -notmatch '^PS' } | \
                      ForEach-Object { \"$($_.Name) = $($_.Value)\" } } }";
        let out = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", script])
            .output()
            .map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(format!(
                "Startup registry read failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
        Ok(if text.is_empty() {
            "Startup apps (registry Run keys): none found.".into()
        } else {
            format!("Startup apps (registry Run keys, read-only):\n{text}")
        })
    }
    #[cfg(not(windows))]
    {
        let dir =
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/autostart");
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .map(|rd| {
                rd.flatten()
                    .map(|e| e.file_name().to_string_lossy().to_string())
                    .filter(|n| n.ends_with(".desktop"))
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        Ok(if names.is_empty() {
            format!(
                "Startup apps: none in {} (Windows registry Run keys are read on Windows).",
                dir.display()
            )
        } else {
            format!("Startup apps ({}):\n{}", dir.display(), names.join("\n"))
        })
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TempStats {
    pub bytes: u64,
    pub files: u64,
    pub dirs: u64,
    pub capped: bool,
}

const TEMP_WALK_CAP: u64 = 200_000;

pub fn temp_stats_in(dir: &Path) -> TempStats {
    let mut st = TempStats::default();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for entry in rd.flatten() {
            if st.files + st.dirs >= TEMP_WALK_CAP {
                st.capped = true;
                return st;
            }
            let path = entry.path();
            match entry.file_type() {
                Ok(ft) if ft.is_dir() => {
                    st.dirs += 1;
                    stack.push(path);
                }
                Ok(ft) if ft.is_file() => {
                    st.files += 1;
                    st.bytes += entry.metadata().map(|m| m.len()).unwrap_or(0);
                }
                _ => {}
            }
        }
    }
    st
}

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 {
        format!("{bytes} B")
    } else {
        format!("{v:.1} {}", UNITS[u])
    }
}

pub fn temp_size_report() -> String {
    let dir = std::env::temp_dir();
    let st = temp_stats_in(&dir);
    format!(
        "Temp files: {} in {} ({} files, {} folders{}). Say \"clear temp files\" to delete (asks approval first; locked files are skipped).",
        format_bytes(st.bytes),
        dir.display(),
        st.files,
        st.dirs,
        if st.capped { ", count capped" } else { "" }
    )
}

/// Delete the *contents* of the temp dir. Caller must have approval.
/// Locked/in-use files are skipped and counted, never forced.
pub fn clear_temp_in(dir: &Path) -> Result<String, String> {
    // Safety: never clear a root, home, or suspiciously shallow path.
    let canon = std::fs::canonicalize(dir).map_err(|e| e.to_string())?;
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from);
    if canon.parent().is_none()
        || canon.components().count() < 3
        || home.as_deref() == Some(canon.as_path())
    {
        return Err(format!(
            "Refusing to clear {} — that does not look like a temp folder.",
            canon.display()
        ));
    }
    let before = temp_stats_in(&canon);
    let (mut removed, mut skipped) = (0u64, 0u64);
    if let Ok(rd) = std::fs::read_dir(&canon) {
        for entry in rd.flatten() {
            let path = entry.path();
            let res = if path.is_dir() {
                std::fs::remove_dir_all(&path)
            } else {
                std::fs::remove_file(&path)
            };
            match res {
                Ok(()) => removed += 1,
                Err(_) => skipped += 1,
            }
        }
    }
    let after = temp_stats_in(&canon);
    Ok(format!(
        "Temp cleared: freed {} ({} top-level items removed, {} skipped as locked/in-use). Remaining: {}.",
        format_bytes(before.bytes.saturating_sub(after.bytes)),
        removed,
        skipped,
        format_bytes(after.bytes)
    ))
}

pub fn clear_temp() -> Result<String, String> {
    clear_temp_in(&std::env::temp_dir())
}

const PROTECTED_PROCESSES: &[&str] = &[
    "system",
    "registry",
    "smss",
    "csrss",
    "wininit",
    "winlogon",
    "services",
    "lsass",
    "svchost",
    "dwm",
    "explorer",
    "roventis-agent",
    "roventisagent",
];

/// Close an app by process name. Caller must have approval. Graceful first
/// (no force flag): Windows `taskkill /IM name.exe`, Linux `pkill -x name`.
pub fn close_app(name: &str) -> Result<String, String> {
    let name = name.trim().trim_end_matches(".exe").trim();
    if name.is_empty()
        || name.len() > 64
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.'))
    {
        return Err("Give a plain app/process name, e.g. \"close notepad\".".into());
    }
    if PROTECTED_PROCESSES
        .iter()
        .any(|p| p.eq_ignore_ascii_case(name))
    {
        return Err(format!(
            "Refusing to close '{name}' — protected system process (or Roventis itself)."
        ));
    }
    #[cfg(windows)]
    {
        let image = format!("{name}.exe");
        let out = std::process::Command::new("taskkill")
            .args(["/IM", &image])
            .output()
            .map_err(|e| e.to_string())?;
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
        .trim()
        .to_string();
        if out.status.success() {
            Ok(format!("Closed {image}. {text}"))
        } else {
            Err(format!(
                "Could not close {image} (not running, or it refused): {text}"
            ))
        }
    }
    #[cfg(not(windows))]
    {
        let out = std::process::Command::new("pkill")
            .args(["-x", name])
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(format!("Sent close signal to {name}."))
        } else {
            Err(format!("No running process named '{name}' found to close."))
        }
    }
}

// ---------------------------------------------------------------------------
// Screen explain gating (local vision only — never cloud)
// ---------------------------------------------------------------------------

pub fn endpoint_is_local(endpoint: &str) -> bool {
    let rest = endpoint
        .strip_prefix("http://")
        .or_else(|| endpoint.strip_prefix("https://"))
        .unwrap_or(endpoint);
    let host = rest
        .split(['/', ':'])
        .next()
        .unwrap_or("")
        .trim_matches(|c| c == '[' || c == ']')
        .to_lowercase();
    matches!(host.as_str(), "127.0.0.1" | "localhost" | "::1")
}

/// Why screen-explain cannot run, or `None` if it may proceed to the local
/// vision endpoint. Screenshot is always saved by the caller first.
pub fn screen_explain_blocker(cfg: &crate::config::Config) -> Option<String> {
    if !cfg.vision_enabled {
        return Some(
            "Screen explain unavailable: vision is off in Settings. Enable it only if \
             your loaded local model supports images (the Qwen3-8B text GGUF cannot \
             see). Screenshot saved."
                .into(),
        );
    }
    if !endpoint_is_local(&cfg.endpoint) {
        return Some(format!(
            "Screen explain unavailable: endpoint {} is not local, and screenshots are \
             never sent to the cloud. Screenshot saved.",
            cfg.endpoint
        ));
    }
    None
}

// ---------------------------------------------------------------------------
// Windows-safe atomic file replace (retry on sharing violations)
// ---------------------------------------------------------------------------

/// Write `bytes` to `path` via a unique temp file + rename, retrying the
/// rename with backoff. On Windows, rename-over-existing can transiently
/// fail while another reader (or antivirus) holds the destination open;
/// a plain `fs::rename` loses the write. Used by memory + routines.
pub fn write_atomic_retry(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!(
        "tmp.{}.{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::write(&tmp, bytes)?;
    let mut last_err = None;
    for attempt in 0..10 {
        match std::fs::rename(&tmp, path) {
            Ok(()) => return Ok(()),
            Err(e) => {
                last_err = Some(e);
                std::thread::sleep(std::time::Duration::from_millis(25 * (attempt + 1)));
            }
        }
    }
    let _ = std::fs::remove_file(&tmp);
    Err(last_err.unwrap_or_else(|| std::io::Error::other("rename failed")))
}

/// Read a text file retrying transient sharing violations (Windows).
pub fn read_to_string_retry(path: &Path) -> std::io::Result<String> {
    let mut last_err = None;
    for attempt in 0..6 {
        match std::fs::read_to_string(path) {
            Ok(s) => return Ok(s),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(e),
            Err(e) => {
                last_err = Some(e);
                std::thread::sleep(std::time::Duration::from_millis(25 * (attempt + 1)));
            }
        }
    }
    Err(last_err.unwrap_or_else(|| std::io::Error::other("read failed")))
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "roventis-v5-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn orb_states_roundtrip_and_mapping() {
        for s in OrbState::ALL {
            assert_eq!(OrbState::parse(s.key()), Some(s));
            assert!(!s.label().is_empty());
            assert!(s.spin_deg_per_tick() > 0.0);
            assert!(s.radius_factor() > 0.0 && s.radius_factor() <= 1.0);
        }
        assert_eq!(
            OrbState::from_vex_state("thinking", Effort::Hard),
            OrbState::ThinkingHard
        );
        assert_eq!(
            OrbState::from_vex_state("pilot", Effort::Easy),
            OrbState::Tool
        );
        assert_eq!(
            OrbState::from_vex_state("approval", Effort::Normal),
            OrbState::Tool
        );
        assert_eq!(
            OrbState::from_vex_state("nonsense", Effort::Normal),
            OrbState::Idle
        );
        let tour = orb_demo_tour();
        assert_eq!(tour.len(), 10);
        assert_eq!(*tour.last().unwrap(), OrbState::Idle);
        // harder thinking spins faster and sits larger
        assert!(
            OrbState::ThinkingHard.spin_deg_per_tick() > OrbState::ThinkingEasy.spin_deg_per_tick()
        );
    }

    #[test]
    fn effort_tokens_and_prompt() {
        assert_eq!(Effort::parse("easy"), Some(Effort::Easy));
        assert_eq!(Effort::parse(" HARD "), Some(Effort::Hard));
        assert_eq!(Effort::parse("banana"), None);
        assert!(Effort::Easy.max_tokens() < Effort::Normal.max_tokens());
        assert!(Effort::Normal.max_tokens() < Effort::Hard.max_tokens());
        assert!(Effort::Hard.prompt_instruction().contains("HARD"));
        assert_eq!(Effort::from_config("junk"), Effort::Normal);
        assert_eq!(Language::parse("hindi"), Some(Language::Hindi));
        assert_eq!(Language::parse("portuguese"), Some(Language::Portuguese));
        assert!(Language::Hindi.reply_instruction().contains("Hindi"));
    }

    #[test]
    fn routines_crud_and_match() {
        let dir = temp_dir("routines");
        let path = dir.join("routines.json");
        let (trig, act) = parse_routine_create("When I say movie time, do open youtube").unwrap();
        assert_eq!(trig, "movie time");
        assert_eq!(act, "open youtube");
        assert_eq!(
            parse_routine_create("when i say focus do timer 25 minutes"),
            Some(("focus".into(), "timer 25 minutes".into()))
        );
        assert!(parse_routine_create("when i say hello").is_none());

        add_routine_to(&path, &trig, &act).unwrap();
        add_routine_to(&path, "focus", "timer 25 minutes").unwrap();
        // replace same trigger, no duplicate
        add_routine_to(&path, "Movie Time!", "open chrome").unwrap();
        let all = load_routines_from(&path);
        assert_eq!(all.len(), 2);
        let hit = find_routine(&all, "  MOVIE   time. ").unwrap();
        assert_eq!(hit.action, "open chrome");
        assert!(find_routine(&all, "movie").is_none());
        assert!(add_routine_to(&path, "loop", "loop").is_err());
        assert!(routines_summary(&all).contains("movie time"));
        assert!(delete_routine_from(&path, "movie time").unwrap());
        assert!(!delete_routine_from(&path, "movie time").unwrap());
        assert_eq!(load_routines_from(&path).len(), 1);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn timer_parse_forms() {
        assert_eq!(parse_timer("timer 5 minutes"), Some((300, "Timer".into())));
        assert_eq!(
            parse_timer("set a timer for 90 seconds"),
            Some((90, "Timer".into()))
        );
        assert_eq!(
            parse_timer("timer 1 hour 30 minutes for tea"),
            Some((5400, "tea".into()))
        );
        assert_eq!(parse_timer("timer 5"), Some((300, "Timer".into())));
        assert_eq!(
            parse_timer("alarm in 10 minutes"),
            Some((600, "Alarm".into()))
        );
        assert_eq!(
            parse_timer("timer ten minutes called stretch"),
            Some((600, "stretch".into()))
        );
        let (secs, label) = parse_timer("alarm 7:30 am wake up").unwrap();
        assert!(secs > 0 && secs <= 24 * 3600);
        assert_eq!(label, "wake up");
        assert!(parse_timer("timer").is_none());
        assert!(parse_timer("timer 0 minutes").is_none());
        assert!(parse_timer("what time is it").is_none());
        assert_eq!(format_duration(5400), "1h 30m");
        assert_eq!(format_duration(45), "45s");
    }

    #[test]
    fn rss_parse_items_entities_cdata() {
        let xml = r#"<?xml version="1.0"?><rss><channel>
            <title>Channel Title Must Not Appear</title>
            <item><title><![CDATA[Big &amp; bold headline]]></title>
            <link>https://example.com/a</link><source>Wire</source></item>
            <item><title>Second &#8212; story</title>
            <link>https://example.com/b</link></item>
            <item><title></title><link>https://example.com/skip</link></item>
            </channel></rss>"#;
        let items = parse_rss(xml, 8);
        assert_eq!(items.len(), 2);
        assert_eq!(
            items[0].title,
            "Big &amp; bold headline".replace("&amp;", "&")
        );
        assert_eq!(items[0].source, "Wire");
        assert_eq!(items[1].title, "Second — story");
        assert_eq!(parse_rss(xml, 1).len(), 1);
        assert!(news_feed_url(None).contains("bbci.co.uk"));
        assert!(news_feed_url(Some("gold price")).contains("gold+price"));
    }

    #[test]
    fn pc_care_temp_and_close_guards() {
        let dir = temp_dir("tempcare");
        std::fs::write(dir.join("a.bin"), vec![0u8; 2048]).unwrap();
        let sub = dir.join("sub");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(sub.join("b.bin"), vec![0u8; 1024]).unwrap();
        let st = temp_stats_in(&dir);
        assert_eq!(st.files, 2);
        assert_eq!(st.bytes, 3072);
        assert_eq!(format_bytes(3072), "3.0 KB");
        let msg = clear_temp_in(&dir).unwrap();
        assert!(msg.contains("freed 3.0 KB"), "{msg}");
        assert_eq!(temp_stats_in(&dir).files, 0);
        // shallow path refused
        assert!(clear_temp_in(Path::new("/")).is_err());
        // protected / malformed process names refused before any kill attempt
        assert!(close_app("lsass").is_err());
        assert!(close_app("explorer.exe").is_err());
        assert!(close_app("bad;name").is_err());
        assert!(close_app("").is_err());
        let status = system_status_detail(&dir);
        assert!(status.contains("App usage: unavailable"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn screen_explain_gating() {
        let mut cfg = crate::config::Config {
            vision_enabled: false,
            ..Default::default()
        };
        assert!(screen_explain_blocker(&cfg)
            .unwrap()
            .contains("vision is off"));
        cfg.vision_enabled = true;
        cfg.endpoint = "https://api.example.com/v1".into();
        assert!(screen_explain_blocker(&cfg)
            .unwrap()
            .contains("never sent to the cloud"));
        cfg.endpoint = "http://127.0.0.1:1234/v1".into();
        assert!(screen_explain_blocker(&cfg).is_none());
        assert!(endpoint_is_local("http://localhost:5001/v1"));
        assert!(!endpoint_is_local("https://example.com"));
    }

    #[test]
    fn atomic_write_retry_roundtrip() {
        let dir = temp_dir("atomic");
        let path = dir.join("nested/file.txt");
        write_atomic_retry(&path, b"one").unwrap();
        write_atomic_retry(&path, b"two").unwrap();
        assert_eq!(read_to_string_retry(&path).unwrap(), "two");
        std::fs::remove_dir_all(&dir).ok();
    }
}
