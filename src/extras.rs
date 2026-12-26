//! Reminders, memory notes, weather, morning brief. All local except weather (wttr.in).
use serde::{Deserialize, Serialize};

fn memory_path() -> std::path::PathBuf {
    crate::config::app_data_dir().join("memory.md")
}
pub fn remember(note: &str) -> Result<(), String> {
    use std::io::Write;
    // Same lock as MemoryStore readers/writers (one memory.md, one lock).
    crate::memory::with_memory_lock(|| {
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(memory_path())
            .map_err(|e| e.to_string())?;
        writeln!(
            f,
            "- [{}] {}",
            chrono::Local::now().format("%Y-%m-%d"),
            note
        )
        .map_err(|e| e.to_string())
    })
}
pub fn recall() -> String {
    let text = crate::memory::with_memory_lock(|| {
        crate::v5::read_to_string_retry(&memory_path()).unwrap_or_default()
    });
    if text.trim().is_empty() {
        "No memory notes yet.".into()
    } else {
        text.chars()
            .rev()
            .take(3000)
            .collect::<String>()
            .chars()
            .rev()
            .collect()
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Reminder {
    pub due_unix: i64,
    pub text: String,
    pub fired: bool,
}
fn reminders_path() -> std::path::PathBuf {
    crate::config::app_data_dir().join("reminders.json")
}
pub fn load_reminders() -> Vec<Reminder> {
    std::fs::read_to_string(reminders_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}
fn save_reminders(r: &[Reminder]) -> Result<(), String> {
    crate::v5::write_atomic_retry(
        &reminders_path(),
        serde_json::to_string_pretty(r).unwrap().as_bytes(),
    )
    .map_err(|e| e.to_string())
}
pub fn add_reminder(minutes: i64, text: &str) -> Result<(), String> {
    let mut r = load_reminders();
    r.push(Reminder {
        due_unix: chrono::Local::now().timestamp() + minutes * 60,
        text: text.to_string(),
        fired: false,
    });
    save_reminders(&r)
}
/// Timer/alarm variant with second precision (same store, same due check).
pub fn add_reminder_seconds(seconds: u64, text: &str) -> Result<(), String> {
    let mut r = load_reminders();
    r.push(Reminder {
        due_unix: chrono::Local::now().timestamp() + seconds as i64,
        text: text.to_string(),
        fired: false,
    });
    save_reminders(&r)
}

/// Returns newly-due reminder texts and marks them fired.
pub fn due_reminders() -> Vec<String> {
    let now = chrono::Local::now().timestamp();
    let mut r = load_reminders();
    let mut due = Vec::new();
    for rem in r.iter_mut() {
        if !rem.fired && rem.due_unix <= now {
            rem.fired = true;
            due.push(rem.text.clone());
        }
    }
    if !due.is_empty() {
        let _ = save_reminders(&r);
    }
    due
}

pub async fn weather(place: &str) -> Result<String, String> {
    let url = format!(
        "https://wttr.in/{}?format=%l:+%C+%t,+feels+%f,+humidity+%h,+wind+%w",
        crate::tools::url_encode(place)
    );
    let text = reqwest::Client::new()
        .get(&url)
        .header("User-Agent", "curl")
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await
        .map_err(|e| format!("Weather needs internet (wttr.in): {e}"))?
        .text()
        .await
        .map_err(|e| e.to_string())?;
    Ok(text.trim().to_string())
}

pub async fn morning_brief() -> String {
    let now = chrono::Local::now();
    let mut out = format!(
        "Good morning. {} — {}.",
        now.format("%A, %d %B %Y"),
        now.format("%I:%M %p")
    );
    match weather("").await {
        Ok(w) => out.push_str(&format!("\nWeather: {w}")),
        Err(_) => out.push_str("\nWeather: unavailable (offline)."),
    }
    let pending: Vec<String> = load_reminders()
        .iter()
        .filter(|r| !r.fired)
        .map(|r| {
            format!(
                "- {} ({})",
                r.text,
                chrono::DateTime::from_timestamp(r.due_unix, 0)
                    .map(|d| d
                        .with_timezone(&chrono::Local)
                        .format("%I:%M %p")
                        .to_string())
                    .unwrap_or_default()
            )
        })
        .collect();
    if pending.is_empty() {
        out.push_str("\nReminders: none pending.");
    } else {
        out.push_str(&format!("\nReminders:\n{}", pending.join("\n")));
    }
    out
}
