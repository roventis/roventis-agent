//! Memory brain: durable, human-readable facts in `memory.md`.
//!
//! The file is plain text, one fact per line: `- [YYYY-MM-DD] fact`.
//! The user may edit or delete lines externally at any time; call
//! [`MemoryStore::reload`] (or re-`open`) to pick up external edits.
//! Non-fact lines (headings, comments, notes) are preserved verbatim
//! across saves — only fact lines are managed.
//!
//! Safety: [`MemoryStore::add`] refuses anything that looks like a
//! password, API key/token, private key/seed phrase, card number,
//! OTP/verification code, PIN, or government ID number, because
//! `memory.md` is unencrypted plain text. The error names the
//! category only; the secret value is never echoed back.
//!
//! This module is pure: it knows nothing about an enabled/disabled
//! flag, UI, or the LLM. The caller decides whether memory is on,
//! when to call [`extract_facts`] on user text, and where to inject
//! [`MemoryStore::recall_for`] output. No sidecar index is needed;
//! `memory.md` is the single source of truth.
//!
//! Dependencies: std only.

use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const FILE_NAME: &str = "memory.md";

/// One process-wide lock for memory.md: readers (`open`/`reload`/recall)
/// and writers (`save`/remember-append) take the SAME lock, so a read can
/// never observe a half-replaced file and two writes cannot interleave.
/// (v1.1.0-notes fix: reader/writer lock split caused torn reads.)
static MEMORY_FILE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Run `f` holding the memory.md lock. Do not nest: the lock is not
/// re-entrant, and no code path here calls back into it while holding it.
pub fn with_memory_lock<T>(f: impl FnOnce() -> T) -> T {
    let _guard = MEMORY_FILE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    f()
}
const MAX_FACT_CHARS: usize = 500;
const HEADER: &str = "# Roventis Agent Memory\n\
\n\
<!-- One fact per line: - [YYYY-MM-DD] fact. Edit or delete lines freely; \
the agent re-reads this file. Never put passwords, keys, tokens, card \
numbers or OTPs here: this file is plain text. -->\n";

/// One remembered fact. `date` is `YYYY-MM-DD` (UTC) or empty when the
/// line was added externally without a date.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemoryEntry {
    pub date: String,
    pub fact: String,
}

impl MemoryEntry {
    /// Render as the canonical `memory.md` line.
    pub fn to_line(&self) -> String {
        if self.date.is_empty() {
            format!("- {}", self.fact)
        } else {
            format!("- [{}] {}", self.date, self.fact)
        }
    }
}

#[derive(Debug)]
pub enum MemoryError {
    /// Refused by the secret filter. Payload is a category label such
    /// as `"a password"` — never the secret itself.
    Secret(&'static str),
    /// Empty, over-long, or otherwise unusable fact.
    Invalid(String),
    /// Delete target not present.
    NotFound(String),
    Io(std::io::Error),
}

impl fmt::Display for MemoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MemoryError::Secret(category) => write!(
                f,
                "Refused to store memory: it looks like {category}. \
                 memory.md is plain text - never store secrets there."
            ),
            MemoryError::Invalid(msg) => write!(f, "Invalid memory: {msg}"),
            MemoryError::NotFound(msg) => write!(f, "Memory not found: {msg}"),
            MemoryError::Io(e) => write!(f, "Memory file error: {e}"),
        }
    }
}

impl std::error::Error for MemoryError {}

impl From<std::io::Error> for MemoryError {
    fn from(e: std::io::Error) -> Self {
        MemoryError::Io(e)
    }
}

pub type MemoryResult<T> = Result<T, MemoryError>;

/// A document line: either a managed fact or raw user content
/// (heading, comment, blank line, freeform note) kept verbatim.
enum DocLine {
    Entry(MemoryEntry),
    Raw(String),
}

pub struct MemoryStore {
    dir: PathBuf,
    lines: Vec<DocLine>,
    /// Facts added during this session, for `undo_last`.
    added: Vec<MemoryEntry>,
}

impl MemoryStore {
    /// Open (creating if needed) `memory.md` inside `dir` — the
    /// caller passes the app data directory. Creates `dir` and the
    /// file with a header when missing; never clobbers an existing
    /// file. An existing empty file gets the header in memory,
    /// persisted on the first mutation.
    pub fn open(dir: impl AsRef<Path>) -> MemoryResult<Self> {
        let dir = dir.as_ref().to_path_buf();
        fs::create_dir_all(&dir)?;
        let path = dir.join(FILE_NAME);
        let lines = with_memory_lock(|| -> MemoryResult<Vec<DocLine>> {
            if path.exists() {
                let content = crate::v5::read_to_string_retry(&path)?;
                Ok(if content.trim().is_empty() {
                    parse(HEADER)
                } else {
                    parse(&content)
                })
            } else {
                crate::v5::write_atomic_retry(&path, HEADER.as_bytes())?;
                Ok(parse(HEADER))
            }
        })?;
        Ok(Self {
            dir,
            lines,
            added: Vec::new(),
        })
    }

    /// Path of the underlying `memory.md` (for "open memory file" UI).
    pub fn path(&self) -> PathBuf {
        self.dir.join(FILE_NAME)
    }

    pub fn len(&self) -> usize {
        self.lines
            .iter()
            .filter(|l| matches!(l, DocLine::Entry(_)))
            .count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Re-read `memory.md` from disk, picking up external edits.
    /// Clears the undo stack.
    pub fn reload(&mut self) -> MemoryResult<()> {
        let content = with_memory_lock(|| crate::v5::read_to_string_retry(&self.path()))?;
        self.lines = if content.trim().is_empty() {
            parse(HEADER)
        } else {
            parse(&content)
        };
        self.added.clear();
        Ok(())
    }

    /// Add a fact, stamped with today's date (UTC). Returns its
    /// 0-based index in [`list`](Self::list) order.
    ///
    /// Whitespace/newlines are collapsed to one line. An exact
    /// duplicate (case-insensitive) is a no-op returning the existing
    /// index. Secret-looking input is refused with
    /// [`MemoryError::Secret`]; nothing is written in that case.
    pub fn add(&mut self, fact: &str) -> MemoryResult<usize> {
        let fact = normalize_fact(fact);
        if fact.is_empty() {
            return Err(MemoryError::Invalid("fact is empty".into()));
        }
        if fact.chars().count() > MAX_FACT_CHARS {
            return Err(MemoryError::Invalid(format!(
                "fact is over {MAX_FACT_CHARS} characters"
            )));
        }
        if let Some(category) = secret_warning(&fact) {
            return Err(MemoryError::Secret(category));
        }
        let needle = fact.to_lowercase();
        for (i, entry) in self.list().into_iter().enumerate() {
            if entry.fact.to_lowercase() == needle {
                return Ok(i);
            }
        }
        let entry = MemoryEntry {
            date: today_utc(),
            fact,
        };
        self.lines.push(DocLine::Entry(entry.clone()));
        if let Err(e) = self.save() {
            self.lines.pop();
            return Err(e);
        }
        self.added.push(entry);
        Ok(self.len() - 1)
    }

    /// All facts, in file order. Indices used by
    /// [`delete`](Self::delete) refer to this order.
    pub fn list(&self) -> Vec<&MemoryEntry> {
        self.lines
            .iter()
            .filter_map(|l| match l {
                DocLine::Entry(e) => Some(e),
                DocLine::Raw(_) => None,
            })
            .collect()
    }

    /// Facts containing every whitespace-separated term of `query`
    /// (case-insensitive substring). Empty query returns all facts.
    /// Returns `(index, entry)` pairs.
    pub fn search(&self, query: &str) -> Vec<(usize, &MemoryEntry)> {
        let terms: Vec<String> = query.split_whitespace().map(|t| t.to_lowercase()).collect();
        self.list()
            .into_iter()
            .enumerate()
            .filter(|(_, e)| {
                let hay = e.fact.to_lowercase();
                terms.iter().all(|t| hay.contains(t.as_str()))
            })
            .collect()
    }

    /// Delete the fact at 0-based `index` (see [`list`](Self::list)).
    pub fn delete(&mut self, index: usize) -> MemoryResult<MemoryEntry> {
        let mut seen = 0usize;
        let mut pos = None;
        for (i, line) in self.lines.iter().enumerate() {
            if matches!(line, DocLine::Entry(_)) {
                if seen == index {
                    pos = Some(i);
                    break;
                }
                seen += 1;
            }
        }
        let pos = pos.ok_or_else(|| MemoryError::NotFound(format!("no fact at index {index}")))?;
        match self.lines.remove(pos) {
            DocLine::Entry(entry) => {
                if let Err(e) = self.save() {
                    self.lines.insert(pos, DocLine::Entry(entry));
                    return Err(e);
                }
                Ok(entry)
            }
            DocLine::Raw(_) => unreachable!("pos points at an entry"),
        }
    }

    /// Delete the first fact exactly matching `fact`
    /// (case-insensitive, whitespace-normalized).
    pub fn delete_exact(&mut self, fact: &str) -> MemoryResult<MemoryEntry> {
        let needle = normalize_fact(fact).to_lowercase();
        let index = self
            .list()
            .into_iter()
            .position(|e| e.fact.to_lowercase() == needle)
            .ok_or_else(|| MemoryError::NotFound("no fact matches that text".into()))?;
        self.delete(index)
    }

    /// Remove every fact. Headings/comments/notes in the file are
    /// kept; the undo stack is cleared.
    pub fn clear(&mut self) -> MemoryResult<()> {
        let backup: Vec<DocLine> = std::mem::take(&mut self.lines);
        self.lines = backup
            .iter()
            .filter(|l| matches!(l, DocLine::Raw(_)))
            .map(|l| match l {
                DocLine::Raw(s) => DocLine::Raw(s.clone()),
                DocLine::Entry(_) => unreachable!(),
            })
            .collect();
        if self.lines.is_empty() {
            self.lines = parse(HEADER);
        }
        if let Err(e) = self.save() {
            self.lines = backup;
            return Err(e);
        }
        self.added.clear();
        Ok(())
    }

    /// Undo the most recent fact added in this session (skipping any
    /// already deleted). Returns the removed entry, or `None` when
    /// there is nothing to undo.
    pub fn undo_last(&mut self) -> MemoryResult<Option<MemoryEntry>> {
        while let Some(entry) = self.added.pop() {
            // Find the last matching entry in the document.
            let pos = self.lines.iter().rposition(|l| match l {
                DocLine::Entry(e) => *e == entry,
                DocLine::Raw(_) => false,
            });
            if let Some(pos) = pos {
                let removed = self.lines.remove(pos);
                if let Err(e) = self.save() {
                    self.lines.insert(pos, removed);
                    self.added.push(entry);
                    return Err(e);
                }
                return Ok(Some(entry));
            }
            // Already gone (deleted manually): try the previous add.
        }
        Ok(None)
    }

    /// The full `memory.md` document as it is (or would be) on disk.
    pub fn export(&self) -> String {
        render(&self.lines)
    }

    /// Relevant fact lines for `task`, ranked by keyword overlap
    /// (distinct shared content words, stopwords ignored; ties go to
    /// the most recently added). Output is `- [date] fact` lines
    /// joined by `\n`, at most `max_chars` characters, whole lines
    /// only — except a single best line longer than the budget,
    /// which is truncated to fit. Empty when nothing overlaps or
    /// `max_chars` is 0; the caller decides on any fallback.
    pub fn recall_for(&self, task: &str, max_chars: usize) -> String {
        if max_chars == 0 {
            return String::new();
        }
        let task_words = content_words(task);
        if task_words.is_empty() {
            return String::new();
        }
        let mut scored: Vec<(usize, usize, &MemoryEntry)> = self
            .list()
            .into_iter()
            .enumerate()
            .filter_map(|(i, e)| {
                let score = content_words(&e.fact).intersection(&task_words).count();
                (score > 0).then_some((score, i, e))
            })
            .collect();
        // Highest score first; newest first on ties.
        scored.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));

        let mut out = String::new();
        for (_, _, entry) in scored {
            let line = entry.to_line();
            let extra = if out.is_empty() {
                line.chars().count()
            } else {
                line.chars().count() + 1
            };
            if out.chars().count() + extra <= max_chars {
                if !out.is_empty() {
                    out.push('\n');
                }
                out.push_str(&line);
            } else if out.is_empty() {
                // Best line alone exceeds budget: truncate to fit.
                return truncate_chars(&line, max_chars);
            }
            // Otherwise skip it; a shorter, less relevant line may fit.
        }
        out
    }

    /// Associated-function alias for [`extract_facts`].
    pub fn extract_facts(user_text: &str) -> Vec<String> {
        extract_facts(user_text)
    }

    fn save(&self) -> MemoryResult<()> {
        // Same lock as readers; unique-temp + retry rename is Windows-safe
        // (rename-over-open-file sharing violations are retried, not lost).
        with_memory_lock(|| {
            crate::v5::write_atomic_retry(&self.path(), render(&self.lines).as_bytes())
        })?;
        Ok(())
    }
}

/// Extract durable facts from a user message, conservatively.
///
/// Only explicit, lasting statements are taken: `my name is …`,
/// `call me …`, `I live in …`, `I am from …`, `I prefer …`,
/// `my favourite … is …`, `my project is …`, `I work on/at/as …`,
/// `my company/job is …`, `I speak …`, `my timezone/birthday is …`,
/// and `remember that …` / `note that …`. Questions, transient
/// statements ("today", "tomorrow", …), tasks ("remember to …"),
/// and secret-looking text yield nothing. Facts are normalized to
/// third person (`User lives in …`) except `remember that …`, which
/// is kept as stated. At most 8 facts per message, deduplicated.
///
/// The caller should still pass each fact through
/// [`MemoryStore::add`], which re-runs the secret filter.
pub fn extract_facts(user_text: &str) -> Vec<String> {
    let mut facts: Vec<String> = Vec::new();
    for segment in segments(user_text) {
        if facts.len() >= 8 {
            break;
        }
        if let Some(fact) = extract_one(&segment) {
            if secret_warning(&fact).is_some() {
                continue;
            }
            if !facts
                .iter()
                .any(|f| f.to_lowercase() == fact.to_lowercase())
            {
                facts.push(fact);
            }
        }
    }
    facts
}

/// If `text` looks like it contains a secret, return a category
/// label (`"a password"`, `"an API key or token"`, `"a card
/// number"`, `"an OTP / verification code"`, `"a PIN"`,
/// `"a private key or seed phrase"`, `"an ID number"`).
/// Heuristic and deliberately cautious, but tuned to let ordinary
/// facts through ("I prefer password managers", "my project uses
/// token-based auth", a postal PIN code). Never returns the value.
pub fn secret_warning(text: &str) -> Option<&'static str> {
    let lower = text.to_lowercase();

    // Known credential prefixes / markers.
    const PREFIXES: &[&str] = &[
        "sk-",
        "sk_live",
        "rk_live",
        "ghp_",
        "gho_",
        "ghu_",
        "ghs_",
        "ghr_",
        "github_pat_",
        "xoxb-",
        "xoxp-",
        "xoxa-",
        "xoxr-",
        "xoxs-",
        "glpat-",
        "npm_",
        "-----begin",
    ];
    if PREFIXES.iter().any(|p| lower.contains(p)) {
        return Some("an API key or token");
    }
    if lower.contains("private key")
        || lower.contains("seed phrase")
        || lower.contains("recovery phrase")
        || lower.contains("mnemonic")
    {
        // Bare mention is allowed ("my project stores keys safely");
        // an assigned value is not.
        for kw in ["private key", "seed phrase", "recovery phrase", "mnemonic"] {
            if assigned_value(&lower, kw).is_some() {
                return Some("a private key or seed phrase");
            }
        }
    }
    if let Some(rest) = lower.split("bearer ").nth(1) {
        let token: String = rest.chars().take_while(|c| !c.is_whitespace()).collect();
        if token.len() >= 10 {
            return Some("an API key or token");
        }
    }
    // AWS access key id: AKIA + 16 upper/digit chars.
    for token in text.split(|c: char| !c.is_ascii_alphanumeric()) {
        if token.len() >= 20
            && token.starts_with("AKIA")
            && token
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        {
            return Some("an API key or token");
        }
    }

    // Keyword with an assigned value: "password is X", "api key: X".
    const KEYWORDS: &[(&str, &str)] = &[
        ("password", "a password"),
        ("passwd", "a password"),
        ("passcode", "a password"),
        ("api key", "an API key or token"),
        ("apikey", "an API key or token"),
        ("api-key", "an API key or token"),
        ("secret key", "an API key or token"),
        ("client secret", "an API key or token"),
        ("access token", "an API key or token"),
        ("auth token", "an API key or token"),
        ("refresh token", "an API key or token"),
        ("otp", "an OTP / verification code"),
        ("one-time code", "an OTP / verification code"),
        ("one time code", "an OTP / verification code"),
        ("verification code", "an OTP / verification code"),
        ("cvv", "a card number"),
        ("cvc", "a card number"),
    ];
    for (kw, category) in KEYWORDS {
        if let Some(value) = assigned_value(&lower, kw) {
            if !SAFE_VALUES.contains(&value.as_str()) {
                return Some(category);
            }
        }
    }

    // OTP / PIN / CVV: keyword anywhere plus a short digit run.
    let has_short_digits = digit_runs(text)
        .iter()
        .any(|(digits, _)| (4..=8).contains(&digits.len()));
    if has_short_digits {
        for kw in ["otp", "one-time code", "one time code", "verification code"] {
            if lower.contains(kw) {
                return Some("an OTP / verification code");
            }
        }
        // "pin code" is a postal code in India; only a bare PIN counts.
        let without_postal = lower.replace("pin code", "postal code");
        if contains_word(&without_postal, "pin") {
            return Some("a PIN");
        }
        if contains_word(&lower, "cvv") || contains_word(&lower, "cvc") {
            return Some("a card number");
        }
        // "my code is 123456" — but not "country code is 91" (too
        // short) and not postal codes.
        if let Some(value) = assigned_value(&without_postal, "code") {
            if (4..=8).contains(&value.len())
                && value.chars().all(|c| c.is_ascii_digit())
                && !without_postal.contains("country code")
                && !without_postal.contains("postal code")
                && !without_postal.contains("zip code")
            {
                return Some("an OTP / verification code");
            }
        }
    }

    // Card / ID numbers: digit groups separated by spaces or dashes.
    for (digits, groups) in digit_runs(text) {
        if groups == [4, 4, 4] {
            return Some("an ID number"); // Aadhaar-style grouping.
        }
        if groups == [3, 2, 4] {
            return Some("an ID number"); // SSN-style grouping.
        }
        if (13..=19).contains(&digits.len()) && luhn_valid(&digits) {
            return Some("a card number");
        }
    }

    // Long high-entropy-looking token (generic key/JWT/base64/hex).
    for raw in text.split_whitespace() {
        let token = raw.trim_matches(|c: char| {
            matches!(c, ',' | ';' | ':' | '(' | ')' | '[' | ']' | '"' | '\'')
        });
        if token.len() >= 32 && looks_like_blob(token) {
            return Some("an API key or token");
        }
    }

    None
}

/// Values after "password is …" that are plainly not secrets.
const SAFE_VALUES: &[&str] = &[
    "required",
    "enabled",
    "disabled",
    "stored",
    "kept",
    "saved",
    "changed",
    "reset",
    "expired",
    "protected",
    "hashed",
    "encrypted",
    "never",
    "not",
    "the",
    "a",
    "an",
    "in",
    "on",
    "for",
    "to",
    "very",
    "really",
    "quite",
    "too",
    "long",
    "short",
    "strong",
    "weak",
    "same",
    "different",
    "new",
    "old",
    "correct",
    "wrong",
    "manager",
    "managers",
    "policy",
    "authentication",
    "based",
    "protected",
    "unknown",
];

/// If `keyword` in `lower` is followed by `is`/`was`/`:`/`=` and a
/// value token of length >= 3, return that value (lowercased).
fn assigned_value(lower: &str, keyword: &str) -> Option<String> {
    let mut start = 0;
    while let Some(rel) = lower[start..].find(keyword) {
        let after = start + rel + keyword.len();
        let rest = lower[after..].trim_start();
        let rest = rest
            .strip_prefix("is ")
            .or_else(|| rest.strip_prefix("was "))
            .or_else(|| rest.strip_prefix(':'))
            .or_else(|| rest.strip_prefix('='))
            .map(str::trim_start);
        if let Some(rest) = rest {
            let value: String = rest
                .chars()
                .take_while(|c| !c.is_whitespace())
                .collect::<String>()
                .trim_matches(|c: char| matches!(c, '.' | ',' | ';' | '"' | '\''))
                .to_string();
            if value.chars().count() >= 3 {
                return Some(value);
            }
        }
        start = after;
    }
    None
}

fn contains_word(haystack: &str, word: &str) -> bool {
    haystack
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|w| w == word)
}

/// Runs of digits optionally grouped by single spaces/dashes.
/// Returns `(all_digits, group_lengths)` per run.
fn digit_runs(text: &str) -> Vec<(String, Vec<usize>)> {
    let chars: Vec<char> = text.chars().collect();
    let mut runs = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let mut digits = String::new();
        let mut groups = Vec::new();
        let mut group_len = 0usize;
        while i < chars.len() {
            let c = chars[i];
            if c.is_ascii_digit() {
                digits.push(c);
                group_len += 1;
                i += 1;
            } else if (c == ' ' || c == '-')
                && group_len > 0
                && chars.get(i + 1).is_some_and(|n| n.is_ascii_digit())
            {
                groups.push(group_len);
                group_len = 0;
                i += 1;
            } else {
                break;
            }
        }
        groups.push(group_len);
        runs.push((digits, groups));
    }
    runs
}

fn luhn_valid(digits: &str) -> bool {
    let mut sum = 0u32;
    for (i, c) in digits.chars().rev().enumerate() {
        let mut d = c.to_digit(10).unwrap_or(0);
        if i % 2 == 1 {
            d *= 2;
            if d > 9 {
                d -= 9;
            }
        }
        sum += d;
    }
    !digits.is_empty() && sum.is_multiple_of(10)
}

fn looks_like_blob(token: &str) -> bool {
    if token.starts_with("http://") || token.starts_with("https://") {
        return false;
    }
    if !token
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '+' | '/' | '=' | '.'))
    {
        return false;
    }
    let has_digit = token.chars().any(|c| c.is_ascii_digit());
    let has_lower = token.chars().any(|c| c.is_ascii_lowercase());
    let has_upper = token.chars().any(|c| c.is_ascii_uppercase());
    if !has_digit || !(has_lower || has_upper) {
        return false;
    }
    // A dot usually means a filename/URL; only JWT shape counts.
    if token.contains('.') {
        return token.starts_with("eyJ") && token.matches('.').count() == 2;
    }
    // A slash usually means a path; only base64 markers count.
    if token.contains('/') && !token.contains('+') && !token.ends_with('=') {
        return token
            .split('/')
            .any(|seg| seg.len() >= 20 && seg.chars().any(|c| c.is_ascii_digit()));
    }
    let is_hex = token
        .chars()
        .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c));
    is_hex || (has_upper && has_lower) || token.contains('+') || token.ends_with('=')
}

// ---------- extraction ----------

/// Split into sentence-like segments, then sub-split on " and " when
/// what follows starts a new durable statement.
fn segments(text: &str) -> Vec<String> {
    let mut sentences = Vec::new();
    let mut current = String::new();
    for c in text.chars() {
        if c == '\n' || c == ';' {
            if !current.trim().is_empty() {
                sentences.push(std::mem::take(&mut current));
            } else {
                current.clear();
            }
        } else {
            current.push(c);
            if matches!(c, '.' | '!' | '?') {
                sentences.push(std::mem::take(&mut current));
            }
        }
    }
    if !current.trim().is_empty() {
        sentences.push(current);
    }

    let mut out = Vec::new();
    for sentence in sentences {
        let mut rest = sentence.trim().to_string();
        loop {
            let lower = rest.to_lowercase();
            let mut split_at = None;
            for sep in [", and ", " and "] {
                let mut from = 0;
                while let Some(rel) = lower[from..].find(sep) {
                    let tail = &lower[from + rel + sep.len()..];
                    if starts_with_trigger(tail) {
                        split_at = Some((from + rel, sep.len()));
                        break;
                    }
                    from += rel + sep.len();
                }
                if split_at.is_some() {
                    break;
                }
            }
            match split_at {
                // `idx` comes from the lowercased copy; guard against
                // non-ASCII case folding shifting byte offsets.
                Some((idx, sep_len))
                    if rest.is_char_boundary(idx) && rest.is_char_boundary(idx + sep_len) =>
                {
                    out.push(rest[..idx].trim().to_string());
                    rest = rest[idx + sep_len..].trim().to_string();
                }
                _ => {
                    out.push(rest);
                    break;
                }
            }
        }
    }
    out.into_iter().filter(|s| !s.is_empty()).collect()
}

fn starts_with_trigger(lower: &str) -> bool {
    [
        "i ",
        "i'm ",
        "my ",
        "call me ",
        "remember that ",
        "note that ",
    ]
    .iter()
    .any(|p| lower.starts_with(p))
}

fn extract_one(segment: &str) -> Option<String> {
    let mut s = segment.trim();
    // Strip leading fillers.
    loop {
        let lower = s.to_lowercase();
        let mut stripped = false;
        for filler in ["please ", "hey ", "ok ", "okay ", "so ", "also "] {
            if lower.starts_with(filler) {
                s = s[filler.len()..].trim_start_matches(',').trim_start();
                stripped = true;
                break;
            }
        }
        if !stripped {
            break;
        }
    }
    if s.ends_with('?') || s.chars().count() > 240 {
        return None;
    }
    let lower = s.to_lowercase();
    // Transient statements are not durable facts.
    for marker in [
        " today",
        " tomorrow",
        " tonight",
        " yesterday",
        " this week",
        " right now",
        " currently",
    ] {
        if lower.contains(marker) {
            return None;
        }
    }

    // (prefix, template with {} = value, max value words or 0 = all)
    const RULES: &[(&str, &str, usize)] = &[
        ("remember that ", "{}", 0),
        ("always remember that ", "{}", 0),
        ("remember: ", "{}", 0),
        ("note that ", "{}", 0),
        ("my name is ", "User's name is {}", 4),
        ("call me ", "User prefers to be called {}", 4),
        ("i live in ", "User lives in {}", 0),
        ("i live at ", "User lives at {}", 0),
        ("i am from ", "User is from {}", 0),
        ("i'm from ", "User is from {}", 0),
        ("i prefer ", "User prefers {}", 0),
        ("my project is called ", "User's project is called {}", 0),
        ("my project is ", "User's project is {}", 0),
        ("my project: ", "User's project is {}", 0),
        ("i work on ", "User works on {}", 0),
        ("i'm working on ", "User works on {}", 0),
        ("i am working on ", "User works on {}", 0),
        ("i work at ", "User works at {}", 0),
        ("i work as ", "User works as {}", 0),
        ("my company is ", "User's company is {}", 0),
        ("my job is ", "User's job is {}", 0),
        ("i speak ", "User speaks {}", 0),
        ("my timezone is ", "User's timezone is {}", 0),
        ("my time zone is ", "User's timezone is {}", 0),
        ("my birthday is ", "User's birthday is {}", 0),
    ];
    for (prefix, template, max_words) in RULES {
        if lower.starts_with(prefix) {
            let raw = s.get(prefix.len()..).unwrap_or("");
            let mut value = clean_value(raw);
            if *max_words > 0 {
                value = value
                    .split_whitespace()
                    .take(*max_words)
                    .collect::<Vec<_>>()
                    .join(" ");
            }
            if value.is_empty() || value.chars().count() < 2 {
                return None;
            }
            let fact = template.replace("{}", &value);
            return Some(capitalize(&fact));
        }
    }
    // "my favourite colour is blue" -> "User's favourite colour is blue"
    for prefix in ["my favourite ", "my favorite "] {
        if lower.starts_with(prefix) && lower.contains(" is ") {
            let rest = s.get(3..).unwrap_or(""); // after "my "
            let fact = format!("User's {}", clean_value(rest));
            return Some(capitalize(&fact));
        }
    }
    None
}

fn clean_value(raw: &str) -> String {
    let v = raw
        .trim()
        .trim_end_matches(['.', '!', '?'])
        .trim()
        .trim_matches(['"', '\''])
        .trim();
    // Drop a trailing ", please" / " please".
    let v = v
        .strip_suffix(", please")
        .or_else(|| v.strip_suffix(" please"))
        .unwrap_or(v);
    normalize_fact(v)
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

// ---------- file format ----------

fn parse(content: &str) -> Vec<DocLine> {
    content
        .lines()
        .map(|line| match parse_entry(line) {
            Some(entry) => DocLine::Entry(entry),
            None => DocLine::Raw(line.to_string()),
        })
        .collect()
}

fn parse_entry(line: &str) -> Option<MemoryEntry> {
    let rest = line
        .trim_start()
        .strip_prefix("- ")
        .or_else(|| line.trim_start().strip_prefix("* "))?
        .trim();
    if rest.is_empty() {
        return None;
    }
    // Optional [YYYY-MM-DD] prefix.
    let bytes = rest.as_bytes();
    if bytes.len() > 12 && bytes[0] == b'[' && bytes[11] == b']' && is_date(&rest[1..11]) {
        let fact = rest[12..].trim();
        if !fact.is_empty() {
            return Some(MemoryEntry {
                date: rest[1..11].to_string(),
                fact: fact.to_string(),
            });
        }
        return None;
    }
    Some(MemoryEntry {
        date: String::new(),
        fact: rest.to_string(),
    })
}

fn is_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}

fn render(lines: &[DocLine]) -> String {
    let mut out = String::new();
    for line in lines {
        match line {
            DocLine::Entry(e) => out.push_str(&e.to_line()),
            DocLine::Raw(s) => out.push_str(s),
        }
        out.push('\n');
    }
    if out.is_empty() {
        out.push_str(HEADER);
    }
    out
}

fn normalize_fact(fact: &str) -> String {
    fact.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    if max_chars <= 3 {
        return s.chars().take(max_chars).collect();
    }
    let mut out: String = s.chars().take(max_chars - 1).collect();
    out.push('…');
    out
}

// ---------- recall ----------

const STOPWORDS: &[&str] = &[
    "the", "a", "an", "and", "or", "but", "if", "then", "else", "for", "to", "of", "in", "on",
    "at", "by", "with", "from", "is", "are", "was", "were", "be", "been", "it", "its", "this",
    "that", "these", "those", "i", "you", "he", "she", "we", "they", "my", "your", "me", "him",
    "her", "us", "them", "what", "when", "where", "who", "how", "why", "can", "could", "should",
    "would", "do", "does", "did", "please", "make", "made", "get", "got", "use", "using", "used",
    "user", "users", "s",
];

fn content_words(text: &str) -> HashSet<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() >= 2 && !STOPWORDS.contains(w))
        .map(|w| {
            // Crude plural fold so "projects" matches "project".
            if w.chars().count() > 3 && w.ends_with('s') && !w.ends_with("ss") {
                w[..w.len() - 1].to_string()
            } else {
                w.to_string()
            }
        })
        .collect()
}

// ---------- date (std only, UTC) ----------

fn today_utc() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    date_from_unix(secs)
}

fn date_from_unix(secs: i64) -> String {
    // Civil-from-days algorithm (Howard Hinnant), days since 1970-01-01.
    let days = secs.div_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn temp_store() -> (PathBuf, MemoryStore) {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir =
            std::env::temp_dir().join(format!("roventis-memory-test-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let store = MemoryStore::open(&dir).unwrap();
        (dir, store)
    }

    #[test]
    fn extraction_takes_durable_facts_only() {
        let facts = extract_facts(
            "Hi! My name is Prajwal C and I live in Mandya. \
             I prefer dark mode. Call me Praju please. \
             My project is Roventis Agent. I work on a Rust desktop app.",
        );
        assert_eq!(
            facts,
            vec![
                "User's name is Prajwal C",
                "User lives in Mandya",
                "User prefers dark mode",
                "User prefers to be called Praju",
                "User's project is Roventis Agent",
                "User works on a Rust desktop app",
            ]
        );

        assert_eq!(
            extract_facts("Remember that my sister's wedding is in June."),
            vec!["My sister's wedding is in June"]
        );
        assert_eq!(
            extract_facts("My favourite colour is navy blue."),
            vec!["User's favourite colour is navy blue"]
        );

        // Conservative: questions, tasks, transient states, chatter.
        assert!(extract_facts("What is my name?").is_empty());
        assert!(extract_facts("Remember to buy milk.").is_empty());
        assert!(extract_facts("I am busy today.").is_empty());
        assert!(extract_facts("I live in Mandya today only.").is_empty());
        assert!(extract_facts("That looks great, thanks!").is_empty());
        assert!(extract_facts("I like pizza.").is_empty());
        // Secret-bearing statements never extract.
        assert!(extract_facts("Remember that my password is hunter2x.").is_empty());
    }

    #[test]
    fn secret_filter_rejects_and_allows_near_misses() {
        let rejected = [
            "User's password is hunter2x",
            "api key: abcdef123456",
            "the token is sk-1234567890abcdef",
            "ghp_1234567890abcdefghij",
            "card 4111 1111 1111 1111",
            "4111111111111111",
            "my otp is 482913",
            "verification code 991204",
            "my code is 123456",
            "atm pin 4829",
            "cvv is 731",
            "seed phrase: alpha bravo charlie",
            "id 1234 5678 9012",
            "ssn 123-45-6789",
            "Authorization: Bearer abcdefghij123456",
            "key aGVsbG8td29ybGQtdGhpcy1pcy1hLXNlY3JldA==",
        ];
        for text in rejected {
            assert!(secret_warning(text).is_some(), "should reject: {text}");
        }

        let allowed = [
            "User prefers password managers",
            "User's project uses token-based auth",
            "User's password is very strong",
            "User lives in Mandya, pin code is 571401",
            "User's country code is 91",
            "User works on roventis-agent-memory-module-v2",
            "User prefers dark mode and navy/yellow colours",
            "User's project shipped in 2026 with 720 shorts planned",
            "User speaks Kannada and English",
        ];
        for text in allowed {
            assert_eq!(secret_warning(text), None, "should allow: {text}");
        }
    }

    #[test]
    fn add_rejects_secret_without_writing() {
        let (dir, mut store) = temp_store();
        let err = store.add("my password is hunter2x").unwrap_err();
        assert!(matches!(err, MemoryError::Secret(_)));
        assert!(!err.to_string().contains("hunter2x"));
        assert!(store.is_empty());
        assert!(!store.export().contains("hunter2x"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn recall_ranks_by_keyword_overlap_within_budget() {
        let (dir, mut store) = temp_store();
        store.add("User lives in Mandya").unwrap();
        store
            .add("User's project is a Rust desktop agent with voice")
            .unwrap();
        store.add("User prefers dark mode in every app").unwrap();
        store.add("User works on Rust video rendering").unwrap();

        let recall = store.recall_for("fix the Rust desktop agent build", 500);
        let lines: Vec<&str> = recall.lines().collect();
        assert_eq!(lines.len(), 2, "only overlapping facts: {recall}");
        assert!(lines[0].contains("desktop agent"), "best first: {recall}");
        assert!(lines[1].contains("video rendering"));

        // Budget: whole lines only, never over max_chars.
        let small = store.recall_for("Rust desktop agent voice", 40);
        assert!(small.chars().count() <= 40);
        assert_eq!(store.recall_for("quantum chromodynamics", 500), "");
        assert_eq!(store.recall_for("Rust", 0), "");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn delete_by_index_and_exact() {
        let (dir, mut store) = temp_store();
        store.add("User lives in Mandya").unwrap();
        store.add("User prefers dark mode").unwrap();
        store.add("User speaks Kannada").unwrap();

        let removed = store.delete(1).unwrap();
        assert_eq!(removed.fact, "User prefers dark mode");
        assert_eq!(store.len(), 2);
        assert!(store.delete(9).is_err());

        let removed = store.delete_exact("user lives in mandya").unwrap();
        assert_eq!(removed.fact, "User lives in Mandya");
        assert!(store.delete_exact("not present").is_err());
        assert_eq!(store.list()[0].fact, "User speaks Kannada");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn undo_last_removes_most_recent_add() {
        let (dir, mut store) = temp_store();
        assert_eq!(store.undo_last().unwrap(), None);
        store.add("User lives in Mandya").unwrap();
        store.add("User prefers dark mode").unwrap();
        // Duplicate add is a no-op and must not create an undo step.
        store.add("User prefers dark mode").unwrap();
        assert_eq!(store.len(), 2);

        let undone = store.undo_last().unwrap().unwrap();
        assert_eq!(undone.fact, "User prefers dark mode");
        assert_eq!(store.len(), 1);
        let undone = store.undo_last().unwrap().unwrap();
        assert_eq!(undone.fact, "User lives in Mandya");
        assert_eq!(store.undo_last().unwrap(), None);
        assert!(store.is_empty());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn roundtrip_file_and_external_edits() {
        let (dir, mut store) = temp_store();
        let idx = store.add("User lives in Mandya").unwrap();
        assert_eq!(idx, 0);
        store.add("User prefers dark mode").unwrap();

        // On-disk format: header + dated fact lines.
        let on_disk = fs::read_to_string(store.path()).unwrap();
        assert!(on_disk.starts_with("# Roventis Agent Memory"));
        assert!(on_disk.contains(&format!("- [{}] User lives in Mandya", today_utc())));
        assert_eq!(on_disk, store.export());

        // Reopen: same facts.
        let mut reopened = MemoryStore::open(&dir).unwrap();
        assert_eq!(reopened.len(), 2);
        assert_eq!(reopened.list()[1].fact, "User prefers dark mode");
        assert_eq!(reopened.search("dark").len(), 1);
        assert_eq!(reopened.search("").len(), 2);

        // External edit: user adds a heading, a note, an undated fact,
        // and deletes a fact line. Reload must honour all of it, and
        // the next add must preserve the user's own lines.
        let edited = format!(
            "# My notes\n\
             some freeform note\n\
             - [{}] User lives in Mandya\n\
             - User speaks Kannada\n",
            today_utc()
        );
        fs::write(reopened.path(), edited).unwrap();
        reopened.reload().unwrap();
        assert_eq!(reopened.len(), 2);
        assert_eq!(reopened.list()[1].date, "");
        assert_eq!(reopened.list()[1].fact, "User speaks Kannada");

        reopened.add("User works on Roventis Agent").unwrap();
        let after = fs::read_to_string(reopened.path()).unwrap();
        assert!(after.contains("# My notes"));
        assert!(after.contains("some freeform note"));
        assert!(after.contains("- User speaks Kannada"));
        assert!(after.contains("User works on Roventis Agent"));
        assert!(!after.contains("dark mode"));

        // Clear removes facts, keeps user lines.
        reopened.clear().unwrap();
        assert!(reopened.is_empty());
        let cleared = fs::read_to_string(reopened.path()).unwrap();
        assert!(cleared.contains("# My notes"));
        assert!(!cleared.contains("Mandya"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn date_conversion_known_values() {
        assert_eq!(date_from_unix(0), "1970-01-01");
        assert_eq!(date_from_unix(951_782_400), "2000-02-29");
        assert_eq!(date_from_unix(1_766_275_200), "2025-12-21");
        assert!(is_date(&today_utc()));
    }
}
