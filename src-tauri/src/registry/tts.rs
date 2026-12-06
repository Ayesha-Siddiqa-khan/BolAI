//! Text-to-speech through an approved external Python worker (OmniVoice).
//! Nothing is run until the user has approved the interpreter; the worker
//! script is compiled into the app and never read from a model folder.

use super::worker::WorkerProcess;
use super::{store, Format, RegistryModel, Task};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;
use tauri::AppHandle;

const WORKER_SOURCE: &str = include_str!("../../resources/bolai_tts_worker.py");
const RUNTIME_ID: &str = "external-python-omnivoice";
const LOAD_TIMEOUT: Duration = Duration::from_secs(600);
const RUN_TIMEOUT: Duration = Duration::from_secs(600);
const MAX_CHARS: usize = 2000;

struct Session {
    model_path: String,
    proc: WorkerProcess,
}

static SESSION: Mutex<Option<Session>> = Mutex::new(None);

/// Whether a worker exists for this model (decided from metadata only).
pub fn supported(m: &RegistryModel) -> bool {
    m.task == Task::TextToSpeech
        && m.format == Format::Safetensors
        && m.architecture.as_deref() == Some("omnivoice")
}

fn write_worker_script() -> Result<PathBuf, String> {
    use sha2::{Digest, Sha256};
    let hash: String = Sha256::digest(WORKER_SOURCE.as_bytes())
        .iter()
        .take(6)
        .map(|b| format!("{b:02x}"))
        .collect();
    let dir = std::env::temp_dir().join("bolai");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("tts_worker_{hash}.py"));
    if std::fs::read_to_string(&path).ok().as_deref() != Some(WORKER_SOURCE) {
        std::fs::write(&path, WORKER_SOURCE).map_err(|e| e.to_string())?;
    }
    Ok(path)
}

/// Speak `text` with a library TTS model and play it on the output device.
/// Blocks until playback ends.
pub fn speak(
    app: &AppHandle,
    model_id: &str,
    text: &str,
    language: Option<&str>,
) -> Result<(), String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("Type some text first".into());
    }
    if text.chars().count() > MAX_CHARS {
        return Err(format!("Text is too long (limit {MAX_CHARS} characters)"));
    }
    let reg = store::load(&store::file_path(app)?);
    let model = reg
        .models
        .iter()
        .find(|m| m.id == model_id)
        .ok_or("Model not found in My Models")?;
    if !supported(model) {
        return Err("No worker exists for this model".into());
    }
    let rt = reg
        .runtimes
        .iter()
        .find(|r| r.id == RUNTIME_ID)
        .ok_or("Runtime slot missing")?;
    // Re-checked on every use: a changed executable revokes the approval.
    if !store::approval_valid(rt) {
        return Err("Set up the runtimes under My Models first".into());
    }
    let python = PathBuf::from(rt.executable.clone().ok_or("No executable approved")?);
    let script = write_worker_script()?;

    let mut guard = SESSION.lock().map_err(|_| "worker lock poisoned")?;
    let need_new = match guard.as_mut() {
        Some(s) => s.model_path != model.path || !s.proc.is_alive(),
        None => true,
    };
    if need_new {
        *guard = None;
        let mut proc = WorkerProcess::spawn(&python, &script, &std::env::temp_dir())?;
        proc.call(
            "load",
            serde_json::json!({"model_path": model.path, "device": "auto"}),
            LOAD_TIMEOUT,
        )?;
        *guard = Some(Session {
            model_path: model.path.clone(),
            proc,
        });
    }
    let session = guard.as_mut().ok_or("worker not running")?;

    let out = std::env::temp_dir().join(format!("bolai-tts-{}.wav", std::process::id()));
    let result = session.proc.call(
        "synthesize",
        serde_json::json!({
            "text": text,
            "language": language,
            "out_path": out.to_string_lossy(),
        }),
        RUN_TIMEOUT,
    );
    if let Err(e) = result {
        *guard = None; // restart cleanly next time
        return Err(e);
    }
    drop(guard); // do not hold the worker while the sound plays
    let played = crate::audio_feedback::play_file_blocking(app, &out);
    let _ = std::fs::remove_file(&out);
    played
}

/// Stop the worker and free its memory.
pub fn stop() {
    if let Ok(mut g) = SESSION.lock() {
        *g = None;
    }
}
