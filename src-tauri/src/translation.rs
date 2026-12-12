//! Text translation for dictation and Computer Audio output.
//!
//! The two IndicTrans2 bundles are managed models (downloaded, verified and
//! removed like the speech models) but they run in their own long-lived
//! worker process. Keeping them apart from the dictation worker means a
//! translation model and a speech model never evict each other, and a phrase
//! can be translated without touching the model that produced it.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::AppHandle;

use crate::managed;
use crate::registry::{external, store, worker};
use crate::settings::ComputerAudioOutputMode;

const LOAD_TIMEOUT: Duration = Duration::from_secs(600);
const TRANSLATE_TIMEOUT: Duration = Duration::from_secs(120);

/// The worker's own default, kept for short Computer Audio phrases.
const LIVE_MAX_NEW_TOKENS: u32 = 128;
/// Text-page chunks are longer, so their output may be too.
const TEXT_MAX_NEW_TOKENS: u32 = 256;
/// The model reads at most 256 tokens and silently drops the rest, so a chunk
/// stays far below that. Sentences are packed up to this size to keep context.
const CHUNK_CHARS: usize = 280;

const EN_UR: &str = "indictrans2-en-ur-int8";
const UR_EN: &str = "indictrans2-ur-en-int8";

/// The language a phrase is translated into.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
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
fn ensure_session(
    app: &AppHandle,
    model_id: &'static str,
    session: &mut Option<Session>,
) -> Result<(), String> {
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
    if session
        .as_mut()
        .is_some_and(|session| session.model_id == model_id && session.proc.is_alive())
    {
        return Ok(());
    }
    *session = None;
    let started = Instant::now();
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
    log::debug!(
        "IndicTrans2 load: model={model_id} elapsed_ms={}",
        started.elapsed().as_millis()
    );
    *session = Some(Session { model_id, proc });
    Ok(())
}

/// Translate `text` into `target` using the installed bundle for that direction.
pub fn translate(app: &AppHandle, text: &str, target: Language) -> Result<String, String> {
    let model_id = model_id(target);
    let (src_lang, tgt_lang) =
        managed::translation::language_pair(model_id).ok_or("Unknown translation direction")?;
    translate_with_model(app, model_id, text, src_lang, tgt_lang, LIVE_MAX_NEW_TOKENS)
        .and_then(|translated| {
            let has_target_letters = match target {
                Language::English => translated.chars().any(|ch| ch.is_ascii_alphabetic()),
                Language::Urdu => translated.chars().any(is_urdu_letter),
            };
            if translated == text.trim() || !has_target_letters {
                return Err("The model did not return text in the requested language".into());
            }
            Ok(translated)
        })
        .map_err(|error| format!("IndicTrans2 ({src_lang} → {tgt_lang}): {error}"))
}

fn translate_with_model(
    app: &AppHandle,
    model_id: &'static str,
    text: &str,
    src_lang: &str,
    tgt_lang: &str,
    max_new_tokens: u32,
) -> Result<String, String> {
    let mut guard = SESSION.lock().map_err(|_| "translation lock poisoned")?;
    ensure_session(app, model_id, &mut guard)?;
    let session = guard
        .as_mut()
        .ok_or("The translation model is not running")?;
    let started = Instant::now();
    let result = session.proc.call(
        "translate",
        serde_json::json!({
            "text": text,
            "src_lang": src_lang,
            "tgt_lang": tgt_lang,
            "max_new_tokens": max_new_tokens,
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
    log::debug!(
        "IndicTrans2 inference: {src_lang} -> {tgt_lang} elapsed_ms={}",
        started.elapsed().as_millis()
    );
    Ok(translated.to_string())
}

/// The newest Text Translation request. Older ones stop between chunks.
static LATEST_TEXT_REQUEST: AtomicU32 = AtomicU32::new(0);

pub const CANCELLED: &str = "cancelled";

/// Stop any Text Translation still running, such as when its page is cleared.
pub fn cancel_text() {
    LATEST_TEXT_REQUEST.store(0, Ordering::SeqCst);
}

/// Translate a whole document for the Text Translation page.
///
/// Paragraph breaks are kept. Each paragraph is cut into sentences and
/// neighbouring sentences are packed into chunks, so the model sees some
/// context without ever exceeding its input limit (which it would otherwise
/// truncate without a word). Any failure is returned; the source is never
/// handed back as if it were a translation.
pub fn translate_text(
    app: &AppHandle,
    text: &str,
    target: Language,
    request_id: u32,
) -> Result<String, String> {
    LATEST_TEXT_REQUEST.store(request_id, Ordering::SeqCst);
    check_direction(text, target)?;
    let model_id = model_id(target);
    let (src_lang, tgt_lang) =
        managed::translation::language_pair(model_id).ok_or("Unknown translation direction")?;
    let started = Instant::now();
    let mut translated_any = false;
    let mut lines = Vec::new();
    for line in text.lines() {
        let mut pieces = Vec::new();
        for chunk in chunks(line) {
            if LATEST_TEXT_REQUEST.load(Ordering::SeqCst) != request_id {
                return Err(CANCELLED.into());
            }
            if !needs_translation(&chunk, target) {
                pieces.push(chunk);
                continue;
            }
            let translated = translate_with_model(
                app,
                model_id,
                &chunk,
                src_lang,
                tgt_lang,
                TEXT_MAX_NEW_TOKENS,
            )
            .map_err(|error| format!("IndicTrans2 ({src_lang} → {tgt_lang}): {error}"))?;
            if translated == chunk || !has_letters_of(&translated, target) {
                return Err(format!(
                    "IndicTrans2 ({src_lang} → {tgt_lang}): the model did not return text in the requested language"
                ));
            }
            translated_any = true;
            pieces.push(match target {
                Language::English => tidy_english(&translated),
                Language::Urdu => translated,
            });
        }
        lines.push(pieces.join(" "));
    }
    if !translated_any {
        return Err("There is no text in the source language to translate".into());
    }
    log::debug!(
        "IndicTrans2 text: {src_lang} -> {tgt_lang} chars={} elapsed_ms={}",
        text.chars().count(),
        started.elapsed().as_millis()
    );
    Ok(lines.join("\n"))
}

/// The English detokenizer leaves a space before punctuation ("morning .").
fn tidy_english(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        if matches!(ch, '.' | ',' | '!' | '?' | ';' | ':') && out.ends_with(' ') {
            out.pop();
        }
        out.push(ch);
    }
    out
}

fn has_letters_of(text: &str, language: Language) -> bool {
    match language {
        Language::English => text.chars().any(|ch| ch.is_ascii_alphabetic()),
        Language::Urdu => text.chars().any(is_urdu_letter),
    }
}

/// A chunk is translated when it has letters of the source language;
/// numbers, punctuation and text already in the target pass through.
fn needs_translation(chunk: &str, target: Language) -> bool {
    match target {
        Language::Urdu => has_letters_of(chunk, Language::English),
        Language::English => has_letters_of(chunk, Language::Urdu),
    }
}

/// Refuse text that is mostly in the wrong language for the chosen direction.
fn check_direction(text: &str, target: Language) -> Result<(), String> {
    let urdu = text.chars().filter(|&ch| is_urdu_letter(ch)).count();
    let latin = text.chars().filter(char::is_ascii_alphabetic).count();
    match target {
        Language::Urdu if latin == 0 || urdu > latin => {
            Err("The text is not English. Switch the direction to Urdu → English.".into())
        }
        Language::English if urdu == 0 || latin > urdu => {
            Err("The text is not Urdu. Switch the direction to English → Urdu.".into())
        }
        _ => Ok(()),
    }
}

fn is_sentence_end(ch: char) -> bool {
    matches!(ch, '.' | '!' | '?' | '؟' | '۔' | '…' | '।')
}

fn sentences(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        current.push(ch);
        if !is_sentence_end(ch) {
            continue;
        }
        while let Some(&next) = chars.peek() {
            if is_sentence_end(next) || matches!(next, '"' | '\'' | ')' | '”' | '’') {
                current.push(next);
                chars.next();
            } else {
                break;
            }
        }
        if chars.peek().is_none_or(|next| next.is_whitespace()) {
            out.push(std::mem::take(&mut current));
        }
    }
    out.push(current);
    out.into_iter()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .collect()
}

/// Cut a sentence longer than a chunk at a clause mark, else a space.
fn split_long(sentence: &str) -> Vec<String> {
    let chars: Vec<char> = sentence.chars().collect();
    let mut out = Vec::new();
    let mut start = 0;
    while chars.len() - start > CHUNK_CHARS {
        let window = &chars[start..start + CHUNK_CHARS];
        let cut = window
            .iter()
            .rposition(|c| matches!(c, ',' | ';' | ':' | '،' | '؛'))
            .filter(|&i| i > CHUNK_CHARS / 3)
            .or_else(|| {
                window
                    .iter()
                    .rposition(|c| c.is_whitespace())
                    .filter(|&i| i > 0)
            })
            .map_or(CHUNK_CHARS, |i| i + 1);
        out.push(chars[start..start + cut].iter().collect::<String>());
        start += cut;
    }
    out.push(chars[start..].iter().collect());
    out.into_iter()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .collect()
}

/// One paragraph as chunks of whole sentences, each at most `CHUNK_CHARS`
/// where a sentence allows it.
fn chunks(line: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut current = String::new();
    for sentence in sentences(line) {
        for piece in split_long(&sentence) {
            let joined = current.chars().count() + 1 + piece.chars().count();
            if !current.is_empty() && joined > CHUNK_CHARS {
                out.push(std::mem::take(&mut current));
            }
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(&piece);
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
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

fn is_urdu_letter(ch: char) -> bool {
    ch.is_alphabetic()
        && matches!(
            ch,
            '\u{0600}'..='\u{06FF}'
                | '\u{0750}'..='\u{077F}'
                | '\u{FB50}'..='\u{FDFF}'
                | '\u{FE70}'..='\u{FEFF}'
        )
}

fn script_of(text: &str) -> Script {
    let mut latin = false;
    for ch in text.chars() {
        if is_urdu_letter(ch) {
            return Script::Urdu;
        }
        latin |= ch.is_ascii_alphabetic();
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

pub fn format_output(mode: ComputerAudioOutputMode, source: &str, translated: &str) -> String {
    if mode == ComputerAudioOutputMode::OriginalAndTranslation {
        format!("{source}\n{translated}")
    } else {
        translated.to_owned()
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
    fn sentences_split_on_english_and_urdu_marks() {
        assert_eq!(
            sentences("Hello there. How are you? Dr.Smith is 3.5 years old!"),
            ["Hello there.", "How are you?", "Dr.Smith is 3.5 years old!"]
        );
        assert_eq!(
            sentences("آپ کیسے ہیں؟ میں ٹھیک ہوں۔"),
            ["آپ کیسے ہیں؟", "میں ٹھیک ہوں۔"]
        );
    }

    #[test]
    fn chunks_pack_sentences_and_never_exceed_the_limit() {
        let short = "One. Two. Three.";
        assert_eq!(chunks(short), ["One. Two. Three."]);
        let long = "word ".repeat(200);
        let pieces = chunks(&long);
        assert!(pieces.len() > 1);
        assert!(pieces.iter().all(|p| p.chars().count() <= CHUNK_CHARS));
        assert_eq!(pieces.join(" ").split_whitespace().count(), 200);
        let many = "This is a sentence of some length. ".repeat(30);
        let pieces = chunks(&many);
        assert!(pieces.iter().all(|p| p.chars().count() <= CHUNK_CHARS));
        assert!(pieces.iter().all(|p| p.ends_with('.')));
    }

    #[test]
    fn english_output_loses_space_before_punctuation() {
        assert_eq!(
            tidy_english("Good morning . How are you ?"),
            "Good morning. How are you?"
        );
    }

    #[test]
    fn wrong_direction_is_refused() {
        assert!(check_direction("Good morning", Language::Urdu).is_ok());
        assert!(check_direction("صبح بخیر", Language::English).is_ok());
        assert!(check_direction("صبح بخیر", Language::Urdu).is_err());
        assert!(check_direction("Good morning", Language::English).is_err());
        assert!(check_direction("12345", Language::Urdu).is_err());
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
