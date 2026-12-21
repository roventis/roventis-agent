//! Offline voice: Windows built-in SAPI (System.Speech) via PowerShell — no cloud,
//! no model download, no big dependency. Non-Windows: TTS via espeak if present,
//! STT honestly unavailable. NOT VERIFIED on real Windows in this build environment.
//!
//! Evil voice: [`speak_evil`] speaks through SAPI with an SSML prosody pitch
//! (deep by default, per [`Intensity`]) and a SAPI rate, optionally selecting
//! an installed voice by name ([`list_voices`]). Mute is the caller's job:
//! if muted, simply do not call these functions.

/// Vex personality (intensity, prompt, canned lines), re-exported here so
/// voice callers can reach it as `voice::personality::…` / `voice::Intensity`.
/// Canonical path is `crate::personality` (declared in `lib.rs`).
pub use crate::personality;
pub use crate::personality::Intensity;

use std::sync::atomic::AtomicBool;
#[cfg(windows)]
use std::sync::atomic::Ordering;
use std::sync::Arc;

#[cfg_attr(not(windows), allow(dead_code))]
fn ps_capture(script: &str) -> Result<String, String> {
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command", script])
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// Clamp an SSML pitch offset (percent) to the range SAPI accepts.
/// -50 is as deep as it goes, +50 as high.
pub fn clamp_pitch(pitch_percent: i32) -> i32 {
    pitch_percent.clamp(-50, 50)
}

/// Clamp a SAPI speaking rate to its documented -10..=10 range.
pub fn clamp_rate(rate: i32) -> i32 {
    rate.clamp(-10, 10)
}

/// Escape text for safe embedding in SSML/XML. This is the injection
/// barrier: spoken text can never break out of the `<prosody>` element
/// or inject SSML tags of its own.
pub fn xml_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}

/// Build the SSML document for `text` at a clamped pitch offset (percent).
/// Text is XML-escaped; pitch is formatted as e.g. `pitch="-30%"`.
pub fn build_ssml(text: &str, pitch_percent: i32) -> String {
    format!(
        "<speak version=\"1.0\" xmlns=\"http://www.w3.org/2001/10/synthesis\" \
         xml:lang=\"en-US\"><prosody pitch=\"{}%\">{}</prosody></speak>",
        clamp_pitch(pitch_percent),
        xml_escape(text)
    )
}

/// Strip markdown noise and cap length, as the original `speak` did.
fn clean_for_speech(text: &str) -> String {
    text.chars()
        .filter(|c| !matches!(c, '`' | '*' | '#'))
        .take(600)
        .collect::<String>()
        .trim()
        .to_string()
}

/// Effective pitch: explicit value wins, else the intensity default.
#[cfg_attr(not(windows), allow(dead_code))]
fn resolve_pitch(intensity: Intensity, pitch: Option<i32>) -> i32 {
    clamp_pitch(pitch.unwrap_or_else(|| intensity.default_pitch_percent()))
}

/// Effective rate: explicit value wins, else the intensity default.
#[cfg_attr(not(windows), allow(dead_code))]
fn resolve_rate(intensity: Intensity, rate: Option<i32>) -> i32 {
    clamp_rate(rate.unwrap_or_else(|| intensity.default_rate()))
}

/// Speak `text` in the Vex voice (blocking; call from a thread).
///
/// - `intensity`: persona level; supplies default pitch/rate.
/// - `pitch`: SSML pitch offset in percent (e.g. `Some(-30)` = deep),
///   clamped to -50..=50. `None` uses the intensity default
///   (Normal 0, Evil -30, FullVillain -45).
/// - `rate`: SAPI rate, clamped to -10..=10. `None` uses the intensity
///   default (Normal 0, Evil -1, FullVillain -2).
/// - `voice_name`: installed SAPI voice to select by exact name
///   (see [`list_voices`]). `None`/empty keeps the system default; an
///   unknown name falls back to the default voice instead of failing.
///
/// Windows only (System.Speech via PowerShell). Non-Windows returns a
/// labelled `Err` — it never fakes speaking. Empty/whitespace text is a
/// no-op `Ok(())`. Mute is handled by the caller.
pub fn speak_evil(
    text: &str,
    intensity: Intensity,
    pitch: Option<i32>,
    rate: Option<i32>,
    voice_name: Option<&str>,
) -> Result<(), String> {
    let clean = clean_for_speech(text);
    if clean.is_empty() {
        return Ok(());
    }
    #[cfg(windows)]
    {
        let ssml = build_ssml(&clean, resolve_pitch(intensity, pitch));
        let rate = resolve_rate(intensity, rate);
        // PowerShell single-quoted strings: escape ' by doubling it. The
        // SSML text inside is already XML-escaped, so neither layer can
        // be broken out of by the spoken text.
        let ssml_ps = ssml.replace('\'', "''");
        let select_voice = match voice_name.map(str::trim).filter(|n| !n.is_empty()) {
            Some(name) => {
                let name_ps = name
                    .chars()
                    .filter(|c| !c.is_control())
                    .collect::<String>()
                    .replace('\'', "''");
                format!("try {{ $s.SelectVoice('{name_ps}') }} catch {{ }}; ")
            }
            None => String::new(),
        };
        ps_capture(&format!(
            "Add-Type -AssemblyName System.Speech; \
             $s=New-Object System.Speech.Synthesis.SpeechSynthesizer; \
             {select_voice}$s.Rate={rate}; $s.SpeakSsml('{ssml_ps}')"
        ))?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = (intensity, pitch, rate, voice_name);
        Err(
            "speak_evil: the evil SAPI voice (System.Speech) is Windows-only; \
             not available on this OS."
                .into(),
        )
    }
}

/// Speak an evil laugh for `intensity`, rotating variants by `seed`
/// (see [`personality::laugh_text`]). Deep pitch/rate come from the
/// intensity defaults. Windows only, like [`speak_evil`].
pub fn speak_evil_laugh(
    intensity: Intensity,
    seed: u64,
    voice_name: Option<&str>,
) -> Result<(), String> {
    speak_evil(
        personality::laugh_text(intensity, seed),
        intensity,
        None,
        None,
        voice_name,
    )
}

/// Names of installed SAPI voices, for `voice_name` selection in
/// [`speak_evil`]. Windows only; elsewhere a labelled `Err`.
pub fn list_voices() -> Result<Vec<String>, String> {
    #[cfg(windows)]
    {
        let out = ps_capture(
            "Add-Type -AssemblyName System.Speech; \
             $s=New-Object System.Speech.Synthesis.SpeechSynthesizer; \
             $s.GetInstalledVoices() | ForEach-Object { $_.VoiceInfo.Name }",
        )?;
        Ok(out
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(str::to_string)
            .collect())
    }
    #[cfg(not(windows))]
    {
        Err(
            "list_voices: SAPI voices (System.Speech) are Windows-only; \
             not available on this OS."
                .into(),
        )
    }
}

/// Speak text aloud (blocking; call from a thread).
/// Plain normal voice: on Windows this delegates to [`speak_evil`] with
/// [`Intensity::Normal`] at neutral pitch/rate; elsewhere it keeps the
/// original espeak fallback.
pub fn speak(text: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        speak_evil(text, Intensity::Normal, Some(0), Some(0), None)
    }
    #[cfg(not(windows))]
    {
        let clean = clean_for_speech(text);
        for cmd in ["espeak-ng", "espeak", "spd-say"] {
            if std::process::Command::new(cmd)
                .arg(&clean)
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
            {
                return Ok(());
            }
        }
        Err("No local TTS found (Windows SAPI is the supported path).".into())
    }
}

/// Push-to-talk: listen once (up to ~8s), return transcript. Windows SAPI dictation.
pub fn listen_once() -> Result<String, String> {
    #[cfg(windows)]
    {
        let script = "Add-Type -AssemblyName System.Speech; \
            $r=New-Object System.Speech.Recognition.SpeechRecognitionEngine; \
            $r.LoadGrammar((New-Object System.Speech.Recognition.DictationGrammar)); \
            $r.SetInputToDefaultAudioDevice(); \
            $r.BabbleTimeout=[TimeSpan]::FromSeconds(3); \
            $r.InitialSilenceTimeout=[TimeSpan]::FromSeconds(5); \
            $res=$r.Recognize([TimeSpan]::FromSeconds(10)); \
            if($res){$res.Text}";
        let text = ps_capture(script)?;
        if text.is_empty() {
            Err("Heard nothing. Check mic + Windows speech language pack.".into())
        } else {
            Ok(text)
        }
    }
    #[cfg(not(windows))]
    {
        Err("Offline STT uses Windows built-in speech recognition; not available on this OS. Type instead.".into())
    }
}

/// Wake-word listener: background thread, SAPI grammar limited to the wake phrases,
/// then one dictation capture. Calls `on_command(text)` for each command heard.
/// Returns stop flag. Windows only; elsewhere returns Err (never fakes listening).
pub fn start_wake_listener<F>(on_command: F) -> Result<Arc<AtomicBool>, String>
where
    F: Fn(String) + Send + 'static,
{
    #[cfg(not(windows))]
    {
        let _ = on_command;
        Err("Wake word uses Windows SAPI; not available on this OS.".into())
    }
    #[cfg(windows)]
    {
        let stop = Arc::new(AtomicBool::new(false));
        let stop2 = stop.clone();
        std::thread::spawn(move || {
            while !stop2.load(Ordering::Relaxed) {
                let script = "Add-Type -AssemblyName System.Speech; \
                    $r=New-Object System.Speech.Recognition.SpeechRecognitionEngine; \
                    $c=New-Object System.Speech.Recognition.Choices; \
                    $c.Add('roventis'); $c.Add('hey roventis'); \
                    $g=New-Object System.Speech.Recognition.Grammar((New-Object System.Speech.Recognition.GrammarBuilder($c))); \
                    $r.LoadGrammar($g); $r.SetInputToDefaultAudioDevice(); \
                    $res=$r.Recognize([TimeSpan]::FromSeconds(20)); \
                    if($res -and $res.Confidence -gt 0.5){'WAKE'}";
                match ps_capture(script) {
                    Ok(out) if out.contains("WAKE") => {
                        if let Ok(cmd) = listen_once() {
                            on_command(cmd);
                        }
                    }
                    _ => std::thread::sleep(std::time::Duration::from_millis(300)),
                }
            }
        });
        Ok(stop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_escape_escapes_all_specials() {
        assert_eq!(
            xml_escape(r#"<a href="x">&'</a>"#),
            "&lt;a href=&quot;x&quot;&gt;&amp;&apos;&lt;/a&gt;"
        );
        assert_eq!(xml_escape("plain text."), "plain text.");
    }

    #[test]
    fn ssml_is_injection_safe() {
        // Spoken text trying to close prosody and inject its own tags must
        // come out as inert entities, inside exactly one prosody element.
        let ssml = build_ssml("</prosody><break time=\"9s\"/>evil & 'quoted'", -30);
        assert!(ssml.contains("pitch=\"-30%\""), "{ssml}");
        assert!(ssml.contains("&lt;/prosody&gt;"), "{ssml}");
        assert!(ssml.contains("&lt;break"), "{ssml}");
        assert!(ssml.contains("evil &amp; &apos;quoted&apos;"), "{ssml}");
        assert_eq!(ssml.matches("<prosody").count(), 1, "{ssml}");
        assert_eq!(ssml.matches("</prosody>").count(), 1, "{ssml}");
        assert!(!ssml.contains("<break"), "{ssml}");
    }

    #[test]
    fn pitch_and_rate_clamp() {
        assert_eq!(clamp_pitch(-30), -30);
        assert_eq!(clamp_pitch(-999), -50);
        assert_eq!(clamp_pitch(999), 50);
        assert_eq!(clamp_rate(0), 0);
        assert_eq!(clamp_rate(-999), -10);
        assert_eq!(clamp_rate(999), 10);
        // Clamping applies inside SSML too.
        assert!(build_ssml("hi", -999).contains("pitch=\"-50%\""));
        assert!(build_ssml("hi", 999).contains("pitch=\"50%\""));
    }

    #[test]
    fn intensity_defaults_and_overrides_resolve() {
        assert_eq!(resolve_pitch(Intensity::Normal, None), 0);
        assert_eq!(resolve_pitch(Intensity::Evil, None), -30);
        assert_eq!(resolve_pitch(Intensity::FullVillain, None), -45);
        assert_eq!(resolve_pitch(Intensity::Evil, Some(-10)), -10);
        assert_eq!(resolve_pitch(Intensity::Evil, Some(-999)), -50);
        assert_eq!(resolve_rate(Intensity::Normal, None), 0);
        assert_eq!(resolve_rate(Intensity::Evil, None), -1);
        assert_eq!(resolve_rate(Intensity::FullVillain, None), -2);
        assert_eq!(resolve_rate(Intensity::Evil, Some(999)), 10);
    }

    #[test]
    fn empty_text_is_noop() {
        assert!(speak_evil("", Intensity::Evil, None, None, None).is_ok());
        assert!(speak_evil("   ", Intensity::Evil, None, None, None).is_ok());
    }

    #[cfg(not(windows))]
    #[test]
    fn non_windows_stubs_are_labelled_errors() {
        let err = speak_evil("boo", Intensity::Evil, None, None, None)
            .expect_err("non-Windows speak_evil must not fake speaking");
        assert!(err.contains("Windows-only"), "{err}");
        let err = speak_evil_laugh(Intensity::Evil, 0, None)
            .expect_err("non-Windows laugh must not fake speaking");
        assert!(err.contains("Windows-only"), "{err}");
        let err = list_voices().expect_err("non-Windows list_voices must error");
        assert!(err.contains("Windows-only"), "{err}");
    }
}
