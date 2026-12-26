//! Roventis Agent — native Slint GUI (no WebView2/Electron/localhost).
#![cfg_attr(windows, windows_subsystem = "windows")]
use roventis_agent::agent::{self, Agent, Event};
use roventis_agent::config::Config;
use roventis_agent::llm::LlmClient;
use roventis_agent::storage::SessionStore;
use slint::{Model, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};

slint::slint! {
#[edition = "1.19"]
import { LineEdit, TextEdit, ComboBox, ListView, ScrollView, Palette } from "std-widgets.slint";

export struct ChatMsg { role: string, text: string }

// ===== Design System v8 — theme tokens (Rust: src/appearance.rs) =====
export global Theme {
    in-out property <color> accent: #E5484D;
    in-out property <color> accent-hover: #F2555A;
    in-out property <color> bg: #08090D;
    in-out property <color> surface: #0F1117;
    in-out property <color> raised: #161923;
    in-out property <color> overlay: #1C202E;
    in-out property <color> hover: #23293A;
    in-out property <color> border: #2E3549;
    in-out property <color> text: #F2F4F8;
    in-out property <color> muted: #A6AEC2;
    in-out property <color> faint: #878FA0;
    in-out property <bool> light: false;
    in-out property <duration> anim: 200ms;
    in-out property <bool> compact: false;
    in-out property <bool> perf: false;
    in-out property <string> orb-style: "classic";
}

// ===== Roventis Design System v7 — million-dollar desktop polish =====
// Tokens: bg #08090D · surface Theme.surface · raised Theme.raised · overlay Theme.overlay
// border Theme.border · hairline Theme.border · text Theme.text · muted Theme.muted · faint Theme.faint
// accent #E5484D (primary/active only) · violet #7C6CF0 (rare) · success #3FB68B · warn #E8A33D
// Radius 8/10/12/16 (concentric: outer = inner + padding) · 4pt spacing rhythm
// Type 11/12/13/14/16/20/24/28, weights 400/600/700 · motion 120-220ms ease-out, press 0.96 feel
// Icons: custom 24px stroke set (1.8 stroke, round caps), drawn as Slint Paths — no emoji.

// Custom stroke icon set. One consistent grid/stroke for every glyph.
component Icon inherits Rectangle {
    in property <string> name;
    in property <color> tint: Theme.muted;
    width: 16px; height: 16px;
    property <string> d:
        root.name == "chat" ? "M4 5h16v11H9l-5 4z"
        : root.name == "monitor" ? "M3 5h18v11H3z M9 20h6 M12 16v4"
        : root.name == "code" ? "M8 6l-6 6 6 6 M16 6l6 6-6 6"
        : root.name == "globe" ? "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18 M3 12h18 M12 3c3 3.5 3 14.5 0 18 M12 3c-3 3.5-3 14.5 0 18"
        : root.name == "crosshair" ? "M12 5a7 7 0 1 0 0 14 7 7 0 0 0 0-14 M12 2v4 M12 18v4 M2 12h4 M18 12h4 M12 11h.01"
        : root.name == "agents" ? "M6 4a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5 M18 4a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5 M12 15a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5 M8.5 6h7 M7.5 8.5l3 5 M16.5 8.5l-3 5"
        : root.name == "cube" ? "M12 3l8 4.5v9L12 21l-8-4.5v-9z M4 7.5l8 4.5 8-4.5 M12 12v9"
        : root.name == "grid" ? "M4 4h7v7H4z M13 4h7v7h-7z M4 13h7v7H4z M13 13h7v7h-7z"
        : root.name == "command" ? "M9 9V6a3 3 0 1 0-3 3h3v6H6a3 3 0 1 0 3 3v-3h6v3a3 3 0 1 0 3-3h-3V9h3a3 3 0 1 0-3-3v3z"
        : root.name == "help" ? "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18 M9.5 9.5A2.5 2.5 0 1 1 12 12v2 M12 17.5h.01"
        : root.name == "plus" ? "M12 5v14 M5 12h14"
        : root.name == "search" ? "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14 M16.5 16.5L21 21"
        : root.name == "settings" ? "M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6 M12 2v3 M12 19v3 M2 12h3 M19 12h3 M4.9 4.9l2.1 2.1 M17 17l2.1 2.1 M19.1 4.9L17 7 M7 17l-2.1 2.1"
        : root.name == "trash" ? "M4 7h16 M9 7V4h6v3 M6 7l1 13h10l1-13 M10 11v6 M14 11v6"
        : root.name == "mic" ? "M12 3a3 3 0 0 1 3 3v6a3 3 0 0 1-6 0V6a3 3 0 0 1 3-3 M5 11a7 7 0 0 0 14 0 M12 18v3"
        : root.name == "stop" ? "M7 7h10v10H7z"
        : root.name == "send" ? "M22 2L11 13 M22 2l-7 20-4-9-9-4z"
        : root.name == "attach" ? "M20 12l-8 8a5 5 0 0 1-7-7l8-8a3.5 3.5 0 0 1 5 5l-8 8a1.8 1.8 0 0 1-2.5-2.5l7-7"
        : root.name == "check" ? "M4 12.5l5 5L20 6.5"
        : root.name == "x" ? "M6 6l12 12 M18 6L6 18"
        : root.name == "shield" ? "M12 3l7 3v6c0 4.5-3 7.5-7 9-4-1.5-7-4.5-7-9V6z M9 12l2 2 4-4"
        : root.name == "download" ? "M12 4v11 M6 10l6 6 6-6 M4 20h16"
        : root.name == "refresh" ? "M20 12a8 8 0 1 1-2.3-5.6 M20 3v5h-5"
        : root.name == "bolt" ? "M13 2L4 14h6l-1 8 9-12h-6z"
        : root.name == "spark" ? "M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8z"
        : root.name == "clock" ? "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18 M12 7v5l3 2"
        : root.name == "sliders" ? "M5 7h14 M5 12h14 M5 17h14 M9 5v4 M15 10v4 M8 15v4"
        : root.name == "star" ? "M12 3l2.7 5.6 6.1.9-4.4 4.3 1 6.1-5.4-2.9-5.4 2.9 1-6.1L3.2 9.5l6.1-.9z"
        : root.name == "play" ? "M7 4l13 8-13 8z"
        : root.name == "pause" ? "M7 4h4v16H7z M13 4h4v16h-4z"
        : root.name == "eye" ? "M2 12s3.5-6 10-6 10 6 10 6-3.5 6-10 6-10-6-10-6 M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6"
        : root.name == "bell" ? "M6 16v-5a6 6 0 0 1 12 0v5l1.5 3h-15z M10 21a2.2 2.2 0 0 0 4 0"
        : root.name == "wrench" ? "M14.5 6.5a4 4 0 0 1 5.6-3.6l-3 3 1.4 2.8 3.4-.6a4 4 0 0 1-5.4 3.4L7 21a2 2 0 0 1-2.8-2.8l9.3-9.3a4 4 0 0 1 1-2.4z"
        : root.name == "layers" ? "M12 3l9 5-9 5-9-5z M3 13l9 5 9-5"
        : root.name == "folder" ? "M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"
        : "M12 12h.01";
    Path {
        width: parent.width; height: parent.height;
        viewbox-width: 24; viewbox-height: 24;
        commands: root.d;
        stroke: root.tint; stroke-width: 1.8px;
        stroke-line-cap: round; stroke-line-join: round;
        fill: transparent;
    }
}

// Roventis logo mark — orb in a rounded tile (sidebar brand, about, pet).
component LogoMark inherits Rectangle {
    in property <length> size: 36px;
    width: root.size; height: root.size; border-radius: root.size * 0.28;
    background: @linear-gradient(135deg, Theme.overlay, Theme.surface);
    border-width: 1px; border-color: Theme.border;
    Rectangle {
        width: parent.width * 0.62; height: self.width;
        x: (parent.width - self.width) / 2; y: (parent.height - self.height) / 2;
        border-radius: self.width / 2; background: transparent;
        border-width: 1px; border-color: #E5484D88;
    }
    Rectangle {
        width: parent.width * 0.34; height: self.width;
        x: (parent.width - self.width) / 2; y: (parent.height - self.height) / 2;
        border-radius: self.width / 2; background: Theme.accent;
        Rectangle {
            width: parent.width * 0.42; height: self.width;
            x: parent.width * 0.16; y: parent.height * 0.12;
            border-radius: self.width / 2; background: #FFFFFF40;
        }
    }
    Rectangle {
        width: parent.width * 0.11; height: self.width;
        x: parent.width * 0.74; y: parent.height * 0.14;
        border-radius: self.width / 2; background: #A79DF5;
    }
}

component GlassBtn inherits Rectangle {
    in property <string> label;
    in property <string> icon: "";
    in property <bool> primary: false;
    in property <bool> danger: false;
    in property <bool> enabled: true;
    callback clicked();
    height: 40px; border-radius: 10px;
    background: !root.enabled ? Theme.raised
        : root.primary ? (ta.pressed ? Theme.accent : ta.has-hover ? Theme.accent-hover : Theme.accent)
        : root.danger ? (ta.pressed ? #46222A : ta.has-hover ? #3A1D22 : #2A171C)
        : ta.pressed ? Theme.raised : ta.has-hover ? Theme.hover : Theme.raised;
    border-width: 1px;
    border-color: root.primary ? Theme.accent-hover : root.danger ? #5C2B33 : ta.has-hover ? Theme.border : Theme.border;
    drop-shadow-blur: root.primary && root.enabled ? 14px : 0px;
    drop-shadow-color: #E5484D40; drop-shadow-offset-y: 3px;
    animate background, border-color { duration: 120ms; easing: ease-out; }
    HorizontalLayout {
        alignment: center; spacing: 7px;
        if root.icon != "": VerticalLayout { alignment: center;
            Icon { name: root.icon; width: 15px; height: 15px;
                   tint: !root.enabled ? Theme.faint : root.primary ? #FFFFFF : root.danger ? #F08A8E : Theme.muted; } }
        Text { text: root.label;
               color: !root.enabled ? Theme.faint : root.primary ? #FFFFFF : root.danger ? #F08A8E : Theme.text;
               font-size: 13px; font-weight: 600; vertical-alignment: center; }
    }
    ta := TouchArea { enabled: root.enabled; mouse-cursor: pointer;
                      clicked => { root.clicked(); } }
}

component IconBtn inherits Rectangle {
    in property <string> icon;
    in property <bool> danger: false;
    callback clicked();
    width: 38px; height: 38px; border-radius: 9px;
    background: ta.pressed ? Theme.raised : ta.has-hover ? Theme.hover : transparent;
    border-width: 1px; border-color: ta.has-hover ? Theme.border : transparent;
    animate background, border-color { duration: 120ms; easing: ease-out; }
    Icon { name: root.icon; width: 16px; height: 16px;
           x: (parent.width - self.width) / 2; y: (parent.height - self.height) / 2;
           tint: root.danger && ta.has-hover ? #F08A8E : ta.has-hover ? Theme.text : Theme.muted; }
    ta := TouchArea { mouse-cursor: pointer; clicked => { root.clicked(); } }
}

component Switch inherits HorizontalLayout {
    in-out property <bool> checked;
    in property <string> label;
    callback toggled(bool);
    spacing: 10px; height: 28px;
    Rectangle {
        width: 40px; height: 22px; y: 3px; border-radius: 11px;
        background: root.checked ? (ta.has-hover ? Theme.accent-hover : Theme.accent) : (ta.has-hover ? Theme.border : Theme.border);
        border-width: 1px; border-color: root.checked ? Theme.accent-hover : Theme.border;
        animate background { duration: 150ms; easing: ease-out; }
        Rectangle {
            width: 16px; height: 16px; border-radius: 8px; background: #FFFFFF;
            x: root.checked ? 21px : 3px; y: 2px;
            drop-shadow-blur: 4px; drop-shadow-color: #00000066; drop-shadow-offset-y: 1px;
            animate x { duration: 160ms; easing: ease-out; }
        }
        ta := TouchArea { mouse-cursor: pointer;
            clicked => { root.checked = !root.checked; root.toggled(root.checked); } }
    }
    Text { text: root.label; color: Theme.text; font-size: 13px; vertical-alignment: center; }
}

component Pill inherits Rectangle {
    in property <string> label;
    in property <string> icon: "";
    in property <bool> active;
    in property <bool> compact: false;
    callback clicked();
    height: root.compact ? 32px : 38px; border-radius: 8px;
    background: root.active ? #232936 : ta.pressed ? Theme.raised : ta.has-hover ? Theme.overlay : transparent;
    border-width: 1px;
    border-color: root.active ? Theme.border : ta.has-hover ? Theme.border : transparent;
    animate background, border-color { duration: 120ms; easing: ease-out; }
    if root.active: Rectangle {
        x: 10px; y: parent.height - 3px; width: parent.width - 20px; height: 2px;
        border-radius: 1px; background: Theme.accent;
    }
    HorizontalLayout {
        padding-left: root.compact ? 7px : 9px; padding-right: root.compact ? 7px : 9px;
        spacing: 6px; alignment: center;
        if root.icon != "": VerticalLayout { alignment: center;
            Icon { name: root.icon; width: 14px; height: 14px;
                   tint: root.active ? Theme.accent-hover : Theme.faint; } }
        Text { text: root.label; color: root.active ? #FFFFFF : Theme.muted;
               font-size: root.compact ? 11px : 13px;
               font-weight: root.active ? 600 : 500; vertical-alignment: center; }
    }
    ta := TouchArea { mouse-cursor: pointer; clicked => { root.clicked(); } }
}

component SectionLabel inherits Text {
    color: Theme.faint; font-size: 11px; font-weight: 700; letter-spacing: 1.4px;
}
component FieldLabel inherits Text {
    color: Theme.muted; font-size: 12px; font-weight: 600;
}
component Divider inherits Rectangle {
    height: 1px; background: Theme.border;
}
component Badge inherits Rectangle {
    in property <string> label;
    in property <string> icon: "";
    height: 22px; border-radius: 7px; background: Theme.overlay;
    border-width: 1px; border-color: Theme.border;
    HorizontalLayout { padding-left: 8px; padding-right: 8px; spacing: 5px;
        if root.icon != "": VerticalLayout { alignment: center;
            Icon { name: root.icon; width: 11px; height: 11px; tint: #3FB68B; } }
        Text { text: root.label; color: Theme.muted; font-size: 11px; font-weight: 600;
               vertical-alignment: center; } }
}

// Modal header: icon chip + title/subtitle + close. One pattern, every modal.
component ModalHeader inherits HorizontalLayout {
    in property <string> icon;
    in property <string> title;
    in property <string> subtitle: "";
    callback close();
    spacing: 12px;
    Rectangle {
        width: 40px; height: 40px; border-radius: 11px;
        background: #2A171C; border-width: 1px; border-color: #5C2B33;
        Icon { name: root.icon; width: 19px; height: 19px; tint: Theme.accent-hover;
               x: (parent.width - self.width) / 2; y: (parent.height - self.height) / 2; }
    }
    VerticalLayout {
        horizontal-stretch: 1; alignment: center; spacing: 1px;
        Text { text: root.title; color: Theme.text; font-size: 19px; font-weight: 700; }
        if root.subtitle != "": Text { text: root.subtitle; color: Theme.faint; font-size: 12px;
                                       overflow: elide; }
    }
    IconBtn { icon: "x"; clicked => { root.close(); } }
}

// ===== v5 Neural Orb HUD (classic mode) =====
// Animated dust-dot orb; state colours/speeds mirror src/v5.rs OrbState.
// Character panel is untouched — this is the classic-HUD alternative.
component NeuralOrb inherits Rectangle {
    in property <string> state: "idle";
    in property <bool> reduced: false;
    in property <bool> show-label: false;
    property <float> phase: 0;
    property <color> core:
        root.state == "listening" || root.state == "done" ? #3FB68B
        : root.state == "thinking-easy" ? #A79DF5
        : root.state == "thinking-normal" ? #7C6CF0
        : root.state == "tool" ? #E8A33D
        : root.state == "speaking" ? #F08A8E
        : root.state == "error" ? #8E2B33
        : root.state == "wake" ? #F2555A
        : #E5484D;
    property <float> speed:
        root.state == "thinking-hard" ? 6.0
        : root.state == "tool" ? 4.5
        : root.state == "thinking-normal" ? 3.2
        : root.state == "wake" ? 3.0
        : root.state == "speaking" ? 2.4
        : root.state == "listening" ? 1.8
        : root.state == "thinking-easy" ? 1.6
        : root.state == "done" ? 1.0
        : root.state == "error" ? 0.4
        : 0.6;
    property <float> radius-f:
        root.state == "thinking-hard" ? 0.88
        : root.state == "wake" ? 0.86
        : root.state == "tool" ? 0.80
        : root.state == "listening" ? 0.78
        : root.state == "speaking" ? 0.76
        : root.state == "thinking-normal" ? 0.74
        : root.state == "done" ? 0.70
        : root.state == "thinking-easy" ? 0.66
        : root.state == "error" ? 0.54
        : 0.62;
    property <length> orb-r: Math.min(root.width, root.height) / 2 * root.radius-f;
    Timer {
        interval: 50ms;
        running: !root.reduced && !Theme.perf;
        triggered => { root.phase = Math.mod(root.phase + root.speed, 360); }
    }
    // halo ring (eases between state radii)
    Rectangle {
        width: root.orb-r * 2.18; height: self.width;
        x: (parent.width - self.width) / 2; y: (parent.height - self.height) / 2;
        border-radius: self.width / 2; background: transparent;
        border-width: 1px; border-color: root.core.with-alpha(0.28);
        animate width, height, x, y { duration: 350ms; easing: ease-out; }
        animate border-color { duration: 300ms; easing: ease-out; }
    }
    Rectangle {
        width: root.orb-r * 1.55; height: self.width;
        x: (parent.width - self.width) / 2; y: (parent.height - self.height) / 2;
        border-radius: self.width / 2;
        background: root.core.with-alpha(0.10);
        animate width, height, x, y { duration: 350ms; easing: ease-out; }
        animate background { duration: 300ms; easing: ease-out; }
    }
    // rings style: extra orbit ring
    if Theme.orb-style == "rings": Rectangle {
        width: root.orb-r * 2.45; height: self.width;
        x: (parent.width - self.width) / 2; y: (parent.height - self.height) / 2;
        border-radius: self.width / 2; background: transparent;
        border-width: 1px; border-color: root.core.with-alpha(0.16);
        animate width, height, x, y { duration: 350ms; easing: ease-out; }
    }
    // outer dust ring, clockwise (hidden in minimal style)
    for i in [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23]: Rectangle {
        property <length> rr: root.orb-r * (0.86 + 0.14 * Math.sin((root.phase * 2 + i * 40) * 1deg));
        width: 3px + Math.mod(i, 3) * 1.5px; height: self.width;
        border-radius: self.width / 2;
        x: parent.width / 2 + rr * Math.cos((root.phase + i * 15) * 1deg) - self.width / 2;
        y: parent.height / 2 + rr * Math.sin((root.phase + i * 15) * 1deg) - self.height / 2;
        background: Theme.orb-style == "minimal" ? transparent : root.core.with-alpha(0.45 + 0.09 * Math.mod(i, 5));
    }
    // inner dust ring, counter-rotating
    for i in [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]: Rectangle {
        property <length> rr: root.orb-r * 0.58;
        width: 2.5px + Math.mod(i, 2) * 1.5px; height: self.width;
        border-radius: self.width / 2;
        x: parent.width / 2 + rr * Math.cos((-root.phase * 0.7 + i * 30) * 1deg) - self.width / 2;
        y: parent.height / 2 + rr * Math.sin((-root.phase * 0.7 + i * 30) * 1deg) - self.height / 2;
        background: Theme.orb-style == "minimal" ? transparent : root.core.with-alpha(0.65);
    }
    // core
    Rectangle {
        width: root.orb-r * 0.92; height: self.width;
        x: (parent.width - self.width) / 2; y: (parent.height - self.height) / 2;
        border-radius: self.width / 2;
        background: root.core.with-alpha(0.88);
        border-width: 1px; border-color: #FFFFFF33;
        animate width, height, x, y { duration: 350ms; easing: ease-out; }
        animate background { duration: 300ms; easing: ease-out; }
        Rectangle {
            width: parent.width * 0.42; height: self.width;
            x: parent.width * 0.18; y: parent.height * 0.14;
            border-radius: self.width / 2; background: #FFFFFF2E;
        }
    }
    if root.show-label: Text {
        text: root.state; color: Theme.muted; font-size: 11px; font-weight: 700;
        letter-spacing: 1.5px; horizontal-alignment: center;
        width: parent.width; y: parent.height - 22px;
    }
}

export component AppWindow inherits Window {
    title: "Roventis Agent";
    icon: @image-url("../assets/icon.png");
    init => {
        Palette.color-scheme = ColorScheme.dark;
    }
    Timer { interval: 400ms; running: true;
            triggered => { Palette.color-scheme = Theme.light ? ColorScheme.light : ColorScheme.dark; } }
    preferred-width: 1280px; preferred-height: 800px;
    min-width: 1280px; min-height: 800px;
    max-width: 1280px; max-height: 800px;
    background: Theme.bg;
    animate background { duration: Theme.anim; easing: ease-out; }
    default-font-size: root.font-px;
    default-font-family: "Segoe UI";
    in-out property <[ChatMsg]> messages;
    in-out property <[string]> sessions;
    in-out property <int> current-session: 0;
    in-out property <string> input-text;
    in-out property <string> mode: "Chat";
    in-out property <string> mode-hint;
    in-out property <string> status: "Ready";
    in-out property <bool> busy: false;
    in-out property <bool> show-settings: false;
    in-out property <string> approval-text;
    in-out property <bool> show-approval: false;
    in-out property <bool> tts: false;
    in-out property <bool> wake: false;
    in-out property <string> char-state: "idle";
    in-out property <string> char-bubble: "I am Vex. Command me.";
    in-out property <string> skill-chip: "";
    in-out property <[string]> skill-names;
    in-out property <string> skill-pick: "Auto skill";
    in-out property <bool> show-setup: false;
    in-out property <string> setup-status: "";
    in-out property <float> setup-progress: 0;
    in-out property <string> update-status: "";
    in-out property <string> update-banner: "";
    in-out property <string> update-last-checked: "";
    callback update-rollback();
    in-out property <bool> pet-enabled: false;
    in-out property <bool> reduced-motion: false;
    in-out property <bool> auto-update: false;
    in-out property <string> set-backend: "lmstudio";
    in-out property <string> set-endpoint;
    in-out property <string> set-model;
    in-out property <string> set-gguf;
    in-out property <string> set-workspace;
    in-out property <bool> set-auto: false;
    in-out property <bool> set-vision: false;
    in-out property <string> set-test-result;
    callback send();
    callback stop();
    callback new-chat();
    callback delete-chat();
    callback select-session(int);
    callback mode-changed(string);
    callback approve(bool);
    callback mic();
    callback screen();
    callback save-settings();
    callback test-connection();
    callback tts-toggled(bool);
    callback wake-toggled(bool);
    callback skill-picked(string);
    callback setup-detect();
    callback setup-download();
    callback setup-pause();
    callback runner-toggle();
    callback update-check();
    callback update-apply();
    callback pet-toggled(bool);
    callback reduced-toggled(bool);
    callback auto-update-toggled(bool);
    callback char-clicked();
    callback open-preview();
    callback suggestion(string);
    in-out property <string> memory-text: "";
    in-out property <string> intensity: "evil";
    in-out property <bool> memory-enabled: true;
    in-out property <bool> muted: false;
    in-out property <bool> start-windows: false;
    in-out property <bool> min-tray: false;
    callback memory-refresh();
    callback memory-undo();
    callback memory-clear();
    callback memory-export();
    callback intensity-picked(string);
    callback voice-preview();
    callback mute-toggled(bool);
    callback memory-toggled(bool);
    callback start-windows-toggled(bool);
    callback min-tray-toggled(bool);
    // v3 detail
    in-out property <bool> show-dashboard: false;
    in-out property <bool> show-palette: false;
    in-out property <bool> show-help: false;
    in-out property <bool> show-onboard: false;
    in-out property <string> dash-text: "";
    in-out property <string> toast: "";
    in-out property <string> palette-query: "";
    in-out property <[string]> palette-items;
    in-out property <string> doc-query: "";
    in-out property <string> sched-title: "";
    in-out property <string> sched-minutes: "60";
    in-out property <string> attach-path: "";
    in-out property <string> session-query: "";
    in-out property <string> reply-stats: "";
    callback dash-refresh();
    callback diagnostics();
    callback doc-search();
    callback export-chat(string);
    callback sched-add();
    callback model-switch();
    callback palette-filter(string);
    callback palette-pick(int);
    callback session-search(string);
    callback attach-file();
    // v5: orb HUD / effort / language
    in-out property <string> orb-state: "idle";
    in-out property <string> orb-label: "Idle";
    in-out property <string> effort: "normal";
    in-out property <string> language: "en";
    in-out property <string> hud-mode: "classic";
    in-out property <string> routines-text: "";
    callback effort-picked(string);
    callback language-picked(string);
    callback hud-picked(string);
    callback vex-skin(string);
    callback vex-emote(string);
    callback onboard-done();
    // v6 easy model selection + advanced
    in-out property <bool> show-models: false;
    in-out property <[string]> model-rows;
    in-out property <string> model-query: "";
    in-out property <string> model-status: "";
    in-out property <string> model-path-input: "";
    in-out property <string> load-preset: "balanced";
    in-out property <string> context-meter: "";
    in-out property <string> perf-overlay: "";
    callback models-refresh(string);
    callback model-pick(int);
    callback model-fav(int);
    callback model-add-path();
    callback model-catalog(int);
    callback load-preset-picked(string);
    callback profile-save();
    callback profile-pick(int);
    callback model-unload();
    callback model-test();
    callback template-pick(int);
    // v8 Obscura browser engine
    in-out property <string> browser-engine: "auto";
    in-out property <string> obscura-path: "";
    in-out property <bool> obscura-stealth: false;
    in-out property <string> obscura-proxy: "";
    in-out property <string> obscura-status: "";
    callback obscura-download();
    callback obscura-test();
    callback obscura-refresh();
    // v8 appearance / advanced options + i18n labels
    in-out property <string> theme-variant: "midnight";
    in-out property <string> accent-name: "crimson";
    in-out property <string> density: "comfortable";
    in-out property <string> font-size-name: "medium";
    in-out property <length> font-px: 13px;
    in-out property <string> anim-speed: "normal";
    in-out property <bool> sidebar-collapsed: false;
    in-out property <string> orb-style-name: "classic";
    in-out property <bool> performance-mode: false;
    in-out property <string> ui-language: "en";
    in-out property <string> lbl-new-chat: "New chat";
    in-out property <string> lbl-send: "Send";
    in-out property <string> lbl-settings: "Settings";
    in-out property <string> lbl-models: "Models";
    in-out property <string> lbl-dashboard: "Dashboard";
    in-out property <string> lbl-commands: "Commands";
    in-out property <string> lbl-help: "Help";
    in-out property <string> lbl-search: "Search sessions…";
    callback appearance-picked();
    callback sidebar-toggled();
    // v9 clean friendly
    in-out property <string> settings-tab: "simple";
    in-out property <bool> sidebar-more: false;
    in-out property <int> onboard-step: 0;
    in-out property <string> custom-accent: "";
    in-out property <bool> show-restart-confirm: false;
    callback restart-app();
    callback restart-runner();

    Rectangle { x: parent.width * 0.55; y: -180px; width: 520px; height: 520px; border-radius: 260px;
                background: Theme.accent.with-alpha(Theme.light ? 0.05 : 0.07); }
    Rectangle { x: -160px; y: parent.height - 320px; width: 420px; height: 420px; border-radius: 210px;
                background: #7C6CF0.with-alpha(Theme.light ? 0.04 : 0.06); }
    HorizontalLayout {
        padding: 12px; spacing: 12px;
        // ---------- Sidebar ----------
        Rectangle {
            width: root.sidebar-collapsed ? 88px : 248px; border-radius: 16px; background: Theme.surface;
            animate width, background { duration: Theme.anim; easing: ease-out; } clip: true;
            border-width: 1px; border-color: Theme.border;
            VerticalLayout {
                padding: 12px; spacing: 6px;
                // Classic HUD: neural orb (same 248x292 geometry as character).
                if root.hud-mode == "classic": Rectangle {
                    width: root.sidebar-collapsed ? 64px : 204px; height: root.sidebar-collapsed ? 130px : 238px;
                    animate width, height { duration: Theme.anim; easing: ease-out; } border-radius: 12px; clip: true;
                    background: Theme.surface;
                    border-width: 1px; border-color: #E5484D55;
                    VerticalLayout {
                        padding: 10px; spacing: 2px;
                        Text { text: "NEURAL ORB"; color: Theme.faint; font-size: 11px;
                               font-weight: 700; letter-spacing: 2px;
                               horizontal-alignment: center; }
                        NeuralOrb { state: root.orb-state; reduced: root.reduced-motion;
                                    vertical-stretch: 1; }
                        Text { text: root.orb-label; color: Theme.text; font-size: 13px;
                               font-weight: 700; horizontal-alignment: center; }
                        Text { text: "Click orb to talk · say \"orb demo\""; color: Theme.faint;
                               font-size: 11px; horizontal-alignment: center; }
                    }
                    TouchArea { clicked => { root.char-clicked(); } }
                }
                // Character panel: WebView2 child view overlays this exact area on Windows.
                if root.hud-mode != "classic": Rectangle {
                    width: root.sidebar-collapsed ? 64px : 204px; height: root.sidebar-collapsed ? 130px : 238px;
                    animate width, height { duration: Theme.anim; easing: ease-out; } border-radius: 12px; clip: true;
                    background: Theme.surface;
                    border-width: 1px; border-color: #E5484D55;
                    VerticalLayout {
                        alignment: center; spacing: 4px;
                        Text { text: "VEX"; color: #E5484D; font-size: 30px; font-weight: 700;
                               horizontal-alignment: center; letter-spacing: 3px; }
                        Text { text: root.char-state; color: #A79DF5; font-size: 12px; font-weight: 700;
                               horizontal-alignment: center; }
                        Text { text: "3D character panel (WebView2 on Windows).\nClick Vex to talk.";
                               color: Theme.muted; font-size: 11px; horizontal-alignment: center; }
                    }
                    TouchArea { clicked => { root.char-clicked(); } }
                }
                if !root.sidebar-collapsed: Rectangle {
                    border-radius: 12px; background: Theme.raised; border-width: 1px; border-color: Theme.accent;
                    VerticalLayout { padding: 8px;
                        Text { text: root.char-bubble; color: Theme.text; font-size: 12px; font-weight: 600;
                               wrap: word-wrap; horizontal-alignment: center; } }
                }
                if root.hud-mode != "classic": HorizontalLayout {
                    spacing: 10px; height: 56px;
                    NeuralOrb { state: root.orb-state; reduced: root.reduced-motion;
                                width: 56px; height: 56px; }
                    VerticalLayout {
                        alignment: center;
                        Text { text: root.orb-label; color: Theme.text; font-size: 13px;
                               font-weight: 700; }
                        Text { text: "Neural orb · classic HUD in Settings";
                               color: Theme.faint; font-size: 11px; }
                    }
                }
                if !root.sidebar-collapsed: HorizontalLayout { spacing: 4px;
                    Text { text: "Effort"; color: Theme.faint; font-size: 11px;
                           font-weight: 700; vertical-alignment: center; }
                    for e in ["easy", "normal", "hard"]: Pill {
                        label: e; active: root.effort == e; compact: true;
                        clicked => { root.effort = e; root.effort-picked(e); } }
                    Rectangle { horizontal-stretch: 1; }
                    Badge { label: root.language == "hi" ? "Hindi" : root.language == "pt" ? "Portuguese" : "English"; }
                }
                HorizontalLayout {
                    spacing: 10px;
                    LogoMark { size: 38px; }
                    if !root.sidebar-collapsed: VerticalLayout {
                        alignment: center; spacing: 0px;
                        Text { text: "Roventis Agent"; color: Theme.text; font-size: 16px; font-weight: 700; }
                        Text { text: root.busy ? "Vex is working…" : "Local · private · Rust";
                               color: Theme.faint; font-size: 11px; }
                    }
                    Rectangle { horizontal-stretch: 1; }
                    Rectangle { width: 9px; height: 9px; border-radius: 5px; y: 14px;
                        background: root.busy ? #E8A33D : #3FB68B;
                        drop-shadow-blur: 6px; drop-shadow-color: root.busy ? #E8A33D66 : #3FB68B66;
                        animate background { duration: 200ms; } }
                }
                GlassBtn { label: root.sidebar-collapsed ? "" : root.lbl-new-chat; icon: "plus"; primary: true; clicked => { root.new-chat(); } }
                if !root.sidebar-collapsed: LineEdit { text <=> root.session-query; placeholder-text: root.lbl-search;
                           edited(t) => { root.session-search(t); } }
                if !root.sidebar-collapsed: GlassBtn { label: root.sidebar-more ? "Hide character options" : "Character options"; icon: "spark";
                    clicked => { root.sidebar-more = !root.sidebar-more; } }
                if !root.sidebar-collapsed && root.sidebar-more: HorizontalLayout { spacing: 4px;
                    for sk in ["crimson", "violet", "emerald", "gold", "frost"]: Pill {
                        label: sk; active: false; compact: true; clicked => { root.vex-skin(sk); } } }
                if !root.sidebar-collapsed && root.sidebar-more: HorizontalLayout { spacing: 4px;
                    for em in ["wave", "laugh", "angry", "celebrate", "sleep"]: Pill {
                        label: em; active: false; compact: true; clicked => { root.vex-emote(em); } } }
                ListView {
                    vertical-stretch: 1;
                    for title[i] in root.sessions: Rectangle {
                        height: 38px; border-radius: 9px;
                        background: i == root.current-session ? Theme.hover : sta.has-hover ? Theme.raised : transparent;
                        border-width: 1px;
                        border-color: i == root.current-session ? Theme.border : transparent;
                        animate background { duration: 120ms; easing: ease-out; }
                        if i == root.current-session: Rectangle {
                            x: 0px; y: 9px; width: 3px; height: 20px;
                            border-radius: 2px; background: #E5484D; }
                        HorizontalLayout { padding-left: 12px; padding-right: 10px; spacing: 8px;
                            VerticalLayout { alignment: center;
                                Icon { name: "chat"; width: 14px; height: 14px;
                                       tint: i == root.current-session ? #F2555A : Theme.faint; } }
                            Text { text: title; color: i == root.current-session ? Theme.text : Theme.muted;
                                   font-size: 13px; font-weight: i == root.current-session ? 600 : 400;
                                   vertical-alignment: center; overflow: elide; horizontal-stretch: 1; }
                        }
                        sta := TouchArea { mouse-cursor: pointer; clicked => { root.select-session(i); } }
                    }
                }
                Divider { }
                if !root.sidebar-collapsed: Switch { label: "Speak answers out loud"; checked <=> root.tts;
                         toggled(v) => { root.tts-toggled(v); } }
                if !root.sidebar-collapsed: Switch { label: "Wake word: Roventis"; checked <=> root.wake;
                         toggled(v) => { root.wake-toggled(v); } }
                if !root.sidebar-collapsed: Switch { label: "Desktop pet Vex"; checked <=> root.pet-enabled;
                         toggled(v) => { root.pet-toggled(v); } }
                HorizontalLayout {
                    spacing: 8px;
                    GlassBtn { label: root.sidebar-collapsed ? "" : "Delete"; icon: "trash"; danger: true; horizontal-stretch: 1; clicked => { root.delete-chat(); } }
                    GlassBtn { label: root.sidebar-collapsed ? "" : root.lbl-settings; icon: "settings"; horizontal-stretch: 1;
                               clicked => { root.show-settings = true; } }
                }
            }
        }
        // ---------- Main ----------
        VerticalLayout {
            spacing: 12px;
            Rectangle {
                height: 56px; border-radius: 16px; background: Theme.surface;
                border-width: 1px; border-color: Theme.border;
                HorizontalLayout {
                    padding: 8px; spacing: 4px;
                for m in ["Chat", "Computer", "Coding", "Browser", "Pilot", "Multi-Agent"]: Pill {
                    label: m; active: root.mode == m; compact: true;
                    icon: m == "Chat" ? "chat" : m == "Computer" ? "monitor" : m == "Coding" ? "code"
                        : m == "Browser" ? "globe" : m == "Pilot" ? "crosshair" : "agents";
                    clicked => { root.mode = m; root.mode-changed(m); }
                }
                Rectangle { horizontal-stretch: 1; }
                IconBtn { icon: "layers"; clicked => { root.sidebar-toggled(); } }
                GlassBtn { label: root.lbl-models; icon: "cube"; width: 86px; primary: true; clicked => { root.show-models = true; root.models-refresh(""); } }
                GlassBtn { label: root.lbl-dashboard; icon: "grid"; width: 96px; clicked => { root.show-dashboard = true; root.dash-refresh(); } }
                GlassBtn { label: root.lbl-commands; icon: "command"; width: 96px; clicked => { root.show-palette = true; root.palette-filter(""); } }
                GlassBtn { label: root.lbl-help; icon: "help"; width: 60px; clicked => { root.show-help = true; } }
                GlassBtn { label: "Screen"; icon: "eye"; width: 72px; clicked => { root.screen(); } }
                }
            }
            if root.update-banner != "": Rectangle {
                height: 48px; border-radius: 12px; background: #2A1418;
                border-width: 1px; border-color: #E5484D88;
                drop-shadow-blur: 18px; drop-shadow-color: #E5484D33; drop-shadow-offset-y: 4px;
                HorizontalLayout { padding: 8px; spacing: 8px;
                    VerticalLayout { alignment: center;
                        Icon { name: "download"; width: 17px; height: 17px; tint: #F2555A; } }
                    Text { text: root.update-banner; color: Theme.text; font-size: 13px; font-weight: 600;
                           vertical-alignment: center; overflow: elide; horizontal-stretch: 1; }
                    GlassBtn { label: "Download + apply"; icon: "download"; primary: true; width: 186px; clicked => { root.update-apply(); } }
                    GlassBtn { label: "Later"; width: 80px; clicked => { root.update-banner = ""; } }
                }
            }
            HorizontalLayout {
                spacing: 8px;
                Text { text: root.mode-hint; color: Theme.muted; font-size: 12px;
                       vertical-alignment: center; overflow: elide; horizontal-stretch: 1; }
                if root.skill-chip != "": Rectangle {
                    border-radius: 12px; background: Theme.hover; border-width: 1px; border-color: #7C6CF0;
                    HorizontalLayout { padding-left: 10px; padding-right: 10px;
                        Text { text: root.skill-chip; color: #A79DF5; font-size: 11px;
                               font-weight: 700; vertical-alignment: center; } }
                }
                ComboBox {
                    width: 150px; model: root.skill-names;
                    current-value <=> root.skill-pick;
                    selected(v) => { root.skill-picked(v); }
                }
            }
            if root.show-setup: Rectangle {
                border-radius: 12px; background: Theme.raised; border-width: 1px; border-color: #E5484D88;
                VerticalLayout {
                    padding: 14px; spacing: 8px;
                    Text { text: "One-click model setup"; color: Theme.text; font-size: 16px; font-weight: 600; }
                    Text { text: "No local model found yet. Vex can download Qwen3-8B abliterated Q4_K_M (5.49 GB) + the official llama.cpp runner — only when you click. Check you have ~6 GB free first.";
                           color: Theme.muted; font-size: 12px; wrap: word-wrap; }
                    Rectangle { height: 10px; border-radius: 5px; background: Theme.border;
                        Rectangle { width: parent.width * root.setup-progress; height: 10px; border-radius: 5px;
                            background: @linear-gradient(90deg, #ff2a3c, #7C6CF0);
                            animate width { duration: 200ms; } } }
                    Text { text: root.setup-status; color: #A79DF5; font-size: 12px; wrap: word-wrap; }
                    HorizontalLayout {
                        spacing: 8px;
                        GlassBtn { label: "Detect existing"; width: 150px; clicked => { root.setup-detect(); } }
                        GlassBtn { label: "Download model + runner"; primary: true; width: 220px;
                                   clicked => { root.setup-download(); } }
                        GlassBtn { label: "Pause"; width: 90px; clicked => { root.setup-pause(); } }
                        GlassBtn { label: "Start / stop runner"; width: 170px; clicked => { root.runner-toggle(); } }
                        Rectangle { horizontal-stretch: 1; }
                        GlassBtn { label: "Later"; width: 80px; clicked => { root.show-setup = false; } }
                    }
                }
            }
            if root.messages.length == 0: VerticalLayout {
                vertical-stretch: 1; alignment: center; spacing: 14px;
                HorizontalLayout { alignment: center;
                    NeuralOrb { state: root.orb-state; reduced: root.reduced-motion;
                                width: 120px; height: 120px; } }
                Text { text: "Hi, I am Vex. What can I do for you?"; color: Theme.text; font-size: 28px; font-weight: 700;
                       horizontal-alignment: center; }
                Text { text: "Chat, code, browse the web, control this PC, or talk to Vex — approvals before anything runs.";
                       color: Theme.muted; font-size: 13px; horizontal-alignment: center; }
                HorizontalLayout {
                    alignment: center; spacing: 10px;
                    for s in ["news", "timer 5 minutes", "pc status", "orb demo"]: Rectangle {
                        width: 168px; height: 64px; border-radius: 12px;
                        background: sga.has-hover ? Theme.overlay : Theme.surface;
                        border-width: 1px; border-color: sga.has-hover ? Theme.border : Theme.border;
                        animate background, border-color { duration: 140ms; easing: ease-out; }
                        VerticalLayout { padding: 12px; spacing: 5px;
                            Icon { name: s == "news" ? "globe" : s == "timer 5 minutes" ? "clock"
                                        : s == "pc status" ? "monitor" : "spark";
                                   width: 17px; height: 17px; tint: #F2555A; }
                            Text { text: s; color: Theme.text; font-size: 13px; font-weight: 600; }
                        }
                        sga := TouchArea { mouse-cursor: pointer; clicked => { root.suggestion(s); } }
                    }
                }
            }
            if root.messages.length > 0: ListView {
                vertical-stretch: 1;
                for msg in root.messages: VerticalLayout {
                  padding-bottom: 8px;
                  HorizontalLayout {
                    spacing: 10px;
                    if msg.role == "user": Rectangle { width: 110px; }
                    if msg.role != "user": VerticalLayout {
                        if msg.role == "assistant" || msg.role == "vex": LogoMark { size: 28px; }
                        if msg.role == "tool": Rectangle {
                            width: 28px; height: 28px; border-radius: 9px; background: Theme.overlay;
                            border-width: 1px; border-color: #E8A33D55;
                            Icon { name: "wrench"; width: 14px; height: 14px; tint: #E8A33D;
                                   x: 7px; y: 7px; } }
                        if msg.role == "status": Rectangle {
                            width: 28px; height: 28px; border-radius: 9px; background: Theme.raised;
                            border-width: 1px; border-color: Theme.border;
                            Icon { name: "bolt"; width: 14px; height: 14px; tint: Theme.faint;
                                   x: 7px; y: 7px; } }
                    }
                    Rectangle {
                      horizontal-stretch: 1;
                      background: msg.role == "user" ? Theme.accent.with-alpha(Theme.light ? 0.10 : 0.16) : Theme.surface;
                      border-radius: 14px; border-width: 1px;
                      border-color: msg.role == "user" ? #E5484D55 : Theme.border;
                      VerticalLayout {
                          padding: 13px; spacing: 4px;
                          Text { text: msg.role == "user" ? "YOU" : msg.role == "tool" ? "TOOL OUTPUT" : msg.role == "status" ? "STATUS" : "VEX";
                                 color: msg.role == "user" ? #F08A8E : msg.role == "tool" ? #E8A33D : msg.role == "status" ? Theme.faint : #A79DF5;
                                 font-weight: 700; font-size: 11px; letter-spacing: 1.2px; }
                          Text { text: msg.text; color: msg.role == "status" ? Theme.muted : Theme.text; font-size: msg.role == "status" ? 12px : 14px; wrap: word-wrap; }
                      }
                    }
                  }
                }
            }
            if root.show-approval: Rectangle {
                background: Theme.overlay; border-color: #E8A33D; border-width: 1px; border-radius: 12px;
                VerticalLayout {
                    padding: 14px; spacing: 8px;
                    HorizontalLayout { spacing: 9px;
                        VerticalLayout { alignment: center;
                            Icon { name: "shield"; width: 18px; height: 18px; tint: #E8A33D; } }
                        Text { text: "Approval required — exact action below";
                               color: #E8A33D; font-weight: 700; font-size: 15px;
                               vertical-alignment: center; }
                    }
                    Text { text: root.approval-text; color: Theme.text; wrap: word-wrap; font-size: 13px; }
                    HorizontalLayout {
                        spacing: 10px;
                        GlassBtn { label: "Approve"; icon: "check"; primary: true; width: 152px;
                                   clicked => { root.approve(true); } }
                        GlassBtn { label: "Deny"; icon: "x"; danger: true; width: 140px; clicked => { root.approve(false); } }
                    }
                }
            }
            if root.busy: HorizontalLayout { spacing: 8px; height: 20px;
                LogoMark { size: 20px; }
                Text { text: "Vex is thinking"; color: Theme.muted; font-size: 12px; font-weight: 600;
                       vertical-alignment: center; }
                for i in [0, 1, 2]: Rectangle {
                    width: 6px; height: 6px; border-radius: 3px; y: 7px; background: #E5484D;
                    opacity: root.reduced-motion ? 0.8 : 0.35 + 0.3 * Math.abs(Math.sin((animation-tick() / 280ms + i * 0.33) * 180deg));
                }
            }
            Rectangle {
                border-radius: 16px; background: Theme.surface; border-width: 1px; border-color: Theme.border;
                drop-shadow-blur: 22px; drop-shadow-color: #00000055; drop-shadow-offset-y: 6px;
                HorizontalLayout {
                    padding: 10px; spacing: 10px;
                    TextEdit {
                        text <=> root.input-text; height: 62px; horizontal-stretch: 1;
                        placeholder-text: "Message Vex…  Instant: news · timer 5 minutes · pc status · when I say X, do Y · effort hard";
                    }
                    VerticalLayout {
                        spacing: 6px;
                        GlassBtn { label: root.lbl-send; icon: "send"; primary: true; width: 110px; enabled: !root.busy;
                                   clicked => { root.send(); } }
                        HorizontalLayout {
                            spacing: 6px;
                            GlassBtn { label: "Mic"; icon: "mic"; width: 56px; clicked => { root.mic(); } }
                            GlassBtn { label: "Stop"; icon: "stop"; width: 48px; enabled: root.busy;
                                       clicked => { root.stop(); } }
                        }
                    }
                }
            }
            HorizontalLayout { spacing: 8px;
                LineEdit { text <=> root.attach-path; horizontal-stretch: 1;
                           placeholder-text: "Attach a file — paste its path here…"; }
                GlassBtn { label: "Attach"; icon: "attach"; width: 98px; clicked => { root.attach-file(); } }
                Text { text: root.reply-stats + (root.context-meter == "" ? "" : "  ·  " + root.context-meter); color: #A79DF5; font-size: 11px; vertical-alignment: center; }
            }
            HorizontalLayout { spacing: 8px; height: 30px;
                NeuralOrb { state: root.orb-state; reduced: root.reduced-motion;
                            width: 30px; height: 30px; }
                Text { text: root.orb-label; color: Theme.text; font-size: 11px;
                       font-weight: 700; vertical-alignment: center; }
                Text { text: root.busy ? "Working" : "Ready"; color: Theme.muted;
                       font-size: 11px; font-weight: 600; vertical-alignment: center; }
                Text { text: root.status; color: Theme.faint; font-size: 11px; overflow: elide;
                       vertical-alignment: center; horizontal-stretch: 1; }
                GlassBtn { label: "Restart"; icon: "refresh"; width: 104px;
                    clicked => { if root.busy { root.show-restart-confirm = true; } else { root.restart-app(); } } }
                Badge { label: "v9.0.0"; }
                Badge { label: "Local only"; icon: "shield"; }
            }
        }
    }

    if root.show-settings: Rectangle {
        background: #05070BD9;
        Rectangle {
            property <float> enter: 0;
            Timer { interval: 16ms; running: enter < 1; triggered => { enter = 1; } }
            opacity: enter;
            animate opacity { duration: Theme.anim; easing: ease-out; }
            width: 800px; height: 700px; x: (parent.width - self.width) / 2;
            y: (parent.height - self.height) / 2;
            background: Theme.raised; border-radius: 16px; drop-shadow-blur: 40px; drop-shadow-color: #00000088; drop-shadow-offset-y: 12px; border-color: #7C6CF055; border-width: 1px;
            ScrollView {
                VerticalLayout {
                    padding: 22px; spacing: 10px;
                    ModalHeader { icon: "settings"; title: "Settings";
                                  subtitle: "Model, voice, memory, desktop, safety, updates";
                                  close => { root.show-settings = false; } }
                    HorizontalLayout { spacing: 8px;
                        Pill { label: "Simple"; icon: "check"; active: root.settings-tab == "simple";
                               clicked => { root.settings-tab = "simple"; } }
                        Pill { label: "Advanced"; icon: "sliders"; active: root.settings-tab == "advanced";
                               clicked => { root.settings-tab = "advanced"; } }
                        Text { text: root.settings-tab == "simple" ? "Everyday choices, plain words." : "Browser, model paths, memory, safety, updates.";
                               color: Theme.muted; font-size: 12px; vertical-alignment: center; }
                    }
                    SectionLabel { text: "LOOK AND FEEL — pick a theme, it applies instantly"; }
                    HorizontalLayout { spacing: 8px;
                        for th in ["daylight", "midnight", "graphite", "abyss", "ember", "auto"]: Rectangle {
                            horizontal-stretch: 1; height: 64px; border-radius: 12px;
                            background: th == "daylight" ? #FFFFFF : th == "graphite" ? #262730 : th == "abyss" ? #0D1324 : th == "ember" ? #201616 : th == "auto" ? #3A435E : #161923;
                            border-width: root.theme-variant == th ? 2px : 1px;
                            border-color: root.theme-variant == th ? Theme.accent : Theme.border;
                            animate border-color { duration: Theme.anim; easing: ease-out; }
                            VerticalLayout { padding: 8px; spacing: 4px;
                                Rectangle { width: 22px; height: 22px; border-radius: 11px; background: Theme.accent; }
                                Text { text: th; color: th == "daylight" ? #161B28 : #F2F4F8;
                                       font-size: 12px; font-weight: 700; }
                            }
                            TouchArea { mouse-cursor: pointer;
                                clicked => { root.theme-variant = th; root.appearance-picked(); } }
                        }
                    }
                    HorizontalLayout { spacing: 8px;
                        for ac in ["crimson", "violet", "emerald", "gold", "frost"]: Rectangle {
                            width: 44px; height: 36px; border-radius: 10px;
                            background: ac == "violet" ? #7C6CF0 : ac == "emerald" ? #2FB07C : ac == "gold" ? #D9A441 : ac == "frost" ? #5CA4F0 : #E5484D;
                            border-width: root.accent-name == ac ? 3px : 1px;
                            border-color: root.accent-name == ac ? Theme.text : Theme.border;
                            TouchArea { mouse-cursor: pointer;
                                clicked => { root.accent-name = ac; root.appearance-picked(); } }
                        }
                        LineEdit { text <=> root.custom-accent; horizontal-stretch: 1;
                                   placeholder-text: "Custom colour #RRGGBB, e.g. #3366FF"; }
                        GlassBtn { label: "Use colour"; width: 116px;
                                   clicked => { root.accent-name = root.custom-accent; root.appearance-picked(); } }
                    }
                    HorizontalLayout { spacing: 8px;
                        GlassBtn { label: "Restart app"; icon: "refresh"; width: 160px;
                            clicked => { if root.busy { root.show-restart-confirm = true; } else { root.restart-app(); } } }
                        GlassBtn { label: "Restart model runner"; icon: "bolt"; width: 210px;
                            clicked => { root.restart-runner(); } }
                        Text { text: "Restart keeps your chats and settings."; color: Theme.muted;
                               font-size: 12px; vertical-alignment: center; }
                    }
                    HorizontalLayout { spacing: 8px;
                        VerticalLayout { spacing: 4px; horizontal-stretch: 1;
                            FieldLabel { text: "Theme"; }
                            ComboBox { model: ["daylight", "midnight", "graphite", "abyss", "ember", "auto"];
                                       current-value <=> root.theme-variant;
                                       selected(v) => { root.appearance-picked(); } } }
                        VerticalLayout { spacing: 4px; horizontal-stretch: 1;
                            FieldLabel { text: "Accent"; }
                            ComboBox { model: ["crimson", "violet", "emerald", "gold", "frost"];
                                       current-value <=> root.accent-name;
                                       selected(v) => { root.appearance-picked(); } } }
                        VerticalLayout { spacing: 4px; horizontal-stretch: 1;
                            FieldLabel { text: "Density"; }
                            ComboBox { model: ["comfortable", "compact"];
                                       current-value <=> root.density;
                                       selected(v) => { root.appearance-picked(); } } }
                    }
                    HorizontalLayout { spacing: 8px;
                        VerticalLayout { spacing: 4px; horizontal-stretch: 1;
                            FieldLabel { text: "Font size"; }
                            ComboBox { model: ["small", "medium", "large"];
                                       current-value <=> root.font-size-name;
                                       selected(v) => { root.appearance-picked(); } } }
                        VerticalLayout { spacing: 4px; horizontal-stretch: 1;
                            FieldLabel { text: "Animation speed"; }
                            ComboBox { model: ["off", "reduced", "normal", "lively"];
                                       current-value <=> root.anim-speed;
                                       selected(v) => { root.appearance-picked(); } } }
                        VerticalLayout { spacing: 4px; horizontal-stretch: 1;
                            FieldLabel { text: "Orb style"; }
                            ComboBox { model: ["classic", "rings", "minimal"];
                                       current-value <=> root.orb-style-name;
                                       selected(v) => { root.appearance-picked(); } } }
                        VerticalLayout { spacing: 4px; horizontal-stretch: 1;
                            FieldLabel { text: "UI language"; }
                            ComboBox { model: ["en", "hi", "kn", "pt"];
                                       current-value <=> root.ui-language;
                                       selected(v) => { root.appearance-picked(); } } }
                    }
                    HorizontalLayout { spacing: 14px;
                        Switch { label: "Collapse sidebar"; checked <=> root.sidebar-collapsed;
                                 toggled(v) => { root.appearance-picked(); } }
                        Switch { label: "Performance mode (calm orb, no motion)"; checked <=> root.performance-mode;
                                 toggled(v) => { root.appearance-picked(); } }
                    }
                    Text { text: "Languages: Rust core + Slint UI · JS/TS orb/character panel · HTML/CSS preview · optional Python plugins (workspace/plugins, only if you have Python). UI labels EN/Hindi/Kannada/Portuguese. Reduced-motion always wins.";
                           color: Theme.faint; font-size: 11px; wrap: word-wrap; }
                    if root.settings-tab == "advanced": VerticalLayout { spacing: 10px;
                    SectionLabel { text: "BROWSER ENGINE — OBSCURA HEADLESS (Apache-2.0)"; }
                    FieldLabel { text: "Engine: auto = Obscura first, visible Chrome/Edge fallback · obscura = headless first · chrome = visible only"; }
                    ComboBox { model: ["auto", "obscura", "chrome"];
                               current-value <=> root.browser-engine; }
                    Text { text: root.obscura-status; color: #A79DF5; font-size: 12px; wrap: word-wrap; }
                    FieldLabel { text: "Obscura binary path (blank = auto-detect beside exe / app-data / PATH)"; }
                    LineEdit { text <=> root.obscura-path; placeholder-text: "C:/tools/obscura/obscura.exe"; }
                    HorizontalLayout { spacing: 10px;
                        Switch { label: "Stealth fingerprint"; checked <=> root.obscura-stealth; toggled(v) => { } }
                        LineEdit { text <=> root.obscura-proxy; horizontal-stretch: 1;
                                   placeholder-text: "Proxy (optional) http://127.0.0.1:8080"; }
                    }
                    HorizontalLayout { spacing: 10px;
                        GlassBtn { label: "Download Obscura 69.5 MB"; primary: true; width: 230px;
                                   clicked => { root.obscura-download(); } }
                        GlassBtn { label: "Test engine"; width: 130px; clicked => { root.obscura-test(); } }
                        GlassBtn { label: "Refresh status"; width: 150px; clicked => { root.obscura-refresh(); } }
                    }
                    Text { text: "Fast on light pages (1-4s verified). Heavy pages can be slow/partial — fallback to Chrome is automatic and shown in chat. Passwords/cards/OTP are never typed, on either engine. Save settings to apply engine/path/stealth/proxy.";
                           color: Theme.faint; font-size: 11px; wrap: word-wrap; }
                    SectionLabel { text: "MODEL"; }
                    GlassBtn { label: "One-click model setup…"; primary: true;
                               clicked => { root.show-settings = false; root.show-setup = true; root.setup-detect(); } }
                    FieldLabel { text: "Backend (LM Studio / KoboldCpp / custom / local runner)"; }
                    ComboBox { model: ["lmstudio", "koboldcpp", "custom", "gguf"];
                               current-value <=> root.set-backend; }
                    FieldLabel { text: "Endpoint"; }
                    LineEdit { text <=> root.set-endpoint; }
                    FieldLabel { text: "Model (Qwen3-8B abliterated Q4_K_M)"; }
                    LineEdit { text <=> root.set-model; }
                    FieldLabel { text: "GGUF file path"; }
                    LineEdit { text <=> root.set-gguf; placeholder-text: "C:/models/Huihui-Qwen3-8B-abliterated-v2-Q4_K_M.gguf"; }
                    FieldLabel { text: "Workspace root (file sandbox)"; }
                    LineEdit { text <=> root.set-workspace; }
                    HorizontalLayout {
                        spacing: 10px;
                        GlassBtn { label: "Test connection"; width: 170px; clicked => { root.test-connection(); } }
                        Text { text: root.set-test-result; color: #A79DF5; wrap: word-wrap;
                               horizontal-stretch: 1; vertical-alignment: center; font-size: 12px; }
                    }
                    SectionLabel { text: "CHARACTER + DESKTOP"; }
                    Switch { label: "Desktop pet Vex (always on top)"; checked <=> root.pet-enabled;
                             toggled(v) => { root.pet-toggled(v); } }
                    Switch { label: "Reduced motion (calm Vex)"; checked <=> root.reduced-motion;
                             toggled(v) => { root.reduced-toggled(v); } }
                    GlassBtn { label: "Open character preview"; width: 220px; clicked => { root.open-preview(); } }
                    SectionLabel { text: "EVIL VOICE + PERSONALITY"; }
                    ComboBox { model: ["normal", "evil", "full-villain"];
                               current-value <=> root.intensity;
                               selected(v) => { root.intensity-picked(v); } }
                    HorizontalLayout {
                        spacing: 10px;
                        GlassBtn { label: "Preview voice"; width: 200px; clicked => { root.voice-preview(); } }
                        Switch { label: "Mute Vex"; checked <=> root.muted;
                                 toggled(v) => { root.mute-toggled(v); } }
                    }
                    SectionLabel { text: "MEMORY BRAIN (local memory.md)"; }
                    Switch { label: "Long-term memory on"; checked <=> root.memory-enabled;
                             toggled(v) => { root.memory-toggled(v); } }
                    TextEdit { text <=> root.memory-text; height: 110px; read-only: true; }
                    HorizontalLayout {
                        spacing: 8px;
                        GlassBtn { label: "Refresh"; width: 100px; clicked => { root.memory-refresh(); } }
                        GlassBtn { label: "Undo last"; width: 110px; clicked => { root.memory-undo(); } }
                        GlassBtn { label: "Export"; width: 100px; clicked => { root.memory-export(); } }
                        GlassBtn { label: "Forget all"; width: 110px; clicked => { root.memory-clear(); } }
                    }
                    SectionLabel { text: "DESKTOP"; }
                    FieldLabel { text: "Summon Vex anywhere: Alt+Space (Windows)"; }
                    Switch { label: "Start with Windows"; checked <=> root.start-windows;
                             toggled(v) => { root.start-windows-toggled(v); } }
                    Switch { label: "Minimize to tray"; checked <=> root.min-tray;
                             toggled(v) => { root.min-tray-toggled(v); } }
                    SectionLabel { text: "V5 HUD + THINKING + LANGUAGE"; }
                    FieldLabel { text: "Sidebar HUD (classic = neural orb, character = Vex panel; panel applies on restart)"; }
                    ComboBox { model: ["classic", "character"];
                               current-value <=> root.hud-mode;
                               selected(v) => { root.hud-picked(v); } }
                    FieldLabel { text: "Thinking effort (prompt depth + max tokens: easy 512 / normal 1536 / hard 4096)"; }
                    ComboBox { model: ["easy", "normal", "hard"];
                               current-value <=> root.effort;
                               selected(v) => { root.effort-picked(v); } }
                    FieldLabel { text: "Reply language"; }
                    ComboBox { model: ["en", "hi", "pt"];
                               current-value <=> root.language;
                               selected(v) => { root.language-picked(v); } }
                    SectionLabel { text: "ROUTINES (when I say X, do Y)"; }
                    TextEdit { text <=> root.routines-text; height: 84px; read-only: true; }
                    Text { text: "Create in chat: when I say movie time, do open youtube · list routines · delete routine movie time. Running a routine asks approval first.";
                           color: Theme.faint; font-size: 11px; wrap: word-wrap; }
                    SectionLabel { text: "SAFETY"; }
                    Switch { label: "Auto-approve shell / writes / Pilot clicks (dangerous)";
                             checked <=> root.set-auto; toggled(v) => { } }
                    Switch { label: "Vision: What's-on-screen via endpoint (needs vision model)";
                             checked <=> root.set-vision; toggled(v) => { } }
                    SectionLabel { text: "UPDATES"; }
                    Switch { label: "Auto-check for updates"; checked <=> root.auto-update;
                             toggled(v) => { root.auto-update-toggled(v); } }
                    HorizontalLayout {
                        spacing: 10px;
                        GlassBtn { label: "Check for updates"; width: 180px; clicked => { root.update-check(); } }
                        GlassBtn { label: "Download + apply update"; width: 220px; clicked => { root.update-apply(); } }
                        GlassBtn { label: "Rollback"; danger: true; width: 120px; clicked => { root.update-rollback(); } }
                    }
                    Text { text: (root.update-last-checked == "" ? "" : "Last checked: " + root.update-last-checked + "\n") + root.update-status; color: #A79DF5; font-size: 12px; wrap: word-wrap; }
                    Text { text: "Model: huggingface.co/ggufvault/Huihui-Qwen3-8B-abliterated-v2-GGUF (Q4_K_M, 5.49 GB). Local runner: official llama.cpp (MIT). Browser cannot click inside pages. Pilot: Esc-Esc stops; never types passwords/cards. Skills are instructions only — they cannot bypass approvals or the sandbox.";
                           color: Theme.faint; wrap: word-wrap; font-size: 11px; }
                    }
                    HorizontalLayout {
                        spacing: 10px; alignment: end;
                        GlassBtn { label: "Cancel"; width: 110px; clicked => { root.show-settings = false; } }
                        GlassBtn { label: "Save"; primary: true; width: 110px; clicked => { root.save-settings(); } }
                    }
                }
            }
        }
    }
    if root.show-restart-confirm: Rectangle {
        background: #05070BD9;
        Rectangle {
            width: 460px; height: 230px; x: (parent.width - self.width) / 2;
            y: (parent.height - self.height) / 2;
            background: Theme.raised; border-radius: 16px; border-width: 1px; border-color: Theme.border;
            VerticalLayout { padding: 22px; spacing: 12px;
                Text { text: "Restart now?"; color: Theme.text; font-size: 20px; font-weight: 700; }
                Text { text: "Vex is working right now. Restarting will stop the current task. Your chats and settings are saved.";
                       color: Theme.muted; font-size: 13px; wrap: word-wrap; }
                HorizontalLayout { spacing: 10px; alignment: end;
                    GlassBtn { label: "Keep working"; width: 150px;
                               clicked => { root.show-restart-confirm = false; } }
                    GlassBtn { label: "Restart anyway"; icon: "refresh"; primary: true; width: 170px;
                               clicked => { root.show-restart-confirm = false; root.restart-app(); } }
                }
            }
        }
    }
    if root.toast != "": Rectangle {
        property <float> enter: 0;
        Timer { interval: 16ms; running: enter < 1; triggered => { enter = 1; } }
        opacity: enter; animate opacity, y { duration: Theme.anim; easing: ease-out; }
        x: (parent.width - 440px) / 2; y: 6px + enter * 12px; width: 440px; height: 46px;
        background: Theme.overlay; border-radius: 12px; border-width: 1px; border-color: Theme.border;
        drop-shadow-blur: 28px; drop-shadow-color: #00000077; drop-shadow-offset-y: 8px;
        HorizontalLayout { padding-left: 14px; padding-right: 14px; spacing: 9px; alignment: center;
            VerticalLayout { alignment: center;
                Icon { name: "check"; width: 16px; height: 16px; tint: #3FB68B; } }
            Text { text: root.toast; color: Theme.text; font-size: 13px; font-weight: 600;
                   vertical-alignment: center; overflow: elide; }
        }
        TouchArea { clicked => { root.toast = ""; } }
    }
    if root.show-dashboard: Rectangle {
        background: #05070BD9;
        Rectangle {
            property <float> enter: 0;
            Timer { interval: 16ms; running: enter < 1; triggered => { enter = 1; } }
            opacity: enter;
            animate opacity { duration: Theme.anim; easing: ease-out; }
            width: 860px; height: 680px; x: (parent.width - self.width) / 2;
            y: (parent.height - self.height) / 2;
            background: Theme.raised; border-radius: 16px; drop-shadow-blur: 40px; drop-shadow-color: #00000088; drop-shadow-offset-y: 12px; border-color: #E5484D66; border-width: 1px;
            ScrollView { VerticalLayout {
                alignment: start; padding: 22px; spacing: 10px;
                ModalHeader { icon: "grid"; title: "Dashboard";
                              subtitle: "Live system, model, sessions, audit, PC care";
                              close => { root.show-dashboard = false; } }
                HorizontalLayout { alignment: end;
                    GlassBtn { label: "Refresh stats"; icon: "refresh"; width: 152px; clicked => { root.dash-refresh(); } }
                }
                if root.dash-text == "": Text { text: "Live system, model, sessions, scheduled tasks, audit and screenshots load here. Press Refresh stats.";
                    color: Theme.muted; font-size: 13px; wrap: word-wrap; }
                if root.dash-text != "": Text { text: root.dash-text; color: Theme.text; font-size: 13px; wrap: word-wrap; }
                SectionLabel { text: "DOCUMENT SEARCH (local RAG-lite, workspace)"; }
                HorizontalLayout { spacing: 8px;
                    LineEdit { text <=> root.doc-query; horizontal-stretch: 1; placeholder-text: "Search documents/code in workspace…"; }
                    GlassBtn { label: "Search docs"; primary: true; width: 130px; clicked => { root.doc-search(); } }
                }
                SectionLabel { text: "SCHEDULED TASK (runs prompt on interval while app open)"; }
                HorizontalLayout { spacing: 8px;
                    LineEdit { text <=> root.sched-title; horizontal-stretch: 1; placeholder-text: "Prompt, e.g. morning brief"; }
                    LineEdit { text <=> root.sched-minutes; width: 90px; placeholder-text: "minutes"; }
                    GlassBtn { label: "Schedule"; width: 110px; clicked => { root.sched-add(); } }
                }
                HorizontalLayout { spacing: 8px;
                    GlassBtn { label: "Run diagnostics"; width: 160px; clicked => { root.diagnostics(); } }
                    GlassBtn { label: "Switch GGUF model"; width: 170px; clicked => { root.model-switch(); } }
                    GlassBtn { label: "Export chat .md"; width: 150px; clicked => { root.export-chat("md"); } }
                    GlassBtn { label: "Export chat .html"; width: 160px; clicked => { root.export-chat("html"); } }
                }
                SectionLabel { text: "PC CARE + V5 (runs as instant command, approvals apply)"; }
                HorizontalLayout { spacing: 8px;
                    GlassBtn { label: "PC status"; width: 110px; clicked => { root.suggestion("pc status"); } }
                    GlassBtn { label: "Startup apps"; width: 130px; clicked => { root.suggestion("startup apps"); } }
                    GlassBtn { label: "Temp size"; width: 110px; clicked => { root.suggestion("temp files"); } }
                    GlassBtn { label: "Clear temp"; width: 110px; clicked => { root.suggestion("clear temp files"); } }
                    GlassBtn { label: "News"; width: 90px; clicked => { root.suggestion("news"); } }
                    GlassBtn { label: "Routines"; width: 110px; clicked => { root.suggestion("list routines"); } }
                }
                Text { text: "About: local-first Rust agent. Chat/Computer/Coding/Browser/Pilot/Multi-Agent, evil voice, memory brain, skills, desktop pet Vex (Hunyuan3D-2 clear-face, Kaggle 2xT4). Approvals + sandbox always on; passwords/cards/OTP are typed by you only. Data: %APPDATA%\\RoventisAgent (config, sessions, memory, audit, scheduled).";
                       color: Theme.faint; font-size: 11px; wrap: word-wrap; }
            } }
        }
    }

    if root.show-models: Rectangle {
        background: #05070BD9;
        Rectangle {
            property <float> enter: 0;
            Timer { interval: 16ms; running: enter < 1; triggered => { enter = 1; } }
            opacity: enter;
            animate opacity { duration: Theme.anim; easing: ease-out; }
            width: 900px; height: 700px; x: (parent.width - self.width) / 2;
            y: (parent.height - self.height) / 2;
            background: Theme.raised; border-radius: 16px; drop-shadow-blur: 40px; drop-shadow-color: #00000088; drop-shadow-offset-y: 12px; border-color: #E5484D66; border-width: 1px;
            VerticalLayout { padding: 22px; spacing: 10px;
                ModalHeader { icon: "cube"; title: "Select LLM model";
                              subtitle: "One click — auto-scanned on this PC and pendrive";
                              close => { root.show-models = false; } }
                HorizontalLayout { alignment: end;
                    GlassBtn { label: "Rescan"; icon: "refresh"; width: 116px; clicked => { root.models-refresh(root.model-query); } }
                }
                Text { text: "Auto-scanned: Downloads, Documents, LM Studio, app models, pendrive/removable drives. Badge = fit for 16 GB RAM + RTX 3050. Click a model to select it. ★ = favourite (right list in status)."; color: Theme.muted; font-size: 12px; wrap: word-wrap; }
                LineEdit { text <=> root.model-query; placeholder-text: "Search models… (name or quant, e.g. Q4_K_M)";
                           edited(t) => { root.models-refresh(t); } }
                ListView { vertical-stretch: 1;
                    for row[i] in root.model-rows: Rectangle {
                        height: 42px; border-radius: 10px;
                        background: mta.has-hover ? Theme.hover : Theme.raised;
                        border-width: 1px; border-color: mta.has-hover ? Theme.border : Theme.border;
                        animate background, border-color { duration: 120ms; easing: ease-out; }
                        HorizontalLayout { padding-left: 13px; padding-right: 12px; spacing: 10px;
                            VerticalLayout { alignment: center;
                                Icon { name: "cube"; width: 16px; height: 16px; tint: #F2555A; } }
                            Text { text: row; color: Theme.text; font-size: 12px; font-weight: 500;
                                   vertical-alignment: center; overflow: elide; horizontal-stretch: 1; }
                            VerticalLayout { alignment: center;
                                Icon { name: "check"; width: 14px; height: 14px;
                                       tint: mta.has-hover ? #3FB68B : Theme.border; } }
                        }
                        mta := TouchArea { mouse-cursor: pointer; clicked => { root.model-pick(i); } }
                    }
                }
                if root.model-status != "": Text { text: root.model-status; color: Theme.text; font-size: 12px; wrap: word-wrap; }
                SectionLabel { text: "ADD MODEL / FOLDER (paste .gguf path or folder path, incl pendrive E:\\models)"; }
                HorizontalLayout { spacing: 8px;
                    LineEdit { text <=> root.model-path-input; horizontal-stretch: 1; placeholder-text: "D:\\models\\my-model.gguf  or  E:\\models"; }
                    GlassBtn { label: "Add"; icon: "plus"; primary: true; width: 102px; clicked => { root.model-add-path(); } }
                }
                SectionLabel { text: "DOWNLOAD FREE MODEL (explicit click, resumable, disk-checked)"; }
                HorizontalLayout { spacing: 8px;
                    GlassBtn { label: "Qwen3-8B 5.49GB"; width: 160px; clicked => { root.model-catalog(0); } }
                    GlassBtn { label: "Qwen3-4B 2.5GB"; width: 150px; clicked => { root.model-catalog(1); } }
                    GlassBtn { label: "Qwen3-1.7B 1.28GB"; width: 170px; clicked => { root.model-catalog(2); } }
                    GlassBtn { label: "Qwen3-14B 9GB"; width: 150px; clicked => { root.model-catalog(3); } }
                }
                SectionLabel { text: "LOAD PRESET + PROFILE"; }
                HorizontalLayout { spacing: 8px;
                    for pr in ["precise", "balanced", "creative"]: Pill { label: pr; active: root.load-preset == pr;
                        clicked => { root.load-preset = pr; root.load-preset-picked(pr); } }
                    GlassBtn { label: "Save profile"; width: 130px; clicked => { root.profile-save(); } }
                    GlassBtn { label: "Test model"; width: 120px; clicked => { root.model-test(); } }
                    GlassBtn { label: "Unload / free RAM"; danger: true; width: 170px; clicked => { root.model-unload(); } }
                }
                if root.perf-overlay != "": Text { text: root.perf-overlay; color: Theme.faint; font-size: 11px; }
            }
        }
    }
    if root.show-palette: Rectangle {
        background: #05070BB3;
        Rectangle {
            property <float> enter: 0;
            Timer { interval: 16ms; running: enter < 1; triggered => { enter = 1; } }
            opacity: enter;
            animate opacity { duration: Theme.anim; easing: ease-out; }
            width: 560px; height: 480px; x: (parent.width - self.width) / 2; y: 90px;
            background: Theme.raised; border-radius: 16px; border-color: #7C6CF066; drop-shadow-blur: 40px; drop-shadow-color: #00000088; drop-shadow-offset-y: 12px; border-width: 1px;
            VerticalLayout { padding: 16px; spacing: 10px;
                ModalHeader { icon: "command"; title: "Command palette";
                              subtitle: "Every action, one search away";
                              close => { root.show-palette = false; } }
                LineEdit { text <=> root.palette-query; placeholder-text: "Type to filter commands…";
                           edited(t) => { root.palette-filter(t); } }
                if root.palette-items.length == 0: Text { text: "Start typing to filter commands — modes, dashboard, diagnostics, export, voice, updates.";
                    color: Theme.muted; font-size: 13px; wrap: word-wrap; }
                ListView { vertical-stretch: 1;
                    for item[i] in root.palette-items: Rectangle {
                        height: 42px; border-radius: 10px;
                        background: pta.has-hover ? Theme.hover : transparent;
                        border-width: 1px; border-color: pta.has-hover ? Theme.border : transparent;
                        animate background, border-color { duration: 120ms; easing: ease-out; }
                        HorizontalLayout { padding-left: 12px; padding-right: 12px; spacing: 10px;
                            VerticalLayout { alignment: center;
                                Icon { name: "bolt"; width: 14px; height: 14px;
                                       tint: pta.has-hover ? #F2555A : Theme.faint; } }
                            Text { text: item; color: Theme.text; font-size: 13px; font-weight: 500;
                                   vertical-alignment: center; overflow: elide; horizontal-stretch: 1; }
                        }
                        pta := TouchArea { mouse-cursor: pointer; clicked => { root.palette-pick(i); } }
                    }
                }
                GlassBtn { label: "Close"; width: 180px; clicked => { root.show-palette = false; } }
            }
        }
    }
    if root.show-help: Rectangle {
        background: #05070BD9;
        Rectangle {
            property <float> enter: 0;
            Timer { interval: 16ms; running: enter < 1; triggered => { enter = 1; } }
            opacity: enter;
            animate opacity { duration: Theme.anim; easing: ease-out; }
            width: 560px; height: 520px; x: (parent.width - self.width) / 2;
            y: (parent.height - self.height) / 2;
            background: Theme.raised; border-radius: 16px; drop-shadow-blur: 40px; drop-shadow-color: #00000088; drop-shadow-offset-y: 12px; border-color: #7C6CF055; border-width: 1px;
            VerticalLayout { alignment: start; padding: 22px; spacing: 12px;
                ModalHeader { icon: "help"; title: "Keyboard + help";
                              subtitle: "Shortcuts, instant commands, safety";
                              close => { root.show-help = false; } }
                Text { text: "Alt+Space — summon/hide Vex anywhere (Windows)\nCtrl+K button — command palette (filter + click)\nEsc-Esc — stop Pilot immediately\nMic button / click Vex — push to talk\nWake word: say Roventis (Settings)\nInstant commands: open chrome · volume up · news · timer 5 minutes · alarm 7:30 am · pc status · startup apps · temp files · clear temp files (approval) · close notepad (approval) · explain my screen · orb demo · effort easy/normal/hard · reply in hindi/portuguese · classic/character mode\nRoutines: when I say movie time, do open youtube — then say the trigger (approval first) · list routines · delete routine movie time\nModes: Chat / Computer / Coding / Browser / Pilot / Multi-Agent\nSkins + emotes: sidebar pills (tint + whole-body motion)\nDashboard: live stats, diagnostics, doc search, scheduled tasks, model switch, export, audit + screenshots\nSafety: approvals show exact action; sandbox = workspace root; Vex never types passwords, cards or OTP.";
                       color: Theme.text; font-size: 13px; wrap: word-wrap; }
                GlassBtn { label: "Close"; primary: true; width: 110px; clicked => { root.show-help = false; } }
            }
        }
    }
    if root.show-onboard: Rectangle {
        background: #05070BE6;
        Rectangle {
            property <float> enter: 0;
            Timer { interval: 16ms; running: enter < 1; triggered => { enter = 1; } }
            opacity: enter;
            animate opacity { duration: Theme.anim; easing: ease-out; }
            width: 620px; height: 480px; x: (parent.width - self.width) / 2;
            y: (parent.height - self.height) / 2;
            background: Theme.raised; border-radius: 16px; drop-shadow-blur: 40px; drop-shadow-color: #00000088; drop-shadow-offset-y: 12px; border-color: #E5484D88; border-width: 1px;
            VerticalLayout { alignment: start; padding: 26px; spacing: 16px;
                HorizontalLayout { spacing: 14px;
                    LogoMark { size: 52px; }
                    VerticalLayout { alignment: center; spacing: 1px;
                        Text { text: "Welcome to Roventis Agent"; color: Theme.text; font-size: 24px; font-weight: 700; }
                        Text { text: "Your local AI agent — private by design"; color: Theme.faint; font-size: 12px; }
                    }
                }
                HorizontalLayout { spacing: 8px; alignment: center;
                    for i in [0, 1, 2]: Rectangle { width: 36px; height: 6px; border-radius: 3px;
                        background: root.onboard-step == i ? Theme.accent : Theme.border;
                        animate background { duration: Theme.anim; easing: ease-out; } }
                }
                Text { text: root.onboard-step == 0 ? "Step 1 of 3 — Pick your brain\n\nOne click sets up the free local model (Qwen3-8B, 5.49 GB). Nothing downloads until you click. Already have LM Studio? Vex can use that instead."
                        : root.onboard-step == 1 ? "Step 2 of 3 — Just ask\n\nType, talk with the mic, or press Alt+Space anywhere. Try: news, timer 5 minutes, pc status, open chrome."
                        : "Step 3 of 3 — You stay in control\n\nBefore Vex runs anything on your PC, you see the exact action and tap Approve or Deny. Passwords, cards and OTP are always typed by you, never Vex.";
                       color: Theme.text; font-size: 15px; wrap: word-wrap; }
                HorizontalLayout { spacing: 10px;
                    if root.onboard-step > 0: GlassBtn { label: "Back"; width: 110px;
                        clicked => { root.onboard-step -= 1; } }
                    if root.onboard-step < 2: GlassBtn { label: "Next"; icon: "check"; primary: true; width: 170px;
                        clicked => { root.onboard-step += 1; } }
                    if root.onboard-step == 2: GlassBtn { label: "Set up my model"; primary: true; width: 190px;
                               clicked => { root.show-onboard = false; root.show-setup = true; root.setup-detect(); } }
                    GlassBtn { label: "Skip — start chatting"; width: 200px; clicked => { root.onboard-done(); } }
                }
            }
        }
    }
}
export component PetWindow inherits Window {
    title: "Vex";
    no-frame: true;
    background: transparent;
    width: 260px; height: 340px;
    in-out property <string> bubble: "I am Vex. Click me to talk.";
    in-out property <bool> show-menu: false;
    in-out property <bool> muted: false;
    callback clicked();
    callback right-clicked();
    callback dragged(float, float);
    callback open-app();
    callback mute();
    callback hide-pet();
    callback quit-pet();
    Rectangle {
        border-radius: 10px; background: #08090D66;
        VerticalLayout {
            padding: 8px; spacing: 6px;
            Rectangle {
                border-radius: 12px; background: Theme.raised; border-width: 1px; border-color: #E5484D66;
                VerticalLayout { padding: 7px;
                    Text { text: root.bubble; color: Theme.text; font-size: 12px; font-weight: 600;
                           wrap: word-wrap; horizontal-alignment: center; } }
            }
            Rectangle { vertical-stretch: 1;
                VerticalLayout { alignment: center; spacing: 8px;
                    HorizontalLayout { alignment: center; LogoMark { size: 72px; } }
                    Text { text: "VEX"; color: #E5484D; font-size: 22px; font-weight: 700;
                           letter-spacing: 4px; horizontal-alignment: center; }
                }
            }
            if root.show-menu: VerticalLayout {
                spacing: 5px;
                for item in ["Open app", "Mute / unmute", "Hide pet", "Quit pet"]: Rectangle {
                    height: 32px; border-radius: 9px; background: Theme.raised;
                    border-width: 1px; border-color: Theme.border;
                    Text { text: item; color: Theme.text; font-size: 12px; font-weight: 700;
                           horizontal-alignment: center; vertical-alignment: center; }
                    TouchArea { clicked => {
                        if item == "Open app" { root.open-app(); }
                        if item == "Mute / unmute" { root.mute(); }
                        if item == "Hide pet" { root.hide-pet(); }
                        if item == "Quit pet" { root.quit-pet(); }
                    } }
                }
            }
        }
        TouchArea {
            property <length> start-x;
            property <length> start-y;
            property <bool> was-moved;
            pointer-event(ev) => {
                if ev.button == PointerEventButton.right && ev.kind == PointerEventKind.down {
                    root.right-clicked();
                }
                if ev.kind == PointerEventKind.down {
                    self.start-x = self.mouse-x; self.start-y = self.mouse-y; self.was-moved = false;
                }
            }
            moved => {
                if self.pressed {
                    let dx = self.mouse-x - self.start-x;
                    let dy = self.mouse-y - self.start-y;
                    if dx > 4px || dx < -4px || dy > 4px || dy < -4px { self.was-moved = true; }
                    root.dragged(dx / 1px, dy / 1px);
                }
            }
            clicked => { if !self.was-moved { root.clicked(); } }
        }
    }
}
}

struct State {
    cfg: Config,
    store: SessionStore,
    current: usize,
    cancel: Arc<AtomicBool>,
    wake_stop: Option<Arc<AtomicBool>>,
    setup_cancel: Arc<AtomicBool>,
    runner: Option<roventis_agent::setup::Runner>,
    pet_child: Option<std::process::Child>,
    last_release: Option<roventis_agent::update::ReleaseInfo>,
    session_filter: String,
    palette_actions: Vec<String>,
    gguf_cycle: usize,
    model_paths: Vec<String>,
}

thread_local! {
    static UI_STATE: RefCell<Option<Rc<RefCell<State>>>> = const { RefCell::new(None) };
}
fn ui_state() -> Rc<RefCell<State>> {
    UI_STATE.with(|s| s.borrow().clone().expect("UI state set in main"))
}
static APPROVAL_SLOT: std::sync::Mutex<Option<mpsc::Sender<bool>>> = std::sync::Mutex::new(None);

fn mode_key(label: &str) -> &'static str {
    agent::MODES
        .iter()
        .find(|m| m.label == label)
        .map(|m| m.key)
        .unwrap_or("chat")
}

/// v8: push appearance config into Slint Theme global + i18n labels (live).
fn apply_appearance(ui: &AppWindow, cfg: &Config) {
    let t = roventis_agent::appearance::theme_tokens(&cfg.theme_variant, &cfg.accent);
    let theme = ui.global::<Theme>();
    let c = |rgb: (u8, u8, u8)| slint::Color::from_rgb_u8(rgb.0, rgb.1, rgb.2);
    theme.set_accent(c(t.accent));
    theme.set_accent_hover(c(t.accent_hover));
    theme.set_bg(c(t.bg));
    theme.set_surface(c(t.surface));
    theme.set_raised(c(t.raised));
    theme.set_overlay(c(t.overlay));
    theme.set_hover(c(t.hover));
    theme.set_border(c(t.border));
    theme.set_text(c(t.text));
    theme.set_muted(c(t.muted));
    theme.set_faint(c(t.faint));
    theme.set_light(t.light);
    theme.set_anim(roventis_agent::appearance::anim_ms(
        &cfg.anim_speed,
        cfg.reduced_motion,
        cfg.performance_mode,
    ) as i64);
    theme.set_compact(cfg.density == "compact");
    theme.set_perf(cfg.performance_mode);
    theme.set_orb_style(cfg.orb_style.clone().into());
    ui.set_theme_variant(cfg.theme_variant.clone().into());
    ui.set_accent_name(cfg.accent.clone().into());
    ui.set_density(cfg.density.clone().into());
    ui.set_font_size_name(cfg.font_size.clone().into());
    ui.set_font_px(roventis_agent::appearance::font_px(&cfg.font_size));
    ui.set_anim_speed(cfg.anim_speed.clone().into());
    ui.set_sidebar_collapsed(cfg.sidebar_collapsed);
    ui.set_orb_style_name(cfg.orb_style.clone().into());
    ui.set_performance_mode(cfg.performance_mode);
    ui.set_ui_language(cfg.ui_language.clone().into());
    let l = |k: &str| roventis_agent::appearance::label(&cfg.ui_language, k);
    ui.set_lbl_new_chat(l("new_chat").into());
    ui.set_lbl_send(l("send").into());
    ui.set_lbl_settings(l("settings").into());
    ui.set_lbl_models(l("models").into());
    ui.set_lbl_dashboard(l("dashboard").into());
    ui.set_lbl_commands(l("commands").into());
    ui.set_lbl_help(l("help").into());
    ui.set_lbl_search(l("search_sessions").into());
}

fn refresh_models(ui: &AppWindow, st: &mut State, query: &str) {
    let folders = roventis_agent::models::default_scan_folders(&st.cfg.model_folders);
    let all =
        roventis_agent::models::scan_models(&folders, &st.cfg.model_favourites, &st.cfg.gguf_path);
    let shown = roventis_agent::models::filter_models(&all, query);
    st.model_paths = shown.iter().map(|m| m.path.clone()).collect();
    let rows: Vec<SharedString> = if shown.is_empty() {
        vec![
            "No .gguf found yet - download one below or add a folder/path (pendrive works).".into(),
        ]
    } else {
        shown.iter().map(|m| m.row().into()).collect()
    };
    ui.set_model_rows(ModelRc::new(VecModel::from(rows)));
    let profiles = roventis_agent::models::load_profiles();
    ui.set_model_status(format!(
        "{} model(s) found - current: {} - preset {} ctx {} temp {} - profiles: {} - recent: {}",
        all.len(),
        if st.cfg.gguf_path.is_empty() { "none selected".to_string() } else { st.cfg.model.clone() },
        st.cfg.load.preset, st.cfg.load.context, st.cfg.load.temperature,
        if profiles.is_empty() { "none".to_string() } else { profiles.iter().map(|p| p.name.clone()).collect::<Vec<_>>().join(", ") },
        st.cfg.recent_models.len()
    ).into());
    let text = st
        .store
        .sessions
        .get(st.current)
        .map(|x| {
            x.messages
                .iter()
                .map(|m| m.1.clone())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .unwrap_or_default();
    let used = roventis_agent::detail::estimate_tokens(&text);
    let (_pct, label) = roventis_agent::models::context_meter(used, st.cfg.load.context);
    ui.set_context_meter(label.into());
}

fn refresh(ui: &AppWindow, st: &State) {
    let q = st.session_filter.to_lowercase();
    let sessions: Vec<SharedString> = st
        .store
        .sessions
        .iter()
        .filter(|s| {
            q.is_empty()
                || s.title.to_lowercase().contains(&q)
                || s.messages
                    .iter()
                    .any(|(_, c)| c.to_lowercase().contains(&q))
        })
        .map(|s| s.title.clone().into())
        .collect();
    ui.set_sessions(ModelRc::new(VecModel::from(sessions)));
    ui.set_current_session(st.current as i32);
    let msgs: Vec<ChatMsg> = st
        .store
        .sessions
        .get(st.current)
        .map(|s| {
            s.messages
                .iter()
                .map(|(r, c)| ChatMsg {
                    role: r.clone().into(),
                    text: c.clone().into(),
                })
                .collect()
        })
        .unwrap_or_default();
    ui.set_messages(ModelRc::new(VecModel::from(msgs)));
    ui.set_routines_text(
        roventis_agent::v5::routines_summary(&roventis_agent::v5::load_routines()).into(),
    );
    ui.set_status(
        format!(
            "{} · {} · {} · workspace: {}",
            st.cfg.backend, st.cfg.model, st.cfg.endpoint, st.cfg.workspace_root
        )
        .into(),
    );
}

fn append_msg(ui: &AppWindow, role: &str, text: &str) {
    let mut v: Vec<ChatMsg> = ui.get_messages().iter().collect();
    v.push(ChatMsg {
        role: role.into(),
        text: text.into(),
    });
    ui.set_messages(ModelRc::new(VecModel::from(v)));
}

thread_local! {
    static CHAR_WEBVIEW: RefCell<Option<CharView>> = const { RefCell::new(None) };
}
#[cfg(windows)]
type CharView = wry::WebView;
#[cfg(not(windows))]
#[allow(dead_code)]
type CharView = ();

fn set_orb(ui: &AppWindow, orb: roventis_agent::v5::OrbState) {
    ui.set_orb_state(orb.key().into());
    ui.set_orb_label(orb.label().into());
}

fn vex_state(ui: &AppWindow, state: &str, bubble: &str) {
    ui.set_char_state(state.into());
    set_orb(
        ui,
        roventis_agent::v5::OrbState::from_vex_state(
            state,
            roventis_agent::v5::Effort::from_config(&ui.get_effort()),
        ),
    );
    if !bubble.is_empty() {
        ui.set_char_bubble(bubble.into());
    }
    #[cfg(windows)]
    CHAR_WEBVIEW.with(|w| {
        if let Some(view) = w.borrow().as_ref() {
            let js = format!(
                "window.vexSetState && vexSetState({}, {});",
                serde_json::to_string(state).unwrap(),
                serde_json::to_string(bubble).unwrap()
            );
            let _ = view.evaluate_script(&js);
        }
    });
}

fn vex_js(js: String) {
    #[cfg(windows)]
    CHAR_WEBVIEW.with(|w| {
        if let Some(view) = w.borrow().as_ref() {
            let _ = view.evaluate_script(&js);
        }
    });
    #[cfg(not(windows))]
    let _ = js;
}
fn toast(ui: &AppWindow, msg: &str) {
    ui.set_toast(msg.into());
}
fn dash_text(st: &State) -> String {
    use roventis_agent::detail::*;
    let stats = sys_stats(std::path::Path::new(&st.cfg.workspace_root));
    let mut out = String::from("SYSTEM (live)\n");
    for (k, v) in stats.summary_lines() {
        out.push_str(&format!("{k}: {v}\n"));
    }
    out.push_str(&format!(
        "\nMODEL\nbackend {} · model {} · endpoint {}\nworkspace {}\n",
        st.cfg.backend, st.cfg.model, st.cfg.endpoint, st.cfg.workspace_root
    ));
    let gguf_dir = if st.cfg.gguf_path.is_empty() {
        setup_dir()
    } else {
        std::path::Path::new(&st.cfg.gguf_path)
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(setup_dir)
    };
    let models = list_gguf_models(&gguf_dir);
    out.push_str(&format!("GGUF models found: {}\n", models.len()));
    for (n, _, gb) in models.iter().take(8) {
        out.push_str(&format!("  {n} ({gb:.2} GB)\n"));
    }
    out.push_str("\nRECENT SESSIONS\n");
    for sess in st.store.sessions.iter().take(6) {
        out.push_str(&format!(
            "  {} ({} msgs)\n",
            sess.title,
            sess.messages.len()
        ));
    }
    let tasks = load_scheduled();
    out.push_str(&format!("\nSCHEDULED TASKS: {}\n", tasks.len()));
    for t in tasks.iter().take(8) {
        out.push_str(&format!(
            "  [{}] {} every {}m next {} id {}\n",
            if t.enabled { "on" } else { "off" },
            t.title,
            t.every_minutes,
            t.next_run_unix,
            t.id
        ));
    }
    out.push_str(&format!(
        "\nV5\nHUD {} · effort {} (max {} tokens) · language {}\n{}\n",
        st.cfg.hud_mode,
        st.cfg.effort,
        roventis_agent::v5::Effort::from_config(&st.cfg.effort).max_tokens(),
        roventis_agent::v5::Language::from_config(&st.cfg.language).label(),
        roventis_agent::v5::routines_summary(&roventis_agent::v5::load_routines())
    ));
    let shots = screenshot_gallery();
    out.push_str(&format!("\nSCREENSHOT GALLERY: {} file(s)\n", shots.len()));
    for f in shots.iter().take(6) {
        out.push_str(&format!("  {}\n", f.display()));
    }
    out.push_str("\nAUDIT TIMELINE (latest)\n");
    let audit = read_audit_tail(12);
    if audit.is_empty() {
        out.push_str("  unavailable: no audit.log yet\n");
    }
    for line in audit {
        out.push_str(&format!("  {line}\n"));
    }
    out
}
fn all_skills() -> Vec<roventis_agent::skills::Skill> {
    let dir = roventis_agent::config::app_data_dir().join("skills");
    let mut v = roventis_agent::skills::bundled_skills();
    v.extend(roventis_agent::skills::load_user_skills(&dir));
    let disabled = roventis_agent::skills::load_disabled(
        &roventis_agent::config::app_data_dir().join("skills-disabled.json"),
    );
    roventis_agent::skills::apply_disabled(&mut v, &disabled);
    v
}

fn setup_dir() -> std::path::PathBuf {
    roventis_agent::config::app_data_dir().join("model")
}

#[cfg(windows)]
fn embed_character(ui: &AppWindow, pet: bool) {
    let handle = ui.window().window_handle();
    let (x, y, w, h) = if pet {
        (0, 0, 260, 340)
    } else {
        (24, 24, 248, 292)
    };
    let ui_weak = ui.as_weak();
    let builder = wry::WebViewBuilder::new()
        .with_bounds(wry::Rect {
            position: wry::dpi::LogicalPosition::new(x, y).into(),
            size: wry::dpi::LogicalSize::new(w, h).into(),
        })
        .with_html(include_str!("../character/panel.html"))
        .with_ipc_handler(move |req: wry::http::Request<String>| {
            if req.body() == "mic" {
                let ui_weak = ui_weak.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = ui_weak.upgrade() {
                        ui.invoke_mic();
                    }
                });
            }
        });
    match builder.build_as_child(&handle) {
        Ok(view) => CHAR_WEBVIEW.with(|w| *w.borrow_mut() = Some(view)),
        Err(e) => ui.set_status(
            format!("Character 3D unavailable (WebView2 runtime?): {e}. Fallback panel shown.")
                .into(),
        ),
    }
}
#[cfg(not(windows))]
fn embed_character(_ui: &AppWindow, _pet: bool) {}

fn run_pet() -> Result<(), slint::PlatformError> {
    let ui = PetWindow::new()?;
    let cfg = Config::load();
    if cfg.pet_x >= 0 && cfg.pet_y >= 0 {
        ui.window()
            .set_position(slint::PhysicalPosition::new(cfg.pet_x, cfg.pet_y));
    }
    #[cfg(windows)]
    {
        use raw_window_handle::HasWindowHandle;
        {
            let h = ui.window().window_handle();
            if let Ok(raw) = h.window_handle() {
                if let raw_window_handle::RawWindowHandle::Win32(w) = raw.as_raw() {
                    unsafe {
                        let hwnd = windows::Win32::Foundation::HWND(w.hwnd.get() as *mut _);
                        let _ = windows::Win32::UI::WindowsAndMessaging::SetWindowPos(
                            hwnd,
                            windows::Win32::UI::WindowsAndMessaging::HWND_TOPMOST,
                            0,
                            0,
                            0,
                            0,
                            windows::Win32::UI::WindowsAndMessaging::SWP_NOMOVE
                                | windows::Win32::UI::WindowsAndMessaging::SWP_NOSIZE,
                        );
                    }
                }
            }
        }
    }
    // Character WebView2 child fills pet window (Windows); fallback label elsewhere.
    #[cfg(windows)]
    {
        {
            let handle = ui.window().window_handle();
            let builder = wry::WebViewBuilder::new()
                .with_bounds(wry::Rect {
                    position: wry::dpi::LogicalPosition::new(0, 44).into(),
                    size: wry::dpi::LogicalSize::new(260, 296).into(),
                })
                .with_html(include_str!("../character/panel.html"));
            if let Ok(view) = builder.build_as_child(&handle) {
                CHAR_WEBVIEW.with(|w| *w.borrow_mut() = Some(view));
            }
        }
    }
    let muted = Rc::new(RefCell::new(false));
    {
        let ui_weak = ui.as_weak();
        let muted = muted.clone();
        ui.on_clicked(move || {
            let ui = ui_weak.unwrap();
            ui.set_bubble("Listening… speak, mortal.".into());
            let ui_weak2 = ui.as_weak();
            let is_muted = *muted.borrow();
            std::thread::spawn(move || {
                let r = roventis_agent::voice::listen_once();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = ui_weak2.upgrade() {
                        match r {
                            Ok(text) => {
                                ui.set_bubble(format!("Heard: {text}").into());
                                if !is_muted {
                                    let _ = roventis_agent::voice::speak(
                                        "Heard you. Open the app to send.",
                                    );
                                }
                            }
                            Err(_) => ui.set_bubble("I heard nothing. Try again.".into()),
                        }
                    }
                });
            });
        });
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_right_clicked(move || {
            let ui = ui_weak.unwrap();
            ui.set_show_menu(!ui.get_show_menu());
        });
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_dragged(move |dx, dy| {
            let ui = ui_weak.unwrap();
            let pos = ui.window().position();
            let scale = ui.window().scale_factor();
            let nx = pos.x + (dx * scale) as i32;
            let ny = pos.y + (dy * scale) as i32;
            ui.window()
                .set_position(slint::PhysicalPosition::new(nx, ny));
            let mut cfg = Config::load();
            cfg.pet_x = nx;
            cfg.pet_y = ny;
            let _ = cfg.save();
        });
    }
    ui.on_open_app(|| {
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new(exe).spawn();
        }
    });
    {
        let ui_weak = ui.as_weak();
        let muted = muted.clone();
        ui.on_mute(move || {
            let ui = ui_weak.unwrap();
            let m = !*muted.borrow();
            *muted.borrow_mut() = m;
            ui.set_muted(m);
            ui.set_bubble(
                if m {
                    "Muted. Finally, silence."
                } else {
                    "Unmuted. I speak again."
                }
                .into(),
            );
            ui.set_show_menu(false);
        });
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_hide_pet(move || {
            let _ = ui_weak.unwrap().hide();
        });
    }
    ui.on_quit_pet(|| std::process::exit(0));
    // Idle chatter, low frequency (pet fps is capped by character panel).
    let lines = [
        "Still here. Watching.",
        "Command me, mortal.",
        "Your desktop. My throne.",
        "Click me. Talk.",
    ];
    let idx = Rc::new(RefCell::new(0usize));
    let timer = slint::Timer::default();
    {
        let ui_weak = ui.as_weak();
        let idx = idx.clone();
        timer.start(
            slint::TimerMode::Repeated,
            std::time::Duration::from_secs(45),
            move || {
                if let Some(ui) = ui_weak.upgrade() {
                    let i = *idx.borrow();
                    *idx.borrow_mut() = i + 1;
                    ui.set_bubble(lines[i % lines.len()].into());
                }
            },
        );
    }
    ui.run()
}

fn main() -> Result<(), slint::PlatformError> {
    if let Ok(exe) = std::env::current_exe() {
        let _ = roventis_agent::update::apply_pending_on_startup(&exe);
    }
    if std::env::args().any(|a| a == "--pet") {
        return run_pet();
    }
    let ui = AppWindow::new()?;
    let cfg = Config::load();
    let mut store = SessionStore::load();
    if store.sessions.is_empty() {
        store.new_session();
    }
    if std::env::var("ROVENTIS_DEMO").is_ok() && store.sessions[0].messages.is_empty() {
        store.append(0, "user", "Open Chrome, then list my project files");
        store.append(0, "assistant", "One lightweight Rust app: Chat, Computer, Coding, Browser, Pilot master control, Multi-Agent, voice + instant commands — running your local Qwen3-8B. Shell, writes and Pilot clicks ask approval first; Esc-Esc stops Pilot.");
        store.append(
            0,
            "status",
            &roventis_agent::v5::status_frame("thinking", "normal · max 1536 tokens · English"),
        );
        store.append(
            0,
            "tool",
            "list_files -> Cargo.toml, src/main.rs, src/agent.rs, src/pilot.rs",
        );
    }
    let state = Rc::new(RefCell::new(State {
        cfg: cfg.clone(),
        store,
        current: 0,
        cancel: Arc::new(AtomicBool::new(false)),
        wake_stop: None,
        setup_cancel: Arc::new(AtomicBool::new(false)),
        runner: None,
        pet_child: None,
        last_release: None,
        session_filter: String::new(),
        palette_actions: Vec::new(),
        gguf_cycle: 0,
        model_paths: Vec::new(),
    }));
    UI_STATE.with(|s| *s.borrow_mut() = Some(state.clone()));
    ui.set_mode(agent::mode(&cfg.mode).label.into());
    ui.set_mode_hint(agent::mode(&cfg.mode).hint.into());
    ui.set_tts(cfg.tts_enabled);
    ui.set_wake(cfg.wake_word_enabled);
    ui.set_set_backend(cfg.backend.clone().into());
    ui.set_set_endpoint(cfg.endpoint.clone().into());
    ui.set_set_model(cfg.model.clone().into());
    ui.set_set_gguf(cfg.gguf_path.clone().into());
    ui.set_set_workspace(cfg.workspace_root.clone().into());
    ui.set_set_auto(cfg.auto_approve);
    ui.set_set_vision(cfg.vision_enabled);
    if std::env::var("ROVENTIS_SETTINGS").is_ok() {
        ui.set_show_settings(true);
    }
    // Screenshot/QA hook: ROVENTIS_SCREEN=settings|dashboard|palette|help|onboard
    match std::env::var("ROVENTIS_SCREEN").as_deref() {
        Ok("settings") | Ok("browser") => ui.set_show_settings(true),
        Ok("dashboard") => ui.set_show_dashboard(true),
        Ok("palette") => ui.set_show_palette(true),
        Ok("help") => ui.set_show_help(true),
        Ok("onboard") => ui.set_show_onboard(true),
        Ok("models") => {
            ui.set_show_models(true);
            ui.invoke_models_refresh("".into());
        }
        Ok("approval") => {
            ui.set_approval_text("shell: cargo test --release  (workspace root only)".into());
            ui.set_show_approval(true);
        }
        Ok("update") => {
            ui.set_update_banner(
                "Update v7.0.0 available — million-dollar UI. SHA256 verified before apply.".into(),
            );
        }
        Ok("restart") => ui.set_show_restart_confirm(true),
        Ok("toast") => ui.set_toast("Model selected — Qwen3-8B Q4_K_M".into()),
        Ok("templates") => {
            ui.set_show_palette(true);
            ui.invoke_palette_filter("template".into());
        }
        _ => {}
    }
    ui.set_pet_enabled(cfg.pet_enabled);
    ui.set_reduced_motion(cfg.reduced_motion);
    ui.set_auto_update(cfg.auto_update_check);
    ui.set_update_last_checked(cfg.update_last_checked.clone().into());
    ui.set_skill_pick(cfg.skill_pick.clone().into());
    ui.set_intensity(cfg.intensity.clone().into());
    ui.set_memory_enabled(cfg.memory_enabled);
    ui.set_muted(cfg.muted);
    ui.set_start_windows(cfg.start_with_windows);
    ui.set_min_tray(cfg.minimize_to_tray);
    ui.set_effort(cfg.effort.clone().into());
    ui.set_language(cfg.language.clone().into());
    ui.set_hud_mode(cfg.hud_mode.clone().into());
    ui.set_browser_engine(cfg.browser_engine.clone().into());
    ui.set_obscura_path(cfg.obscura_path.clone().into());
    ui.set_obscura_stealth(cfg.obscura_stealth);
    ui.set_obscura_proxy(cfg.obscura_proxy.clone().into());
    ui.set_obscura_status(roventis_agent::obscura::status_line(&cfg.obscura_path).into());
    apply_appearance(&ui, &cfg);
    if let Ok(th) = std::env::var("ROVENTIS_THEME") {
        let mut c2 = cfg.clone();
        c2.theme_variant = th;
        apply_appearance(&ui, &c2);
    }
    if let Ok(tab) = std::env::var("ROVENTIS_TAB") {
        ui.set_settings_tab(tab.into());
    }
    // Screenshot/QA hooks: ROVENTIS_HUD=classic|character, ROVENTIS_ORB=<state>
    if let Ok(hud) = std::env::var("ROVENTIS_HUD") {
        ui.set_hud_mode(hud.into());
    }
    if let Ok(orb) = std::env::var("ROVENTIS_ORB") {
        if let Some(o) = roventis_agent::v5::OrbState::parse(&orb) {
            set_orb(&ui, o);
        }
    }
    {
        let mut names: Vec<SharedString> = vec!["Auto skill".into(), "No skill".into()];
        names.extend(
            all_skills()
                .iter()
                .filter(|s| s.enabled)
                .map(|s| s.name.clone().into()),
        );
        ui.set_skill_names(ModelRc::new(VecModel::from(names)));
    }
    if !cfg.setup_done {
        ui.set_show_setup(true);
        ui.set_setup_status("Checking for an existing local model…".into());
    }
    refresh(&ui, &state.borrow());
    if ui.get_hud_mode() != "classic" {
        embed_character(&ui, false);
    }
    if cfg.reduced_motion {
        #[cfg(windows)]
        CHAR_WEBVIEW.with(|w| {
            if let Some(v) = w.borrow().as_ref() {
                let _ = v.evaluate_script("window.vexReduced && vexReduced(true);");
            }
        });
    }
    if cfg.auto_update_check {
        ui.invoke_update_check();
    }
    // Summon hotkey (Alt+Space) + tray — Windows; honest no-op elsewhere.
    #[cfg(windows)]
    {
        let ui_weak = ui.as_weak();
        let hotkey = roventis_agent::summon::start_hotkey(
            &cfg.hotkey,
            Box::new(move || {
                let ui_weak = ui_weak.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = ui_weak.upgrade() {
                        if ui.window().is_visible() {
                            let _ = ui.hide();
                        } else {
                            let _ = ui.show();
                        }
                    }
                });
            }),
        );
        match hotkey {
            Ok(h) => {
                Box::leak(Box::new(h));
            }
            Err(e) => ui.set_status(format!("Summon hotkey unavailable (conflict?): {e}").into()),
        }
        let ui_weak = ui.as_weak();
        let tray = roventis_agent::summon::start_tray(Box::new(move |action| {
            use roventis_agent::summon::TrayAction::*;
            let ui_weak = ui_weak.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = ui_weak.upgrade() {
                    match action {
                        Open => {
                            let _ = ui.show();
                        }
                        Pet => ui.invoke_pet_toggled(true),
                        Mute => ui.invoke_mute_toggled(true),
                        Quit => std::process::exit(0),
                    }
                }
            });
        }));
        if let Ok(t) = tray {
            Box::leak(Box::new(t));
        }
    }

    let ui_weak = ui.as_weak();
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_secs(5),
        move || {
            {
                let now = chrono::Local::now().timestamp();
                let mut tasks = roventis_agent::detail::load_scheduled();
                let due = roventis_agent::detail::due_tasks(&tasks, now);
                if !due.is_empty() {
                    for t in &due {
                        roventis_agent::detail::mark_run(&mut tasks, &t.id, now);
                    }
                    let _ = roventis_agent::detail::save_scheduled(&tasks);
                    if let Some(ui) = ui_weak.upgrade() {
                        for t in due {
                            append_msg(&ui, "tool", &format!("Scheduled task: {}", t.title));
                            if !ui.get_busy() {
                                start_turn(&ui, &ui_state(), t.prompt.clone());
                            }
                        }
                    }
                }
            }
            for text in roventis_agent::extras::due_reminders() {
                if let Some(ui) = ui_weak.upgrade() {
                    append_msg(&ui, "assistant", &format!("Reminder: {text}"));
                    toast(&ui, &format!("⏰ {text}"));
                    set_orb(&ui, roventis_agent::v5::OrbState::Done);
                    if ui.get_tts() {
                        let t = text.clone();
                        std::thread::spawn(move || {
                            let _ = roventis_agent::voice::speak(&format!("Reminder. {t}"));
                        });
                    }
                }
            }
        },
    );

    {
        let state = state.clone();
        let ui_weak = ui.as_weak();
        ui.on_send(move || {
            let ui = ui_weak.unwrap();
            let text = ui.get_input_text().to_string();
            if text.trim().is_empty() || ui.get_busy() {
                return;
            }
            ui.set_input_text("".into());
            start_turn(&ui, &state, text);
        });
    }
    {
        let state = state.clone();
        ui.on_stop(move || {
            state.borrow().cancel.store(true, Ordering::Relaxed);
            roventis_agent::pilot::request_stop();
        });
    }
    macro_rules! wire {
        ($on:ident, $body:expr) => {{
            let state = state.clone();
            let ui_weak = ui.as_weak();
            ui.$on(move |arg| {
                let ui = ui_weak.unwrap();
                let mut st = state.borrow_mut();
                $body(&ui, &mut st, arg)
            });
        }};
    }
    macro_rules! wire0 {
        ($on:ident, $body:expr) => {{
            let state = state.clone();
            let ui_weak = ui.as_weak();
            ui.$on(move || {
                let ui = ui_weak.unwrap();
                let mut st = state.borrow_mut();
                $body(&ui, &mut st, ())
            });
        }};
    }
    wire0!(on_new_chat, |ui: &AppWindow, st: &mut State, _arg: ()| {
        st.current = st.store.new_session();
        refresh(ui, st);
    });
    wire0!(on_delete_chat, |ui: &AppWindow,
                            st: &mut State,
                            _arg: ()| {
        if st.current < st.store.sessions.len() {
            st.store.sessions.remove(st.current);
        }
        if st.store.sessions.is_empty() {
            st.store.new_session();
        }
        st.current = 0;
        st.store.save();
        refresh(ui, st);
    });
    wire!(on_select_session, |ui: &AppWindow,
                              st: &mut State,
                              idx: i32| {
        let q = st.session_filter.to_lowercase();
        let visible: Vec<usize> = st
            .store
            .sessions
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                q.is_empty()
                    || s.title.to_lowercase().contains(&q)
                    || s.messages
                        .iter()
                        .any(|(_, c)| c.to_lowercase().contains(&q))
            })
            .map(|(i, _)| i)
            .collect();
        st.current = visible
            .get(idx.max(0) as usize)
            .copied()
            .unwrap_or_else(|| st.current.min(st.store.sessions.len().saturating_sub(1)));
        refresh(ui, st);
    });
    wire!(
        on_mode_changed,
        |ui: &AppWindow, st: &mut State, label: SharedString| {
            let key = mode_key(&label);
            st.cfg.mode = key.into();
            ui.set_mode_hint(agent::mode(key).hint.into());
            let _ = st.cfg.save();
        }
    );
    wire!(on_approve, |ui: &AppWindow, _st: &mut State, yes: bool| {
        ui.set_show_approval(false);
        if let Some(tx) = APPROVAL_SLOT.lock().unwrap().take() {
            let _ = tx.send(yes);
        }
    });
    wire!(on_tts_toggled, |_ui: &AppWindow,
                           st: &mut State,
                           on: bool| {
        st.cfg.tts_enabled = on;
        let _ = st.cfg.save();
    });
    {
        let state = state.clone();
        let ui_weak = ui.as_weak();
        ui.on_wake_toggled(move |on| {
            let ui = ui_weak.unwrap();
            let mut st = state.borrow_mut();
            st.cfg.wake_word_enabled = on;
            let _ = st.cfg.save();
            if on {
                let ui_weak2 = ui.as_weak();
                match roventis_agent::voice::start_wake_listener(move |cmd| {
                    let ui_weak3 = ui_weak2.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(ui) = ui_weak3.upgrade() {
                            start_turn(&ui, &ui_state(), cmd);
                        }
                    });
                }) {
                    Ok(stop) => {
                        st.wake_stop = Some(stop);
                        ui.set_status("Wake word listening: say Roventis".into());
                        set_orb(&ui, roventis_agent::v5::OrbState::Wake);
                    }
                    Err(e) => {
                        ui.set_wake(false);
                        append_msg(&ui, "assistant", &e);
                    }
                }
            } else if let Some(stop) = st.wake_stop.take() {
                stop.store(true, Ordering::Relaxed);
                ui.set_status("Wake word off.".into());
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_mic(move || {
            let ui = ui_weak.unwrap();
            ui.set_status("Listening… speak now".into());
            vex_state(&ui, "listening", "Speak. I am listening, mortal.");
            let ui_weak2 = ui.as_weak();
            std::thread::spawn(move || {
                let result = roventis_agent::voice::listen_once();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = ui_weak2.upgrade() {
                        match result {
                            Ok(text) => {
                                ui.set_input_text(text.into());
                                ui.set_status("Heard you — press Send.".into());
                                vex_state(&ui, "idle", "Heard you. Press Send.");
                            }
                            Err(e) => {
                                append_msg(&ui, "assistant", &e);
                                ui.set_status("Mic: nothing heard.".into());
                                vex_state(&ui, "error", "I heard nothing.");
                            }
                        }
                    }
                });
            });
        });
    }
    {
        let state = state.clone();
        let ui_weak = ui.as_weak();
        ui.on_screen(move || {
            let ui = ui_weak.unwrap();
            let cfg = state.borrow().cfg.clone();
            ui.set_busy(true);
            vex_state(&ui, "tool", "Looking at your screen…");
            let ui_weak2 = ui.as_weak();
            std::thread::spawn(move || {
                let msg = screen_answer(&cfg);
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = ui_weak2.upgrade() {
                        let unavailable = msg.contains("unavailable");
                        append_msg(&ui, "assistant", &msg);
                        ui.set_busy(false);
                        if unavailable {
                            vex_state(&ui, "error", "Screen explain unavailable — see chat.");
                        } else {
                            vex_state(&ui, "speaking", "That is what I see.");
                        }
                    }
                });
            });
        });
    }
    wire0!(on_save_settings, |ui: &AppWindow,
                              st: &mut State,
                              _arg: ()| {
        let backend = ui.get_set_backend().to_string();
        let mut endpoint = ui.get_set_endpoint().to_string();
        if backend != st.cfg.backend && backend != "gguf" {
            endpoint = Config::endpoint_for(&backend).into();
            ui.set_set_endpoint(endpoint.clone().into());
        }
        st.cfg.backend = backend;
        st.cfg.endpoint = endpoint;
        st.cfg.model = ui.get_set_model().to_string();
        st.cfg.gguf_path = ui.get_set_gguf().to_string();
        st.cfg.workspace_root = ui.get_set_workspace().to_string();
        st.cfg.auto_approve = ui.get_set_auto();
        st.cfg.vision_enabled = ui.get_set_vision();
        st.cfg.effort = ui.get_effort().to_string();
        st.cfg.language = ui.get_language().to_string();
        st.cfg.hud_mode = ui.get_hud_mode().to_string();
        st.cfg.browser_engine = ui.get_browser_engine().to_string();
        st.cfg.obscura_path = ui.get_obscura_path().to_string();
        st.cfg.obscura_stealth = ui.get_obscura_stealth();
        st.cfg.obscura_proxy = ui.get_obscura_proxy().to_string();
        st.cfg.theme_variant = ui.get_theme_variant().to_string();
        st.cfg.accent = ui.get_accent_name().to_string();
        st.cfg.density = ui.get_density().to_string();
        st.cfg.font_size = ui.get_font_size_name().to_string();
        st.cfg.anim_speed = ui.get_anim_speed().to_string();
        st.cfg.sidebar_collapsed = ui.get_sidebar_collapsed();
        st.cfg.orb_style = ui.get_orb_style_name().to_string();
        st.cfg.performance_mode = ui.get_performance_mode();
        st.cfg.ui_language = ui.get_ui_language().to_string();
        apply_appearance(ui, &st.cfg.clone());
        let errs = st.cfg.validate();
        if errs.is_empty() {
            let _ = st.cfg.save();
            ui.set_show_settings(false);
            refresh(ui, st);
        } else {
            ui.set_set_test_result(errs.join("; ").into());
        }
    });
    {
        let ui_weak = ui.as_weak();
        ui.on_test_connection(move || {
            let ui = ui_weak.unwrap();
            let mut cfg = Config::load();
            cfg.backend = ui.get_set_backend().to_string();
            cfg.endpoint = ui.get_set_endpoint().to_string();
            cfg.model = ui.get_set_model().to_string();
            cfg.gguf_path = ui.get_set_gguf().to_string();
            ui.set_set_test_result("Testing…".into());
            let ui_weak2 = ui.as_weak();
            std::thread::spawn(move || {
                let rt = tokio::runtime::Runtime::new().unwrap();
                let (ok, msg) = rt.block_on(LlmClient::new(&cfg).test_connection());
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = ui_weak2.upgrade() {
                        ui.set_set_test_result(
                            format!("{} {msg}", if ok { "OK" } else { "FAIL" }).into(),
                        );
                    }
                });
            });
        });
    }

    // ---------- v8 Obscura callbacks ----------
    {
        let ui_weak = ui.as_weak();
        ui.on_obscura_refresh(move || {
            let ui = ui_weak.unwrap();
            let path = ui.get_obscura_path().to_string();
            ui.set_obscura_status(roventis_agent::obscura::status_line(&path).into());
        });
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_obscura_test(move || {
            let ui = ui_weak.unwrap();
            let path_in = ui.get_obscura_path().to_string();
            let stealth = ui.get_obscura_stealth();
            let proxy = ui.get_obscura_proxy().to_string();
            let Some(path) = roventis_agent::obscura::detect(&path_in) else {
                ui.set_obscura_status("Obscura not installed — click Download Obscura first (69.5 MB, SHA256 verified). Chrome engine still works.".into());
                return;
            };
            ui.set_obscura_status(format!("Testing {} — fetching example.com…", path.display()).into());
            let ui_weak2 = ui.as_weak();
            std::thread::spawn(move || {
                let rt = tokio::runtime::Runtime::new().unwrap();
                let r = rt.block_on(roventis_agent::obscura::test_fetch(&path, stealth, &proxy));
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = ui_weak2.upgrade() {
                        ui.set_obscura_status(match r { Ok(m) => m, Err(e) => format!("Obscura test FAIL: {e}") }.into());
                    }
                });
            });
        });
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_obscura_download(move || {
            let ui = ui_weak.unwrap();
            ui.set_obscura_status("Downloading Obscura v0.2.9 Windows build (69.5 MB) from GitHub…".into());
            let ui_weak2 = ui.as_weak();
            std::thread::spawn(move || {
                let rt = tokio::runtime::Runtime::new().unwrap();
                let ui_weak3 = ui_weak2.clone();
                let r = rt.block_on(roventis_agent::obscura::download_windows(move |done, total| {
                    let ui_weak4 = ui_weak3.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(ui) = ui_weak4.upgrade() {
                            ui.set_obscura_status(format!("Downloading Obscura: {:.1} / {:.1} MB",
                                done as f64 / 1e6, total as f64 / 1e6).into());
                        }
                    });
                }));
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = ui_weak2.upgrade() {
                        match r {
                            Ok(p) => {
                                ui.set_obscura_path(p.display().to_string().into());
                                ui.set_obscura_status(format!("Obscura installed + SHA256 verified: {} · {} — click Test engine, then Save.",
                                    p.display(),
                                    roventis_agent::obscura::version_of(&p).unwrap_or_default()).into());
                            }
                            Err(e) => ui.set_obscura_status(format!("Obscura download failed: {e}").into()),
                        }
                    }
                });
            });
        });
    }

    wire0!(
        on_appearance_picked,
        |ui: &AppWindow, st: &mut State, _a: ()| {
            st.cfg.theme_variant = ui.get_theme_variant().to_string();
            st.cfg.accent = ui.get_accent_name().to_string();
            st.cfg.density = ui.get_density().to_string();
            st.cfg.font_size = ui.get_font_size_name().to_string();
            st.cfg.anim_speed = ui.get_anim_speed().to_string();
            st.cfg.sidebar_collapsed = ui.get_sidebar_collapsed();
            st.cfg.orb_style = ui.get_orb_style_name().to_string();
            st.cfg.performance_mode = ui.get_performance_mode();
            st.cfg.ui_language = ui.get_ui_language().to_string();
            let cfg = st.cfg.clone();
            apply_appearance(ui, &cfg);
            let _ = st.cfg.save();
        }
    );
    wire0!(on_sidebar_toggled, |ui: &AppWindow,
                                st: &mut State,
                                _a: ()| {
        st.cfg.sidebar_collapsed = !st.cfg.sidebar_collapsed;
        ui.set_sidebar_collapsed(st.cfg.sidebar_collapsed);
        let _ = st.cfg.save();
    });
    // ---------- v3 detail callbacks ----------
    wire0!(on_dash_refresh, |ui: &AppWindow, st: &mut State, _a: ()| {
        ui.set_dash_text(dash_text(st).into());
    });
    wire0!(on_diagnostics, |ui: &AppWindow, st: &mut State, _a: ()| {
        let mut out = String::from("DIAGNOSTICS (local, no network)\n");
        for (name, ok, detail) in roventis_agent::detail::run_diagnostics(&st.cfg) {
            out.push_str(&format!(
                "{} {name}: {detail}\n",
                if ok { "PASS" } else { "FAIL" }
            ));
        }
        ui.set_dash_text(out.into());
        toast(ui, "Diagnostics done");
    });
    wire0!(on_doc_search, |ui: &AppWindow, st: &mut State, _a: ()| {
        let q = ui.get_doc_query().to_string();
        let root = std::path::PathBuf::from(&st.cfg.workspace_root);
        let ui_weak2 = ui.as_weak();
        ui.set_dash_text("Indexing workspace documents…".into());
        std::thread::spawn(move || {
            let chunks = roventis_agent::detail::index_folder(&root, 2000);
            let hits = roventis_agent::detail::search_docs(&chunks, &q, 10);
            let mut out = format!(
                "DOC SEARCH '{q}' — {} chunks indexed, {} hits\n",
                chunks.len(),
                hits.len()
            );
            for (score, path, snip) in hits {
                out.push_str(&format!("\n[{score:.2}] {}\n{snip}\n", path.display()));
            }
            if out.lines().count() <= 1 {
                out.push_str("No matches.\n");
            }
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = ui_weak2.upgrade() {
                    ui.set_dash_text(out.into());
                }
            });
        });
    });
    wire!(
        on_export_chat,
        |ui: &AppWindow, st: &mut State, fmt: SharedString| {
            if let Some(sess) = st.store.sessions.get(st.current) {
                let dir = roventis_agent::config::app_data_dir().join("exports");
                let _ = std::fs::create_dir_all(&dir);
                let ext = if fmt.as_str() == "html" { "html" } else { "md" };
                let body = if ext == "html" {
                    roventis_agent::detail::export_chat_html(&sess.title, &sess.messages)
                } else {
                    roventis_agent::detail::export_chat_md(&sess.title, &sess.messages)
                };
                let path = dir.join(format!("chat-{}.{ext}", sess.id));
                match std::fs::write(&path, body) {
                    Ok(()) => toast(ui, &format!("Exported {}", path.display())),
                    Err(e) => toast(ui, &roventis_agent::appearance::plain_error(&e.to_string())),
                }
            }
        }
    );
    wire0!(on_sched_add, |ui: &AppWindow, st: &mut State, _a: ()| {
        let title = ui.get_sched_title().to_string();
        let mins: u64 = ui.get_sched_minutes().parse().unwrap_or(60).max(1);
        if title.trim().is_empty() {
            toast(ui, "Type a scheduled prompt first");
            return;
        }
        let now = chrono::Local::now().timestamp();
        match roventis_agent::detail::add_scheduled_task(title.trim(), title.trim(), mins, now) {
            Ok(t) => {
                toast(ui, &format!("Scheduled every {mins}m: {}", t.title));
                ui.set_dash_text(dash_text(st).into());
            }
            Err(e) => toast(ui, &roventis_agent::appearance::plain_error(&e.to_string())),
        }
    });
    wire0!(on_model_switch, |ui: &AppWindow, st: &mut State, _a: ()| {
        let dir = if st.cfg.gguf_path.is_empty() {
            setup_dir()
        } else {
            std::path::Path::new(&st.cfg.gguf_path)
                .parent()
                .map(|p| p.to_path_buf())
                .unwrap_or_else(setup_dir)
        };
        let models = roventis_agent::detail::list_gguf_models(&dir);
        if models.is_empty() {
            toast(ui, "No GGUF models found near setup folder");
            ui.set_dash_text(dash_text(st).into());
            return;
        }
        let (name, path, gb) = &models[st.gguf_cycle % models.len()];
        st.gguf_cycle += 1;
        st.cfg.gguf_path = path.display().to_string();
        st.cfg.model = name.clone();
        let _ = st.cfg.save();
        ui.set_set_gguf(st.cfg.gguf_path.clone().into());
        ui.set_set_model(name.clone().into());
        toast(
            ui,
            &format!("Model: {name} ({gb:.2} GB) — restart runner to load"),
        );
        ui.set_dash_text(dash_text(st).into());
        refresh(ui, st);
    });

    wire!(
        on_models_refresh,
        |ui: &AppWindow, st: &mut State, q: SharedString| {
            refresh_models(ui, st, &q);
        }
    );
    wire!(on_model_pick, |ui: &AppWindow, st: &mut State, idx: i32| {
        let Some(path) = st.model_paths.get(idx.max(0) as usize).cloned() else {
            return;
        };
        st.cfg.gguf_path = path.clone();
        st.cfg.model = std::path::Path::new(&path)
            .file_stem()
            .map(|x| x.to_string_lossy().into_owned())
            .unwrap_or_default();
        st.cfg.recent_models.retain(|r| r != &path);
        st.cfg.recent_models.insert(0, path.clone());
        st.cfg.recent_models.truncate(10);
        let _ = st.cfg.save();
        ui.set_set_gguf(path.into());
        ui.set_set_model(st.cfg.model.clone().into());
        toast(
            ui,
            &format!(
                "Selected {} - restart runner / Test model to load",
                st.cfg.model
            ),
        );
        refresh_models(ui, st, "");
        refresh(ui, st);
    });
    wire!(on_model_fav, |ui: &AppWindow, st: &mut State, idx: i32| {
        if let Some(path) = st.model_paths.get(idx.max(0) as usize).cloned() {
            if st.cfg.model_favourites.contains(&path) {
                st.cfg.model_favourites.retain(|f| f != &path);
            } else {
                st.cfg.model_favourites.push(path);
            }
            let _ = st.cfg.save();
            refresh_models(ui, st, "");
        }
    });
    wire0!(on_model_add_path, |ui: &AppWindow,
                               st: &mut State,
                               _a: ()| {
        let input = ui.get_model_path_input().to_string();
        let path = std::path::PathBuf::from(input.trim().trim_matches('"'));
        if path.is_file() && input.to_lowercase().ends_with(".gguf") {
            st.cfg.gguf_path = path.to_string_lossy().into_owned();
            st.cfg.model = path
                .file_stem()
                .map(|x| x.to_string_lossy().into_owned())
                .unwrap_or_default();
            if let Some(parent) = path.parent() {
                let f = parent.to_string_lossy().into_owned();
                if !st.cfg.model_folders.contains(&f) {
                    st.cfg.model_folders.push(f);
                }
            }
            toast(ui, &format!("Added + selected {}", st.cfg.model));
        } else if path.is_dir() {
            let f = path.to_string_lossy().into_owned();
            if !st.cfg.model_folders.contains(&f) {
                st.cfg.model_folders.push(f);
            }
            toast(ui, "Folder added - rescanning");
        } else {
            toast(
                ui,
                "Path not found - paste a real .gguf file or folder path",
            );
            return;
        }
        let _ = st.cfg.save();
        ui.set_model_path_input("".into());
        refresh_models(ui, st, "");
    });
    wire!(on_model_catalog, |ui: &AppWindow,
                             st: &mut State,
                             idx: i32| {
        let cat = roventis_agent::models::catalog();
        let Some(entry) = cat.get(idx.max(0) as usize) else {
            return;
        };
        // Reuse setup download flow status; explicit click only, disk-checked in setup.
        ui.set_show_models(false);
        ui.set_show_setup(true);
        ui.set_setup_status(
            format!(
                "Download {} ({:.2} GB, {}) - use Download button; file: {}",
                entry.name, entry.size_gb, entry.license, entry.filename
            )
            .into(),
        );
        toast(
            ui,
            &format!("Catalog: {} - confirm download in setup", entry.name),
        );
        let _ = st;
    });
    wire!(
        on_load_preset_picked,
        |ui: &AppWindow, st: &mut State, name: SharedString| {
            let ctx = st.cfg.load.context;
            st.cfg.load = roventis_agent::models::LoadSettings::preset(&name);
            st.cfg.load.context = ctx;
            st.cfg.temperature = st.cfg.load.temperature;
            let _ = st.cfg.save();
            toast(
                ui,
                &format!(
                    "Preset {name}: temp {} top-p {}",
                    st.cfg.load.temperature, st.cfg.load.top_p
                ),
            );
            refresh_models(ui, st, "");
        }
    );
    wire0!(on_profile_save, |ui: &AppWindow, st: &mut State, _a: ()| {
        if st.cfg.gguf_path.is_empty() {
            toast(ui, "Select a model first, then save profile");
            return;
        }
        let name = format!(
            "{}-{}",
            st.cfg.model.chars().take(24).collect::<String>(),
            st.cfg.load.preset
        );
        let list = roventis_agent::models::upsert_profile(
            roventis_agent::models::load_profiles(),
            roventis_agent::models::Profile {
                name: name.clone(),
                gguf_path: st.cfg.gguf_path.clone(),
                model: st.cfg.model.clone(),
                load: st.cfg.load.clone(),
            },
        );
        match roventis_agent::models::save_profiles(&list) {
            Ok(()) => {
                st.cfg.active_profile = name.clone();
                let _ = st.cfg.save();
                toast(ui, &format!("Profile saved: {name}"));
            }
            Err(e) => toast(ui, &roventis_agent::appearance::plain_error(&e.to_string())),
        }
        refresh_models(ui, st, "");
    });
    wire!(on_profile_pick, |ui: &AppWindow,
                            st: &mut State,
                            idx: i32| {
        let profiles = roventis_agent::models::load_profiles();
        if let Some(p) = profiles.get(idx.max(0) as usize) {
            st.cfg.gguf_path = p.gguf_path.clone();
            st.cfg.model = p.model.clone();
            st.cfg.load = p.load.clone();
            st.cfg.active_profile = p.name.clone();
            let _ = st.cfg.save();
            ui.set_load_preset(p.load.preset.clone().into());
            toast(ui, &format!("Profile: {} - restart runner to load", p.name));
            refresh_models(ui, st, "");
        }
    });
    wire0!(on_model_unload, |ui: &AppWindow, st: &mut State, _a: ()| {
        if let Some(mut r) = st.runner.take() {
            let _ = r.stop();
            toast(ui, "Model unloaded - RAM freed");
        } else {
            toast(
                ui,
                "No local runner running (LM Studio/Kobold models unload in that app)",
            );
        }
        ui.set_perf_overlay("unloaded".into());
    });
    wire0!(on_model_test, |ui: &AppWindow, st: &mut State, _a: ()| {
        ui.invoke_test_connection();
        let _ = st;
    });
    wire!(on_template_pick, |ui: &AppWindow,
                             st: &mut State,
                             idx: i32| {
        let templates = roventis_agent::models::prompt_templates();
        if let Some((_n, text)) = templates.get(idx.max(0) as usize) {
            ui.set_input_text((*text).into());
            toast(ui, "Template loaded into composer");
        }
        let _ = st;
    });
    wire!(
        on_palette_filter,
        |ui: &AppWindow, st: &mut State, q: SharedString| {
            let cmds = roventis_agent::detail::filter_palette(&q);
            st.palette_actions = cmds.iter().map(|c| c.action.clone()).collect();
            let items: Vec<SharedString> = cmds
                .iter()
                .map(|c| format!("{} — {}", c.label, c.hint).into())
                .collect();
            ui.set_palette_items(ModelRc::new(VecModel::from(items)));
        }
    );
    wire!(on_palette_pick, |ui: &AppWindow,
                            st: &mut State,
                            idx: i32| {
        let action = st
            .palette_actions
            .get(idx.max(0) as usize)
            .cloned()
            .unwrap_or_default();
        ui.set_show_palette(false);
        match action.as_str() {
            "new_chat" => ui.invoke_new_chat(),
            "open_settings" => ui.set_show_settings(true),
            "system_stats" | "scheduled_tasks" | "screenshot_gallery" | "audit_log" => {
                ui.set_show_dashboard(true);
                ui.set_dash_text(dash_text(st).into());
            }
            "diagnostics" => {
                ui.set_show_dashboard(true);
                ui.invoke_diagnostics();
            }
            "search_docs" => ui.set_show_dashboard(true),
            "export_md" => ui.invoke_export_chat("md".into()),
            "export_html" => ui.invoke_export_chat("html".into()),
            "switch_model" | "open_models" => {
                ui.set_show_models(true);
                ui.invoke_models_refresh("".into());
            }
            "memory" | "skills" => ui.set_show_settings(true),
            "toggle_voice" => {
                let v = !ui.get_tts();
                ui.set_tts(v);
                ui.invoke_tts_toggled(v);
            }
            "toggle_pet" => {
                let v = !ui.get_pet_enabled();
                ui.set_pet_enabled(v);
                ui.invoke_pet_toggled(v);
            }
            "check_updates" => ui.invoke_update_check(),
            // v5: run as instant commands (deferred: palette closure holds state)
            "news" | "pc_status" | "startup_apps" | "temp_size" | "clear_temp"
            | "list_routines" | "timer_5" | "orb_demo" | "screen_explain" => {
                let text = match action.as_str() {
                    "news" => "news",
                    "pc_status" => "pc status",
                    "startup_apps" => "startup apps",
                    "temp_size" => "temp files",
                    "clear_temp" => "clear temp files",
                    "list_routines" => "list routines",
                    "timer_5" => "timer 5 minutes",
                    "orb_demo" => "orb demo",
                    _ => "explain my screen",
                }
                .to_string();
                let ui_weak = ui.as_weak();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = ui_weak.upgrade() {
                        start_turn(&ui, &ui_state(), text);
                    }
                });
            }
            a if a.starts_with("effort:") => {
                let v = a[7..].to_string();
                st.cfg.effort = v.clone();
                let _ = st.cfg.save();
                ui.set_effort(v.clone().into());
                set_orb(ui, roventis_agent::v5::Effort::from_config(&v).orb_state());
                toast(ui, &format!("Effort: {v}"));
            }
            a if a.starts_with("language:") => {
                let v = a[9..].to_string();
                st.cfg.language = v.clone();
                let _ = st.cfg.save();
                ui.set_language(v.clone().into());
                toast(
                    ui,
                    &format!(
                        "Reply language: {}",
                        roventis_agent::v5::Language::from_config(&v).label()
                    ),
                );
            }
            a if a.starts_with("hud:") => {
                let v = a[4..].to_string();
                st.cfg.hud_mode = v.clone();
                let _ = st.cfg.save();
                ui.set_hud_mode(v.clone().into());
                toast(ui, &format!("HUD: {v} (panel applies on restart)"));
            }
            a if a.starts_with("mode:") => {
                let label = match &a[5..] {
                    "chat" => "Chat",
                    "computer" => "Computer",
                    "coding" => "Coding",
                    "browser" => "Browser",
                    "pilot" => "Pilot",
                    _ => "Multi-Agent",
                };
                ui.set_mode(label.into());
                ui.invoke_mode_changed(label.into());
            }
            _ => {}
        }
    });
    wire!(
        on_session_search,
        |ui: &AppWindow, st: &mut State, q: SharedString| {
            st.session_filter = q.to_string();
            refresh(ui, st);
        }
    );
    wire0!(on_attach_file, |ui: &AppWindow, _st: &mut State, _a: ()| {
        let path = ui.get_attach_path().to_string();
        match std::fs::read_to_string(path.trim()) {
            Ok(text) => {
                let preview: String = text.chars().take(6000).collect();
                let cur = ui.get_input_text().to_string();
                ui.set_input_text(
                    format!("{cur}\n[Attached file: {}]\n{preview}\n", path.trim()).into(),
                );
                toast(ui, "File attached (preview in message)");
            }
            Err(e) => toast(ui, &format!("Attach failed (text files only): {e}")),
        }
    });
    wire!(on_vex_skin, |ui: &AppWindow,
                        _st: &mut State,
                        name: SharedString| {
        vex_js(format!(
            "window.vexSkin && vexSkin({});",
            serde_json::to_string(name.as_str()).unwrap()
        ));
        toast(ui, &format!("Vex skin: {name}"));
    });
    wire!(on_vex_emote, |ui: &AppWindow,
                         _st: &mut State,
                         name: SharedString| {
        vex_js(format!(
            "window.vexEmote && vexEmote({});",
            serde_json::to_string(name.as_str()).unwrap()
        ));
        vex_state(ui, "speaking", &format!("*{name}*"));
    });
    wire0!(on_onboard_done, |ui: &AppWindow, st: &mut State, _a: ()| {
        ui.set_show_onboard(false);
        st.cfg.setup_done = true;
        let _ = st.cfg.save();
    });
    // ---------- v5 callbacks ----------
    wire!(
        on_effort_picked,
        |ui: &AppWindow, st: &mut State, v: SharedString| {
            st.cfg.effort = v.to_string();
            let _ = st.cfg.save();
            let effort = roventis_agent::v5::Effort::from_config(&v);
            set_orb(ui, effort.orb_state());
            toast(
                ui,
                &format!(
                    "Effort: {} (max {} tokens)",
                    effort.key(),
                    effort.max_tokens()
                ),
            );
        }
    );
    wire!(
        on_language_picked,
        |ui: &AppWindow, st: &mut State, v: SharedString| {
            st.cfg.language = v.to_string();
            let _ = st.cfg.save();
            toast(
                ui,
                &format!(
                    "Reply language: {}",
                    roventis_agent::v5::Language::from_config(&v).label()
                ),
            );
        }
    );
    wire!(on_hud_picked, |ui: &AppWindow,
                          st: &mut State,
                          v: SharedString| {
        st.cfg.hud_mode = v.to_string();
        let _ = st.cfg.save();
        toast(ui, &format!("HUD: {v} (sidebar panel applies on restart)"));
    });
    // ---------- v2 callbacks ----------
    wire!(
        on_skill_picked,
        |_ui: &AppWindow, st: &mut State, v: SharedString| {
            st.cfg.skill_pick = v.to_string();
            let _ = st.cfg.save();
        }
    );
    {
        let state = state.clone();
        let ui_weak = ui.as_weak();
        ui.on_suggestion(move |v| {
            let ui = ui_weak.unwrap();
            ui.set_show_dashboard(false);
            start_turn(&ui, &state, v.to_string());
        });
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_char_clicked(move || {
            ui_weak.unwrap().invoke_mic();
        });
    }
    ui.on_open_preview(|| {
        let p = std::env::current_exe()
            .ok()
            .and_then(|e| e.parent().map(|d| d.join("character/preview.html")))
            .filter(|p| p.exists())
            .unwrap_or_else(|| std::path::PathBuf::from("character/preview.html"));
        #[cfg(windows)]
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", &p.to_string_lossy()])
            .spawn();
        #[cfg(not(windows))]
        let _ = std::process::Command::new("xdg-open").arg(&p).spawn();
    });
    wire!(on_reduced_toggled, |_ui: &AppWindow,
                               st: &mut State,
                               v: bool| {
        st.cfg.reduced_motion = v;
        let _ = st.cfg.save();
        #[cfg(windows)]
        CHAR_WEBVIEW.with(|w| {
            if let Some(view) = w.borrow().as_ref() {
                let _ = view.evaluate_script(&format!("window.vexReduced && vexReduced({v});"));
            }
        });
    });
    wire!(
        on_auto_update_toggled,
        |_ui: &AppWindow, st: &mut State, v: bool| {
            st.cfg.auto_update_check = v;
            let _ = st.cfg.save();
        }
    );
    {
        let state = state.clone();
        let ui_weak = ui.as_weak();
        ui.on_pet_toggled(move |on| {
            let ui = ui_weak.unwrap();
            let mut st = state.borrow_mut();
            st.cfg.pet_enabled = on;
            let _ = st.cfg.save();
            if on {
                if st.pet_child.is_none() {
                    match std::env::current_exe()
                        .and_then(|e| std::process::Command::new(e).arg("--pet").spawn())
                    {
                        Ok(child) => {
                            st.pet_child = Some(child);
                            vex_state(&ui, "idle", "Pet mode. I will haunt your desktop.");
                        }
                        Err(e) => ui.set_status(format!("Pet failed to start: {e}").into()),
                    }
                }
            } else if let Some(mut child) = st.pet_child.take() {
                let _ = child.kill();
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_setup_detect(move || {
            let ui = ui_weak.unwrap();
            ui.set_setup_status("Detecting LM Studio / KoboldCpp / local runner…".into());
            let ui_weak2 = ui.as_weak();
            std::thread::spawn(move || {
                let rt = tokio::runtime::Runtime::new().unwrap();
                let found = rt.block_on(roventis_agent::setup::detect_endpoints());
                let st = roventis_agent::setup::setup_state(&setup_dir());
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = ui_weak2.upgrade() {
                        let live: Vec<String> = found.iter().filter(|e| e.reachable)
                            .map(|e| format!("{} ({})", e.name, e.url)).collect();
                        let free = st.free_disk_bytes.map(|b| format!("{:.1} GB free", b as f64 / 1e9))
                            .unwrap_or_else(|| "free space unknown".into());
                        if live.is_empty() {
                            ui.set_setup_status(format!("No local model endpoint found. Model on disk: {}. Runner: {}. {free}. Download needs ~6 GB — click Download only if you have space.",
                                if st.model_present { "yes" } else { "no" },
                                if st.runner_present { "yes" } else { "no" }).into());
                        } else {
                            ui.set_setup_status(format!("Found: {}. You can close this and chat.", live.join(", ")).into());
                            vex_state(&ui, "speaking", "Model found. We are in business.");
                        }
                    }
                });
            });
        });
    }
    {
        let state = state.clone();
        let ui_weak = ui.as_weak();
        ui.on_setup_download(move || {
            let ui = ui_weak.unwrap();
            let cancel = Arc::new(AtomicBool::new(false));
            state.borrow_mut().setup_cancel = cancel.clone();
            ui.set_setup_status("Downloading… (pause keeps progress for resume)".into());
            vex_state(&ui, "tool", "Downloading my brain. 5.49 GB of evil.");
            let ui_weak2 = ui.as_weak();
            std::thread::spawn(move || {
                let rt = tokio::runtime::Runtime::new().unwrap();
                let ui_weak3 = ui_weak2.clone();
                let result = rt.block_on(roventis_agent::setup::ensure_model_and_runner(
                    &setup_dir(),
                    cancel,
                    move |p| {
                        let ui_weak4 = ui_weak3.clone();
                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(ui) = ui_weak4.upgrade() {
                                if let Some(pct) = p.percent {
                                    ui.set_setup_progress((pct / 100.0) as f32);
                                }
                                ui.set_setup_status(
                                    format!(
                                        "{}: {:.2} GB{} · {:.1} MB/s",
                                        p.phase,
                                        p.done as f64 / 1e9,
                                        p.percent
                                            .map(|x| format!(" ({x:.1}%)"))
                                            .unwrap_or_default(),
                                        p.speed_bps / 1e6
                                    )
                                    .into(),
                                );
                            }
                        });
                    },
                ));
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = ui_weak2.upgrade() {
                        match result {
                            Ok(st) if st.ready() => {
                                ui.set_setup_progress(1.0);
                                ui.set_setup_status(
                                    "Model + runner ready. Click Start / stop runner.".into(),
                                );
                                vex_state(&ui, "speaking", "Brain installed. Start the runner.");
                                let s2 = ui_state();
                                let mut b = s2.borrow_mut();
                                b.cfg.setup_done = true;
                                b.cfg.gguf_path = st.model_path.to_string_lossy().into();
                                let _ = b.cfg.save();
                            }
                            Ok(_) => ui.set_setup_status(
                                "Paused. Progress kept — click Download to resume.".into(),
                            ),
                            Err(e) => {
                                ui.set_setup_status(format!("Setup failed: {e}").into());
                                vex_state(&ui, "error", "Download failed. Check space/network.");
                            }
                        }
                    }
                });
            });
        });
    }
    {
        let state = state.clone();
        ui.on_setup_pause(move || {
            state.borrow().setup_cancel.store(true, Ordering::Relaxed);
        });
    }
    {
        let state = state.clone();
        let ui_weak = ui.as_weak();
        {
            let ui_weak2 = ui.as_weak();
            ui.on_restart_app(move || {
                let _ = ui_weak2;
                if let Ok(exe) = std::env::current_exe() {
                    let args: Vec<String> = std::env::args().skip(1).collect();
                    let _ = std::process::Command::new(exe).args(args).spawn();
                }
                std::process::exit(0);
            });
        }
        {
            let state2 = state.clone();
            let ui_weak2 = ui.as_weak();
            ui.on_restart_runner(move || {
                let ui = ui_weak2.unwrap();
                let mut st = state2.borrow_mut();
                if let Some(mut r) = st.runner.take() {
                    let _ = r.stop();
                }
                ui.invoke_runner_toggle();
                toast(&ui, "Model runner restarting…");
            });
        }
        ui.on_runner_toggle(move || {
            let ui = ui_weak.unwrap();
            let mut st = state.borrow_mut();
            if let Some(mut r) = st.runner.take() {
                let _ = r.stop();
                ui.set_setup_status("Local runner stopped.".into());
                vex_state(&ui, "idle", "Runner stopped. I nap now.");
                return;
            }
            let s = roventis_agent::setup::setup_state(&setup_dir());
            match (s.runner_path, s.model_present) {
                (Some(exe), true) => match roventis_agent::setup::Runner::start(&exe, &s.model_path, 8080) {
                    Ok(r) => {
                        st.runner = Some(r);
                        st.cfg.backend = "custom".into();
                        st.cfg.endpoint = "http://127.0.0.1:8080/v1".into();
                        st.cfg.setup_done = true;
                        let _ = st.cfg.save();
                        ui.set_set_endpoint(st.cfg.endpoint.clone().into());
                        ui.set_setup_status("Runner starting on 127.0.0.1:8080 — model loads in ~10-30s, then chat.".into());
                        vex_state(&ui, "thinking", "Waking the local brain…");
                    }
                    Err(e) => ui.set_setup_status(format!("Runner failed: {e}").into()),
                },
                _ => ui.set_setup_status("Model/runner not installed yet — click Download first.".into()),
            }
        });
    }
    {
        let state = state.clone();
        let ui_weak = ui.as_weak();
        ui.on_update_check(move || {
            let ui = ui_weak.unwrap();
            let endpoint = state.borrow().cfg.update_endpoint.clone();
            ui.set_update_status("Checking GitHub Releases…".into());
            let ui_weak2 = ui.as_weak();
            std::thread::spawn(move || {
                let rt = tokio::runtime::Runtime::new().unwrap();
                let r = rt.block_on(roventis_agent::update::check_for_update(&endpoint));
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = ui_weak2.upgrade() {
                        {
                            let now = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
                            ui.set_update_last_checked(now.clone().into());
                            let st = ui_state();
                            st.borrow_mut().cfg.update_last_checked = now;
                            let _ = st.borrow().cfg.save();
                        }
                        match r {
                            Ok(Some(rel)) => {
                                ui.set_update_banner(roventis_agent::update::update_banner(&rel.version, &rel.notes).into());
                                ui.set_update_status(format!("Update {} available.\n{}\nClick Download + apply (SHA256 verified, backup kept).",
                                    rel.version, rel.notes.chars().take(400).collect::<String>()).into());
                                ui_state().borrow_mut().last_release = Some(rel);
                            }
                            Ok(None) => ui.set_update_status(format!("Up to date (v{}). Repo is public - auto-update works for everyone.",
                                roventis_agent::update::CURRENT_VERSION).into()),
                            Err(e) => ui.set_update_status(format!("Update check: {e}").into()),
                        }
                    }
                });
            });
        });
    }
    {
        let state = state.clone();
        let ui_weak = ui.as_weak();
        ui.on_update_apply(move || {
            let ui = ui_weak.unwrap();
            let rel = state.borrow().last_release.clone();
            let Some(rel) = rel else {
                ui.set_update_status("Check for updates first.".into()); return;
            };
            if rel.sha256.is_none() {
                ui.set_update_status("Refusing: release has no SHA256 checksum to verify.".into()); return;
            }
            ui.set_update_status(format!("Downloading {}…", rel.asset_name).into());
            let ui_weak2 = ui.as_weak();
            std::thread::spawn(move || {
                let rt = tokio::runtime::Runtime::new().unwrap();
                let dest = roventis_agent::config::app_data_dir().join("update").join(&rel.asset_name);
                let ui_weak3 = ui_weak2.clone();
                let r = rt.block_on(roventis_agent::update::download_and_verify(
                    &rel.asset_url, &dest, rel.sha256.as_deref(), move |done, total| {
                        let ui_weak4 = ui_weak3.clone();
                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(ui) = ui_weak4.upgrade() {
                                ui.set_update_status(format!("Downloading update: {:.1} / {:.1} MB",
                                    done as f64 / 1e6, total as f64 / 1e6).into());
                            }
                        });
                    }));
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = ui_weak2.upgrade() {
                        match r.and_then(|p| {
                            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
                            roventis_agent::update::apply_update(&p, &exe).map(|_| ())
                        }) {
                            Ok(()) => ui.set_update_status("Update verified + staged. Restart Roventis Agent to apply (backup kept for rollback).".into()),
                            Err(e) => ui.set_update_status(format!("Update refused/failed: {e}").into()),
                        }
                    }
                });
            });
        });
    }

    {
        let ui_weak = ui.as_weak();
        ui.on_update_rollback(move || {
            let ui = ui_weak.unwrap();
            match std::env::current_exe()
                .map_err(|e| e.to_string())
                .and_then(|exe| roventis_agent::update::rollback(&exe))
            {
                Ok(_) => ui.set_update_status(
                    "Rollback staged from backup. Restart Roventis Agent to apply.".into(),
                ),
                Err(e) => ui.set_update_status(format!("Rollback: {e}").into()),
            }
        });
    }
    wire!(
        on_intensity_picked,
        |_ui: &AppWindow, st: &mut State, v: SharedString| {
            st.cfg.intensity = v.to_string();
            let _ = st.cfg.save();
        }
    );
    wire!(on_mute_toggled, |_ui: &AppWindow,
                            st: &mut State,
                            v: bool| {
        st.cfg.muted = v;
        let _ = st.cfg.save();
    });
    wire!(on_memory_toggled, |_ui: &AppWindow,
                              st: &mut State,
                              v: bool| {
        st.cfg.memory_enabled = v;
        let _ = st.cfg.save();
    });
    wire!(
        on_min_tray_toggled,
        |_ui: &AppWindow, st: &mut State, v: bool| {
            st.cfg.minimize_to_tray = v;
            let _ = st.cfg.save();
        }
    );
    {
        let state = state.clone();
        let ui_weak = ui.as_weak();
        ui.on_start_windows_toggled(move |on| {
            let ui = ui_weak.unwrap();
            let mut st = state.borrow_mut();
            st.cfg.start_with_windows = on;
            let _ = st.cfg.save();
            match roventis_agent::summon::set_start_with_windows(on) {
                Ok(()) => ui.set_status(
                    if on {
                        "Vex will start with Windows."
                    } else {
                        "Start with Windows off."
                    }
                    .into(),
                ),
                Err(e) => ui.set_status(format!("Start with Windows: {e}").into()),
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_voice_preview(move || {
            let ui = ui_weak.unwrap();
            let cfg = state.borrow().cfg.clone();
            vex_state(&ui, "speaking", "Listen well, mortal.");
            std::thread::spawn(move || {
                let inten = roventis_agent::personality::Intensity::parse(&cfg.intensity)
                    .unwrap_or(roventis_agent::personality::Intensity::Evil);
                let seed = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let _ = roventis_agent::voice::speak_evil_laugh(inten, seed, None);
                let _ = roventis_agent::voice::speak_evil(
                    roventis_agent::personality::greeting(inten, seed),
                    inten,
                    Some(cfg.voice_pitch),
                    Some(cfg.voice_rate),
                    if cfg.voice_name.is_empty() {
                        None
                    } else {
                        Some(cfg.voice_name.as_str())
                    },
                );
            });
        });
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_memory_refresh(move || {
            let ui = ui_weak.unwrap();
            if let Ok(store) =
                roventis_agent::memory::MemoryStore::open(roventis_agent::config::app_data_dir())
            {
                ui.set_memory_text(store.export().into());
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_memory_undo(move || {
            let ui = ui_weak.unwrap();
            if let Ok(mut store) =
                roventis_agent::memory::MemoryStore::open(roventis_agent::config::app_data_dir())
            {
                let _ = store.undo_last();
                ui.set_memory_text(store.export().into());
                vex_state(&ui, "idle", "Forgotten. Mostly.");
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_memory_clear(move || {
            let ui = ui_weak.unwrap();
            if let Ok(mut store) =
                roventis_agent::memory::MemoryStore::open(roventis_agent::config::app_data_dir())
            {
                let _ = store.clear();
                ui.set_memory_text(store.export().into());
                vex_state(&ui, "idle", "Memory wiped, mortal.");
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_memory_export(move || {
            let ui = ui_weak.unwrap();
            if let Ok(store) =
                roventis_agent::memory::MemoryStore::open(roventis_agent::config::app_data_dir())
            {
                let dest = roventis_agent::config::app_data_dir().join("memory-export.md");
                let _ = std::fs::write(&dest, store.export());
                ui.set_status(format!("Memory exported: {}", dest.display()).into());
            }
        });
    }
    if !state.borrow().cfg.setup_done {
        ui.set_show_onboard(true);
    }
    if std::env::var("ROVENTIS_SCREEN").as_deref() == Ok("models") {
        ui.invoke_models_refresh("".into());
    }
    ui.run()
}

fn screen_answer(cfg: &Config) -> String {
    let path = std::path::Path::new(&cfg.workspace_root).join("screenshot.png");
    if let Err(e) = roventis_agent::pilot::screenshot(&path) {
        return format!("Screenshot failed: {e}");
    }
    // Local vision only: labelled unavailable (screenshot saved) when the
    // endpoint cannot/should not see it. Never sent to the cloud.
    if let Some(why) = roventis_agent::v5::screen_explain_blocker(cfg) {
        return format!("{why} ({})", path.display());
    }
    let Ok(bytes) = std::fs::read(&path) else {
        return format!(
            "Screen explain unavailable: screenshot unreadable. ({})",
            path.display()
        );
    };
    let rt = tokio::runtime::Runtime::new().unwrap();
    match rt.block_on(LlmClient::new(cfg).chat_vision(
        "Describe what is on this screen, briefly and accurately.",
        &roventis_agent::llm::base64_encode(&bytes),
    )) {
        Ok(text) if !text.trim().is_empty() => text,
        Ok(_) => format!(
            "Screen explain unavailable: local vision endpoint returned nothing (model may not support images). Screenshot saved: {}",
            path.display()
        ),
        Err(e) => format!(
            "Screen explain unavailable: local vision endpoint failed (model may not support images): {e}. Screenshot saved: {}",
            path.display()
        ),
    }
}

/// Speak a reply if TTS is on (evil voice, respects mute).
fn speak_reply(cfg: &Config, reply: &str) {
    if cfg.tts_enabled && !cfg.muted {
        let r = reply.to_string();
        let cfg2 = cfg.clone();
        std::thread::spawn(move || {
            let inten = roventis_agent::personality::Intensity::parse(&cfg2.intensity)
                .unwrap_or(roventis_agent::personality::Intensity::Evil);
            let _ = roventis_agent::voice::speak_evil(
                &r,
                inten,
                Some(cfg2.voice_pitch),
                Some(cfg2.voice_rate),
                None,
            );
        });
    }
}

/// Finish an instant/routine turn on the UI thread: store, refresh, orb.
fn post_reply(ui_weak: slint::Weak<AppWindow>, current: usize, reply: String) {
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = ui_weak.upgrade() {
            let state2 = ui_state();
            state2
                .borrow_mut()
                .store
                .append(current, "assistant", &reply);
            refresh(&ui, &state2.borrow());
            ui.set_busy(false);
            if reply.starts_with("Error") || reply.starts_with("Denied") {
                vex_state(&ui, "error", "That did not run.");
            } else {
                set_orb(&ui, roventis_agent::v5::OrbState::Done);
                ui.set_char_bubble(reply.chars().take(90).collect::<String>().into());
            }
        }
    });
}

/// Show the approval card and run `action` on a thread only if approved.
fn approval_then<F>(ui: &AppWindow, current: usize, cfg: Config, approval_text: String, action: F)
where
    F: FnOnce() -> String + Send + 'static,
{
    let ui_weak = ui.as_weak();
    std::thread::spawn(move || {
        let (tx, rx) = mpsc::channel::<bool>();
        *APPROVAL_SLOT.lock().unwrap() = Some(tx);
        let ui_weak2 = ui_weak.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = ui_weak2.upgrade() {
                vex_state(&ui, "approval", "Approve this exact action?");
                ui.set_approval_text(approval_text.into());
                ui.set_show_approval(true);
            }
        });
        let reply = if rx.recv().unwrap_or(false) {
            action()
        } else {
            "Denied. Nothing ran.".to_string()
        };
        speak_reply(&cfg, &reply);
        post_reply(ui_weak, current, reply);
    });
}

/// Orb demo tour: cycle every state in the sidebar/status orb.
fn orb_demo(ui: &AppWindow, current: usize, cfg: Config) {
    let ui_weak = ui.as_weak();
    std::thread::spawn(move || {
        for orb in roventis_agent::v5::orb_demo_tour() {
            let ui_weak2 = ui_weak.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = ui_weak2.upgrade() {
                    set_orb(&ui, orb);
                    ui.set_status(format!("Orb demo: {}", orb.label()).into());
                    ui.set_char_bubble(format!("Orb: {}", orb.label()).into());
                }
            });
            std::thread::sleep(std::time::Duration::from_millis(900));
        }
        let reply = "Orb demo done: wake → listening → thinking easy/normal/hard → tool → speaking → done → error → idle.".to_string();
        speak_reply(&cfg, &reply);
        post_reply(ui_weak, current, reply);
    });
}

fn start_turn(ui: &AppWindow, state: &Rc<RefCell<State>>, text: String) {
    start_turn_inner(ui, state, text, true);
}

fn start_turn_inner(ui: &AppWindow, state: &Rc<RefCell<State>>, text: String, allow_routine: bool) {
    let (cfg, history, current) = {
        let mut st = state.borrow_mut();
        let cur = st.current;
        st.store.append(cur, "user", &text);
        // Status/tool timeline rows are UI history, not model input.
        let history: Vec<(String, String)> = st.store.sessions[st.current]
            .messages
            .iter()
            .filter(|(r, _)| r == "user" || r == "assistant")
            .cloned()
            .collect();
        (st.cfg.clone(), history, st.current)
    };
    refresh(ui, &state.borrow());
    ui.set_busy(true);
    if cfg.mode == "pilot" {
        vex_state(
            ui,
            "pilot",
            "Pilot mode. I take the mouse. Esc-Esc stops me.",
        );
    } else {
        vex_state(ui, "thinking", "Thinking…");
    }

    // Routines: exact trigger phrase runs its action after approval.
    // (Routine create/list/delete commands fall through to instant parse.)
    let parsed = roventis_agent::instant::parse(&text);
    let is_routine_mgmt = matches!(
        parsed,
        Some(
            roventis_agent::instant::Instant::RoutineCreate(..)
                | roventis_agent::instant::Instant::RoutineList
                | roventis_agent::instant::Instant::RoutineDelete(_)
        )
    );
    if allow_routine && !is_routine_mgmt {
        if let Some(routine) =
            roventis_agent::v5::find_routine(&roventis_agent::v5::load_routines(), &text).cloned()
        {
            let action = routine.action.clone();
            let approval_text =
                format!("Routine \"{}\" \u{2192} {action}\nRun it?", routine.trigger);
            // Instant action: execute after approval. Anything else: run as
            // a normal agent turn (tool approvals still apply inside).
            if let Some(cmd) = roventis_agent::instant::parse(&action) {
                let workspace = cfg.workspace_root.clone();
                approval_then(ui, current, cfg.clone(), approval_text, move || {
                    if cmd.needs_approval() {
                        // The routine approval above covers this exact action.
                        return match &cmd {
                            roventis_agent::instant::Instant::ClearTemp => {
                                roventis_agent::v5::clear_temp()
                                    .unwrap_or_else(|e| format!("Error: {e}"))
                            }
                            roventis_agent::instant::Instant::CloseApp(app) => {
                                roventis_agent::v5::close_app(app)
                                    .unwrap_or_else(|e| format!("Error: {e}"))
                            }
                            _ => unreachable!(),
                        };
                    }
                    let rt = tokio::runtime::Runtime::new().unwrap();
                    rt.block_on(roventis_agent::instant::execute(&cmd, &workspace))
                        .unwrap_or_else(|e| e)
                });
            } else {
                let ui_weak = ui.as_weak();
                std::thread::spawn(move || {
                    let (tx, rx) = mpsc::channel::<bool>();
                    *APPROVAL_SLOT.lock().unwrap() = Some(tx);
                    let ui_weak2 = ui_weak.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(ui) = ui_weak2.upgrade() {
                            vex_state(&ui, "approval", "Approve this routine?");
                            ui.set_approval_text(approval_text.into());
                            ui.set_show_approval(true);
                        }
                    });
                    if rx.recv().unwrap_or(false) {
                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(ui) = ui_weak.upgrade() {
                                ui.set_busy(false);
                                start_turn_inner(&ui, &ui_state(), action, false);
                            }
                        });
                    } else {
                        post_reply(ui_weak, current, "Denied. Routine did not run.".into());
                    }
                });
            }
            return;
        }
    }

    if let Some(cmd) = parsed {
        use roventis_agent::instant::Instant;
        // UI-state commands update live config + orb immediately.
        match &cmd {
            Instant::SetEffort(e) => {
                state.borrow_mut().cfg.effort = e.clone();
                let _ = state.borrow().cfg.save();
                ui.set_effort(e.clone().into());
                set_orb(ui, roventis_agent::v5::Effort::from_config(e).orb_state());
            }
            Instant::SetLanguage(code) => {
                state.borrow_mut().cfg.language = code.clone();
                let _ = state.borrow().cfg.save();
                ui.set_language(code.clone().into());
            }
            Instant::SetHud(mode) => {
                state.borrow_mut().cfg.hud_mode = mode.clone();
                let _ = state.borrow().cfg.save();
                ui.set_hud_mode(mode.clone().into());
            }
            Instant::OrbDemo => {
                orb_demo(ui, current, cfg.clone());
                return;
            }
            Instant::ScreenExplain => {
                vex_state(ui, "tool", "Looking at your screen\u{2026}");
                let cfg2 = cfg.clone();
                let ui_weak = ui.as_weak();
                std::thread::spawn(move || {
                    let reply = screen_answer(&cfg2);
                    speak_reply(&cfg2, &reply);
                    post_reply(ui_weak, current, reply);
                });
                return;
            }
            _ => {}
        }
        if cmd.needs_approval() {
            let approval_text = cmd.approval_text();
            approval_then(
                ui,
                current,
                cfg.clone(),
                approval_text,
                move || match &cmd {
                    Instant::ClearTemp => {
                        roventis_agent::v5::clear_temp().unwrap_or_else(|e| format!("Error: {e}"))
                    }
                    Instant::CloseApp(app) => {
                        roventis_agent::v5::close_app(app).unwrap_or_else(|e| format!("Error: {e}"))
                    }
                    _ => unreachable!(),
                },
            );
            return;
        }
        let workspace = cfg.workspace_root.clone();
        let cfg2 = cfg.clone();
        let ui_weak = ui.as_weak();
        std::thread::spawn(move || {
            let rt = tokio::runtime::Runtime::new().unwrap();
            let reply = rt
                .block_on(roventis_agent::instant::execute(&cmd, &workspace))
                .unwrap_or_else(|e| e);
            speak_reply(&cfg2, &reply);
            post_reply(ui_weak, current, reply);
        });
        return;
    }

    // Memory brain: extract durable facts, visible chip via bubble.
    if cfg.memory_enabled {
        let facts = roventis_agent::memory::extract_facts(&text);
        if !facts.is_empty() {
            if let Ok(mut store) =
                roventis_agent::memory::MemoryStore::open(roventis_agent::config::app_data_dir())
            {
                let mut remembered = Vec::new();
                for f in &facts {
                    if store.add(f).is_ok() {
                        remembered.push(f.clone());
                    }
                }
                if !remembered.is_empty() {
                    ui.set_skill_chip(format!("remembered: {}", remembered.join("; ")).into());
                }
            }
        }
        if text.to_lowercase().starts_with("forget ") {
            let q = text[7..].trim().to_string();
            if let Ok(mut store) =
                roventis_agent::memory::MemoryStore::open(roventis_agent::config::app_data_dir())
            {
                let _ = store.delete_exact(&q);
                vex_state(ui, "idle", "Forgotten, mortal.");
            }
        }
    }
    // Skill selection: manual pick, else auto-match. Chip shows what was used.
    let skills = all_skills();
    let picked = if cfg.skill_pick == "No skill" {
        None
    } else if cfg.skill_pick != "Auto skill" {
        skills
            .iter()
            .find(|s| s.enabled && s.name == cfg.skill_pick)
    } else {
        roventis_agent::skills::match_skill(&skills, &text)
    };
    let skill_extra = picked
        .map(roventis_agent::skills::injection_text)
        .unwrap_or_default();
    ui.set_skill_chip(picked.map(|s| s.name.clone()).unwrap_or_default().into());
    let cancel = Arc::new(AtomicBool::new(false));
    state.borrow_mut().cancel = cancel.clone();
    roventis_agent::pilot::clear_stop();
    let ui_weak = ui.as_weak();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let streaming = Arc::new(std::sync::Mutex::new(String::new()));
        let on_event = {
            let ui_weak = ui_weak.clone();
            let streaming = streaming.clone();
            Arc::new(move |ev: Event| {
                let ui_weak = ui_weak.clone();
                let streaming = streaming.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(ui) = ui_weak.upgrade() else { return };
                    match ev {
                        Event::Token(t) => {
                            vex_state(&ui, "speaking", "");
                            let mut s = streaming.lock().unwrap();
                            if s.is_empty() {
                                append_msg(&ui, "assistant", "");
                            }
                            s.push_str(&t);
                            let mut v: Vec<ChatMsg> = ui.get_messages().iter().collect();
                            if let Some(last) = v.last_mut() {
                                last.text = s.clone().into();
                            }
                            ui.set_messages(ModelRc::new(VecModel::from(v)));
                        }
                        Event::ToolCall { name, description } => {
                            vex_state(&ui, "tool", &format!("Running {name}…"));
                            streaming.lock().unwrap().clear();
                            append_msg(&ui, "tool", &format!("{name}\n{description}"));
                        }
                        Event::ToolResult { output, .. } => {
                            append_msg(&ui, "tool", &output.chars().take(1200).collect::<String>());
                        }
                        Event::Error(t) => {
                            vex_state(&ui, "error", "Something broke.");
                            append_msg(&ui, "assistant", &t)
                        }
                        Event::Denied(t) => {
                            vex_state(&ui, "error", "Denied. Fine. Your PC, your rules.");
                            append_msg(&ui, "assistant", &t)
                        }
                        Event::Status(t) => {
                            append_msg(&ui, "status", &t);
                            let state2 = ui_state();
                            let cur = state2.borrow().current;
                            state2.borrow_mut().store.append(cur, "status", &t);
                        }
                        Event::Info(t) => append_msg(&ui, "assistant", &t),
                        Event::AgentLabel(label) => {
                            vex_state(&ui, "thinking", &format!("{label} is on it…"));
                            streaming.lock().unwrap().clear();
                            append_msg(&ui, "assistant", &format!("▶ {label}"));
                        }
                    }
                });
            }) as agent::EventFn
        };
        let approval = {
            let ui_weak = ui_weak.clone();
            Arc::new(
                move |_name: &str, _args: &serde_json::Value, desc: &str| -> bool {
                    let (tx, rx) = mpsc::channel::<bool>();
                    *APPROVAL_SLOT.lock().unwrap() = Some(tx);
                    let desc = desc.to_string();
                    let ui_weak2 = ui_weak.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(ui) = ui_weak2.upgrade() {
                            vex_state(&ui, "approval", "Approve this exact action?");
                            ui.set_approval_text(desc.into());
                            ui.set_show_approval(true);
                        }
                    });
                    rx.recv().unwrap_or(false)
                },
            ) as agent::ApprovalFn
        };
        let agent = Agent {
            client: LlmClient::new(&cfg),
            cfg: cfg.clone(),
            approval,
            on_event,
            cancel,
        };
        let mode_key = cfg.mode.clone();
        let turn_started = std::time::Instant::now();
        let result = rt.block_on(async {
            if mode_key == "multi" {
                let task = history.last().map(|(_, c)| c.clone()).unwrap_or_default();
                agent.run_multi(&task).await
            } else {
                agent.run(&history, &mode_key, &skill_extra).await
            }
        });
        let reply = result.unwrap_or_else(|e| format!("Error: {e}"));
        let elapsed_ms = turn_started.elapsed().as_millis() as u64;
        if cfg.tts_enabled && !cfg.muted {
            let r = reply.clone();
            let cfg2 = cfg.clone();
            std::thread::spawn(move || {
                let inten = roventis_agent::personality::Intensity::parse(&cfg2.intensity)
                    .unwrap_or(roventis_agent::personality::Intensity::Evil);
                let _ = roventis_agent::voice::speak_evil(
                    &r,
                    inten,
                    Some(cfg2.voice_pitch),
                    Some(cfg2.voice_rate),
                    None,
                );
            });
        }
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = ui_weak.upgrade() {
                let state2 = ui_state();
                state2
                    .borrow_mut()
                    .store
                    .append(current, "assistant", &reply);
                refresh(&ui, &state2.borrow());
                ui.set_busy(false);
                ui.set_reply_stats(
                    roventis_agent::detail::reply_stats(&reply, elapsed_ms)
                        .label()
                        .into(),
                );
                if reply.starts_with("Error:") {
                    vex_state(&ui, "error", "That failed. Check the model connection.");
                } else {
                    vex_state(&ui, "done", "Done. Next command?");
                }
            }
        });
    });
}
