//! Design System v8 tokens + UI language strings (EN/Hindi/Kannada/Portuguese).
//! Rust resolves tokens; Slint `Theme` global renders them. 60fps-minded:
//! animations are opacity/transform only, 120-260ms, reduced-motion = 0ms.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tokens {
    pub bg: (u8, u8, u8),
    pub surface: (u8, u8, u8),
    pub raised: (u8, u8, u8),
    pub accent: (u8, u8, u8),
    pub accent_hover: (u8, u8, u8),
}

pub fn theme_tokens(variant: &str, accent: &str) -> Tokens {
    let (bg, surface, raised) = match variant {
        "graphite" => ((16, 17, 20), (24, 25, 30), (33, 34, 41)),
        "abyss" => ((4, 6, 14), (8, 12, 24), (13, 19, 36)),
        "ember" => ((14, 9, 9), (22, 15, 15), (32, 22, 22)),
        _ => ((8, 9, 13), (15, 17, 23), (22, 25, 35)), // midnight
    };
    let (accent, accent_hover) = match accent {
        "violet" => ((124, 108, 240), (151, 139, 245)),
        "emerald" => ((47, 176, 124), (63, 201, 143)),
        "gold" => ((217, 164, 65), (232, 184, 92)),
        "frost" => ((92, 164, 240), (125, 186, 248)),
        _ => ((229, 72, 77), (242, 85, 90)), // crimson
    };
    Tokens {
        bg,
        surface,
        raised,
        accent,
        accent_hover,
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
