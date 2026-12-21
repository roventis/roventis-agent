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

component GlassBtn inherits Rectangle {
    in property <string> label;
    in property <bool> primary: false;
    in property <bool> danger: false;
    in property <bool> enabled: true;
    callback clicked();
    height: 36px; border-radius: 10px;
    background: !root.enabled ? #241a38 : root.primary ? @linear-gradient(90deg, #ff2a3c, #8b5cf6)
        : ta.has-hover ? #2c1c4a : #1e1430cc;
    border-width: 1px;
    border-color: root.primary ? #ff5c6c88 : #ffffff22;
    animate background { duration: 160ms; easing: ease-out; }
    Text { text: root.label; color: root.enabled ? #f5eeff : #8d7fa8;
           font-size: 13px; font-weight: 700; horizontal-alignment: center; vertical-alignment: center; }
    ta := TouchArea { enabled: root.enabled; clicked => { root.clicked(); } }
}

component Switch inherits HorizontalLayout {
    in-out property <bool> checked;
    in property <string> label;
    callback toggled(bool);
    spacing: 10px; height: 30px;
    Rectangle {
        width: 44px; height: 24px; y: 3px; border-radius: 12px;
        background: root.checked ? @linear-gradient(90deg, #ff2a3c, #8b5cf6) : #33254f;
        animate background { duration: 180ms; easing: ease-out; }
        Rectangle {
            width: 18px; height: 18px; border-radius: 9px; background: #f5eeff;
            x: root.checked ? 23px : 3px; y: 3px;
            animate x { duration: 180ms; easing: ease-out; }
        }
        TouchArea { clicked => { root.checked = !root.checked; root.toggled(root.checked); } }
    }
    Text { text: root.label; color: #e9defc; font-size: 13px; vertical-alignment: center; }
}

component Pill inherits Rectangle {
    in property <string> label;
    in property <bool> active;
    callback clicked();
    height: 34px; border-radius: 17px;
    background: root.active ? @linear-gradient(90deg, #ff2a3c, #8b5cf6) : ta.has-hover ? #2c1c4a : #1a1130cc;
    border-width: 1px; border-color: root.active ? #ff8f9c : #ffffff1f;
    animate background { duration: 160ms; easing: ease-out; }
    HorizontalLayout {
        padding-left: 14px; padding-right: 14px;
        Text { text: root.label; color: #f5eeff; font-size: 13px;
               font-weight: root.active ? 800 : 600; vertical-alignment: center; }
    }
    ta := TouchArea { clicked => { root.clicked(); } }
}

export component AppWindow inherits Window {
    title: "Roventis Agent — Vex";
    init => { Palette.color-scheme = ColorScheme.dark; }
    width: 1180px; height: 760px;
    background: @linear-gradient(135deg, #0d0716, #07050d 55%, #160818);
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

    // ambient glow orbs (gradient-design / glassmorphism depth)
    Rectangle { x: -140px; y: -160px; width: 460px; height: 460px; border-radius: 230px;
                background: #ff2a3c14; }
    Rectangle { x: 820px; y: 420px; width: 520px; height: 520px; border-radius: 260px;
                background: #8b5cf612; }

    HorizontalLayout {
        padding: 12px; spacing: 12px;
        // ---------- Sidebar ----------
        Rectangle {
            width: 272px; border-radius: 20px; background: #171022cc;
            border-width: 1px; border-color: #ffffff1a;
            VerticalLayout {
                padding: 12px; spacing: 10px;
                // Character panel: WebView2 child view overlays this exact area on Windows.
                Rectangle {
                    height: 292px; border-radius: 16px; clip: true;
                    background: @radial-gradient(circle, #3a0f2acc, #12071fcc);
                    border-width: 1px; border-color: #ff5c6c55;
                    VerticalLayout {
                        alignment: center; spacing: 4px;
                        Text { text: "VEX"; color: #ff5c6c; font-size: 30px; font-weight: 900;
                               horizontal-alignment: center; letter-spacing: 6px; }
                        Text { text: root.char-state; color: #c4b5fd; font-size: 12px; font-weight: 700;
                               horizontal-alignment: center; }
                        Text { text: "3D character panel (WebView2 on Windows).\nClick Vex to talk.";
                               color: #b8a9cc; font-size: 11px; horizontal-alignment: center; }
                    }
                    TouchArea { clicked => { root.char-clicked(); } }
                }
                Rectangle {
                    border-radius: 12px; background: #241233e6; border-width: 1px; border-color: #ff5c6c66;
                    VerticalLayout { padding: 8px;
                        Text { text: root.char-bubble; color: #f5eeff; font-size: 12px; font-weight: 600;
                               wrap: word-wrap; horizontal-alignment: center; } }
                }
                HorizontalLayout {
                    spacing: 8px;
                    VerticalLayout {
                        Text { text: "Roventis Agent"; color: #f5eeff; font-size: 17px; font-weight: 800; }
                        Text { text: root.busy ? "Vex is working…" : "Local · private · Rust";
                               color: #b8a9cc; font-size: 11px; }
                    }
                    Rectangle { horizontal-stretch: 1; }
                    Rectangle { width: 10px; height: 10px; border-radius: 5px; y: 6px;
                        background: root.busy ? #fbbf24 : #34d399;
                        animate background { duration: 200ms; } }
                }
                GlassBtn { label: "+  New chat"; primary: true; clicked => { root.new-chat(); } }
                ListView {
                    vertical-stretch: 1;
                    for title[i] in root.sessions: Rectangle {
                        height: 38px; border-radius: 10px;
                        background: i == root.current-session ? #2c1c4a : transparent;
                        border-width: i == root.current-session ? 1px : 0px; border-color: #8b5cf655;
                        Text { text: title; color: #f5eeff; x: 12px; width: parent.width - 20px;
                               font-size: 13px; vertical-alignment: center; overflow: elide; }
                        TouchArea { clicked => { root.select-session(i); } }
                    }
                }
                Switch { label: "Speak answers (TTS)"; checked <=> root.tts;
                         toggled(v) => { root.tts-toggled(v); } }
                Switch { label: "Wake word: Roventis"; checked <=> root.wake;
                         toggled(v) => { root.wake-toggled(v); } }
                Switch { label: "Desktop pet Vex"; checked <=> root.pet-enabled;
                         toggled(v) => { root.pet-toggled(v); } }
                HorizontalLayout {
                    spacing: 8px;
                    GlassBtn { label: "Delete"; horizontal-stretch: 1; clicked => { root.delete-chat(); } }
                    GlassBtn { label: "Settings"; horizontal-stretch: 1;
                               clicked => { root.show-settings = true; } }
                }
            }
        }
        // ---------- Main ----------
        VerticalLayout {
            spacing: 10px;
            HorizontalLayout {
                spacing: 8px;
                for m in ["Chat", "Computer", "Coding", "Browser", "Pilot", "Multi-Agent"]: Pill {
                    label: m; active: root.mode == m;
                    clicked => { root.mode = m; root.mode-changed(m); }
                }
                Rectangle { horizontal-stretch: 1; }
                GlassBtn { label: "What's on screen?"; width: 150px; clicked => { root.screen(); } }
            }
            HorizontalLayout {
                spacing: 8px;
                Text { text: root.mode-hint; color: #b8a9cc; font-size: 12px;
                       vertical-alignment: center; overflow: elide; horizontal-stretch: 1; }
                if root.skill-chip != "": Rectangle {
                    border-radius: 12px; background: #2c1c4a; border-width: 1px; border-color: #8b5cf6;
                    HorizontalLayout { padding-left: 10px; padding-right: 10px;
                        Text { text: "✦ " + root.skill-chip; color: #c4b5fd; font-size: 11px;
                               font-weight: 700; vertical-alignment: center; } }
                }
                ComboBox {
                    width: 170px; model: root.skill-names;
                    current-value <=> root.skill-pick;
                    selected(v) => { root.skill-picked(v); }
                }
            }
            if root.show-setup: Rectangle {
                border-radius: 16px; background: #1e1030e6; border-width: 1px; border-color: #ff5c6c88;
                VerticalLayout {
                    padding: 14px; spacing: 8px;
                    Text { text: "One-click model setup"; color: #f5eeff; font-size: 16px; font-weight: 800; }
                    Text { text: "No local model found yet. Vex can download Qwen3-8B abliterated Q4_K_M (5.49 GB) + the official llama.cpp runner — only when you click. Check you have ~6 GB free first.";
                           color: #b8a9cc; font-size: 12px; wrap: word-wrap; }
                    Rectangle { height: 10px; border-radius: 5px; background: #33254f;
                        Rectangle { width: parent.width * root.setup-progress; height: 10px; border-radius: 5px;
                            background: @linear-gradient(90deg, #ff2a3c, #8b5cf6);
                            animate width { duration: 200ms; } } }
                    Text { text: root.setup-status; color: #c4b5fd; font-size: 12px; wrap: word-wrap; }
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
                vertical-stretch: 1; alignment: center; spacing: 12px;
                Text { text: "Command me, mortal."; color: #f5eeff; font-size: 28px; font-weight: 900;
                       horizontal-alignment: center; }
                Text { text: "Chat, code, browse, pilot your PC, or just talk to Vex.";
                       color: #b8a9cc; horizontal-alignment: center; }
                HorizontalLayout {
                    alignment: center; spacing: 8px;
                    for s in ["open chrome", "what time is it", "weather", "morning brief"]: Pill {
                        label: s; active: false; clicked => { root.suggestion(s); } }
                }
            }
            if root.messages.length > 0: ListView {
                vertical-stretch: 1;
                for msg in root.messages: Rectangle {
                    background: msg.role == "user" ? #3a1230e6 : msg.role == "tool" ? #120c22e6 : #1a1130cc;
                    border-radius: 14px; border-width: 1px;
                    border-color: msg.role == "user" ? #ff5c6c66 : #ffffff14;
                    VerticalLayout {
                        padding: 12px; spacing: 4px;
                        Text { text: msg.role == "user" ? "YOU" : msg.role == "tool" ? "⚙ TOOL" : "VEX · ROVENTIS";
                               color: msg.role == "user" ? #ff8f9c : #c4b5fd;
                               font-weight: 800; font-size: 11px; letter-spacing: 1.5px; }
                        Text { text: msg.text; color: #f5eeff; font-size: 14px; wrap: word-wrap; }
                    }
                }
            }
            if root.show-approval: Rectangle {
                background: #2a1d05e6; border-color: #fbbf24; border-width: 1px; border-radius: 16px;
                VerticalLayout {
                    padding: 14px; spacing: 8px;
                    Text { text: "⚠  Vex asks: approve this exact action?";
                           color: #fbbf24; font-weight: 800; font-size: 15px; }
                    Text { text: root.approval-text; color: #f5eeff; wrap: word-wrap; font-size: 13px; }
                    HorizontalLayout {
                        spacing: 10px;
                        GlassBtn { label: "Approve"; primary: true; width: 140px;
                                   clicked => { root.approve(true); } }
                        GlassBtn { label: "Deny"; width: 140px; clicked => { root.approve(false); } }
                    }
                }
            }
            Rectangle {
                border-radius: 18px; background: #171022cc; border-width: 1px; border-color: #ffffff22;
                HorizontalLayout {
                    padding: 10px; spacing: 10px;
                    TextEdit {
                        text <=> root.input-text; height: 62px; horizontal-stretch: 1;
                        placeholder-text: "Message Vex, or instant command: open chrome / volume up / remind me in 10 minutes to ...";
                    }
                    VerticalLayout {
                        spacing: 6px;
                        GlassBtn { label: "Send  ➤"; primary: true; width: 110px; enabled: !root.busy;
                                   clicked => { root.send(); } }
                        HorizontalLayout {
                            spacing: 6px;
                            GlassBtn { label: "🎙 Mic"; width: 52px; clicked => { root.mic(); } }
                            GlassBtn { label: "Stop"; width: 52px; enabled: root.busy;
                                       clicked => { root.stop(); } }
                        }
                    }
                }
            }
            Text { text: root.status; color: #8d7fa8; font-size: 11px; overflow: elide; }
        }
    }

    if root.show-settings: Rectangle {
        background: #05030acc;
        Rectangle {
            width: 680px; height: 660px; x: (parent.width - self.width) / 2;
            y: (parent.height - self.height) / 2;
            background: #150d26f2; border-radius: 20px; border-color: #8b5cf655; border-width: 1px;
            ScrollView {
                VerticalLayout {
                    padding: 22px; spacing: 10px;
                    Text { text: "Settings"; color: #f5eeff; font-size: 22px; font-weight: 900; }
                    Text { text: "MODEL"; color: #ff8f9c; font-size: 11px; font-weight: 800; letter-spacing: 2px; }
                    GlassBtn { label: "One-click model setup…"; primary: true;
                               clicked => { root.show-settings = false; root.show-setup = true; root.setup-detect(); } }
                    Text { text: "Backend (LM Studio / KoboldCpp / custom / local runner)"; color: #b8a9cc; font-size: 12px; }
                    ComboBox { model: ["lmstudio", "koboldcpp", "custom", "gguf"];
                               current-value <=> root.set-backend; }
                    Text { text: "Endpoint"; color: #b8a9cc; font-size: 12px; }
                    LineEdit { text <=> root.set-endpoint; }
                    Text { text: "Model (Qwen3-8B abliterated Q4_K_M)"; color: #b8a9cc; font-size: 12px; }
                    LineEdit { text <=> root.set-model; }
                    Text { text: "GGUF file path"; color: #b8a9cc; font-size: 12px; }
                    LineEdit { text <=> root.set-gguf; placeholder-text: "C:/models/Huihui-Qwen3-8B-abliterated-v2-Q4_K_M.gguf"; }
                    Text { text: "Workspace root (file sandbox)"; color: #b8a9cc; font-size: 12px; }
                    LineEdit { text <=> root.set-workspace; }
                    HorizontalLayout {
                        spacing: 10px;
                        GlassBtn { label: "Test connection"; width: 170px; clicked => { root.test-connection(); } }
                        Text { text: root.set-test-result; color: #c4b5fd; wrap: word-wrap;
                               horizontal-stretch: 1; vertical-alignment: center; font-size: 12px; }
                    }
                    Text { text: "CHARACTER + DESKTOP"; color: #ff8f9c; font-size: 11px; font-weight: 800; letter-spacing: 2px; }
                    Switch { label: "Desktop pet Vex (always on top)"; checked <=> root.pet-enabled;
                             toggled(v) => { root.pet-toggled(v); } }
                    Switch { label: "Reduced motion (calm Vex)"; checked <=> root.reduced-motion;
                             toggled(v) => { root.reduced-toggled(v); } }
                    GlassBtn { label: "Open character preview"; width: 220px; clicked => { root.open-preview(); } }
                    Text { text: "EVIL VOICE + PERSONALITY"; color: #ff8f9c; font-size: 11px; font-weight: 800; letter-spacing: 2px; }
                    ComboBox { model: ["normal", "evil", "full-villain"];
                               current-value <=> root.intensity;
                               selected(v) => { root.intensity-picked(v); } }
                    HorizontalLayout {
                        spacing: 10px;
                        GlassBtn { label: "▶ Preview evil voice"; width: 200px; clicked => { root.voice-preview(); } }
                        Switch { label: "Mute Vex"; checked <=> root.muted;
                                 toggled(v) => { root.mute-toggled(v); } }
                    }
                    Text { text: "MEMORY BRAIN (local memory.md)"; color: #ff8f9c; font-size: 11px; font-weight: 800; letter-spacing: 2px; }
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
                    Text { text: "DESKTOP"; color: #ff8f9c; font-size: 11px; font-weight: 800; letter-spacing: 2px; }
                    Text { text: "Summon Vex anywhere: Alt+Space (Windows)"; color: #b8a9cc; font-size: 12px; }
                    Switch { label: "Start with Windows"; checked <=> root.start-windows;
                             toggled(v) => { root.start-windows-toggled(v); } }
                    Switch { label: "Minimize to tray"; checked <=> root.min-tray;
                             toggled(v) => { root.min-tray-toggled(v); } }
                    Text { text: "SAFETY"; color: #ff8f9c; font-size: 11px; font-weight: 800; letter-spacing: 2px; }
                    Switch { label: "Auto-approve shell / writes / Pilot clicks (dangerous)";
                             checked <=> root.set-auto; toggled(v) => { } }
                    Switch { label: "Vision: What's-on-screen via endpoint (needs vision model)";
                             checked <=> root.set-vision; toggled(v) => { } }
                    Text { text: "UPDATES"; color: #ff8f9c; font-size: 11px; font-weight: 800; letter-spacing: 2px; }
                    Switch { label: "Auto-check for updates"; checked <=> root.auto-update;
                             toggled(v) => { root.auto-update-toggled(v); } }
                    HorizontalLayout {
                        spacing: 10px;
                        GlassBtn { label: "Check for updates"; width: 180px; clicked => { root.update-check(); } }
                        GlassBtn { label: "Download + apply update"; width: 220px; clicked => { root.update-apply(); } }
                    }
                    Text { text: root.update-status; color: #c4b5fd; font-size: 12px; wrap: word-wrap; }
                    Text { text: "Model: huggingface.co/ggufvault/Huihui-Qwen3-8B-abliterated-v2-GGUF (Q4_K_M, 5.49 GB). Local runner: official llama.cpp (MIT). Browser cannot click inside pages. Pilot: Esc-Esc stops; never types passwords/cards. Skills are instructions only — they cannot bypass approvals or the sandbox.";
                           color: #8d7fa8; wrap: word-wrap; font-size: 11px; }
                    HorizontalLayout {
                        spacing: 10px; alignment: end;
                        GlassBtn { label: "Cancel"; width: 110px; clicked => { root.show-settings = false; } }
                        GlassBtn { label: "Save"; primary: true; width: 110px; clicked => { root.save-settings(); } }
                    }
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
        border-radius: 20px; background: #0d071633;
        VerticalLayout {
            padding: 8px; spacing: 6px;
            Rectangle {
                border-radius: 12px; background: #241233e6; border-width: 1px; border-color: #ff5c6c66;
                VerticalLayout { padding: 7px;
                    Text { text: root.bubble; color: #f5eeff; font-size: 12px; font-weight: 600;
                           wrap: word-wrap; horizontal-alignment: center; } }
            }
            Rectangle { vertical-stretch: 1;
                Text { text: "VEX"; color: #ff5c6c; font-size: 26px; font-weight: 900;
                       letter-spacing: 5px; horizontal-alignment: center; vertical-alignment: center; }
            }
            if root.show-menu: VerticalLayout {
                spacing: 5px;
                for item in ["Open app", "Mute / unmute", "Hide pet", "Quit pet"]: Rectangle {
                    height: 32px; border-radius: 9px; background: #1e1430e6;
                    border-width: 1px; border-color: #ffffff22;
                    Text { text: item; color: #f5eeff; font-size: 12px; font-weight: 700;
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

fn refresh(ui: &AppWindow, st: &State) {
    let sessions: Vec<SharedString> = st
        .store
        .sessions
        .iter()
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

fn vex_state(ui: &AppWindow, state: &str, bubble: &str) {
    ui.set_char_state(state.into());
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
    ui.set_pet_enabled(cfg.pet_enabled);
    ui.set_reduced_motion(cfg.reduced_motion);
    ui.set_auto_update(cfg.auto_update_check);
    ui.set_skill_pick(cfg.skill_pick.clone().into());
    ui.set_intensity(cfg.intensity.clone().into());
    ui.set_memory_enabled(cfg.memory_enabled);
    ui.set_muted(cfg.muted);
    ui.set_start_windows(cfg.start_with_windows);
    ui.set_min_tray(cfg.minimize_to_tray);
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
    embed_character(&ui, false);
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
        std::time::Duration::from_secs(20),
        move || {
            for text in roventis_agent::extras::due_reminders() {
                if let Some(ui) = ui_weak.upgrade() {
                    append_msg(&ui, "assistant", &format!("Reminder: {text}"));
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
        st.current = (idx.max(0) as usize).min(st.store.sessions.len().saturating_sub(1));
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
                        append_msg(&ui, "assistant", &msg);
                        ui.set_busy(false);
                        vex_state(&ui, "speaking", "That is what I see.");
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
                        match r {
                            Ok(Some(rel)) => {
                                ui.set_update_status(format!("Update {} available.\n{}\nClick Download + apply (SHA256 verified, backup kept).",
                                    rel.version, rel.notes.chars().take(400).collect::<String>()).into());
                                ui_state().borrow_mut().last_release = Some(rel);
                            }
                            Ok(None) => ui.set_update_status(format!("Up to date (v{}). Private repo note: updates need the repo public or a token.",
                                roventis_agent::update::CURRENT_VERSION).into()),
                            Err(e) => ui.set_update_status(format!("Update check: {e} (private repo / no release yet is expected until published)").into()),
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
        ui.invoke_setup_detect();
    }
    ui.run()
}

fn screen_answer(cfg: &Config) -> String {
    let path = std::path::Path::new(&cfg.workspace_root).join("screenshot.png");
    if let Err(e) = roventis_agent::pilot::screenshot(&path) {
        return format!("Screenshot failed: {e}");
    }
    if !cfg.vision_enabled {
        return format!("Screenshot saved to {}. Vision is off: enable it in Settings only if your loaded model supports images — Qwen3-8B text GGUF cannot see it.", path.display());
    }
    let Ok(bytes) = std::fs::read(&path) else {
        return "Screenshot unreadable.".into();
    };
    let rt = tokio::runtime::Runtime::new().unwrap();
    match rt.block_on(LlmClient::new(cfg).chat_vision(
        "Describe what is on this screen, briefly and accurately.",
        &roventis_agent::llm::base64_encode(&bytes),
    )) {
        Ok(text) => text,
        Err(e) => format!("Vision endpoint failed (model may not support images): {e}"),
    }
}

fn start_turn(ui: &AppWindow, state: &Rc<RefCell<State>>, text: String) {
    let (cfg, history, current) = {
        let mut st = state.borrow_mut();
        let cur = st.current;
        st.store.append(cur, "user", &text);
        let history = st.store.sessions[st.current].messages.clone();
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

    if let Some(cmd) = roventis_agent::instant::parse(&text) {
        let workspace = cfg.workspace_root.clone();
        let tts = cfg.tts_enabled;
        let ui_weak = ui.as_weak();
        std::thread::spawn(move || {
            let rt = tokio::runtime::Runtime::new().unwrap();
            let reply = rt
                .block_on(roventis_agent::instant::execute(&cmd, &workspace))
                .unwrap_or_else(|e| e);
            if tts {
                let r = reply.clone();
                std::thread::spawn(move || {
                    let cfg2 = Config::load();
                    if !cfg2.muted {
                        let inten = roventis_agent::personality::Intensity::parse(&cfg2.intensity)
                            .unwrap_or(roventis_agent::personality::Intensity::Evil);
                        let _ = roventis_agent::voice::speak_evil(
                            &r,
                            inten,
                            Some(cfg2.voice_pitch),
                            Some(cfg2.voice_rate),
                            None,
                        );
                    }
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
                    vex_state(&ui, "speaking", &reply.chars().take(90).collect::<String>());
                }
            });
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
        let result = rt.block_on(async {
            if mode_key == "multi" {
                let task = history.last().map(|(_, c)| c.clone()).unwrap_or_default();
                agent.run_multi(&task).await
            } else {
                agent.run(&history, &mode_key, &skill_extra).await
            }
        });
        let reply = result.unwrap_or_else(|e| format!("Error: {e}"));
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
                if reply.starts_with("Error:") {
                    vex_state(&ui, "error", "That failed. Check the model connection.");
                } else {
                    vex_state(&ui, "idle", "Done. Next command?");
                }
            }
        });
    });
}
