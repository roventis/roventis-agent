//! Summon hotkey, system tray, start-with-Windows, and minimize-to-tray
//! helpers for Roventis Agent (Vex).
//!
//! Everything real here is Windows-only (`cfg(windows)`), implemented
//! directly on the `windows` crate — no `tray-icon` / `global-hotkey`
//! dependency. On other platforms the same API compiles and returns
//! `Err("Windows only: ...")` / `false`, so callers need no `cfg` of
//! their own.
//!
//! # Threading contract (important)
//!
//! Hotkey and tray callbacks run on dedicated message-loop threads owned
//! by this module, **not** on the Slint/UI thread. A callback must not
//! touch Slint state directly; send a message over a channel or use
//! Slint's `invoke_from_event_loop` / weak-handle upgrade pattern.
//! Callbacks are `Fn` (not `FnMut`) because the tray window procedure
//! only holds a shared reference; use interior mutability or a channel
//! sender (the intended design) for state. A panicking callback is
//! caught (`catch_unwind`) so one bad callback cannot kill the message
//! loop; the panic is swallowed after the default panic hook runs.
//!
//! # Conflict safety
//!
//! [`start_hotkey`] reports registration failure synchronously as `Err`
//! (e.g. another app already owns the combination, or Windows reserves
//! it). The caller is expected to log/ignore that and keep running —
//! nothing here panics or exits on a hotkey conflict.
//!
//! # Start with Windows is opt-in
//!
//! Nothing in this module writes the registry on its own. The `HKCU`
//! Run value is only set/removed when the caller explicitly invokes
//! [`set_start_with_windows`] (presumably from a user-facing toggle).
//!
//! # Required `windows` crate features (0.58)
//!
//! Already in `Cargo.toml`: `Win32_Foundation`,
//! `Win32_UI_Input_KeyboardAndMouse`, `Win32_UI_WindowsAndMessaging`,
//! `Win32_Graphics_Gdi`.
//! Parent must add: `Win32_UI_Shell` (Shell_NotifyIconW),
//! `Win32_System_Registry` (Reg* / HKCU Run key),
//! `Win32_System_LibraryLoader` (GetModuleHandleW),
//! `Win32_System_Threading` (GetCurrentThreadId), and
//! `Win32_Security` (only because `RegCreateKeyExW`'s signature
//! mentions `SECURITY_ATTRIBUTES`; no security APIs are called).

use std::path::Path;

/// Default summon combination.
pub const DEFAULT_HOTKEY: &str = "alt+space";

/// Tray icon tooltip.
pub const TRAY_TOOLTIP: &str = "Vex — Roventis Agent";

/// `HKCU` subkey holding per-user logon programs.
pub const RUN_KEY_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// Value name written under [`RUN_KEY_PATH`] when autostart is enabled.
pub const AUTOSTART_VALUE_NAME: &str = "RoventisAgent";

/// Callback invoked on each hotkey press, on the hotkey thread.
pub type HotkeyCallback = Box<dyn Fn() + Send + 'static>;

/// Callback invoked for tray menu / double-click actions, on the tray
/// thread.
pub type TrayCallback = Box<dyn Fn(TrayAction) + Send + 'static>;

/// Actions the tray icon can request. The app decides what each means
/// (e.g. `Mute` toggles voice output; the menu label itself is static
/// and shows no checkmark state).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrayAction {
    /// Show / focus the main window. Also fired on icon double-click.
    Open,
    /// Show / toggle the Vex pet overlay.
    Pet,
    /// Toggle voice mute.
    Mute,
    /// Quit the application.
    Quit,
}

// Menu command ids (pure mapping, unit-tested below).
const MENU_ID_OPEN: usize = 1;
const MENU_ID_PET: usize = 2;
const MENU_ID_MUTE: usize = 3;
const MENU_ID_QUIT: usize = 4;

#[cfg_attr(not(windows), allow(dead_code))] // menu ids only exist on Windows; tested everywhere
fn tray_action_from_menu_id(id: usize) -> Option<TrayAction> {
    match id {
        MENU_ID_OPEN => Some(TrayAction::Open),
        MENU_ID_PET => Some(TrayAction::Pet),
        MENU_ID_MUTE => Some(TrayAction::Mute),
        MENU_ID_QUIT => Some(TrayAction::Quit),
        _ => None,
    }
}

/// A parsed hotkey combination: modifiers plus one virtual-key code.
///
/// Construct via [`parse_hotkey`]; the fields are public so a settings
/// UI can inspect/display the current combination.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Hotkey {
    pub alt: bool,
    pub ctrl: bool,
    pub shift: bool,
    pub win: bool,
    /// Win32 virtual-key code (`VK_*`) of the non-modifier key.
    pub vk: u32,
    /// Normalized key name as parsed (e.g. `"space"`, `"v"`, `"f9"`).
    pub key_name: String,
}

impl Hotkey {
    /// True if at least one modifier is present. [`parse_hotkey`]
    /// already enforces this; the check exists for hand-built values.
    pub fn has_modifier(&self) -> bool {
        self.alt || self.ctrl || self.shift || self.win
    }
}

impl std::fmt::Display for Hotkey {
    /// Canonical form, e.g. `ctrl+shift+v`. Round-trips through
    /// [`parse_hotkey`].
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut parts: Vec<&str> = Vec::new();
        if self.ctrl {
            parts.push("ctrl");
        }
        if self.alt {
            parts.push("alt");
        }
        if self.shift {
            parts.push("shift");
        }
        if self.win {
            parts.push("win");
        }
        parts.push(&self.key_name);
        write!(f, "{}", parts.join("+"))
    }
}

/// Parse a hotkey string such as `"alt+space"` or `"ctrl+shift+v"`.
///
/// Rules (all enforced, with a descriptive `Err`):
/// - case-insensitive; whitespace around `+` is ignored;
/// - modifiers: `alt`, `ctrl`/`control`, `shift`, `win`/`super`/`meta`;
/// - exactly one non-modifier key, and at least one modifier (a bare
///   key would hijack normal typing system-wide, so it is refused);
/// - no duplicate modifiers, no empty tokens, no unknown names.
///
/// Keys: `a`–`z`, `0`–`9`, `f1`–`f24`, `space`, `enter`/`return`,
/// `tab`, `esc`/`escape`, `backspace`, `delete`/`del`, `insert`/`ins`,
/// `home`, `end`, `pageup`/`pgup`, `pagedown`/`pgdn`,
/// `left`/`right`/`up`/`down`, and punctuation names `comma`, `period`,
/// `slash`, `backslash`, `semicolon`, `quote`, `minus`, `equals`,
/// `lbracket`, `rbracket`, `backtick`.
pub fn parse_hotkey(spec: &str) -> Result<Hotkey, String> {
    let mut hotkey = Hotkey {
        alt: false,
        ctrl: false,
        shift: false,
        win: false,
        vk: 0,
        key_name: String::new(),
    };
    let mut seen_key = false;

    for raw in spec.split('+') {
        let token = raw.trim().to_ascii_lowercase();
        if token.is_empty() {
            return Err(format!("invalid hotkey {spec:?}: empty token"));
        }
        // Modifier tokens set a flag; a second occurrence is an error
        // rather than silently accepted, so typos surface in settings.
        let modifier = match token.as_str() {
            "alt" => Some(&mut hotkey.alt),
            "ctrl" | "control" => Some(&mut hotkey.ctrl),
            "shift" => Some(&mut hotkey.shift),
            "win" | "super" | "meta" | "windows" => Some(&mut hotkey.win),
            _ => None,
        };
        if let Some(flag) = modifier {
            if *flag {
                return Err(format!(
                    "invalid hotkey {spec:?}: duplicate modifier {token:?}"
                ));
            }
            *flag = true;
            continue;
        }
        if seen_key {
            return Err(format!(
                "invalid hotkey {spec:?}: more than one key ({:?} and {token:?})",
                hotkey.key_name
            ));
        }
        hotkey.vk = vk_for_key_name(&token)
            .ok_or_else(|| format!("invalid hotkey {spec:?}: unknown key {token:?}"))?;
        hotkey.key_name = canonical_key_name(&token).to_string();
        seen_key = true;
    }

    if !seen_key {
        return Err(format!("invalid hotkey {spec:?}: no key, only modifiers"));
    }
    if !hotkey.has_modifier() {
        return Err(format!(
            "invalid hotkey {spec:?}: at least one modifier (alt/ctrl/shift/win) is required"
        ));
    }
    Ok(hotkey)
}

/// Map alias spellings to the canonical name used by `Display`.
fn canonical_key_name(token: &str) -> &str {
    match token {
        "return" => "enter",
        "escape" => "esc",
        "del" => "delete",
        "ins" => "insert",
        "pgup" => "pageup",
        "pgdn" => "pagedown",
        other => other,
    }
}

/// Win32 virtual-key code for a normalized key name, if known.
fn vk_for_key_name(token: &str) -> Option<u32> {
    // Single letters/digits: VK code is the uppercase ASCII value.
    let bytes = token.as_bytes();
    if bytes.len() == 1 {
        let b = bytes[0];
        if b.is_ascii_lowercase() {
            return Some((b - b'a' + b'A') as u32);
        }
        if b.is_ascii_digit() {
            return Some(b as u32);
        }
        return None;
    }
    // F1..F24: VK_F1 = 0x70, sequential.
    if let Some(rest) = token.strip_prefix('f') {
        if let Ok(n) = rest.parse::<u32>() {
            if (1..=24).contains(&n) {
                return Some(0x70 + n - 1);
            }
        }
        return None;
    }
    Some(match token {
        "space" => 0x20, // VK_SPACE
        "enter" | "return" => 0x0D,
        "tab" => 0x09,
        "esc" | "escape" => 0x1B,
        "backspace" => 0x08,
        "delete" | "del" => 0x2E,
        "insert" | "ins" => 0x2D,
        "home" => 0x24,
        "end" => 0x23,
        "pageup" | "pgup" => 0x21,
        "pagedown" | "pgdn" => 0x22,
        "left" => 0x25,
        "up" => 0x26,
        "right" => 0x27,
        "down" => 0x28,
        "comma" => 0xBC,     // VK_OEM_COMMA
        "period" => 0xBE,    // VK_OEM_PERIOD
        "slash" => 0xBF,     // VK_OEM_2
        "backslash" => 0xDC, // VK_OEM_5
        "semicolon" => 0xBA, // VK_OEM_1
        "quote" => 0xDE,     // VK_OEM_7
        "minus" => 0xBD,     // VK_OEM_MINUS
        "equals" => 0xBB,    // VK_OEM_PLUS
        "lbracket" => 0xDB,  // VK_OEM_4
        "rbracket" => 0xDD,  // VK_OEM_6
        "backtick" => 0xC0,  // VK_OEM_3
        _ => return None,
    })
}

/// The registry command stored for autostart: the exe path in double
/// quotes, so paths containing spaces survive logon parsing.
///
/// Pure function (unit-tested). Note: a path containing a literal `"`
/// is not legal on Windows, so no escaping is needed or attempted;
/// non-UTF-8 path components are lossy-converted via `display()`.
pub fn autostart_value_for_exe(exe: &Path) -> String {
    format!("\"{}\"", exe.display())
}

/// Handle to a running hotkey message loop. Dropping it (or calling
/// [`HotkeyHandle::stop`]) unregisters the hotkey and joins the thread.
pub struct HotkeyHandle {
    /// The combination that was registered.
    pub hotkey: Hotkey,
    #[cfg_attr(not(windows), allow(dead_code))]
    thread_id: u32,
    join: Option<std::thread::JoinHandle<()>>,
}

impl HotkeyHandle {
    /// Unregister the hotkey and stop its thread. Idempotent via
    /// `Drop`; safe to call from inside the hotkey callback itself
    /// (the thread is then detached instead of self-joined).
    pub fn stop(mut self) {
        self.stop_inner();
    }

    fn stop_inner(&mut self) {
        #[cfg(windows)]
        win::post_quit(self.thread_id);
        if let Some(join) = self.join.take() {
            // Joining our own thread would deadlock if the callback
            // dropped the handle; detach in that case — the posted
            // WM_QUIT still ends the loop after the callback returns.
            #[cfg(windows)]
            if win::current_thread_id() == self.thread_id {
                drop(join);
                return;
            }
            let _ = join.join();
        }
    }
}

impl Drop for HotkeyHandle {
    fn drop(&mut self) {
        self.stop_inner();
    }
}

/// Handle to a running tray icon. Dropping it (or calling
/// [`TrayHandle::stop`]) removes the icon and joins the tray thread.
pub struct TrayHandle {
    #[cfg_attr(not(windows), allow(dead_code))]
    thread_id: u32,
    join: Option<std::thread::JoinHandle<()>>,
}

impl TrayHandle {
    /// Remove the tray icon and stop its thread. Safe to call from
    /// inside the tray callback (e.g. on `Quit`); see
    /// [`HotkeyHandle::stop`].
    pub fn stop(mut self) {
        self.stop_inner();
    }

    fn stop_inner(&mut self) {
        #[cfg(windows)]
        win::post_quit(self.thread_id);
        if let Some(join) = self.join.take() {
            #[cfg(windows)]
            if win::current_thread_id() == self.thread_id {
                drop(join);
                return;
            }
            let _ = join.join();
        }
    }
}

impl Drop for TrayHandle {
    fn drop(&mut self) {
        self.stop_inner();
    }
}

/// Register the default summon hotkey ([`DEFAULT_HOTKEY`], Alt+Space).
pub fn start_default_hotkey(callback: HotkeyCallback) -> Result<HotkeyHandle, String> {
    start_hotkey(DEFAULT_HOTKEY, callback)
}

/// Register a global hotkey from a spec string (see [`parse_hotkey`]).
///
/// On Windows this spawns a message-loop thread and calls
/// `RegisterHotKey` with `MOD_NOREPEAT` (holding the keys down fires
/// once, not repeatedly). Registration is confirmed synchronously:
/// if Windows refuses — another app owns the combination, or it is
/// system-reserved — this returns `Err` and no thread is left running,
/// so the app can continue without a summon hotkey.
///
/// Note on Alt+Space specifically: it is also the Windows system-menu
/// shortcut. `RegisterHotKey` normally claims it for the registering
/// app (this is how launcher apps use it), but if a future Windows
/// build or another tool wins the race, the `Err` path above is the
/// designed fallback — offer the user a different combination.
pub fn start_hotkey(spec: &str, callback: HotkeyCallback) -> Result<HotkeyHandle, String> {
    let hotkey = parse_hotkey(spec)?;
    #[cfg(windows)]
    {
        win::start_hotkey(hotkey, callback)
    }
    #[cfg(not(windows))]
    {
        let _ = callback;
        Err(format!(
            "Windows only: global hotkey {hotkey} cannot be registered on this platform"
        ))
    }
}

/// Create the system-tray icon with tooltip [`TRAY_TOOLTIP`].
///
/// Right-click opens a menu — Open / Pet / Mute / Quit — and
/// double-click fires [`TrayAction::Open`]. Single click does nothing
/// (so the first click of a double-click has no side effect). The
/// icon is the stock Windows application icon (`IDI_APPLICATION`);
/// embedding a branded `.ico` resource is a follow-up for the parent
/// (it needs a resource script / build step this module cannot add).
/// If Explorer restarts, the icon is re-added on `TaskbarCreated`.
///
/// Expect one tray icon per process; calling this twice creates two.
pub fn start_tray(callback: TrayCallback) -> Result<TrayHandle, String> {
    #[cfg(windows)]
    {
        win::start_tray(callback)
    }
    #[cfg(not(windows))]
    {
        let _ = callback;
        Err("Windows only: system tray is not available on this platform".to_string())
    }
}

/// Enable or disable start-with-Windows for the current executable.
///
/// Opt-in only: call this solely from an explicit user toggle.
/// Enabling writes `HKCU\...\Run\RoventisAgent = "<exe path>"`
/// (quoted); disabling removes the value. Removing when already
/// absent is `Ok` (idempotent).
pub fn set_start_with_windows(enabled: bool) -> Result<(), String> {
    let exe =
        std::env::current_exe().map_err(|e| format!("cannot determine current exe path: {e}"))?;
    set_start_with_windows_for_exe(enabled, &exe)
}

/// [`set_start_with_windows`] for an explicit exe path (also what the
/// unit-tested [`autostart_value_for_exe`] formats).
pub fn set_start_with_windows_for_exe(enabled: bool, exe: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        win::set_autostart(enabled, exe)
    }
    #[cfg(not(windows))]
    {
        let _ = (enabled, exe);
        Err("Windows only: start-with-Windows registry is not available on this platform".into())
    }
}

/// The current autostart command, if the Run value exists. Lets the
/// caller detect a stale entry pointing at an old install path
/// instead of treating mere presence as "enabled for this exe".
pub fn autostart_command() -> Result<Option<String>, String> {
    #[cfg(windows)]
    {
        win::autostart_command()
    }
    #[cfg(not(windows))]
    {
        Err("Windows only: start-with-Windows registry is not available on this platform".into())
    }
}

/// Convenience boolean: is any autostart value present? `false` on
/// non-Windows and on registry errors; use [`autostart_command`] to
/// distinguish those cases.
pub fn start_with_windows_enabled() -> bool {
    matches!(autostart_command(), Ok(Some(_)))
}

/// Hide a window (minimize-to-tray: pair with [`start_tray`], and
/// [`show_window`] on [`TrayAction::Open`]).
///
/// `hwnd` is the raw Win32 handle as `isize`, e.g.
/// `win32_handle.hwnd.get()` from `raw-window-handle`. A zero handle
/// is an `Err`, never a crash.
pub fn hide_window(hwnd: isize) -> Result<(), String> {
    #[cfg(windows)]
    {
        win::hide_window(hwnd)
    }
    #[cfg(not(windows))]
    {
        let _ = hwnd;
        Err("Windows only: hide_window needs a Win32 HWND".into())
    }
}

/// Show a window hidden by [`hide_window`] (or minimized), bring it to
/// the top, and give it foreground focus. `hwnd` as in [`hide_window`].
pub fn show_window(hwnd: isize) -> Result<(), String> {
    #[cfg(windows)]
    {
        win::show_window(hwnd)
    }
    #[cfg(not(windows))]
    {
        let _ = hwnd;
        Err("Windows only: show_window needs a Win32 HWND".into())
    }
}

/// Toggle visibility; returns the new visibility (`true` = now shown).
pub fn toggle_window(hwnd: isize) -> Result<bool, String> {
    if is_window_visible(hwnd) {
        hide_window(hwnd)?;
        Ok(false)
    } else {
        show_window(hwnd)?;
        Ok(true)
    }
}

/// Is the window currently visible? `false` for a zero handle and on
/// non-Windows.
pub fn is_window_visible(hwnd: isize) -> bool {
    #[cfg(windows)]
    {
        win::is_window_visible(hwnd)
    }
    #[cfg(not(windows))]
    {
        let _ = hwnd;
        false
    }
}

// ---------------------------------------------------------------------
// Windows implementation. All `unsafe` in this module lives below this
// line, inside `mod win`, with a SAFETY note at each call site cluster.
// ---------------------------------------------------------------------
#[cfg(windows)]
mod win {
    use super::*;
    use std::sync::mpsc;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{
        ERROR_CLASS_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, HINSTANCE, HWND, LPARAM,
        LRESULT, POINT, WPARAM,
    };
    use windows::Win32::Graphics::Gdi::HBRUSH;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW,
        RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE,
        REG_OPTION_NON_VOLATILE, REG_SZ,
    };
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
        MOD_SHIFT, MOD_WIN,
    };
    use windows::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, BringWindowToTop, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
        DestroyMenu, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, GetWindowLongPtrW,
        IsIconic, IsWindowVisible, LoadCursorW, LoadIconW, PostMessageW, PostThreadMessageW,
        RegisterClassExW, RegisterWindowMessageW, SetForegroundWindow, SetWindowLongPtrW,
        ShowWindow, TrackPopupMenu, TranslateMessage, GWLP_USERDATA, HMENU, IDC_ARROW,
        IDI_APPLICATION, MF_SEPARATOR, MF_STRING, MSG, SW_HIDE, SW_RESTORE, SW_SHOW, TPM_RETURNCMD,
        TPM_RIGHTBUTTON, WINDOW_EX_STYLE, WM_APP, WM_CONTEXTMENU, WM_LBUTTONDBLCLK, WM_NULL,
        WM_QUIT, WM_RBUTTONUP, WNDCLASSEXW, WS_OVERLAPPED,
    };

    /// `WM_HOTKEY` id. With a null HWND the valid range is 0x0000–0xBFFF;
    /// each hotkey has its own thread/queue, so a fixed id is fine.
    const HOTKEY_ID: i32 = 1;
    /// Tray callback message delivered to our hidden window.
    const WM_TRAYICON: u32 = WM_APP + 1;
    const TRAY_UID: u32 = 1;
    const TRAY_CLASS_NAME: &str = "RoventisAgentTrayWindow";

    pub fn current_thread_id() -> u32 {
        // SAFETY: GetCurrentThreadId takes no pointers and cannot fail.
        unsafe { GetCurrentThreadId() }
    }

    pub fn post_quit(thread_id: u32) {
        if thread_id == 0 {
            return;
        }
        // SAFETY: posting WM_QUIT to a thread id we spawned; if the
        // thread already exited this simply returns Err, which we
        // ignore — the subsequent join is the real synchronization.
        let _ = unsafe { PostThreadMessageW(thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    // ---------------- hotkey ----------------

    pub fn start_hotkey(hotkey: Hotkey, callback: HotkeyCallback) -> Result<HotkeyHandle, String> {
        let mut modifiers = MOD_NOREPEAT;
        if hotkey.alt {
            modifiers |= MOD_ALT;
        }
        if hotkey.ctrl {
            modifiers |= MOD_CONTROL;
        }
        if hotkey.shift {
            modifiers |= MOD_SHIFT;
        }
        if hotkey.win {
            modifiers |= MOD_WIN;
        }
        let vk = hotkey.vk;
        let label = hotkey.to_string();

        // The thread reports registration success/failure before we
        // return, so a conflict is a synchronous Err for the caller.
        let (ready_tx, ready_rx) = mpsc::channel::<Result<u32, String>>();
        let join = std::thread::Builder::new()
            .name("roventis-summon-hotkey".into())
            .spawn(move || hotkey_thread(modifiers, vk, callback, ready_tx))
            .map_err(|e| format!("cannot spawn hotkey thread: {e}"))?;

        match ready_rx.recv() {
            Ok(Ok(thread_id)) => Ok(HotkeyHandle {
                hotkey,
                thread_id,
                join: Some(join),
            }),
            Ok(Err(e)) => {
                let _ = join.join();
                Err(format!("cannot register hotkey {label}: {e}"))
            }
            Err(_) => {
                let _ = join.join();
                Err(format!("hotkey thread for {label} died during startup"))
            }
        }
    }

    fn hotkey_thread(
        modifiers: HOT_KEY_MODIFIERS,
        vk: u32,
        callback: HotkeyCallback,
        ready_tx: mpsc::Sender<Result<u32, String>>,
    ) {
        // SAFETY: null HWND means WM_HOTKEY is posted to this thread's
        // queue, which the loop below pumps. `modifiers`/`vk` are plain
        // values from the validated parser.
        let registered = unsafe { RegisterHotKey(HWND::default(), HOTKEY_ID, modifiers, vk) };
        if let Err(e) = registered {
            let _ = ready_tx.send(Err(format!(
                "{e} (the combination is likely already in use or system-reserved)"
            )));
            return;
        }
        let _ = ready_tx.send(Ok(current_thread_id()));

        let mut msg = MSG::default();
        loop {
            // SAFETY: `msg` is a valid out-pointer; null HWND retrieves
            // thread messages (WM_HOTKEY / WM_QUIT). GetMessageW returns
            // 0 on WM_QUIT and -1 on error; both end the loop.
            let got = unsafe { GetMessageW(&mut msg, HWND::default(), 0, 0) };
            if got.0 <= 0 {
                break;
            }
            if msg.message == windows::Win32::UI::WindowsAndMessaging::WM_HOTKEY
                && msg.wParam.0 == HOTKEY_ID as usize
            {
                // A panicking callback must not kill the loop or unwind
                // across the FFI-adjacent message pump.
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| callback()));
            }
            // SAFETY: `msg` was filled by GetMessageW above.
            unsafe {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        // SAFETY: same id/null-HWND pair as RegisterHotKey, on the same
        // thread that registered it, as the API requires.
        let _ = unsafe { UnregisterHotKey(HWND::default(), HOTKEY_ID) };
    }

    // ---------------- tray ----------------

    pub fn start_tray(callback: TrayCallback) -> Result<TrayHandle, String> {
        let (ready_tx, ready_rx) = mpsc::channel::<Result<u32, String>>();
        let join = std::thread::Builder::new()
            .name("roventis-tray".into())
            .spawn(move || tray_thread(callback, ready_tx))
            .map_err(|e| format!("cannot spawn tray thread: {e}"))?;

        match ready_rx.recv() {
            Ok(Ok(thread_id)) => Ok(TrayHandle {
                thread_id,
                join: Some(join),
            }),
            Ok(Err(e)) => {
                let _ = join.join();
                Err(e)
            }
            Err(_) => {
                let _ = join.join();
                Err("tray thread died during startup".to_string())
            }
        }
    }

    fn tray_thread(callback: TrayCallback, ready_tx: mpsc::Sender<Result<u32, String>>) {
        let hwnd = match create_tray_window() {
            Ok(hwnd) => hwnd,
            Err(e) => {
                let _ = ready_tx.send(Err(e));
                return;
            }
        };

        // Hand the callback to the window procedure via GWLP_USERDATA.
        // Ownership: leaked here, reclaimed below after DestroyWindow,
        // i.e. after the last possible wndproc invocation. Set before
        // NIM_ADD so no tray message can arrive with a null pointer.
        let callback_ptr = Box::into_raw(Box::new(callback));
        // SAFETY: `hwnd` is our live window; storing one pointer-sized
        // value in its user-data slot.
        unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, callback_ptr as isize) };

        if !add_tray_icon(hwnd) {
            // SAFETY: window still ours; clear the slot, destroy it,
            // then reclaim the callback box exactly once.
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                let _ = DestroyWindow(hwnd);
                drop(Box::from_raw(callback_ptr));
            }
            let _ = ready_tx.send(Err(
                "Shell_NotifyIconW(NIM_ADD) failed; tray icon not created".to_string(),
            ));
            return;
        }

        let _ = ready_tx.send(Ok(current_thread_id()));

        let mut msg = MSG::default();
        loop {
            // SAFETY: as in hotkey_thread; null HWND pumps this thread's
            // queue, which includes messages for our hidden window.
            let got = unsafe { GetMessageW(&mut msg, HWND::default(), 0, 0) };
            if got.0 <= 0 {
                break;
            }
            // SAFETY: `msg` was filled by GetMessageW above.
            unsafe {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        // Remove the icon first so no further tray messages are posted,
        // then destroy the window, then reclaim the callback.
        remove_tray_icon(hwnd);
        // SAFETY: same ownership argument as the failure path above.
        // The window class is deliberately left registered so a later
        // start_tray in this process can reuse it.
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            let _ = DestroyWindow(hwnd);
            drop(Box::from_raw(callback_ptr));
        }
    }

    fn create_tray_window() -> Result<HWND, String> {
        // SAFETY: null module name = this process's executable module.
        let module = unsafe { GetModuleHandleW(PCWSTR::null()) }
            .map_err(|e| format!("GetModuleHandleW failed: {e}"))?;
        let instance = HINSTANCE(module.0);

        let class_name = wide(TRAY_CLASS_NAME);
        // SAFETY: loading shared system icon/cursor; they must not be
        // destroyed by us, and we never do. Failure is non-fatal (null
        // handle) except that NIM_ADD needs an icon, handled there.
        let icon = unsafe { LoadIconW(HINSTANCE::default(), IDI_APPLICATION) }.unwrap_or_default();
        let cursor = unsafe { LoadCursorW(HINSTANCE::default(), IDC_ARROW) }.unwrap_or_default();

        let class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: Default::default(),
            lpfnWndProc: Some(tray_wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: icon,
            hCursor: cursor,
            hbrBackground: HBRUSH::default(),
            lpszMenuName: PCWSTR::null(),
            lpszClassName: PCWSTR(class_name.as_ptr()),
            hIconSm: icon,
        };
        // SAFETY: `class` and the class-name buffer outlive the call;
        // the wndproc is a plain extern "system" fn in this module.
        let atom = unsafe { RegisterClassExW(&class) };
        if atom == 0 {
            // Re-registering after a previous tray in this process is
            // expected and harmless (same class name + wndproc).
            // SAFETY: GetLastError reads this thread's last-error slot.
            let err = unsafe { windows::Win32::Foundation::GetLastError() };
            if err != ERROR_CLASS_ALREADY_EXISTS {
                return Err(format!("RegisterClassExW failed (error {})", err.0));
            }
        }

        let title = wide(TRAY_TOOLTIP);
        // A normal (never shown) window rather than HWND_MESSAGE:
        // TrackPopupMenu dismissal behaves correctly only when the
        // owner can become the foreground window.
        // SAFETY: class/title buffers outlive the call; no parent/menu;
        // lpParam unused because the callback is installed via
        // GWLP_USERDATA before the icon exists.
        unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR(class_name.as_ptr()),
                PCWSTR(title.as_ptr()),
                WS_OVERLAPPED,
                0,
                0,
                0,
                0,
                HWND::default(),
                HMENU::default(),
                instance,
                None,
            )
        }
        .map_err(|e| format!("CreateWindowExW for tray window failed: {e}"))
    }

    fn tray_icon_data(hwnd: HWND) -> NOTIFYICONDATAW {
        // SAFETY: shared system icon, not owned/destroyed by us.
        let icon = unsafe { LoadIconW(HINSTANCE::default(), IDI_APPLICATION) }.unwrap_or_default();
        let mut data = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: TRAY_UID,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_TRAYICON,
            hIcon: icon,
            ..Default::default()
        };
        // Tooltip into the fixed 128-WCHAR buffer, truncated, NUL kept
        // by the zero-initialized remainder.
        for (slot, ch) in data
            .szTip
            .iter_mut()
            .take(127)
            .zip(TRAY_TOOLTIP.encode_utf16())
        {
            *slot = ch;
        }
        data
    }

    fn add_tray_icon(hwnd: HWND) -> bool {
        let data = tray_icon_data(hwnd);
        // SAFETY: `data` is fully initialized and outlives the call;
        // Shell copies what it needs.
        unsafe { Shell_NotifyIconW(NIM_ADD, &data).0 != 0 }
    }

    fn remove_tray_icon(hwnd: HWND) {
        let data = tray_icon_data(hwnd);
        // SAFETY: as add_tray_icon; NIM_DELETE only needs hWnd + uID.
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &data);
        }
    }

    /// Message id Explorer broadcasts after (re)creating the taskbar.
    fn taskbar_created_message() -> u32 {
        static ID: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
        *ID.get_or_init(|| {
            let name = wide("TaskbarCreated");
            // SAFETY: NUL-terminated name buffer outlives the call;
            // returns the same system-wide id on every call.
            unsafe { RegisterWindowMessageW(PCWSTR(name.as_ptr())) }
        })
    }

    /// Invoke the tray callback stored in GWLP_USERDATA, if present.
    ///
    /// # Safety
    /// Caller (the wndproc) must guarantee the slot holds either 0 or
    /// the `Box<TrayCallback>` pointer installed by `tray_thread`,
    /// which holds for every message our window can receive.
    unsafe fn dispatch_tray_action(hwnd: HWND, action: TrayAction) {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const TrayCallback;
        if ptr.is_null() {
            return;
        }
        // Shared reference only; the box is reclaimed by tray_thread
        // after DestroyWindow, never concurrently with a wndproc call
        // (both run on the tray thread).
        let callback = &*ptr;
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| callback(action)));
    }

    fn show_tray_menu(hwnd: HWND) {
        // SAFETY: CreatePopupMenu returns an owned HMENU destroyed
        // below on every path; label buffers outlive AppendMenuW.
        unsafe {
            let menu = match CreatePopupMenu() {
                Ok(menu) => menu,
                Err(_) => return,
            };
            let items: [(usize, &str); 4] = [
                (MENU_ID_OPEN, "Open"),
                (MENU_ID_PET, "Pet"),
                (MENU_ID_MUTE, "Mute"),
                (MENU_ID_QUIT, "Quit"),
            ];
            for (index, (id, label)) in items.iter().enumerate() {
                if index == items.len() - 1 {
                    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                }
                let text = wide(label);
                let _ = AppendMenuW(menu, MF_STRING, *id, PCWSTR(text.as_ptr()));
            }

            let mut point = POINT::default();
            if GetCursorPos(&mut point).is_err() {
                let _ = DestroyMenu(menu);
                return;
            }
            // Required so the menu dismisses on click-away (documented
            // Shell_NotifyIcon pattern), plus a WM_NULL afterwards.
            let _ = SetForegroundWindow(hwnd);
            let chosen = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                point.x,
                point.y,
                0,
                hwnd,
                None,
            );
            let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
            let _ = DestroyMenu(menu);

            // With TPM_RETURNCMD the BOOL return is the chosen id
            // (0 = dismissed without choosing).
            if let Some(action) = tray_action_from_menu_id(chosen.0 as usize) {
                dispatch_tray_action(hwnd, action);
            }
        }
    }

    /// Window procedure for the hidden tray window.
    ///
    /// # Safety
    /// Called only by Windows with a valid `hwnd` for our class; the
    /// GWLP_USERDATA invariant is documented at `dispatch_tray_action`.
    unsafe extern "system" fn tray_wndproc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == WM_TRAYICON {
            // Legacy (pre-NOTIFYICON_VERSION_4) semantics, which we use
            // by never sending NIM_SETVERSION: lParam is the mouse
            // message, wParam is the icon id.
            match lparam.0 as u32 {
                WM_RBUTTONUP | WM_CONTEXTMENU => show_tray_menu(hwnd),
                WM_LBUTTONDBLCLK => dispatch_tray_action(hwnd, TrayAction::Open),
                _ => {}
            }
            return LRESULT(0);
        }
        if msg == taskbar_created_message() {
            // Explorer restarted and dropped all icons; re-add ours.
            // (If the icon somehow still exists, NIM_ADD fails
            // harmlessly and the existing icon remains.)
            let _ = add_tray_icon(hwnd);
            return LRESULT(0);
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    // ---------------- autostart (HKCU Run) ----------------

    /// RAII registry key: closes on drop, including error paths.
    struct RegKey(HKEY);

    impl Drop for RegKey {
        fn drop(&mut self) {
            // SAFETY: handle came from RegCreateKeyExW/RegOpenKeyExW
            // and is closed exactly once, here.
            unsafe {
                let _ = RegCloseKey(self.0);
            }
        }
    }

    fn open_run_key(create: bool) -> Result<Option<RegKey>, String> {
        let subkey = wide(RUN_KEY_PATH);
        let mut handle = HKEY::default();
        // SAFETY: subkey buffer outlives the call; `handle` is a valid
        // out-pointer. HKCU needs no elevation.
        let status = unsafe {
            if create {
                RegCreateKeyExW(
                    HKEY_CURRENT_USER,
                    PCWSTR(subkey.as_ptr()),
                    0,
                    PCWSTR::null(),
                    REG_OPTION_NON_VOLATILE,
                    KEY_SET_VALUE | KEY_QUERY_VALUE,
                    None,
                    &mut handle,
                    None,
                )
            } else {
                RegOpenKeyExW(
                    HKEY_CURRENT_USER,
                    PCWSTR(subkey.as_ptr()),
                    0,
                    KEY_QUERY_VALUE,
                    &mut handle,
                )
            }
        };
        if status == ERROR_SUCCESS {
            Ok(Some(RegKey(handle)))
        } else if status == ERROR_FILE_NOT_FOUND && !create {
            Ok(None)
        } else {
            Err(format!(
                "cannot open HKCU\\{RUN_KEY_PATH} (registry error {})",
                status.0
            ))
        }
    }

    pub fn set_autostart(enabled: bool, exe: &Path) -> Result<(), String> {
        let key = open_run_key(true)?.expect("create path always yields a key or Err");
        let name = wide(AUTOSTART_VALUE_NAME);
        if enabled {
            let value = wide(&autostart_value_for_exe(exe));
            // REG_SZ data is the UTF-16 bytes including the NUL.
            // SAFETY: reinterpreting a live u16 buffer as bytes for the
            // duration of the call; length is exact.
            let bytes =
                unsafe { std::slice::from_raw_parts(value.as_ptr().cast::<u8>(), value.len() * 2) };
            // SAFETY: key/name/bytes all outlive the call.
            let status =
                unsafe { RegSetValueExW(key.0, PCWSTR(name.as_ptr()), 0, REG_SZ, Some(bytes)) };
            if status == ERROR_SUCCESS {
                Ok(())
            } else {
                Err(format!(
                    "cannot set autostart value {AUTOSTART_VALUE_NAME} (registry error {})",
                    status.0
                ))
            }
        } else {
            // SAFETY: key/name outlive the call.
            let status = unsafe { RegDeleteValueW(key.0, PCWSTR(name.as_ptr())) };
            // Already absent is success: disabling is idempotent.
            if status == ERROR_SUCCESS || status == ERROR_FILE_NOT_FOUND {
                Ok(())
            } else {
                Err(format!(
                    "cannot remove autostart value {AUTOSTART_VALUE_NAME} (registry error {})",
                    status.0
                ))
            }
        }
    }

    pub fn autostart_command() -> Result<Option<String>, String> {
        let Some(key) = open_run_key(false)? else {
            return Ok(None);
        };
        let name = wide(AUTOSTART_VALUE_NAME);
        // First call sizes the value; second reads it. The value could
        // theoretically grow between calls (another process writing
        // it) — then the read errors and we surface that honestly.
        let mut byte_len: u32 = 0;
        // SAFETY: null data pointer with a valid length out-pointer is
        // the documented size-query form.
        let status = unsafe {
            RegQueryValueExW(
                key.0,
                PCWSTR(name.as_ptr()),
                None,
                None,
                None,
                Some(&mut byte_len),
            )
        };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if status != ERROR_SUCCESS {
            return Err(format!(
                "cannot query autostart value {AUTOSTART_VALUE_NAME} (registry error {})",
                status.0
            ));
        }
        let mut buffer = vec![0u16; (byte_len as usize).div_ceil(2)];
        let mut read_len = byte_len;
        // SAFETY: buffer holds `byte_len` bytes; `read_len` is its
        // capacity in bytes as the API expects.
        let status = unsafe {
            RegQueryValueExW(
                key.0,
                PCWSTR(name.as_ptr()),
                None,
                None,
                Some(buffer.as_mut_ptr().cast::<u8>()),
                Some(&mut read_len),
            )
        };
        if status != ERROR_SUCCESS {
            return Err(format!(
                "cannot read autostart value {AUTOSTART_VALUE_NAME} (registry error {})",
                status.0
            ));
        }
        buffer.truncate((read_len as usize) / 2);
        while buffer.last() == Some(&0) {
            buffer.pop();
        }
        Ok(Some(String::from_utf16_lossy(&buffer)))
    }

    // ---------------- window visibility ----------------

    fn hwnd_from_raw(hwnd: isize) -> Result<HWND, String> {
        if hwnd == 0 {
            Err("window handle is null (0); window may not be realized yet".to_string())
        } else {
            Ok(HWND(hwnd as *mut core::ffi::c_void))
        }
    }

    pub fn hide_window(hwnd: isize) -> Result<(), String> {
        let hwnd = hwnd_from_raw(hwnd)?;
        // SAFETY: caller-supplied handle per the public API contract;
        // ShowWindow on a stale handle fails harmlessly in Win32.
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
        Ok(())
    }

    pub fn show_window(hwnd: isize) -> Result<(), String> {
        let hwnd = hwnd_from_raw(hwnd)?;
        // SAFETY: as hide_window. SW_RESTORE only when minimized, so a
        // maximized window keeps its state; foreground + topmost-of-
        // normal-order raise is best-effort (Windows may refuse focus
        // stealing and flash the taskbar button instead).
        unsafe {
            if IsIconic(hwnd).0 != 0 {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            } else {
                let _ = ShowWindow(hwnd, SW_SHOW);
            }
            let _ = BringWindowToTop(hwnd);
            let _ = SetForegroundWindow(hwnd);
        }
        Ok(())
    }

    pub fn is_window_visible(hwnd: isize) -> bool {
        if hwnd == 0 {
            return false;
        }
        // SAFETY: as hide_window; query only.
        unsafe { IsWindowVisible(HWND(hwnd as *mut core::ffi::c_void)).0 != 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn parses_default_alt_space() {
        let hk = parse_hotkey(DEFAULT_HOTKEY).unwrap();
        assert!(hk.alt && !hk.ctrl && !hk.shift && !hk.win);
        assert_eq!(hk.vk, 0x20);
        assert_eq!(hk.key_name, "space");
        assert_eq!(hk.to_string(), "alt+space");
    }

    #[test]
    fn parses_ctrl_shift_letter_case_and_space_insensitive() {
        let hk = parse_hotkey(" Ctrl + SHIFT + v ").unwrap();
        assert!(hk.ctrl && hk.shift && !hk.alt);
        assert_eq!(hk.vk, 'V' as u32);
        assert_eq!(hk.to_string(), "ctrl+shift+v");
        // Display round-trips.
        assert_eq!(parse_hotkey(&hk.to_string()).unwrap(), hk);
    }

    #[test]
    fn parses_aliases_digits_and_function_keys() {
        assert_eq!(parse_hotkey("control+9").unwrap().vk, '9' as u32);
        assert_eq!(parse_hotkey("super+f9").unwrap().vk, 0x78);
        assert!(parse_hotkey("super+f9").unwrap().win);
        assert_eq!(parse_hotkey("alt+return").unwrap().key_name, "enter");
        assert_eq!(parse_hotkey("win+escape").unwrap().key_name, "esc");
        assert_eq!(parse_hotkey("ctrl+alt+delete").unwrap().vk, 0x2E);
    }

    #[test]
    fn rejects_invalid_specs() {
        for spec in [
            "",           // empty
            "space",      // no modifier: would hijack typing
            "alt",        // modifier only
            "alt+ctrl",   // modifiers only
            "alt+alt+v",  // duplicate modifier
            "alt+v+b",    // two keys
            "alt+banana", // unknown key
            "alt++v",     // empty token
            "alt+f25",    // out-of-range function key
            "hyper+v",    // unknown modifier name
        ] {
            assert!(parse_hotkey(spec).is_err(), "expected Err for {spec:?}");
        }
    }

    #[test]
    fn autostart_value_is_quoted_path() {
        assert_eq!(
            autostart_value_for_exe(&PathBuf::from(
                r"C:\Program Files\Roventis\RoventisAgent.exe"
            )),
            r#""C:\Program Files\Roventis\RoventisAgent.exe""#
        );
        assert_eq!(
            autostart_value_for_exe(&PathBuf::from("RoventisAgent.exe")),
            r#""RoventisAgent.exe""#
        );
    }

    #[test]
    fn registry_constants_are_the_run_key() {
        assert_eq!(
            RUN_KEY_PATH,
            r"Software\Microsoft\Windows\CurrentVersion\Run"
        );
        assert_eq!(AUTOSTART_VALUE_NAME, "RoventisAgent");
        assert_eq!(TRAY_TOOLTIP, "Vex — Roventis Agent");
    }

    #[test]
    fn menu_ids_map_to_actions() {
        assert_eq!(
            tray_action_from_menu_id(MENU_ID_OPEN),
            Some(TrayAction::Open)
        );
        assert_eq!(tray_action_from_menu_id(MENU_ID_PET), Some(TrayAction::Pet));
        assert_eq!(
            tray_action_from_menu_id(MENU_ID_MUTE),
            Some(TrayAction::Mute)
        );
        assert_eq!(
            tray_action_from_menu_id(MENU_ID_QUIT),
            Some(TrayAction::Quit)
        );
        assert_eq!(tray_action_from_menu_id(0), None);
        assert_eq!(tray_action_from_menu_id(99), None);
    }

    #[cfg(not(windows))]
    #[test]
    fn non_windows_stubs_are_honest() {
        assert!(start_hotkey("alt+space", Box::new(|| {})).is_err());
        assert!(start_tray(Box::new(|_| {})).is_err());
        assert!(set_start_with_windows(true).is_err());
        assert!(autostart_command().is_err());
        assert!(!start_with_windows_enabled());
        assert!(hide_window(1).is_err());
        assert!(show_window(1).is_err());
        assert!(!is_window_visible(1));
        // Parse errors still surface before the platform error.
        assert!(start_hotkey("banana", Box::new(|| {})).is_err());
    }
}
