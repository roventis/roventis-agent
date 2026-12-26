//! Design System v9 (clean friendly, light/auto/custom accent) tokens + UI language strings (EN/Hindi/Kannada/Portuguese).
//! Rust resolves tokens; Slint `Theme` global renders them. 60fps-minded:
//! animations are opacity/transform only, 120-260ms, reduced-motion = 0ms.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tokens {
    pub bg: (u8, u8, u8),
    pub surface: (u8, u8, u8),
    pub raised: (u8, u8, u8),
    pub overlay: (u8, u8, u8),
    pub hover: (u8, u8, u8),
    pub border: (u8, u8, u8),
    pub text: (u8, u8, u8),
    pub muted: (u8, u8, u8),
    pub faint: (u8, u8, u8),
    pub accent: (u8, u8, u8),
    pub accent_hover: (u8, u8, u8),
    pub light: bool,
}

/// True when the OS prefers light apps (Windows registry / GTK_THEME hint).
pub fn system_light() -> bool {
    #[cfg(windows)]
    {
        if let Ok(out) = std::process::Command::new("reg")
            .args([
                "query",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
                "/v",
                "AppsUseLightTheme",
            ])
            .output()
        {
            return String::from_utf8_lossy(&out.stdout).contains("0x1");
        }
        false
    }
    #[cfg(not(windows))]
    {
        std::env::var("GTK_THEME")
            .map(|v| v.to_lowercase().contains("light"))
            .unwrap_or(false)
    }
}

pub fn parse_hex(s: &str) -> Option<(u8, u8, u8)> {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 {
        return None;
    }
    Some((
        u8::from_str_radix(&h[0..2], 16).ok()?,
        u8::from_str_radix(&h[2..4], 16).ok()?,
        u8::from_str_radix(&h[4..6], 16).ok()?,
    ))
}
fn lighten(c: (u8, u8, u8)) -> (u8, u8, u8) {
    let f = |v: u8| (v as u16 + (255 - v as u16) / 5) as u8;
    (f(c.0), f(c.1), f(c.2))
}

/// Plain-language error + fix action (v9 friendly errors).
pub fn plain_error(raw: &str) -> String {
    let r = raw.to_lowercase();
    if r.contains("connection refused") || r.contains("connect") {
        format!("Could not reach the local model. Fix: open Models, start the runner, then try again. ({raw})")
    } else if r.contains("timed out") || r.contains("timeout") {
        format!("That took too long and was stopped. Fix: try again, or pick a smaller/faster model in Models. ({raw})")
    } else if r.contains("permission") || r.contains("denied") {
        format!("Permission was denied. Fix: check the folder is inside your workspace, or approve the action. ({raw})")
    } else if r.contains("not found") || r.contains("no such file") {
        format!("Something was not found. Fix: check the path/name, then try again. ({raw})")
    } else {
        format!("Something went wrong. Fix: try again; if it repeats, open Dashboard > Run diagnostics. ({raw})")
    }
}

pub fn theme_tokens(variant: &str, accent: &str) -> Tokens {
    let variant = if variant == "auto" {
        if system_light() {
            "daylight"
        } else {
            "midnight"
        }
    } else {
        variant
    };
    let light = variant == "daylight";
    let (bg, surface, raised, overlay, hover, border, text, muted, faint) = match variant {
        "graphite" => (
            (16, 17, 20),
            (24, 25, 30),
            (33, 34, 41),
            (40, 41, 50),
            (48, 50, 60),
            (58, 60, 72),
            (242, 244, 248),
            (175, 182, 198),
            (135, 143, 160),
        ),
        "abyss" => (
            (4, 6, 14),
            (8, 12, 24),
            (13, 19, 36),
            (18, 26, 48),
            (26, 36, 62),
            (42, 56, 92),
            (240, 244, 255),
            (170, 182, 214),
            (128, 144, 184),
        ),
        "ember" => (
            (14, 9, 9),
            (22, 15, 15),
            (32, 22, 22),
            (42, 28, 28),
            (52, 36, 36),
            (74, 50, 50),
            (250, 242, 240),
            (210, 188, 182),
            (168, 142, 136),
        ),
        "daylight" => (
            (244, 246, 250),
            (255, 255, 255),
            (238, 241, 247),
            (255, 255, 255),
            (232, 236, 244),
            (208, 215, 228),
            (22, 27, 40),
            (74, 84, 104),
            (104, 114, 134),
        ),
        _ => (
            (8, 9, 13),
            (15, 17, 23),
            (22, 25, 35),
            (28, 32, 46),
            (35, 41, 58),
            (46, 53, 73),
            (242, 244, 248),
            (166, 174, 194),
            (135, 143, 160),
        ),
    };
    let custom = parse_hex(accent);
    let (accent, accent_hover) = match accent {
        "violet" => ((124, 108, 240), (151, 139, 245)),
        "emerald" => ((47, 176, 124), (63, 201, 143)),
        "gold" => ((217, 164, 65), (232, 184, 92)),
        "frost" => ((92, 164, 240), (125, 186, 248)),
        _ => ((229, 72, 77), (242, 85, 90)), // crimson
    };
    let (accent, accent_hover) = match custom {
        Some(c) => (c, lighten(c)),
        None => (accent, accent_hover),
    };
    Tokens {
        bg,
        surface,
        raised,
        overlay,
        hover,
        border,
        text,
        muted,
        faint,
        accent,
        accent_hover,
        light,
    }
}

/// Animation duration ms by speed setting; reduced-motion always wins.
pub fn anim_ms(speed: &str, reduced_motion: bool, performance: bool) -> u64 {
    if reduced_motion || performance || speed == "off" {
        0
    } else {
        match speed {
            "reduced" => 90,
            "lively" => 320,
            _ => 200, // normal
        }
    }
}

pub fn font_px(size: &str) -> f32 {
    match size {
        "small" => 12.0,
        "large" => 15.0,
        _ => 13.0,
    }
}

/// Main UI labels. Keys stable; missing translation falls back to English.
pub fn label(lang: &str, key: &str) -> &'static str {
    let table: &[(&str, &str, &str, &str, &str)] = &[
        // key, en, hi, kn, pt
        ("new_chat", "New chat", "नई चैट", "ಹೊಸ ಚಾಟ್", "Nova conversa"),
        ("send", "Send", "भेजें", "ಕಳುಹಿಸಿ", "Enviar"),
        ("settings", "Settings", "सेटिंग्स", "ಸೆಟ್ಟಿಂಗ್‌ಗಳು", "Configurações"),
        ("models", "Models", "मॉडल", "ಮಾದರಿಗಳು", "Modelos"),
        ("dashboard", "Dashboard", "डैशबोर्ड", "ಡ್ಯಾಶ್‌ಬೋರ್ಡ್", "Painel"),
        ("commands", "Commands", "कमांड", "ಆಜ್ಞೆಗಳು", "Comandos"),
        ("help", "Help", "मदद", "ಸಹಾಯ", "Ajuda"),
        (
            "search_sessions",
            "Search sessions…",
            "सत्र खोजें…",
            "ಸೆಷನ್ ಹುಡುಕಿ…",
            "Buscar sessões…",
        ),
        (
            "message_hint",
            "Message Vex…",
            "Vex को संदेश…",
            "Vex ಗೆ ಸಂದೇಶ…",
            "Mensagem para Vex…",
        ),
        ("ready", "Ready", "तैयार", "ಸಿದ್ಧ", "Pronto"),
        (
            "appearance",
            "APPEARANCE + ANIMATION",
            "दिखावट + एनिमेशन",
            "ಗೋಚರತೆ + ಅನಿಮೇಷನ್",
            "APARÊNCIA + ANIMAÇÃO",
        ),
    ];
    for (k, en, hi, kn, pt) in table {
        if *k == key {
            return match lang {
                "hi" => hi,
                "kn" => kn,
                "pt" => pt,
                _ => en,
            };
        }
    }
    "?"
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tokens_variants() {
        assert_ne!(
            theme_tokens("midnight", "crimson").bg,
            theme_tokens("abyss", "crimson").bg
        );
        assert_eq!(theme_tokens("midnight", "violet").accent, (124, 108, 240));
        assert_eq!(theme_tokens("bogus", "bogus").accent, (229, 72, 77));
    }
    #[test]
    fn anim_reduced_wins() {
        assert_eq!(anim_ms("lively", true, false), 0);
        assert_eq!(anim_ms("lively", false, true), 0);
        assert_eq!(anim_ms("off", false, false), 0);
        assert_eq!(anim_ms("normal", false, false), 200);
    }
    #[test]
    fn labels_all_languages() {
        for lang in ["en", "hi", "kn", "pt"] {
            for key in ["new_chat", "send", "settings", "models", "dashboard"] {
                assert_ne!(label(lang, key), "?", "{lang}/{key}");
            }
        }
        assert_eq!(label("kn", "send"), "ಕಳುಹಿಸಿ");
        assert_eq!(label("xx", "send"), "Send");
    }
}

#[cfg(test)]
mod tests_v9 {
    use super::*;
    fn lum(c: (u8, u8, u8)) -> f64 {
        let f = |v: u8| {
            let x = v as f64 / 255.0;
            if x <= 0.03928 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * f(c.0) + 0.7152 * f(c.1) + 0.0722 * f(c.2)
    }
    fn ratio(a: (u8, u8, u8), b: (u8, u8, u8)) -> f64 {
        let (l1, l2) = (lum(a), lum(b));
        (l1.max(l2) + 0.05) / (l1.min(l2) + 0.05)
    }
    #[test]
    fn all_themes_aa_text() {
        for v in ["midnight", "graphite", "abyss", "ember", "daylight"] {
            let t = theme_tokens(v, "crimson");
            assert!(ratio(t.text, t.bg) >= 7.0, "{v} text");
            assert!(ratio(t.muted, t.bg) >= 4.5, "{v} muted");
        }
    }
    #[test]
    fn daylight_light_and_custom_accent() {
        assert!(theme_tokens("daylight", "crimson").light);
        assert_eq!(theme_tokens("midnight", "#3366FF").accent, (51, 102, 255));
        assert_eq!(parse_hex("bogus"), None);
    }
    #[test]
    fn plain_errors_have_fix() {
        assert!(plain_error("connection refused").contains("Fix:"));
        assert!(plain_error("timed out").contains("Models"));
    }
}
