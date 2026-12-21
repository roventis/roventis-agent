use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    pub title: String,
    pub messages: Vec<(String, String)>, // (role, content)
}

pub struct SessionStore {
    pub sessions: Vec<Session>,
}
impl SessionStore {
    fn path() -> std::path::PathBuf {
        crate::config::app_data_dir().join("sessions.json")
    }
    pub fn load() -> Self {
        let sessions = std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        Self { sessions }
    }
    pub fn save(&self) {
        let p = Self::path();
        let tmp = p.with_extension("tmp");
        if std::fs::write(&tmp, serde_json::to_string(&self.sessions).unwrap()).is_ok() {
            let _ = std::fs::rename(tmp, p);
        }
    }
    pub fn new_session(&mut self) -> usize {
        let id = format!("{}", chrono::Local::now().timestamp_millis());
        self.sessions.insert(
            0,
            Session {
                id,
                title: "New chat".into(),
                messages: vec![],
            },
        );
        self.save();
        0
    }
    pub fn append(&mut self, idx: usize, role: &str, content: &str) {
        if let Some(s) = self.sessions.get_mut(idx) {
            if role == "user" && s.title == "New chat" {
                s.title = content
                    .lines()
                    .next()
                    .unwrap_or("New chat")
                    .chars()
                    .take(48)
                    .collect();
            }
            s.messages.push((role.into(), content.into()));
            self.save();
        }
    }
}
