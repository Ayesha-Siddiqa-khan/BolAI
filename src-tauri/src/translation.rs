//! Text translation for Computer Audio output.
//!
//! The two IndicTrans2 bundles are managed models (downloaded, verified and
//! removed like the speech models) but they run in their own long-lived
//! worker process. Keeping them apart from the dictation worker means a
//! translation model and a speech model never evict each other, and a phrase
//! can be translated without touching the model that produced it.

use std::sync::Mutex;
use std::time::Duration;

use tauri::AppHandle;

use crate::managed;
use crate::registry::{external, store, worker};
use crate::settings::ComputerAudioOutputMode;

const LOAD_TIMEOUT: Duration = Duration::from_secs(600);
const TRANSLATE_TIMEOUT: Duration = Duration::from_secs(120);

const EN_UR: &str = "indictrans2-en-ur-int8";
const UR_EN: &str = "indictrans2-ur-en-int8";

/// The language a Computer Audio phrase is translated into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    English,
    Urdu,
}

struct Session {
    model_id: &'static str,
    proc: worker::WorkerProcess,
}

static SESSION: Mutex<Option<Session>> = Mutex::new(None);

fn model_id(language: Language) -> &'static str {
    match language {
        Language::Urdu => EN_UR,
        Language::English => UR_EN,
    }
}

/// Whether the bundle that translates into `language` is ready to run.
fn ensure_session(app: &AppHandle, model_id: &'static str) -> Result<(), String> {
    let base = managed::base_dir(app)?;
    let spec = managed::model(model_id).ok_or("Unknown translation model")?;
    let record = managed::installed(&base, model_id).ok_or(
        "This translation model is not installed. Download it in Computer Audio settings.",
    )?;
    let python = record.python(spec, &base);
    // The interpreter is re-hashed on every use: a changed one is refused.
    if store::sha256_file(&python)? != record.python_sha256 {
        return Err(
            "The installed runtime changed; remove and download the translation model again".into(),
        );
    }
    let mut guard = SESSION.lock().map_err(|_| "translation lock poisoned")?;
    if guard
        .as_mut()
        .is_some_and(|session| session.model_id == model_id && session.proc.is_alive())
    {
        return Ok(());
    }
    *guard = None;
    let script = external::write_worker_script()?;
    let env = external::managed_env(&base);
    let mut proc =
        worker::WorkerProcess::spawn_with_env(&python, &script, &std::env::temp_dir(), &env)?;
    let model_path = managed::model_dir(&base, model_id);
    let loaded = proc.call(
        "load",
        serde_json::json!({
            "backend": spec.backend,
            "model_path": model_path.to_string_lossy(),
            "device": "cpu",
            "cache_dir": model_path.join("cache").to_string_lossy(),
            "assets_dir": base.join("runtimes").join("native").to_string_lossy(),
        }),
        LOAD_TIMEOUT,
    )?;
    external::ensure_worker_paths(&base, &loaded, record.development_python.is_some())?;
    *guard = Some(Session { model_id, proc });
    Ok(())
}

/// Translate `text` into `target`. The caller keeps the original text when
/// this fails, so a missing model never loses what was transcribed.
pub fn translate(app: &AppHandle, text: &str, target: Language) -> Result<String, String> {
    let model_id = model_id(target);
    let (src_lang, tgt_lang) =
        managed::translation::language_pair(model_id).ok_or("Unknown translation direction")?;
    ensure_session(app, model_id)?;
    let mut guard = SESSION.lock().map_err(|_| "translation lock poisoned")?;
    let session = guard
        .as_mut()
        .ok_or("The translation model is not running")?;
    let result = session.proc.call(
        "translate",
        serde_json::json!({
            "text": text,
            "src_lang": src_lang,
            "tgt_lang": tgt_lang,
        }),
        TRANSLATE_TIMEOUT,
    )?;
    let translated = result
        .get("text")
        .and_then(|text| text.as_str())
        .map(str::trim)
        .unwrap_or_default();
    if translated.is_empty() {
        return Err("The translation model returned no text".into());
    }
    Ok(translated.to_string())
}

/// Free the translation worker and its memory when Computer Audio ends.
pub fn release() {
    if let Ok(mut guard) = SESSION.lock() {
        *guard = None;
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Script {
    Urdu,
    Latin,
    Other,
}

fn script_of(text: &str) -> Script {
    let mut latin = false;
    for ch in text.chars() {
        match ch {
            '\u{0600}'..='\u{06FF}'
            | '\u{0750}'..='\u{077F}'
            | '\u{FB50}'..='\u{FDFF}'
            | '\u{FE70}'..='\u{FEFF}' => return Script::Urdu,
            'a'..='z' | 'A'..='Z' => latin = true,
            _ => {}
        }
    }
    if latin {
        Script::Latin
    } else {
        Script::Other
    }
}

/// What to translate a phrase into for the chosen output mode, if anything.
/// Text already in the requested language, and scripts neither model handles,
/// pass through untouched.
pub fn target_for(mode: ComputerAudioOutputMode, text: &str) -> Option<Language> {
    let script = script_of(text);
    match mode {
        ComputerAudioOutputMode::Original => None,
        ComputerAudioOutputMode::TranslateToUrdu => {
            (script == Script::Latin).then_some(Language::Urdu)
        }
        ComputerAudioOutputMode::TranslateToEnglish => {
            (script == Script::Urdu).then_some(Language::English)
        }
        ComputerAudioOutputMode::OriginalAndTranslation => match script {
            Script::Latin => Some(Language::Urdu),
            Script::Urdu => Some(Language::English),
            Script::Other => None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_goes_to_urdu_and_urdu_to_english() {
        assert_eq!(
            target_for(ComputerAudioOutputMode::TranslateToUrdu, "Good morning."),
            Some(Language::Urdu)
        );
        assert_eq!(
            target_for(ComputerAudioOutputMode::TranslateToEnglish, "صبح بخیر"),
            Some(Language::English)
        );
        assert_eq!(
            target_for(ComputerAudioOutputMode::OriginalAndTranslation, "Hello"),
            Some(Language::Urdu)
        );
        assert_eq!(
            target_for(ComputerAudioOutputMode::OriginalAndTranslation, "سلام"),
            Some(Language::English)
        );
    }

    #[test]
    fn matching_and_unsupported_languages_are_left_alone() {
        assert_eq!(
            target_for(ComputerAudioOutputMode::TranslateToUrdu, "صبح بخیر"),
            None
        );
        assert_eq!(
            target_for(ComputerAudioOutputMode::TranslateToEnglish, "Good morning."),
            None
        );
        assert_eq!(
            target_for(ComputerAudioOutputMode::TranslateToUrdu, "सुप्रभात"),
            None
        );
        assert_eq!(
            target_for(ComputerAudioOutputMode::Original, "Good morning."),
            None
        );
    }
}
