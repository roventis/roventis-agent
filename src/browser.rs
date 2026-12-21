//! Full browser clicking control via the Chrome DevTools Protocol (CDP).
//!
//! Launches the user's installed Chrome/Edge (visible window by default) with
//! `--remote-debugging-port` and a dedicated `--user-data-dir` inside the app
//! folder, then talks CDP directly: HTTP for `/json/list`, `/json/new`,
//! `/json/close`, and a minimal hand-rolled id-matched JSON-RPC client over
//! WebSocket for everything else. No chromiumoxide / headless_chrome — the
//! only extra dependency is `tokio-tungstenite` (handshake-only, plain
//! `ws://127.0.0.1`, no TLS stack).
//!
//! Safety model:
//! - [`Browser::type_text`] REFUSES password / card / OTP / PIN fields
//!   (checked from `type`, `autocomplete`, `name`, `id`, `placeholder`,
//!   `aria-label`). The user types secrets themselves in the visible window.
//! - [`is_sensitive_action`] / [`sensitive_reason`] flag submit/send/buy/
//!   delete/login-style actions so the caller can approval-gate them. Clicks
//!   are not blocked here, but sensitive clicks are marked in the audit log
//!   and in the returned log line.
//! - [`captcha_detected`] flags reCAPTCHA/hCaptcha/Turnstile/etc. so the
//!   caller can stop and hand over to the user. CAPTCHAs are never solved.
//! - Every action appends to an audit log ([`Browser::action_log`]) and/or a
//!   caller callback ([`Browser::set_audit_callback`]). Typed text, evaluate
//!   scripts, and URL query strings are never logged.
//! - `javascript:`, `chrome:` and other non-web schemes are refused.
//! - JS dialogs (`alert`/`confirm`) are auto-dismissed (never accepted) so a
//!   page cannot wedge the agent or trick it into confirming something.
//!
//! Integration (parent): add `pub mod browser;` to `lib.rs` and to
//! `Cargo.toml`:
//! ```toml
//! tokio-tungstenite = { version = "0.26", default-features = false, features = ["handshake"] }
//! # and add "net", "io-util" to the existing tokio features
//! ```

use futures_util::{Sink, SinkExt, Stream, StreamExt};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::pin::Pin;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use tokio_tungstenite::tungstenite::{Error as WsError, Message};

type WsSink = Pin<Box<dyn Sink<Message, Error = WsError> + Send>>;
type WsStream = Pin<Box<dyn Stream<Item = Result<Message, WsError>> + Send>>;

const CDP_CALL_TIMEOUT: Duration = Duration::from_secs(30);
const LAUNCH_TIMEOUT: Duration = Duration::from_secs(20);
const NAV_LOAD_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_SNAPSHOT_ELEMENTS: usize = 250;
const MAX_SNAPSHOT_TEXT: usize = 6_000;

// ---------------------------------------------------------------------------
// Public data types
// ---------------------------------------------------------------------------

/// Options for [`Browser::launch_with`]. Default: visible window, free port,
/// profile in `<app folder>/browser-profile`, auto-detected executable.
#[derive(Debug, Clone, Default)]
pub struct LaunchOptions {
    /// Headless (`--headless=new`). Default `false`: visible window so the
    /// user can watch, log in, and solve CAPTCHAs themselves.
    pub headless: bool,
    /// Fixed remote-debugging port. `None` picks a free localhost port.
    pub port: Option<u16>,
    /// Profile directory. `None` = `browser-profile` next to the exe
    /// (falling back to the temp dir). A dedicated profile means the agent
    /// never touches the user's main Chrome profile/cookies.
    pub user_data_dir: Option<PathBuf>,
    /// Explicit chrome.exe / msedge.exe / chromium path. `None` auto-detects
    /// (env `ROVENTIS_BROWSER_PATH` / `CHROME_PATH`, then standard paths).
    pub executable: Option<PathBuf>,
    /// First page to open. `None` = `about:blank`.
    pub start_url: Option<String>,
    /// Window size, e.g. `(1280, 900)`.
    pub window_size: Option<(u32, u32)>,
}

/// One open tab (CDP target of type `page`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabInfo {
    pub id: String,
    pub title: String,
    pub url: String,
    pub web_socket_debugger_url: Option<String>,
}

/// One clickable / fillable element found by [`Browser::snapshot`].
#[derive(Debug, Clone, PartialEq)]
pub struct Element {
    pub tag: String,
    /// Visible label: innerText, aria-label, placeholder, or button value.
    /// Never the current value of a text/password field.
    pub text: String,
    /// CSS selector usable with click_selector / type_text / etc.
    pub selector: String,
    pub role: Option<String>,
    pub input_type: Option<String>,
    pub href: Option<String>,
    /// e.g. `checked` / `unchecked`, or a select's current option text.
    pub state: Option<String>,
    /// Center coordinates in CSS pixels (viewport), for click_xy.
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// DOM summary of the current page, shaped for an LLM prompt.
#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    pub title: String,
    pub url: String,
    /// Visible page text (truncated).
    pub text: String,
    pub elements: Vec<Element>,
    /// True if a CAPTCHA widget was detected: stop, hand over to the user.
    pub captcha: bool,
}

impl Snapshot {
    /// Compact numbered text form for prompts / tool output.
    pub fn to_prompt_text(&self) -> String {
        let mut out = format!("Title: {}\nURL: {}\n", self.title, self.url);
        if self.captcha {
            out.push_str("CAPTCHA DETECTED: stop and ask the user to solve it.\n");
        }
        out.push_str("Elements:\n");
        for (i, e) in self.elements.iter().enumerate() {
            let kind = match &e.input_type {
                Some(t) => format!("{}[type={}]", e.tag, t),
                None => e.tag.clone(),
            };
            let state = e
                .state
                .as_deref()
                .map(|s| format!(" ({s})"))
                .unwrap_or_default();
            let href = e
                .href
                .as_deref()
                .map(|h| format!(" -> {}", truncate_str(h, 80)))
                .unwrap_or_default();
            out.push_str(&format!(
                "[{i}] {kind} {:?}{state} selector={:?} at ({:.0},{:.0}){href}\n",
                truncate_str(&e.text, 80),
                e.selector,
                e.x,
                e.y
            ));
        }
        out.push_str("Page text:\n");
        out.push_str(&self.text);
        out
    }
}

// ---------------------------------------------------------------------------
// Browser
// ---------------------------------------------------------------------------

/// A controlled Chrome/Edge instance (launched by us, or attached by port).
///
/// All methods take `&mut self` (single WebSocket, id-matched requests);
/// wrap in a `Mutex` if shared. Dropping a launched browser kills its
/// process; dropping an attached one only disconnects.
pub struct Browser {
    port: u16,
    child: Option<Child>,
    sink: Option<WsSink>,
    stream: Option<WsStream>,
    next_id: u64,
    target_id: Option<String>,
    audit: Vec<String>,
    on_audit: Option<Box<dyn FnMut(&str) + Send>>,
}

impl std::fmt::Debug for Browser {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Browser")
            .field("port", &self.port)
            .field("launched", &self.child.is_some())
            .field("connected", &self.sink.is_some())
            .field("target_id", &self.target_id)
            .finish()
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Browser {
    // -- lifecycle --------------------------------------------------------

    /// Launch installed Chrome/Edge, visible window, dedicated profile.
    pub async fn launch() -> Result<Browser, String> {
        Self::launch_with(LaunchOptions::default()).await
    }

    /// Launch headless (tests / background checks).
    pub async fn launch_headless() -> Result<Browser, String> {
        Self::launch_with(LaunchOptions {
            headless: true,
            ..Default::default()
        })
        .await
    }

    pub async fn launch_with(opts: LaunchOptions) -> Result<Browser, String> {
        let exe = match &opts.executable {
            Some(p) if p.exists() => p.clone(),
            Some(p) => return Err(format!("browser executable not found: {}", p.display())),
            None => find_browser_executable().ok_or_else(|| {
                "no Chrome/Edge/Chromium found in standard locations; \
                 install Chrome or Edge, or set ROVENTIS_BROWSER_PATH"
                    .to_string()
            })?,
        };
        let port = match opts.port {
            Some(p) => p,
            None => free_local_port()?,
        };
        let profile = match &opts.user_data_dir {
            Some(p) => p.clone(),
            None => default_profile_dir(),
        };
        std::fs::create_dir_all(&profile)
            .map_err(|e| format!("cannot create browser profile {}: {e}", profile.display()))?;

        let start_url = match &opts.start_url {
            Some(u) => normalize_url(u)?,
            None => "about:blank".to_string(),
        };

        let mut cmd = Command::new(&exe);
        cmd.arg(format!("--remote-debugging-port={port}"))
            .arg("--remote-debugging-address=127.0.0.1")
            .arg(format!("--user-data-dir={}", profile.display()))
            .arg("--no-first-run")
            .arg("--no-default-browser-check")
            .arg("--disable-features=Translate");
        if opts.headless {
            cmd.arg("--headless=new").arg("--disable-gpu");
        } else {
            cmd.arg("--start-maximized");
        }
        if let Some((w, h)) = opts.window_size {
            cmd.arg(format!("--window-size={w},{h}"));
        }
        #[cfg(unix)]
        {
            cmd.arg("--disable-dev-shm-usage");
            if is_root_unix() || std::env::var_os("ROVENTIS_BROWSER_NO_SANDBOX").is_some() {
                cmd.arg("--no-sandbox");
            }
        }
        cmd.arg(&start_url)
            .stdin(Stdio::null())
            .stdout(Stdio::null());
        // Set ROVENTIS_BROWSER_DEBUG_LOG=/path to capture Chrome's stderr
        // when diagnosing launch failures.
        match std::env::var_os("ROVENTIS_BROWSER_DEBUG_LOG")
            .and_then(|p| std::fs::File::create(p).ok())
        {
            Some(file) => {
                cmd.stderr(Stdio::from(file));
            }
            None => {
                cmd.stderr(Stdio::null());
            }
        }

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("failed to launch {}: {e}", exe.display()))?;

        // Wait for the DevTools HTTP endpoint, watching for early exit
        // (e.g. profile locked by another instance on the same port).
        let deadline = Instant::now() + LAUNCH_TIMEOUT;
        loop {
            if let Ok(Some(status)) = child.try_wait() {
                return Err(format!(
                    "browser exited during startup ({status}); profile may be in use: {}",
                    profile.display()
                ));
            }
            if http_request(port, "GET", "/json/version").await.is_ok() {
                break;
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "browser did not open DevTools port {port} within {LAUNCH_TIMEOUT:?}"
                ));
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }

        let mut browser = Browser {
            port,
            child: Some(child),
            sink: None,
            stream: None,
            next_id: 1,
            target_id: None,
            audit: Vec::new(),
            on_audit: None,
        };
        browser.connect_first_page().await?;
        browser.log(format!(
            "launch {} port={port} headless={} profile={}",
            exe.display(),
            opts.headless,
            profile.display()
        ));
        Ok(browser)
    }

    /// Attach to an already-running Chrome/Edge started with
    /// `--remote-debugging-port=<port>`. [`Browser::stop`] only disconnects;
    /// it never closes a browser we did not launch.
    pub async fn attach(port: u16) -> Result<Browser, String> {
        http_request(port, "GET", "/json/version").await.map_err(|e| {
            format!("no DevTools endpoint on 127.0.0.1:{port} (start Chrome with --remote-debugging-port={port}): {e}")
        })?;
        let mut browser = Browser {
            port,
            child: None,
            sink: None,
            stream: None,
            next_id: 1,
            target_id: None,
            audit: Vec::new(),
            on_audit: None,
        };
        browser.connect_first_page().await?;
        browser.log(format!("attach port={port}"));
        Ok(browser)
    }

    /// Stop: close the browser if we launched it, otherwise just disconnect.
    /// Idempotent; the audit log is retained.
    pub async fn stop(&mut self) {
        if self.child.is_some() && self.sink.is_some() {
            // Best-effort graceful close; kill below is the guarantee.
            let _ = tokio::time::timeout(
                Duration::from_secs(2),
                self.call("Browser.close", json!({})),
            )
            .await;
        }
        self.sink = None;
        self.stream = None;
        self.target_id = None;
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.log("stop".to_string());
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// True if we launched (and therefore own) the browser process.
    pub fn is_launched(&self) -> bool {
        self.child.is_some()
    }

    pub fn is_connected(&self) -> bool {
        self.sink.is_some()
    }

    // -- audit ------------------------------------------------------------

    /// Every action taken, in order. Typed text / scripts / URL queries are
    /// never included.
    pub fn action_log(&self) -> &[String] {
        &self.audit
    }

    /// Also forward each audit line to a callback (e.g. the app audit log).
    pub fn set_audit_callback(&mut self, cb: impl FnMut(&str) + Send + 'static) {
        self.on_audit = Some(Box::new(cb));
    }

    fn log(&mut self, line: String) {
        if let Some(cb) = self.on_audit.as_mut() {
            cb(&line);
        }
        self.audit.push(line);
    }

    // -- navigation -------------------------------------------------------

    /// Navigate the current tab and wait (best effort) for load.
    /// Bare domains get `https://`; non-web schemes are refused.
    pub async fn navigate(&mut self, url: &str) -> Result<String, String> {
        let url = normalize_url(url)?;
        let result = self.call("Page.navigate", json!({ "url": url })).await?;
        if let Some(err) = result.get("errorText").and_then(Value::as_str) {
            if !err.is_empty() {
                return Err(format!("navigation failed: {err}"));
            }
        }
        self.wait_for_load(NAV_LOAD_TIMEOUT).await;
        let line = format!("navigate {}", redact_url(&url));
        self.log(line.clone());
        Ok(line)
    }

    pub async fn back(&mut self) -> Result<String, String> {
        self.history_step(-1, "back").await
    }

    pub async fn forward(&mut self) -> Result<String, String> {
        self.history_step(1, "forward").await
    }

    async fn history_step(&mut self, delta: i64, name: &str) -> Result<String, String> {
        let hist = self.call("Page.getNavigationHistory", json!({})).await?;
        let current = hist
            .get("currentIndex")
            .and_then(Value::as_i64)
            .ok_or("navigation history unavailable")?;
        let entries = hist
            .get("entries")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let target = current + delta;
        let entry = entries
            .get(target as usize)
            .filter(|_| target >= 0)
            .ok_or_else(|| format!("no {name} history"))?;
        let entry_id = entry
            .get("id")
            .and_then(Value::as_i64)
            .ok_or("history entry has no id")?;
        self.call(
            "Page.navigateToHistoryEntry",
            json!({ "entryId": entry_id }),
        )
        .await?;
        self.wait_for_load(NAV_LOAD_TIMEOUT).await;
        let line = format!("{name} -> {}", redact_url(&self.current_url().await?));
        self.log(line.clone());
        Ok(line)
    }

    pub async fn reload(&mut self) -> Result<String, String> {
        self.call("Page.reload", json!({ "ignoreCache": false }))
            .await?;
        self.wait_for_load(NAV_LOAD_TIMEOUT).await;
        let line = "reload".to_string();
        self.log(line.clone());
        Ok(line)
    }

    /// Poll `document.readyState` until `complete`/`interactive` or timeout.
    /// Returns whether the page finished loading; never errors.
    pub async fn wait_for_load(&mut self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        loop {
            match self.evaluate_value("document.readyState").await {
                Ok(v) => {
                    let state = v.as_str().unwrap_or("");
                    if state == "complete" || state == "interactive" {
                        return true;
                    }
                }
                Err(_) => return false,
            }
            if Instant::now() >= deadline {
                return false;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    pub async fn current_url(&mut self) -> Result<String, String> {
        let v = self.evaluate_value("location.href").await?;
        Ok(v.as_str().unwrap_or_default().to_string())
    }

    pub async fn title(&mut self) -> Result<String, String> {
        let v = self.evaluate_value("document.title").await?;
        Ok(v.as_str().unwrap_or_default().to_string())
    }

    // -- tabs -------------------------------------------------------------

    pub async fn tabs(&mut self) -> Result<Vec<TabInfo>, String> {
        list_tabs(self.port).await
    }

    /// Open a new tab (default `about:blank`) and switch to it.
    pub async fn new_tab(&mut self, url: Option<&str>) -> Result<TabInfo, String> {
        let url = match url {
            Some(u) => normalize_url(u)?,
            None => "about:blank".to_string(),
        };
        let path = format!("/json/new?{}", url_encode(&url));
        // Newer Chrome requires PUT; older accepts GET.
        let (status, body) = http_request(self.port, "PUT", &path).await?;
        let body = if status == 200 {
            body
        } else {
            let (status, body) = http_request(self.port, "GET", &path).await?;
            if status != 200 {
                return Err(format!("new tab failed: HTTP {status} {body}"));
            }
            body
        };
        let tab = parse_tab(&serde_json::from_str::<Value>(&body).map_err(|e| e.to_string())?)
            .ok_or("new tab response missing id")?;
        self.log(format!("new_tab {}", redact_url(&url)));
        self.switch_tab(&tab.id).await?;
        if url != "about:blank" {
            self.wait_for_load(NAV_LOAD_TIMEOUT).await;
        }
        Ok(tab)
    }

    /// Close a tab by id. If it was current, switches to another tab if any.
    pub async fn close_tab(&mut self, id: &str) -> Result<String, String> {
        let path = format!("/json/close/{}", url_encode(id));
        let (status, body) = http_request(self.port, "GET", &path).await?;
        if status != 200 {
            return Err(format!("close tab failed: HTTP {status} {body}"));
        }
        let line = format!("close_tab {id}");
        self.log(line.clone());
        if self.target_id.as_deref() == Some(id) {
            self.sink = None;
            self.stream = None;
            self.target_id = None;
            // Reconnect to a remaining page so later calls keep working.
            let _ = self.connect_first_page().await;
        }
        Ok(line)
    }

    /// Make the tab with `id` the current target.
    pub async fn switch_tab(&mut self, id: &str) -> Result<String, String> {
        let tabs = list_tabs(self.port).await?;
        let tab = tabs
            .iter()
            .find(|t| t.id == id)
            .ok_or_else(|| format!("no tab with id {id}"))?
            .clone();
        self.connect_tab(&tab).await?;
        let line = format!("switch_tab {} {}", tab.id, redact_url(&tab.url));
        self.log(line.clone());
        Ok(line)
    }

    // -- snapshot / reading ----------------------------------------------

    /// DOM/accessibility-ish summary: title, URL, visible text, and every
    /// visible clickable/fillable element with label + CSS selector + center.
    pub async fn snapshot(&mut self) -> Result<Snapshot, String> {
        let v = self.evaluate_value(SNAPSHOT_JS).await?;
        let text = v
            .as_str()
            .ok_or("snapshot script returned no data")?
            .to_string();
        let parsed: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        let mut elements: Vec<Element> = parsed
            .get("elements")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(parse_element).collect())
            .unwrap_or_default();
        elements.truncate(MAX_SNAPSHOT_ELEMENTS);
        let snap = Snapshot {
            title: str_field(&parsed, "title"),
            url: str_field(&parsed, "url"),
            text: truncate_str(&str_field(&parsed, "text"), MAX_SNAPSHOT_TEXT),
            elements,
            captcha: parsed
                .get("captcha")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        };
        self.log(format!(
            "snapshot {} elements={} captcha={}",
            redact_url(&snap.url),
            snap.elements.len(),
            snap.captcha
        ));
        Ok(snap)
    }

    /// Raw page HTML (truncated to `max_chars`), e.g. for captcha checks.
    pub async fn page_html(&mut self, max_chars: usize) -> Result<String, String> {
        let v = self
            .evaluate_value("document.documentElement ? document.documentElement.outerHTML : ''")
            .await?;
        Ok(truncate_str(v.as_str().unwrap_or_default(), max_chars))
    }

    /// PNG screenshot of the current viewport.
    pub async fn screenshot_png(&mut self) -> Result<Vec<u8>, String> {
        let result = self
            .call(
                "Page.captureScreenshot",
                json!({ "format": "png", "captureBeyondViewport": false }),
            )
            .await?;
        let data = result
            .get("data")
            .and_then(Value::as_str)
            .ok_or("screenshot returned no data")?;
        let png = base64_decode(data)?;
        self.log(format!("screenshot_png {} bytes", png.len()));
        Ok(png)
    }

    /// Escape hatch: evaluate JS, return by value (promises awaited).
    /// The script itself is never written to the audit log. Caller gates.
    pub async fn evaluate(&mut self, js: &str) -> Result<Value, String> {
        let v = self.evaluate_value(js).await?;
        self.log(format!("evaluate ({} chars)", js.len()));
        Ok(v)
    }

    // -- clicking ---------------------------------------------------------

    /// Click the visible clickable element whose label best matches `text`
    /// (exact, then prefix, then contains; case/whitespace-insensitive).
    /// Uses real mouse events at the element center.
    pub async fn click_text(&mut self, text: &str) -> Result<String, String> {
        let js = CLICK_TEXT_JS.replace("__ARG__", &js_string(text));
        let v = self.evaluate_value(&js).await?;
        let obj: Value = parse_js_json(&v)?;
        if obj.get("found").and_then(Value::as_bool) != Some(true) {
            let candidates = obj
                .get("candidates")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default();
            return Err(format!(
                "no clickable element matching {text:?}; visible candidates: {candidates}"
            ));
        }
        let (x, y) = (num_field(&obj, "x"), num_field(&obj, "y"));
        let label = str_field(&obj, "text");
        tokio::time::sleep(Duration::from_millis(60)).await;
        self.click_xy(x, y).await?;
        let url = self.current_url().await.unwrap_or_default();
        let mut line = format!(
            "click_text {:?} at ({x:.0},{y:.0})",
            truncate_str(&label, 80)
        );
        if let Some(reason) = sensitive_reason(&label, &url) {
            line.push_str(&format!(" [sensitive: {reason}]"));
        }
        self.log(line.clone());
        Ok(line)
    }

    /// Click the element matching a CSS selector (real mouse events).
    pub async fn click_selector(&mut self, selector: &str) -> Result<String, String> {
        let (x, y, label) = self.element_center(selector).await?;
        self.click_xy(x, y).await?;
        let url = self.current_url().await.unwrap_or_default();
        let mut line = format!(
            "click_selector {selector:?} {:?} at ({x:.0},{y:.0})",
            truncate_str(&label, 80)
        );
        if let Some(reason) = sensitive_reason(&label, &url) {
            line.push_str(&format!(" [sensitive: {reason}]"));
        }
        self.log(line.clone());
        Ok(line)
    }

    /// Real mouse click at viewport coordinates via Input.dispatchMouseEvent.
    pub async fn click_xy(&mut self, x: f64, y: f64) -> Result<String, String> {
        for (kind, buttons) in [("mouseMoved", 0), ("mousePressed", 1), ("mouseReleased", 0)] {
            self.call(
                "Input.dispatchMouseEvent",
                json!({
                    "type": kind, "x": x, "y": y,
                    "button": "left", "buttons": buttons, "clickCount": 1,
                }),
            )
            .await?;
        }
        // Let click-triggered navigation/rendering start.
        tokio::time::sleep(Duration::from_millis(150)).await;
        let line = format!("click_xy ({x:.0},{y:.0})");
        self.log(line.clone());
        Ok(line)
    }

    // -- typing / forms ---------------------------------------------------

    /// Focus the field matching `selector`, select existing content, and
    /// insert `text` with real input events.
    ///
    /// REFUSES password, card-number, CVV, expiry, OTP, and PIN fields —
    /// the user types those themselves. The text is never audit-logged.
    pub async fn type_text(&mut self, selector: &str, text: &str) -> Result<String, String> {
        let js = INSPECT_FIELD_JS.replace("__ARG__", &js_string(selector));
        let v = self.evaluate_value(&js).await?;
        let info: Value = parse_js_json(&v)?;
        if info.get("found").and_then(Value::as_bool) != Some(true) {
            let err = str_field(&info, "error");
            return Err(if err.is_empty() {
                format!("no element matching selector {selector:?}")
            } else {
                format!("selector {selector:?}: {err}")
            });
        }
        let tag = str_field(&info, "tag");
        let input_type = str_field(&info, "type");
        if tag == "select" {
            return Err(format!("{selector:?} is a <select>; use select_dropdown"));
        }
        if input_type == "checkbox" || input_type == "radio" {
            return Err(format!(
                "{selector:?} is a {input_type}; use set_checkbox or click_selector"
            ));
        }
        if info.get("disabled").and_then(Value::as_bool) == Some(true) {
            return Err(format!("field {selector:?} is disabled"));
        }
        if info.get("readOnly").and_then(Value::as_bool) == Some(true) {
            return Err(format!("field {selector:?} is read-only"));
        }
        let hint = format!(
            "{} {} {} {} {}",
            str_field(&info, "name"),
            str_field(&info, "id"),
            str_field(&info, "placeholder"),
            str_field(&info, "ariaLabel"),
            str_field(&info, "label"),
        );
        if is_sensitive_field(&input_type, &str_field(&info, "autocomplete"), &hint) {
            let line =
                format!("REFUSED type_text into sensitive field {selector:?} (type={input_type})");
            self.log(line);
            return Err(
                "refused: password/card/OTP/PIN fields must be typed by the user \
                 in the browser window"
                    .to_string(),
            );
        }

        let focus_js = FOCUS_FIELD_JS.replace("__ARG__", &js_string(selector));
        self.evaluate_value(&focus_js).await?;
        self.call("Input.insertText", json!({ "text": text }))
            .await?;
        // insertText fires input natively; ensure change listeners also run.
        let change_js = CHANGE_EVENT_JS.replace("__ARG__", &js_string(selector));
        let _ = self.evaluate_value(&change_js).await;
        let line = format!("type_text {selector:?} ({} chars)", text.chars().count());
        self.log(line.clone());
        Ok(line)
    }

    /// Press a key: Enter, Tab, Escape, Backspace, Delete, ArrowDown/Up/
    /// Left/Right, Home, End, PageDown, PageUp, Space, or a single character.
    pub async fn press_key(&mut self, key: &str) -> Result<String, String> {
        let (key_name, code, vk) = key_mapping(key);
        for kind in ["keyDown", "keyUp"] {
            let mut params = json!({
                "type": kind, "key": key_name, "code": code,
                "windowsVirtualKeyCode": vk, "nativeVirtualKeyCode": vk,
            });
            if kind == "keyDown" && key_name.chars().count() == 1 {
                params["text"] = json!(key_name);
            }
            self.call("Input.dispatchKeyEvent", params).await?;
        }
        let line = format!("press_key {key}");
        self.log(line.clone());
        Ok(line)
    }

    /// Scroll the page by `dy` CSS pixels (positive = down).
    pub async fn scroll(&mut self, dy: f64) -> Result<String, String> {
        let js = format!("window.scrollBy(0, {dy}); window.scrollY");
        let v = self.evaluate_value(&js).await?;
        let line = format!("scroll dy={dy:.0} scrollY={:.0}", v.as_f64().unwrap_or(0.0));
        self.log(line.clone());
        Ok(line)
    }

    /// Choose a `<select>` option by value, else exact visible text, else
    /// contained visible text (case-insensitive). Fires input + change.
    pub async fn select_dropdown(&mut self, selector: &str, value: &str) -> Result<String, String> {
        let js = SELECT_JS
            .replace("__SEL__", &js_string(selector))
            .replace("__VAL__", &js_string(value));
        let v = self.evaluate_value(&js).await?;
        let obj: Value = parse_js_json(&v)?;
        if obj.get("ok").and_then(Value::as_bool) != Some(true) {
            let options = obj
                .get("options")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default();
            let err = str_field(&obj, "error");
            return Err(if err.is_empty() {
                format!("no option matching {value:?} in {selector:?}; options: {options}")
            } else {
                format!("select {selector:?}: {err}")
            });
        }
        let line = format!(
            "select_dropdown {selector:?} = {:?}",
            str_field(&obj, "chosen")
        );
        self.log(line.clone());
        Ok(line)
    }

    /// Set a checkbox (real click if state differs) and verify the result.
    pub async fn set_checkbox(&mut self, selector: &str, checked: bool) -> Result<String, String> {
        let js = INSPECT_FIELD_JS.replace("__ARG__", &js_string(selector));
        let v = self.evaluate_value(&js).await?;
        let info: Value = parse_js_json(&v)?;
        if info.get("found").and_then(Value::as_bool) != Some(true) {
            return Err(format!("no element matching selector {selector:?}"));
        }
        let input_type = str_field(&info, "type");
        if input_type != "checkbox" && input_type != "radio" {
            return Err(format!(
                "{selector:?} is not a checkbox/radio (type={input_type})"
            ));
        }
        if input_type == "radio" && !checked {
            return Err("a radio button cannot be unchecked directly".to_string());
        }
        let current = info
            .get("checked")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if current != checked {
            self.click_selector(selector).await?;
            tokio::time::sleep(Duration::from_millis(100)).await;
            let v = self.evaluate_value(&js).await?;
            let after: Value = parse_js_json(&v)?;
            let now = after
                .get("checked")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if now != checked {
                return Err(format!(
                    "checkbox {selector:?} did not change (still checked={now}); \
                     it may be covered by another element"
                ));
            }
        }
        let line = format!("set_checkbox {selector:?} = {checked}");
        self.log(line.clone());
        Ok(line)
    }

    /// Wait until an element matching `selector` exists and is visible.
    pub async fn wait_for(&mut self, selector: &str, timeout: Duration) -> Result<String, String> {
        let js = WAIT_FOR_JS.replace("__ARG__", &js_string(selector));
        let deadline = Instant::now() + timeout;
        loop {
            if let Ok(v) = self.evaluate_value(&js).await {
                if v.as_bool() == Some(true) {
                    let line = format!("wait_for {selector:?} ok");
                    self.log(line.clone());
                    return Ok(line);
                }
            }
            if Instant::now() >= deadline {
                return Err(format!(
                    "timed out after {timeout:?} waiting for {selector:?}"
                ));
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    // -- CDP plumbing -----------------------------------------------------

    async fn connect_first_page(&mut self) -> Result<(), String> {
        let tabs = list_tabs(self.port).await?;
        let tab = tabs
            .first()
            .ok_or("browser has no page tab to control")?
            .clone();
        self.connect_tab(&tab).await
    }

    async fn connect_tab(&mut self, tab: &TabInfo) -> Result<(), String> {
        let ws_url = tab
            .web_socket_debugger_url
            .clone()
            .ok_or_else(|| format!("tab {} has no debugger WebSocket URL", tab.id))?;
        // Own TcpStream + client_async keeps tokio-tungstenite handshake-only
        // (no `connect`/TLS features): CDP is plain ws:// on localhost.
        let (host, port, _path) = parse_ws_url(&ws_url)?;
        let tcp = tokio::time::timeout(
            Duration::from_secs(5),
            tokio::net::TcpStream::connect((host.as_str(), port)),
        )
        .await
        .map_err(|_| "CDP WebSocket connect timed out".to_string())?
        .map_err(|e| format!("CDP WebSocket connect failed: {e}"))?;
        let (ws, _resp) = tokio_tungstenite::client_async(ws_url.as_str(), tcp)
            .await
            .map_err(|e| format!("CDP WebSocket handshake failed: {e}"))?;
        let (sink, stream) = ws.split();
        self.sink = Some(Box::pin(sink));
        self.stream = Some(Box::pin(stream));
        self.target_id = Some(tab.id.clone());
        // Page.enable is what delivers javascriptDialogOpening events.
        let _ = self.call("Page.enable", json!({})).await;
        let _ = self.call("Runtime.enable", json!({})).await;
        Ok(())
    }

    /// One id-matched CDP request/response round trip. Events are skipped,
    /// except JS dialogs, which are auto-dismissed (accept=false).
    async fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next_id;
        self.next_id += 1;
        let payload = build_cdp_request(id, method, &params);
        let sink = self
            .sink
            .as_mut()
            .ok_or("browser not connected; launch() or attach() first")?;
        sink.send(Message::Text(payload.into()))
            .await
            .map_err(|e| format!("CDP send failed ({method}): {e}"))?;

        let deadline = Instant::now() + CDP_CALL_TIMEOUT;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(format!(
                    "CDP call {method} timed out after {CDP_CALL_TIMEOUT:?}"
                ));
            }
            let stream = self
                .stream
                .as_mut()
                .ok_or("browser not connected; launch() or attach() first")?;
            let msg = tokio::time::timeout(remaining, stream.next())
                .await
                .map_err(|_| format!("CDP call {method} timed out after {CDP_CALL_TIMEOUT:?}"))?
                .ok_or_else(|| format!("CDP connection closed during {method}"))?
                .map_err(|e| format!("CDP receive failed ({method}): {e}"))?;
            match msg {
                Message::Text(text) => match parse_cdp_message(&text) {
                    CdpMessage::Response { id: rid, result } if rid == id => return Ok(result),
                    CdpMessage::Error { id: rid, message } if rid == id => {
                        return Err(format!("CDP {method} error: {message}"))
                    }
                    CdpMessage::Event { method: ev, params }
                        if ev == "Page.javascriptDialogOpening" =>
                    {
                        let kind = params
                            .get("type")
                            .and_then(Value::as_str)
                            .unwrap_or("dialog")
                            .to_string();
                        let dismiss_id = self.next_id;
                        self.next_id += 1;
                        let dismiss = build_cdp_request(
                            dismiss_id,
                            "Page.handleJavaScriptDialog",
                            &json!({ "accept": false }),
                        );
                        if let Some(sink) = self.sink.as_mut() {
                            let _ = sink.send(Message::Text(dismiss.into())).await;
                        }
                        self.log(format!("auto-dismissed JS {kind} dialog"));
                    }
                    _ => {} // response to an earlier fire-and-forget call
                },
                Message::Close(_) => {
                    self.sink = None;
                    self.stream = None;
                    return Err(format!("CDP connection closed during {method}"));
                }
                _ => {} // ping/pong/binary: tungstenite queues pongs itself
            }
        }
    }

    async fn evaluate_value(&mut self, js: &str) -> Result<Value, String> {
        let result = self
            .call(
                "Runtime.evaluate",
                json!({
                    "expression": js,
                    "returnByValue": true,
                    "awaitPromise": true,
                }),
            )
            .await?;
        if let Some(exc) = result.get("exceptionDetails") {
            let desc = exc
                .pointer("/exception/description")
                .and_then(Value::as_str)
                .or_else(|| exc.get("text").and_then(Value::as_str))
                .unwrap_or("unknown JS exception");
            return Err(format!("page JS error: {}", truncate_str(desc, 300)));
        }
        Ok(result
            .pointer("/result/value")
            .cloned()
            .unwrap_or(Value::Null))
    }

    async fn element_center(&mut self, selector: &str) -> Result<(f64, f64, String), String> {
        let js = CENTER_JS.replace("__ARG__", &js_string(selector));
        let v = self.evaluate_value(&js).await?;
        let obj: Value = parse_js_json(&v)?;
        if obj.get("found").and_then(Value::as_bool) != Some(true) {
            let err = str_field(&obj, "error");
            return Err(if err.is_empty() {
                format!("no element matching selector {selector:?}")
            } else {
                format!("selector {selector:?}: {err}")
            });
        }
        tokio::time::sleep(Duration::from_millis(60)).await;
        Ok((
            num_field(&obj, "x"),
            num_field(&obj, "y"),
            str_field(&obj, "text"),
        ))
    }
}

// ---------------------------------------------------------------------------
// Safety helpers (pure, unit-tested)
// ---------------------------------------------------------------------------

/// True if an action label / URL looks like submit/send/buy/delete/login/
/// payment/etc. and should be approval-gated by the caller before clicking.
pub fn is_sensitive_action(text: &str, url: &str) -> bool {
    sensitive_reason(text, url).is_some()
}

/// Why an action is sensitive, if it is: e.g. `Some("buy/purchase")`.
pub fn sensitive_reason(text: &str, url: &str) -> Option<&'static str> {
    let t = normalize_label(text);
    let tokens: Vec<&str> = t.split(' ').filter(|s| !s.is_empty()).collect();
    let has_token = |words: &[&str]| tokens.iter().any(|tok| words.contains(tok));
    let has_phrase = |phrases: &[&str]| {
        let padded = format!(" {t} ");
        phrases.iter().any(|p| padded.contains(&format!(" {p} ")))
    };

    if has_phrase(&[
        "place order",
        "confirm order",
        "buy now",
        "add to cart and checkout",
    ]) || has_token(&["buy", "purchase", "checkout"])
    {
        return Some("buy/purchase");
    }
    if has_phrase(&["pay now", "make payment", "confirm payment"])
        || has_token(&["pay", "payment", "transfer", "withdraw", "donate"])
    {
        return Some("payment/transfer");
    }
    if has_phrase(&["delete account", "remove account", "close account"])
        || has_token(&["delete", "destroy", "erase"])
    {
        return Some("delete");
    }
    if has_phrase(&["log in", "sign in", "sign up", "create account"])
        || has_token(&["login", "signin", "signup", "register"])
    {
        return Some("login/signup");
    }
    if has_phrase(&[
        "send message",
        "send email",
        "submit form",
        "confirm booking",
    ]) || has_token(&[
        "submit",
        "send",
        "publish",
        "post",
        "confirm",
        "approve",
        "authorize",
        "authorise",
    ]) {
        return Some("submit/send");
    }

    let u = url.to_ascii_lowercase();
    for (needle, reason) in [
        ("/checkout", "buy/purchase"),
        ("/payment", "payment/transfer"),
        ("/pay/", "payment/transfer"),
        ("/login", "login/signup"),
        ("/signin", "login/signup"),
        ("/sign-in", "login/signup"),
        ("/signup", "login/signup"),
        ("/sign-up", "login/signup"),
        ("/delete", "delete"),
        ("/transfer", "payment/transfer"),
        ("/withdraw", "payment/transfer"),
    ] {
        if u.contains(needle) {
            return Some(reason);
        }
    }
    None
}

/// True if a form field must never be typed into by the agent: password,
/// card number / CVV / expiry, OTP / one-time code, PIN. Checked from the
/// input `type`, `autocomplete` tokens, and a combined hint string
/// (name + id + placeholder + aria-label + label text).
pub fn is_sensitive_field(input_type: &str, autocomplete: &str, hint: &str) -> bool {
    if input_type.eq_ignore_ascii_case("password") {
        return true;
    }
    let ac = autocomplete.to_ascii_lowercase();
    for token in [
        "current-password",
        "new-password",
        "one-time-code",
        "cc-number",
        "cc-csc",
        "cc-exp",
        "cc-exp-month",
        "cc-exp-year",
        "cc-type",
    ] {
        if ac.split_whitespace().any(|t| t == token) {
            return true;
        }
    }
    let h = normalize_label(hint);
    let tokens: Vec<&str> = h.split(' ').filter(|s| !s.is_empty()).collect();
    // Whole-token matches avoid false hits like "shipping" containing "pin"
    // or "passage" containing "pass"... but "password" as a token is exact.
    for tok in &tokens {
        if matches!(
            *tok,
            "password"
                | "passwd"
                | "pwd"
                | "otp"
                | "cvv"
                | "cvc"
                | "pin"
                | "cardnumber"
                | "ccnumber"
                | "passcode"
        ) {
            return true;
        }
    }
    let padded = format!(" {h} ");
    for phrase in [
        "card number",
        "credit card",
        "debit card",
        "one time code",
        "one time password",
        "verification code",
        "security code",
        "expiry date",
        "expiration date",
        "card expiry",
        "enter pin",
        "upi pin",
        "atm pin",
    ] {
        if padded.contains(&format!(" {phrase} ")) {
            return true;
        }
    }
    // Concatenated names like "userPassword" / "cardNumber" / "otpCode":
    // normalize_label splits camelCase, so the token check above catches
    // most; this catches all-lowercase compounds.
    let squashed: String = h.chars().filter(|c| *c != ' ').collect();
    ["password", "cardnumber", "otpcode", "cvv", "one-time-code"]
        .iter()
        .any(|needle| squashed.contains(needle))
}

/// True if snapshot text / page HTML shows a CAPTCHA challenge. The caller
/// must stop and let the user solve it; never attempt to bypass.
pub fn captcha_detected(text: &str) -> bool {
    let t = text.to_ascii_lowercase();
    [
        "g-recaptcha",
        "recaptcha/api",
        "google.com/recaptcha",
        "hcaptcha.com",
        "h-captcha",
        "cf-turnstile",
        "challenges.cloudflare.com",
        "turnstile/v0",
        "funcaptcha",
        "arkoselabs",
        "geetest",
        "verify you are human",
        "verify you're human",
        "i'm not a robot",
        "i am not a robot",
        "are you a robot",
        "complete the captcha",
        "solve the captcha",
        "enter the captcha",
        "captcha verification",
        "press and hold to confirm you are",
    ]
    .iter()
    .any(|needle| t.contains(needle))
}

// ---------------------------------------------------------------------------
// Executable discovery
// ---------------------------------------------------------------------------

/// Find an installed Chrome/Edge/Chromium/Brave executable, if any.
/// Order: `ROVENTIS_BROWSER_PATH`, `CHROME_PATH`, then standard OS paths.
pub fn find_browser_executable() -> Option<PathBuf> {
    for var in ["ROVENTIS_BROWSER_PATH", "CHROME_PATH"] {
        if let Some(p) = std::env::var_os(var) {
            let p = PathBuf::from(p);
            if p.exists() {
                return Some(p);
            }
        }
    }
    candidate_executables().into_iter().find(|p| p.exists())
}

fn candidate_executables() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    #[cfg(windows)]
    {
        let roots: Vec<PathBuf> = [
            "ProgramFiles",
            "ProgramFiles(x86)",
            "LocalAppData",
            "ProgramW6432",
        ]
        .iter()
        .filter_map(|v| std::env::var_os(v).map(PathBuf::from))
        .collect();
        let rels = [
            r"Google\Chrome\Application\chrome.exe",
            r"Microsoft\Edge\Application\msedge.exe",
            r"BraveSoftware\Brave-Browser\Application\brave.exe",
            r"Chromium\Application\chrome.exe",
        ];
        for rel in rels {
            for root in &roots {
                out.push(root.join(rel));
            }
        }
        // Hardcoded fallbacks if env vars are missing.
        for rel in rels {
            out.push(PathBuf::from(r"C:\Program Files").join(rel));
            out.push(PathBuf::from(r"C:\Program Files (x86)").join(rel));
        }
    }
    #[cfg(target_os = "macos")]
    {
        for p in [
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
            "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
            "/Applications/Chromium.app/Contents/MacOS/Chromium",
            "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
        ] {
            out.push(PathBuf::from(p));
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        for name in [
            "google-chrome",
            "google-chrome-stable",
            "chromium",
            "chromium-browser",
            "microsoft-edge",
            "microsoft-edge-stable",
            "brave-browser",
        ] {
            if let Some(p) = which(name) {
                out.push(p);
            }
            out.push(PathBuf::from("/usr/bin").join(name));
            out.push(PathBuf::from("/snap/bin").join(name));
        }
    }
    out
}

#[cfg(all(unix, not(target_os = "macos")))]
fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|p| p.exists())
}

#[cfg(unix)]
fn is_root_unix() -> bool {
    std::fs::read_to_string("/proc/self/status")
        .map(|s| {
            s.lines()
                .find(|l| l.starts_with("Uid:"))
                .and_then(|l| l.split_whitespace().nth(1))
                .map(|uid| uid == "0")
                .unwrap_or(false)
        })
        .unwrap_or(false)
}

fn default_profile_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            return dir.join("browser-profile");
        }
    }
    std::env::temp_dir().join("roventis-browser-profile")
}

fn free_local_port() -> Result<u16, String> {
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0))
        .map_err(|e| format!("cannot pick a free port: {e}"))?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    drop(listener);
    Ok(port)
}

// ---------------------------------------------------------------------------
// DevTools HTTP endpoints (raw HTTP/1.1: no proxy env interference)
// ---------------------------------------------------------------------------

async fn list_tabs(port: u16) -> Result<Vec<TabInfo>, String> {
    let (status, body) = http_request(port, "GET", "/json/list").await?;
    if status != 200 {
        return Err(format!("list tabs failed: HTTP {status} {body}"));
    }
    let arr: Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    Ok(arr
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter(|t| t.get("type").and_then(Value::as_str) == Some("page"))
                .filter_map(parse_tab)
                .collect()
        })
        .unwrap_or_default())
}

fn parse_tab(v: &Value) -> Option<TabInfo> {
    Some(TabInfo {
        id: v.get("id")?.as_str()?.to_string(),
        title: str_field(v, "title"),
        url: str_field(v, "url"),
        web_socket_debugger_url: v
            .get("webSocketDebuggerUrl")
            .and_then(Value::as_str)
            .map(str::to_string),
    })
}

/// Minimal HTTP/1.1 request to 127.0.0.1. Returns (status, body).
async fn http_request(port: u16, method: &str, path: &str) -> Result<(u16, String), String> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut stream = tokio::time::timeout(
        Duration::from_secs(5),
        tokio::net::TcpStream::connect(("127.0.0.1", port)),
    )
    .await
    .map_err(|_| format!("connect to 127.0.0.1:{port} timed out"))?
    .map_err(|e| format!("connect to 127.0.0.1:{port}: {e}"))?;
    let req = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\nContent-Length: 0\r\n\r\n"
    );
    stream
        .write_all(req.as_bytes())
        .await
        .map_err(|e| e.to_string())?;
    // Chrome's DevTools HTTP server keeps connections alive even with
    // `Connection: close`, so read until the response is complete per its
    // headers (Content-Length / chunked terminator), not until EOF.
    let mut raw = Vec::new();
    let mut buf = [0u8; 8192];
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if http_response_complete(&raw) {
            break;
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err("DevTools HTTP read timed out".to_string());
        }
        let n = tokio::time::timeout(remaining, stream.read(&mut buf))
            .await
            .map_err(|_| "DevTools HTTP read timed out".to_string())?
            .map_err(|e| e.to_string())?;
        if n == 0 {
            break; // EOF
        }
        raw.extend_from_slice(&buf[..n]);
    }
    parse_http_response(&raw)
}

/// True once headers + full body (per Content-Length or chunked encoding)
/// have arrived.
fn http_response_complete(raw: &[u8]) -> bool {
    let text = String::from_utf8_lossy(raw);
    let Some((head, body)) = text.split_once("\r\n\r\n") else {
        return false;
    };
    let head_lower = head.to_ascii_lowercase();
    if head_lower.contains("transfer-encoding: chunked") {
        return body.contains("\r\n0\r\n") || body.starts_with("0\r\n");
    }
    for line in head_lower.lines() {
        if let Some(len) = line.strip_prefix("content-length:") {
            if let Ok(len) = len.trim().parse::<usize>() {
                return body.len() >= len;
            }
        }
    }
    false // no length info: wait for EOF/timeout
}

fn parse_http_response(raw: &[u8]) -> Result<(u16, String), String> {
    let text = String::from_utf8_lossy(raw);
    let (head, body) = text
        .split_once("\r\n\r\n")
        .ok_or("malformed HTTP response from DevTools endpoint")?;
    let status: u16 = head
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|s| s.parse().ok())
        .ok_or("malformed HTTP status line from DevTools endpoint")?;
    let chunked = head
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked");
    let body = if chunked {
        decode_chunked(body)
    } else if let Some(len) = head
        .to_ascii_lowercase()
        .lines()
        .find_map(|l| l.strip_prefix("content-length:"))
        .and_then(|l| l.trim().parse::<usize>().ok())
    {
        body.get(..len).unwrap_or(body).to_string()
    } else {
        body.to_string()
    };
    Ok((status, body))
}

fn decode_chunked(body: &str) -> String {
    let mut out = String::new();
    let mut rest = body;
    loop {
        let Some((size_line, after)) = rest.split_once("\r\n") else {
            break;
        };
        let Ok(size) = usize::from_str_radix(size_line.trim(), 16) else {
            break;
        };
        if size == 0 || after.len() < size {
            break;
        }
        out.push_str(&after[..size]);
        rest = after[size..].strip_prefix("\r\n").unwrap_or(&after[size..]);
    }
    out
}

// ---------------------------------------------------------------------------
// CDP message build/parse (pure, unit-tested)
// ---------------------------------------------------------------------------

fn build_cdp_request(id: u64, method: &str, params: &Value) -> String {
    json!({ "id": id, "method": method, "params": params }).to_string()
}

#[derive(Debug, PartialEq)]
enum CdpMessage {
    Response { id: u64, result: Value },
    Error { id: u64, message: String },
    Event { method: String, params: Value },
    Other,
}

fn parse_cdp_message(text: &str) -> CdpMessage {
    let Ok(v) = serde_json::from_str::<Value>(text) else {
        return CdpMessage::Other;
    };
    if let Some(id) = v.get("id").and_then(Value::as_u64) {
        if let Some(err) = v.get("error") {
            let message = err
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("unknown CDP error")
                .to_string();
            return CdpMessage::Error { id, message };
        }
        return CdpMessage::Response {
            id,
            result: v.get("result").cloned().unwrap_or(Value::Null),
        };
    }
    if let Some(method) = v.get("method").and_then(Value::as_str) {
        return CdpMessage::Event {
            method: method.to_string(),
            params: v.get("params").cloned().unwrap_or(Value::Null),
        };
    }
    CdpMessage::Other
}

// ---------------------------------------------------------------------------
// Small pure helpers
// ---------------------------------------------------------------------------

/// JS string literal for `s` (JSON string syntax is valid JS).
fn js_string(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".to_string())
}

/// Validate/normalize a navigation URL. Bare domains get https://;
/// javascript:/chrome:/devtools: and friends are refused.
fn normalize_url(url: &str) -> Result<String, String> {
    let u = url.trim();
    if u.is_empty() {
        return Err("empty URL".to_string());
    }
    let lower = u.to_ascii_lowercase();
    for ok in ["http://", "https://", "about:", "data:", "file://"] {
        if lower.starts_with(ok) {
            return Ok(u.to_string());
        }
    }
    if let Some((scheme, rest)) = u.split_once(':') {
        let scheme_ok = scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
        // "example.com:8080/path" / "localhost:8080" are host:port, not schemes.
        let host_port = scheme.contains('.')
            || rest
                .chars()
                .next()
                .map(|c| c.is_ascii_digit())
                .unwrap_or(false);
        if scheme_ok && !host_port {
            return Err(format!(
                "refused URL scheme {scheme:?}: only http/https/about/data/file are allowed"
            ));
        }
    }
    if u.contains(char::is_whitespace) {
        return Err(format!("not a URL: {u:?}"));
    }
    Ok(format!("https://{u}"))
}

/// Split `ws://host:port/path` (CDP debugger URLs; plain ws only).
fn parse_ws_url(url: &str) -> Result<(String, u16, String), String> {
    let rest = url
        .strip_prefix("ws://")
        .ok_or_else(|| format!("unsupported CDP WebSocket URL (want ws://): {url}"))?;
    let (authority, path) = match rest.split_once('/') {
        Some((a, p)) => (a, format!("/{p}")),
        None => (rest, "/".to_string()),
    };
    let (host, port) = authority
        .rsplit_once(':')
        .ok_or_else(|| format!("CDP WebSocket URL missing port: {url}"))?;
    let port: u16 = port
        .parse()
        .map_err(|_| format!("CDP WebSocket URL bad port: {url}"))?;
    Ok((host.to_string(), port, path))
}

/// Scheme + host + path only, for audit logs (query may carry tokens).
fn redact_url(url: &str) -> String {
    let no_query = url.split(['?', '#']).next().unwrap_or(url);
    truncate_str(no_query, 160)
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Lowercase, split camelCase, replace punctuation with spaces, collapse.
fn normalize_label(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    let mut prev_lower = false;
    for c in s.chars() {
        if c.is_ascii_uppercase() && prev_lower {
            out.push(' ');
        }
        prev_lower = c.is_ascii_lowercase() || c.is_ascii_digit();
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        } else {
            out.push(' ');
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn truncate_str(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_string();
    }
    let mut end = max;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &s[..end])
}

fn str_field(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn num_field(v: &Value, key: &str) -> f64 {
    v.get(key).and_then(Value::as_f64).unwrap_or(0.0)
}

fn parse_js_json(v: &Value) -> Result<Value, String> {
    let s = v.as_str().ok_or("page script returned no data")?;
    serde_json::from_str(s).map_err(|e| format!("bad page script result: {e}"))
}

fn parse_element(v: &Value) -> Option<Element> {
    let opt = |key: &str| {
        v.get(key)
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    };
    Some(Element {
        tag: str_field(v, "tag"),
        text: str_field(v, "text"),
        selector: str_field(v, "selector"),
        role: opt("role"),
        input_type: opt("type"),
        href: opt("href"),
        state: opt("state"),
        x: num_field(v, "x"),
        y: num_field(v, "y"),
        width: num_field(v, "w"),
        height: num_field(v, "h"),
    })
}

fn key_mapping(key: &str) -> (String, String, u32) {
    let (name, code, vk): (&str, &str, u32) = match key {
        "Enter" => ("Enter", "Enter", 13),
        "Tab" => ("Tab", "Tab", 9),
        "Escape" | "Esc" => ("Escape", "Escape", 27),
        "Backspace" => ("Backspace", "Backspace", 8),
        "Delete" => ("Delete", "Delete", 46),
        "ArrowDown" => ("ArrowDown", "ArrowDown", 40),
        "ArrowUp" => ("ArrowUp", "ArrowUp", 38),
        "ArrowLeft" => ("ArrowLeft", "ArrowLeft", 37),
        "ArrowRight" => ("ArrowRight", "ArrowRight", 39),
        "Home" => ("Home", "Home", 36),
        "End" => ("End", "End", 35),
        "PageDown" => ("PageDown", "PageDown", 34),
        "PageUp" => ("PageUp", "PageUp", 33),
        "Space" | " " => (" ", "Space", 32),
        _ => return (key.to_string(), String::new(), 0),
    };
    (name.to_string(), code.to_string(), vk)
}

/// Standard base64 decode (screenshot payloads); no extra crate needed.
fn base64_decode(input: &str) -> Result<Vec<u8>, String> {
    fn val(b: u8) -> Result<u32, String> {
        match b {
            b'A'..=b'Z' => Ok((b - b'A') as u32),
            b'a'..=b'z' => Ok((b - b'a' + 26) as u32),
            b'0'..=b'9' => Ok((b - b'0' + 52) as u32),
            b'+' => Ok(62),
            b'/' => Ok(63),
            _ => Err(format!("invalid base64 byte: {}", b as char)),
        }
    }
    let bytes: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    let mut out = Vec::with_capacity(bytes.len() * 3 / 4);
    for chunk in bytes.chunks(4) {
        if chunk.len() < 2 {
            return Err("truncated base64".to_string());
        }
        let pad = chunk.iter().filter(|&&b| b == b'=').count();
        let mut acc: u32 = 0;
        for (i, &b) in chunk.iter().enumerate() {
            let v = if b == b'=' { 0 } else { val(b)? };
            acc |= v << (18 - 6 * i);
        }
        out.push((acc >> 16) as u8);
        if pad < 2 && chunk.len() > 2 {
            out.push((acc >> 8) as u8);
        }
        if pad < 1 && chunk.len() > 3 {
            out.push(acc as u8);
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Page scripts (Runtime.evaluate; __ARG__/__SEL__/__VAL__ replaced with
// JSON-escaped string literals)
// ---------------------------------------------------------------------------

const SNAPSHOT_JS: &str = r#"(() => {
  const esc = s => (window.CSS && CSS.escape) ? CSS.escape(s) : s;
  function selectorFor(el) {
    if (el.id) return '#' + esc(el.id);
    const parts = [];
    let n = el;
    while (n && n.nodeType === 1 && parts.length < 4) {
      let p = n.tagName.toLowerCase();
      if (typeof n.className === 'string' && n.className.trim()) {
        const cls = n.className.trim().split(/\s+/).filter(Boolean).slice(0, 2);
        if (cls.length) p += '.' + cls.map(esc).join('.');
      }
      const parent = n.parentElement;
      if (parent) {
        const sib = [...parent.children].filter(s => s.tagName === n.tagName);
        if (sib.length > 1) p += ':nth-of-type(' + (sib.indexOf(n) + 1) + ')';
      }
      parts.unshift(p);
      n = parent;
    }
    return parts.join(' > ');
  }
  function label(el) {
    const type = (el.getAttribute('type') || '').toLowerCase();
    let t = el.getAttribute('aria-label') || '';
    if (!t && el.tagName !== 'INPUT' && el.tagName !== 'TEXTAREA' && el.tagName !== 'SELECT') {
      t = el.innerText || '';
    }
    if (!t && (type === 'button' || type === 'submit' || type === 'reset')) t = el.value || '';
    if (!t) t = el.getAttribute('placeholder') || el.getAttribute('title') || el.getAttribute('name') || '';
    return t.replace(/\s+/g, ' ').trim().slice(0, 120);
  }
  const nodes = document.querySelectorAll(
    'a[href], button, input, select, textarea, summary, [role="button"], [role="link"], ' +
    '[role="checkbox"], [role="tab"], [role="menuitem"], [onclick], [contenteditable="true"]');
  const elements = [];
  for (const el of nodes) {
    if (elements.length >= 250) break;
    const type = (el.getAttribute('type') || '').toLowerCase();
    if (type === 'hidden') continue;
    const r = el.getBoundingClientRect();
    if (r.width <= 0 || r.height <= 0) continue;
    const style = getComputedStyle(el);
    if (style.display === 'none' || style.visibility === 'hidden' || style.opacity === '0') continue;
    let state = '';
    if (type === 'checkbox' || type === 'radio') state = el.checked ? 'checked' : 'unchecked';
    if (el.tagName === 'SELECT' && el.selectedOptions.length) {
      state = 'selected: ' + el.selectedOptions[0].text.trim().slice(0, 60);
    }
    elements.push({
      tag: el.tagName.toLowerCase(),
      text: label(el),
      selector: selectorFor(el),
      role: el.getAttribute('role') || '',
      type: type,
      href: el.tagName === 'A' ? el.href : '',
      state: state,
      x: r.left + r.width / 2, y: r.top + r.height / 2,
      w: r.width, h: r.height
    });
  }
  const captcha = !!document.querySelector(
    'iframe[src*="recaptcha"], .g-recaptcha, iframe[src*="hcaptcha"], .h-captcha, ' +
    '[class*="cf-turnstile"], iframe[src*="challenges.cloudflare.com"], ' +
    'iframe[src*="funcaptcha"], iframe[src*="arkoselabs"]');
  return JSON.stringify({
    title: document.title,
    url: location.href,
    text: (document.body ? document.body.innerText : '').replace(/\n{3,}/g, '\n\n').slice(0, 6000),
    elements: elements,
    captcha: captcha
  });
})()"#;

const CENTER_JS: &str = r#"(() => {
  let el;
  try { el = document.querySelector(__ARG__); }
  catch (e) { return JSON.stringify({found: false, error: String(e)}); }
  if (!el) return JSON.stringify({found: false});
  el.scrollIntoView({block: 'center', inline: 'center', behavior: 'instant'});
  const r = el.getBoundingClientRect();
  const text = (el.getAttribute('aria-label') || el.innerText || el.value || '')
    .replace(/\s+/g, ' ').trim().slice(0, 80);
  return JSON.stringify({found: true, x: r.left + r.width / 2, y: r.top + r.height / 2, text: text});
})()"#;

const CLICK_TEXT_JS: &str = r#"(() => {
  const wanted = __ARG__.replace(/\s+/g, ' ').trim().toLowerCase();
  const nodes = document.querySelectorAll(
    'a[href], button, input[type="button"], input[type="submit"], summary, ' +
    '[role="button"], [role="link"], [role="tab"], [role="menuitem"], [onclick]');
  const visible = [];
  for (const el of nodes) {
    const r = el.getBoundingClientRect();
    if (r.width <= 0 || r.height <= 0) continue;
    const style = getComputedStyle(el);
    if (style.display === 'none' || style.visibility === 'hidden') continue;
    const text = (el.getAttribute('aria-label') || el.innerText || el.value || el.getAttribute('title') || '')
      .replace(/\s+/g, ' ').trim();
    if (text) visible.push({el: el, text: text, norm: text.toLowerCase()});
  }
  let match = visible.find(v => v.norm === wanted)
    || visible.find(v => v.norm.startsWith(wanted))
    || visible.filter(v => v.norm.includes(wanted))
              .sort((a, b) => a.norm.length - b.norm.length)[0];
  if (!match) {
    return JSON.stringify({found: false,
      candidates: visible.slice(0, 12).map(v => v.text.slice(0, 60))});
  }
  match.el.scrollIntoView({block: 'center', inline: 'center', behavior: 'instant'});
  const r = match.el.getBoundingClientRect();
  return JSON.stringify({found: true, x: r.left + r.width / 2, y: r.top + r.height / 2,
    text: match.text.slice(0, 80)});
})()"#;

const INSPECT_FIELD_JS: &str = r#"(() => {
  let el;
  try { el = document.querySelector(__ARG__); }
  catch (e) { return JSON.stringify({found: false, error: String(e)}); }
  if (!el) return JSON.stringify({found: false});
  let label = '';
  if (el.id) {
    const l = document.querySelector('label[for="' + el.id.replace(/"/g, '') + '"]');
    if (l) label = l.innerText || '';
  }
  if (!label && el.closest('label')) label = el.closest('label').innerText || '';
  return JSON.stringify({
    found: true,
    tag: el.tagName.toLowerCase(),
    type: (el.getAttribute('type') || '').toLowerCase(),
    autocomplete: el.getAttribute('autocomplete') || '',
    name: el.getAttribute('name') || '',
    id: el.id || '',
    placeholder: el.getAttribute('placeholder') || '',
    ariaLabel: el.getAttribute('aria-label') || '',
    label: label.replace(/\s+/g, ' ').trim().slice(0, 120),
    disabled: !!el.disabled,
    readOnly: !!el.readOnly,
    checked: !!el.checked,
    contentEditable: !!el.isContentEditable
  });
})()"#;

const FOCUS_FIELD_JS: &str = r#"(() => {
  const el = document.querySelector(__ARG__);
  if (!el) return false;
  el.scrollIntoView({block: 'center', behavior: 'instant'});
  el.focus();
  if (typeof el.select === 'function' && !el.isContentEditable) {
    try { el.select(); } catch (e) {}
  } else if (el.isContentEditable) {
    const range = document.createRange();
    range.selectNodeContents(el);
    const sel = getSelection();
    sel.removeAllRanges();
    sel.addRange(range);
  }
  return true;
})()"#;

const CHANGE_EVENT_JS: &str = r#"(() => {
  const el = document.querySelector(__ARG__);
  if (el) el.dispatchEvent(new Event('change', {bubbles: true}));
  return true;
})()"#;

const SELECT_JS: &str = r#"(() => {
  let el;
  try { el = document.querySelector(__SEL__); }
  catch (e) { return JSON.stringify({ok: false, error: String(e)}); }
  if (!el) return JSON.stringify({ok: false, error: 'no such element'});
  if (el.tagName !== 'SELECT') {
    return JSON.stringify({ok: false, error: 'not a <select> (is <' + el.tagName.toLowerCase() + '>); use type_text'});
  }
  const wanted = __VAL__;
  const norm = s => s.replace(/\s+/g, ' ').trim().toLowerCase();
  const opts = [...el.options];
  const match = opts.find(o => o.value === wanted)
    || opts.find(o => norm(o.text) === norm(wanted))
    || opts.find(o => norm(o.text).includes(norm(wanted)));
  if (!match) {
    return JSON.stringify({ok: false, options: opts.slice(0, 30).map(o => o.text.trim())});
  }
  el.value = match.value;
  el.dispatchEvent(new Event('input', {bubbles: true}));
  el.dispatchEvent(new Event('change', {bubbles: true}));
  return JSON.stringify({ok: true, chosen: match.text.trim()});
})()"#;

const WAIT_FOR_JS: &str = r#"(() => {
  let el;
  try { el = document.querySelector(__ARG__); } catch (e) { return false; }
  if (!el) return false;
  const r = el.getBoundingClientRect();
  if (r.width <= 0 || r.height <= 0) return false;
  const style = getComputedStyle(el);
  return style.display !== 'none' && style.visibility !== 'hidden';
})()"#;

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sensitive_actions_flagged() {
        for (text, url) in [
            ("Submit", "https://example.com/form"),
            ("Send message", "https://example.com/"),
            ("Buy Now", "https://shop.example.com/item"),
            ("Place order", "https://shop.example.com/cart"),
            ("Delete account", "https://example.com/settings"),
            ("Log in", "https://example.com/"),
            ("Sign in with Google", "https://example.com/"),
            ("Pay now", "https://example.com/bill"),
            ("Continue", "https://example.com/checkout/step2"),
            ("Continue", "https://example.com/login"),
            ("Confirm", "https://example.com/"),
        ] {
            assert!(
                is_sensitive_action(text, url),
                "{text:?} {url} must be sensitive"
            );
        }
    }

    #[test]
    fn benign_actions_not_flagged() {
        for (text, url) in [
            ("Next", "https://example.com/page2"),
            ("Search", "https://example.com/"),
            ("Sender details", "https://example.com/mail"), // "sender" != "send"
            ("Buyer guide", "https://example.com/guide"),   // "buyer" != "buy"
            ("Read more", "https://example.com/article"),
            ("Home", "https://example.com/"),
            ("Posts", "https://example.com/blog"), // "posts" != "post"
        ] {
            assert!(
                !is_sensitive_action(text, url),
                "{text:?} {url} must be benign"
            );
        }
        assert_eq!(sensitive_reason("Buy now", ""), Some("buy/purchase"));
        assert_eq!(sensitive_reason("Delete", ""), Some("delete"));
    }

    #[test]
    fn sensitive_fields_refused() {
        assert!(is_sensitive_field("password", "", ""));
        assert!(is_sensitive_field("text", "current-password", ""));
        assert!(is_sensitive_field("text", "one-time-code", ""));
        assert!(is_sensitive_field("tel", "cc-number", ""));
        assert!(is_sensitive_field("text", "", "cardNumber"));
        assert!(is_sensitive_field("text", "", "user_password"));
        assert!(is_sensitive_field("text", "", "Enter OTP"));
        assert!(is_sensitive_field("number", "", "CVV"));
        assert!(is_sensitive_field("text", "", "UPI PIN"));
        assert!(is_sensitive_field("text", "", "verification code"));
        assert!(is_sensitive_field("text", "", "card expiry"));
    }

    #[test]
    fn normal_fields_allowed() {
        assert!(!is_sensitive_field("text", "name", "full name"));
        assert!(!is_sensitive_field("email", "email", "email address"));
        assert!(!is_sensitive_field("search", "", "search products"));
        assert!(!is_sensitive_field("text", "", "shipping address")); // "pin" inside shipping
        assert!(!is_sensitive_field("text", "", "company"));
        assert!(!is_sensitive_field("tel", "tel", "phone number"));
    }

    #[test]
    fn captcha_markers_detected() {
        assert!(captcha_detected(r#"<div class="g-recaptcha"></div>"#));
        assert!(captcha_detected("Please verify you are human to continue"));
        assert!(captcha_detected(
            r#"<iframe src="https://challenges.cloudflare.com/x">"#
        ));
        assert!(captcha_detected("I'm not a robot"));
        assert!(!captcha_detected("Welcome to our store, buy shoes"));
        assert!(!captcha_detected("Our captcha policy article")); // mere mention
    }

    #[test]
    fn js_string_escapes() {
        assert_eq!(js_string("plain"), "\"plain\"");
        assert_eq!(js_string("a\"b"), "\"a\\\"b\"");
        assert_eq!(js_string("a\\b"), "\"a\\\\b\"");
        assert_eq!(js_string("line\nbreak"), "\"line\\nbreak\"");
        // Injection attempt stays inside the string literal.
        let evil = js_string("\"; alert(1); //");
        assert!(evil.starts_with('"') && evil.ends_with('"'));
        assert!(!evil[1..evil.len() - 1].contains("alert(1); //\""));
        assert_eq!(js_string("हिंदी"), "\"हिंदी\"");
    }

    #[test]
    fn cdp_request_build_and_parse() {
        let req = build_cdp_request(7, "Page.navigate", &json!({ "url": "https://x.test" }));
        let v: Value = serde_json::from_str(&req).unwrap();
        assert_eq!(v["id"], 7);
        assert_eq!(v["method"], "Page.navigate");
        assert_eq!(v["params"]["url"], "https://x.test");

        assert_eq!(
            parse_cdp_message(r#"{"id":7,"result":{"frameId":"F1"}}"#),
            CdpMessage::Response {
                id: 7,
                result: json!({ "frameId": "F1" })
            }
        );
        assert_eq!(
            parse_cdp_message(r#"{"id":8,"error":{"code":-32601,"message":"not found"}}"#),
            CdpMessage::Error {
                id: 8,
                message: "not found".to_string()
            }
        );
        assert_eq!(
            parse_cdp_message(
                r#"{"method":"Page.javascriptDialogOpening","params":{"type":"alert"}}"#
            ),
            CdpMessage::Event {
                method: "Page.javascriptDialogOpening".to_string(),
                params: json!({ "type": "alert" })
            }
        );
        assert_eq!(parse_cdp_message("not json"), CdpMessage::Other);
        assert_eq!(parse_cdp_message("{}"), CdpMessage::Other);
    }

    #[test]
    fn url_normalization_and_refusals() {
        assert_eq!(
            normalize_url("https://example.com").unwrap(),
            "https://example.com"
        );
        assert_eq!(
            normalize_url("example.com/path").unwrap(),
            "https://example.com/path"
        );
        assert_eq!(
            normalize_url("localhost:8080/x").unwrap(),
            "https://localhost:8080/x"
        );
        assert!(normalize_url("javascript:alert(1)").is_err());
        assert!(normalize_url("chrome://settings").is_err());
        assert!(normalize_url("devtools://devtools/bundled/inspector.html").is_err());
        assert!(normalize_url("").is_err());
        assert!(normalize_url("two words").is_err());
        assert_eq!(normalize_url("about:blank").unwrap(), "about:blank");
    }

    #[test]
    fn redact_and_encode() {
        assert_eq!(
            redact_url("https://example.com/reset?token=secret#x"),
            "https://example.com/reset"
        );
        assert_eq!(
            url_encode("https://a.b/c?d=e f"),
            "https%3A%2F%2Fa.b%2Fc%3Fd%3De%20f"
        );
    }

    #[test]
    fn ws_url_parse() {
        assert_eq!(
            parse_ws_url("ws://127.0.0.1:9222/devtools/page/ABC").unwrap(),
            (
                "127.0.0.1".to_string(),
                9222,
                "/devtools/page/ABC".to_string()
            )
        );
        assert!(parse_ws_url("wss://127.0.0.1:9222/x").is_err());
        assert!(parse_ws_url("ws://127.0.0.1/x").is_err());
    }

    #[test]
    fn base64_roundtrip_vectors() {
        assert_eq!(base64_decode("").unwrap(), Vec::<u8>::new());
        assert_eq!(base64_decode("aGVsbG8=").unwrap(), b"hello");
        assert_eq!(base64_decode("aGVsbG8").unwrap(), b"hello"); // no padding
        assert_eq!(
            base64_decode("iVBORw0KGgo=").unwrap(),
            vec![0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n']
        );
        assert!(base64_decode("!!!").is_err());
    }

    #[test]
    fn http_response_parse() {
        let raw =
            b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n[]";
        assert_eq!(parse_http_response(raw).unwrap(), (200, "[]".to_string()));
        let chunked = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2\r\n[]\r\n0\r\n\r\n";
        assert_eq!(
            parse_http_response(chunked).unwrap(),
            (200, "[]".to_string())
        );
        assert!(parse_http_response(b"garbage").is_err());
    }

    /// Full click/type/select/checkbox/screenshot run against a local data:
    /// page. Ignored by default: needs an installed Chrome/Chromium/Edge.
    /// Run: cargo test browser -- --ignored --nocapture
    #[tokio::test]
    #[ignore = "needs installed Chrome/Chromium/Edge"]
    async fn integration_click_type_and_forms() {
        if find_browser_executable().is_none() {
            eprintln!("no browser executable found; skipping");
            return;
        }
        let profile =
            std::env::temp_dir().join(format!("roventis-browser-test-{}", std::process::id()));
        let mut browser = Browser::launch_with(LaunchOptions {
            headless: true,
            user_data_dir: Some(profile),
            window_size: Some((1280, 900)),
            ..Default::default()
        })
        .await
        .expect("launch headless browser");

        let html = r#"<!doctype html><title>Test Page</title>
            <h1>Hello</h1>
            <button id="btn" onclick="document.getElementById('out').textContent='clicked'">Click me</button>
            <div id="out">waiting</div>
            <input id="name" placeholder="Your name">
            <input id="pw" type="password" placeholder="Password">
            <select id="sel"><option value="a">Apple</option><option value="b">Banana</option></select>
            <label><input id="cb" type="checkbox"> Agree</label>
            <a href="about:blank">A link</a>"#;
        let url = format!("data:text/html;charset=utf-8,{}", url_encode(html));
        browser.navigate(&url).await.expect("navigate data page");
        assert_eq!(browser.title().await.unwrap(), "Test Page");

        let snap = browser.snapshot().await.expect("snapshot");
        assert!(!snap.captcha);
        assert!(
            snap.elements.iter().any(|e| e.text == "Click me"),
            "snapshot elements: {:?}",
            snap.elements
        );
        assert!(snap.to_prompt_text().contains("Click me"));

        browser.click_text("Click me").await.expect("click_text");
        let out = browser
            .evaluate("document.getElementById('out').textContent")
            .await
            .unwrap();
        assert_eq!(out.as_str(), Some("clicked"));

        browser
            .type_text("#name", "Prajwal")
            .await
            .expect("type_text");
        let val = browser
            .evaluate("document.getElementById('name').value")
            .await
            .unwrap();
        assert_eq!(val.as_str(), Some("Prajwal"));

        // Password fields are refused, and nothing is typed.
        assert!(browser.type_text("#pw", "secret123").await.is_err());
        let pw = browser
            .evaluate("document.getElementById('pw').value")
            .await
            .unwrap();
        assert_eq!(pw.as_str(), Some(""));

        browser
            .select_dropdown("#sel", "Banana")
            .await
            .expect("select_dropdown");
        let sel = browser
            .evaluate("document.getElementById('sel').value")
            .await
            .unwrap();
        assert_eq!(sel.as_str(), Some("b"));

        browser
            .set_checkbox("#cb", true)
            .await
            .expect("set_checkbox");
        let cb = browser
            .evaluate("document.getElementById('cb').checked")
            .await
            .unwrap();
        assert_eq!(cb.as_bool(), Some(true));

        browser
            .wait_for("#btn", Duration::from_secs(2))
            .await
            .expect("wait_for");
        assert!(browser
            .wait_for("#missing", Duration::from_millis(300))
            .await
            .is_err());

        let png = browser.screenshot_png().await.expect("screenshot");
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G']), "PNG magic");

        let tab = browser.new_tab(None).await.expect("new_tab");
        assert!(browser.tabs().await.unwrap().len() >= 2);
        browser.close_tab(&tab.id).await.expect("close_tab");

        browser.scroll(200.0).await.expect("scroll");
        browser.reload().await.expect("reload");
        assert!(!browser.action_log().is_empty());
        // Typed text must never appear in the audit log.
        assert!(!browser.action_log().join("\n").contains("Prajwal"));
        assert!(!browser.action_log().join("\n").contains("secret123"));

        browser.stop().await;
        assert!(!browser.is_connected());
    }
}
