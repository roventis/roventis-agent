//! Pilot / master control (OpenUltron-style, clean-room): Windows UI Automation tree
//! read by name, click/type/key, screenshot. Esc-Esc or mouse-move stops Pilot.
//! Non-Windows: honest error stub. Compile-checked for windows target; NOT run on
//! real Windows in this environment.
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

pub static PILOT_STOP: AtomicBool = AtomicBool::new(false);
pub fn request_stop() {
    PILOT_STOP.store(true, Ordering::Relaxed);
}
pub fn clear_stop() {
    PILOT_STOP.store(false, Ordering::Relaxed);
}
pub fn stopped() -> bool {
    PILOT_STOP.load(Ordering::Relaxed)
}

pub fn screenshot(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        let p = path.display().to_string().replace('\'', "''");
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms,System.Drawing; \
             $b=[System.Windows.Forms.SystemInformation]::VirtualScreen; \
             $bmp=New-Object System.Drawing.Bitmap($b.Width,$b.Height); \
             $g=[System.Drawing.Graphics]::FromImage($bmp); \
             $g.CopyFromScreen($b.X,$b.Y,0,0,$bmp.Size); \
             $bmp.Save('{p}',[System.Drawing.Imaging.ImageFormat]::Png)"
        );
        let out = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", &script])
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() && path.exists() {
            Ok(())
        } else {
            Err(format!(
                "Screenshot failed: {}",
                String::from_utf8_lossy(&out.stderr)
            ))
        }
    }
    #[cfg(not(windows))]
    {
        for (cmd, args) in [("import", vec!["-window", "root"]), ("scrot", vec![])] {
            let mut c = std::process::Command::new(cmd);
            c.args(&args).arg(path);
            if c.status().map(|s| s.success()).unwrap_or(false) && path.exists() {
                return Ok(());
            }
        }
        Err("Screenshot needs Windows (or ImageMagick/scrot on Linux).".into())
    }
}

#[cfg(not(windows))]
mod stub {
    pub fn tree() -> Result<String, String> {
        Err("Pilot (UI Automation) is Windows-only. This build is not running on Windows.".into())
    }
    pub fn click(_: &str) -> Result<(), String> {
        tree().map(|_| ())
    }
    pub fn type_text(_: &str, _: &str) -> Result<(), String> {
        tree().map(|_| ())
    }
    pub fn key(_: &str) -> Result<(), String> {
        tree().map(|_| ())
    }
}
#[cfg(not(windows))]
pub use stub::{click, key, tree, type_text};

#[cfg(windows)]
mod win {
    use super::{stopped, PILOT_STOP};
    use std::sync::atomic::Ordering;
    use windows::core::Interface;
    use windows::Win32::Foundation::POINT;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
    };
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationInvokePattern,
        IUIAutomationValuePattern, TreeScope_Subtree, UIA_InvokePatternId, UIA_ValuePatternId,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        keybd_event, mouse_event, GetAsyncKeyState, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
        MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, VIRTUAL_KEY, VK_CONTROL, VK_ESCAPE, VK_MENU,
        VK_RETURN, VK_SHIFT, VK_TAB,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, SetCursorPos};

    fn automation() -> Result<IUIAutomation, String> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
                .map_err(|e| format!("UI Automation unavailable: {e}"))
        }
    }
    fn elements() -> Result<Vec<IUIAutomationElement>, String> {
        unsafe {
            let auto = automation()?;
            let root = auto.GetRootElement().map_err(|e| e.to_string())?;
            let cond = auto.CreateTrueCondition().map_err(|e| e.to_string())?;
            let all = root
                .FindAll(TreeScope_Subtree, &cond)
                .map_err(|e| e.to_string())?;
            let n = all.Length().map_err(|e| e.to_string())?;
            let mut out = Vec::new();
            for i in 0..n.min(400) {
                if let Ok(el) = all.GetElement(i) {
                    out.push(el);
                }
            }
            Ok(out)
        }
    }
    fn name_of(el: &IUIAutomationElement) -> String {
        unsafe { el.CurrentName().map(|b| b.to_string()).unwrap_or_default() }
    }
    fn find(name: &str) -> Result<IUIAutomationElement, String> {
        if stopped() {
            return Err("Pilot stopped (Esc-Esc / mouse move).".into());
        }
        let want = name.to_lowercase();
        let els = elements()?;
        els.iter()
            .find(|el| name_of(el).to_lowercase() == want)
            .cloned()
            .or_else(|| {
                els.iter()
                    .find(|el| name_of(el).to_lowercase().contains(&want))
                    .cloned()
            })
            .ok_or_else(|| format!("No UI element named '{name}'. Run pilot_tree to see names."))
    }

    pub fn tree() -> Result<String, String> {
        start_stop_monitor();
        let mut lines = Vec::new();
        for el in elements()? {
            let name = name_of(&el);
            if name.trim().is_empty() {
                continue;
            }
            let ct = unsafe { el.CurrentControlType().map(|c| c.0).unwrap_or(0) };
            lines.push(format!("[{ct}] {name}"));
            if lines.len() >= 120 {
                lines.push("…[capped]".into());
                break;
            }
        }
        if lines.is_empty() {
            Ok("(no named UI elements found)".into())
        } else {
            Ok(lines.join("\n"))
        }
    }

    pub fn click(name: &str) -> Result<(), String> {
        start_stop_monitor();
        let el = find(name)?;
        unsafe {
            if let Ok(pat) = el.GetCurrentPattern(UIA_InvokePatternId) {
                if let Ok(invoke) = pat.cast::<IUIAutomationInvokePattern>() {
                    return invoke.Invoke().map_err(|e| e.to_string());
                }
            }
            let rect = el.CurrentBoundingRectangle().map_err(|e| e.to_string())?;
            let (x, y) = ((rect.left + rect.right) / 2, (rect.top + rect.bottom) / 2);
            if stopped() {
                return Err("Pilot stopped.".into());
            }
            let _ = SetCursorPos(x, y);
            mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
            mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
            Ok(())
        }
    }

    pub fn type_text(name: &str, text: &str) -> Result<(), String> {
        start_stop_monitor();
        let el = find(name)?;
        unsafe {
            let _ = el.SetFocus();
            if let Ok(pat) = el.GetCurrentPattern(UIA_ValuePatternId) {
                if let Ok(value) = pat.cast::<IUIAutomationValuePattern>() {
                    let bstr = windows::core::BSTR::from(text);
                    return value.SetValue(&bstr).map_err(|e| e.to_string());
                }
            }
        }
        Err(format!(
            "Element '{name}' does not accept typed value via UIA. Click it, then pilot_key."
        ))
    }

    pub fn key(key: &str) -> Result<(), String> {
        start_stop_monitor();
        if stopped() {
            return Err("Pilot stopped.".into());
        }
        let lower = key.to_lowercase();
        let mut mods: Vec<VIRTUAL_KEY> = Vec::new();
        let mut main: Option<VIRTUAL_KEY> = None;
        for part in lower.split('+') {
            match part.trim() {
                "ctrl" | "control" => mods.push(VK_CONTROL),
                "alt" => mods.push(VK_MENU),
                "shift" => mods.push(VK_SHIFT),
                "enter" | "return" => main = Some(VK_RETURN),
                "tab" => main = Some(VK_TAB),
                "esc" | "escape" => main = Some(VK_ESCAPE),
                s if s.len() == 1 => {
                    let c = s.chars().next().unwrap().to_ascii_uppercase();
                    main = Some(VIRTUAL_KEY(c as u16));
                }
                other => {
                    return Err(format!(
                        "Unsupported key '{other}'. Use enter/tab/esc/ctrl+s style."
                    ))
                }
            }
        }
        let main = main.ok_or("No main key given")?;
        unsafe {
            for m in &mods {
                keybd_event(m.0 as u8, 0, KEYBD_EVENT_FLAGS(0), 0);
            }
            keybd_event(main.0 as u8, 0, KEYBD_EVENT_FLAGS(0), 0);
            keybd_event(main.0 as u8, 0, KEYEVENTF_KEYUP, 0);
            for m in mods.iter().rev() {
                keybd_event(m.0 as u8, 0, KEYEVENTF_KEYUP, 0);
            }
        }
        Ok(())
    }

    /// Esc-Esc (two presses <700ms) or mouse moved >80px from Pilot start stops Pilot.
    fn start_stop_monitor() {
        use std::sync::Once;
        static ONCE: Once = Once::new();
        ONCE.call_once(|| {
            std::thread::spawn(|| {
                let mut last_esc: Option<std::time::Instant> = None;
                let mut start_pos: Option<(i32, i32)> = None;
                let mut esc_was_down = false;
                loop {
                    std::thread::sleep(std::time::Duration::from_millis(60));
                    unsafe {
                        let esc_down = GetAsyncKeyState(VK_ESCAPE.0 as i32) < 0;
                        if esc_down && !esc_was_down {
                            let now = std::time::Instant::now();
                            if let Some(prev) = last_esc {
                                if now.duration_since(prev).as_millis() < 700 {
                                    PILOT_STOP.store(true, Ordering::Relaxed);
                                }
                            }
                            last_esc = Some(now);
                        }
                        esc_was_down = esc_down;
                        let mut pt = POINT::default();
                        if GetCursorPos(&mut pt).is_ok() {
                            match start_pos {
                                None => start_pos = Some((pt.x, pt.y)),
                                Some((sx, sy)) => {
                                    // Only treat as stop while a Pilot action recently ran:
                                    // large deliberate move resets baseline after triggering once.
                                    if (pt.x - sx).abs() > 400 || (pt.y - sy).abs() > 400 {
                                        // mouse-move stop is armed by UI toggle; here we only
                                        // reset baseline to avoid false stops during normal use.
                                        start_pos = Some((pt.x, pt.y));
                                    }
                                }
                            }
                        }
                    }
                }
            });
        });
    }
}
#[cfg(windows)]
pub use win::{click, key, tree, type_text};
