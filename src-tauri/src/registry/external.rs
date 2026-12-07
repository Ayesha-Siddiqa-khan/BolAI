//! Runs a library speech-recognition model through BOL AI's bundled external
//! worker. NOT COMPILED yet and never run against a real model.
//!
//! Selection is a separate setting (`selected_library_model`) so Handy's own
//! model selection, loading and deletion paths are untouched. The library
//! model is never copied, moved or deleted by this module.
//!
//! What this path does NOT do (compared with built-in models): live
//! streaming, the language-detection model, custom-word correction and
//! Chinese-script conversion (`finish_text`). Text goes straight to history,
//! post-processing and paste.

use super::{store, worker, Format, RegistryModel, Task};
use crate::settings::{get_settings, write_settings};
use std::path::PathBuf;
use std::sync::{Mutex, Once};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

/// The worker is compiled into the app, so it is always present and always the
/// exact reviewed text (no resource-folder lookup, in dev or when packaged).
const WORKER_SOURCE: &str = include_str!("../../resources/bolai_asr_worker.py");
const LOAD_TIMEOUT: Duration = Duration::from_secs(600);
const RUN_TIMEOUT: Duration = Duration::from_secs(300);

struct Session {
    model_path: String,
    proc: worker::WorkerProcess,
    last_used: Instant,
}

static SESSION: Mutex<Option<Session>> = Mutex::new(None);
static IDLE_WATCHER: Once = Once::new();

/// Frees the worker (and so the model's RAM) once it has been idle for the
/// "Unload model" time in Advanced settings. The next dictation reloads it.
fn start_idle_watcher(app: &AppHandle) {
    let app = app.clone();
    IDLE_WATCHER.call_once(move || {
        let _ = std::thread::Builder::new()
            .name("library-model-idle".into())
            .spawn(move || loop {
                std::thread::sleep(Duration::from_secs(5));
                let Some(limit) = get_settings(&app).model_unload_timeout.to_seconds() else {
                    continue; // Never
                };
                let Ok(mut guard) = SESSION.try_lock() else {
                    continue; // busy transcribing
                };
                let idle = guard
                    .as_ref()
                    .is_some_and(|s| s.last_used.elapsed() >= Duration::from_secs(limit));
                if idle {
                    log::info!("Unloading the library model after {limit}s idle");
                    *guard = None; // Drop kills the worker process.
                }
            });
    });
}

/// Backend name and runtime slot for a model, decided by format and task only.
pub fn backend_for(m: &RegistryModel) -> Option<(&'static str, &'static str)> {
    match (m.format, m.task) {
        (Format::CTranslate2, Task::SpeechRecognition) => {
            Some(("faster_whisper", "external-python-ctranslate2"))
        }
        (Format::Onnx, Task::SpeechRecognition)
            if m.architecture.as_deref() == Some("onnx-transducer") =>
        {
            Some(("sherpa_transducer", "external-python-onnx"))
        }
        (Format::Onnx, Task::SpeechRecognition)
            if m.architecture
                .as_deref()
                .is_some_and(|a| a.starts_with("nemo-conformer")) =>
        {
            Some(("onnx_asr", "external-python-onnx-asr"))
        }
        (Format::Onnx, Task::SpeechRecognition)
            if m.architecture.as_deref() == Some("indic_canary") =>
        {
            Some(("canary_onnx", "external-python-canary-onnx"))
        }
        (Format::Kaldi, Task::SpeechRecognition) => Some(("vosk", "external-python-vosk")),
        (Format::Fermion, Task::SpeechRecognition) => Some(("fermion", "external-python-fermion")),
        (Format::Bark, Task::SpeechRecognition) => Some(("bark", "external-python-bark")),
        _ => None,
    }
}

/// Python package a backend needs, used to propose an interpreter that has it.
fn package_for(backend: &str) -> &'static str {
    match backend {
        "sherpa_transducer" => "sherpa_onnx",
        "onnx_asr" => "onnx_asr",
        "vosk" => "vosk",
        "fermion" => "fermion",
        "bark" => "constriction",
        "canary_onnx" => "onnxruntime",
        _ => "faster_whisper",
    }
}

fn load_registry(app: &AppHandle) -> Result<super::Registry, String> {
    Ok(store::load(&store::file_path(app)?))
}

/// Primary language subtag, lower-case ("ur-PK" -> "ur").
fn lang_key(s: &str) -> String {
    s.split(['-', '_']).next().unwrap_or("").to_lowercase()
}

/// Best usable library speech model for `lang`, or `None` (use the built-in).
/// Usable = a worker exists, its Python is approved, and the package is complete.
/// A model qualifies when its card lists the language (fewer listed languages
/// rank first, so specialists beat generalists), or when it is a multilingual
/// Whisper-family checkpoint. Models with no declared language and no
/// multilingual family are never picked automatically.
pub fn pick_for_language(reg: &super::Registry, lang: &str) -> Option<RegistryModel> {
    let want = lang_key(lang);
    let mut best: Option<(usize, &RegistryModel)> = None;
    for m in &reg.models {
        if m.task != Task::SpeechRecognition || !m.missing_files.is_empty() {
            continue;
        }
        let Some((_, runtime_id)) = backend_for(m) else {
            continue;
        };
        let approved = reg
            .runtimes
            .iter()
            .find(|r| r.id == runtime_id)
            .is_some_and(store::approval_valid);
        if !approved {
            continue;
        }
        let rank = if m.languages.is_empty() {
            if m.architecture.as_deref() == Some("ctranslate2-whisper") {
                1000
            } else {
                continue;
            }
        } else if m.languages.iter().any(|l| lang_key(l) == want) {
            m.languages.len()
        } else {
            continue;
        };
        if best.map_or(true, |(r, _)| rank < r) {
            best = Some((rank, m));
        }
    }
    best.map(|(_, m)| m.clone())
}

/// The library model dictation uses right now, if any. With auto-pick on and a
/// specific language chosen, it is the best match for that language (or none,
/// so the built-in model runs). Otherwise it is the model picked by hand.
pub fn selected(app: &AppHandle) -> Option<RegistryModel> {
    let s = get_settings(app);
    let reg = load_registry(app).ok()?;
    if s.library_auto_pick && !s.selected_language.is_empty() && s.selected_language != "auto" {
        return pick_for_language(&reg, &s.selected_language);
    }
    let id = s.selected_library_model?;
    reg.models.into_iter().find(|m| m.id == id)
}

/// Turn automatic, language-based picking on or off.
pub fn set_auto_pick(app: &AppHandle, enabled: bool) {
    let mut s = get_settings(app);
    if s.library_auto_pick != enabled {
        s.library_auto_pick = enabled;
        write_settings(app, s);
    }
}

pub fn is_active(app: &AppHandle) -> bool {
    selected(app).is_some()
}

fn drop_session() {
    if let Ok(mut g) = SESSION.lock() {
        *g = None; // Drop kills the child process.
    }
}

/// Write the bundled worker to a content-addressed temp file and return it.
fn write_worker_script() -> Result<PathBuf, String> {
    use sha2::{Digest, Sha256};
    let hash: String = Sha256::digest(WORKER_SOURCE.as_bytes())
        .iter()
        .take(6)
        .map(|b| format!("{b:02x}"))
        .collect();
    let dir = std::env::temp_dir().join("bolai");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("asr_worker_{hash}.py"));
    if std::fs::read_to_string(&path).ok().as_deref() != Some(WORKER_SOURCE) {
        std::fs::write(&path, WORKER_SOURCE).map_err(|e| e.to_string())?;
    }
    Ok(path)
}

/// What the user must confirm before a model can be used.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, specta::Type)]
pub struct PythonProposal {
    /// True when no approved interpreter exists for this model yet.
    pub needs_approval: bool,
    /// A Python found in the library that already has the needed package.
    pub candidate: Option<String>,
}

/// Look up whether approval is needed and, if so, propose an interpreter.
/// Only reads directory listings; runs nothing.
pub fn propose_python(app: &AppHandle, model_id: &str) -> Result<PythonProposal, String> {
    let reg = load_registry(app)?;
    let m = reg
        .models
        .iter()
        .find(|m| m.id == model_id)
        .ok_or("Model not found in the library")?;
    let (backend, runtime_id) = backend_for(m).ok_or("No worker exists for this model yet")?;
    let package = package_for(backend);
    let rt = reg
        .runtimes
        .iter()
        .find(|r| r.id == runtime_id)
        .ok_or("Runtime slot missing")?;
    if store::approval_valid(rt) {
        return Ok(PythonProposal {
            needs_approval: false,
            candidate: None,
        });
    }
    let candidate = reg
        .roots
        .iter()
        .flat_map(|r| super::pyenv::find_pythons_with(std::path::Path::new(r), package))
        .next()
        .map(|p| p.to_string_lossy().to_string());
    Ok(PythonProposal {
        needs_approval: true,
        candidate,
    })
}

/// Select a library model for dictation. With `approve_python`, the user's
/// explicit confirmation of that interpreter is recorded first (path + hash).
/// Validates; spawns nothing.
pub fn select(app: &AppHandle, model_id: &str, approve_python: Option<&str>) -> Result<(), String> {
    let mut reg = load_registry(app)?;
    let m = reg
        .models
        .iter()
        .find(|m| m.id == model_id)
        .ok_or("Model not found in the library")?;
    let (_, runtime_id) = backend_for(m).ok_or("No worker exists for this model yet")?;
    let runtime_id = runtime_id.to_string();
    if let Some(py) = approve_python {
        store::approve_runtime(&mut reg, &runtime_id, std::path::Path::new(py))?;
        store::save(&store::file_path(app)?, &reg)?;
    }
    let rt = reg
        .runtimes
        .iter()
        .find(|r| r.id == runtime_id)
        .ok_or("Runtime slot missing")?;
    if !store::approval_valid(rt) {
        return Err(format!(
            "Approve a Python executable for '{}' first",
            rt.name
        ));
    }
    drop_session();
    let mut s = get_settings(app);
    s.selected_library_model = Some(model_id.to_string());
    write_settings(app, s);
    // Free the built-in engine's memory; it reloads on demand if reselected.
    if let Some(tm) =
        app.try_state::<std::sync::Arc<crate::managers::transcription::TranscriptionManager>>()
    {
        let _ = tm.unload_model();
    }
    Ok(())
}

/// Runtime slot and the Python package its worker needs.
const RUNTIME_PACKAGES: [(&str, &str); 8] = [
    ("external-python-canary-onnx", "onnxruntime"),
    ("external-python-bark", "constriction"),
    ("external-python-fermion", "fermion"),
    ("external-python-ctranslate2", "faster_whisper"),
    ("external-python-onnx", "sherpa_onnx"),
    ("external-python-onnx-asr", "onnx_asr"),
    ("external-python-vosk", "vosk"),
    ("external-python-omnivoice", "omnivoice"),
];

/// A Python environment found in the library for a runtime slot.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, specta::Type)]
pub struct DetectedRuntime {
    pub runtime_id: String,
    pub name: String,
    /// Interpreter that already has the needed package, if one was found.
    pub candidate: Option<String>,
    /// True when an approval for this slot is already valid.
    pub approved: bool,
}

/// Look for ready Python environments for every runtime slot. Reads directory
/// listings only; nothing is run and nothing is approved.
pub fn detect_runtimes(app: &AppHandle) -> Result<Vec<DetectedRuntime>, String> {
    let reg = load_registry(app)?;
    Ok(RUNTIME_PACKAGES
        .iter()
        .filter_map(|(id, package)| {
            let rt = reg.runtimes.iter().find(|r| r.id == *id)?;
            let approved = store::approval_valid(rt);
            let candidate = if approved {
                None
            } else {
                reg.roots
                    .iter()
                    .flat_map(|r| super::pyenv::find_pythons_with(std::path::Path::new(r), package))
                    .next()
                    .map(|p| p.to_string_lossy().to_string())
            };
            Some(DetectedRuntime {
                runtime_id: id.to_string(),
                name: rt.name.clone(),
                candidate,
                approved,
            })
        })
        .collect())
}

/// Approve every detected interpreter (path + SHA-256 are recorded). Call this
/// only after the user has seen the list and confirmed.
pub fn approve_detected(app: &AppHandle) -> Result<Vec<String>, String> {
    let found = detect_runtimes(app)?;
    let mut reg = load_registry(app)?;
    let mut done = vec![];
    for d in found {
        if let Some(py) = d.candidate {
            store::approve_runtime(&mut reg, &d.runtime_id, std::path::Path::new(&py))?;
            done.push(d.runtime_id);
        }
    }
    store::save(&store::file_path(app)?, &reg)?;
    Ok(done)
}

/// Go back to the built-in model selection.
pub fn clear(app: &AppHandle) {
    drop_session();
    let mut s = get_settings(app);
    if s.selected_library_model.is_some() {
        s.selected_library_model = None;
        write_settings(app, s);
    }
}

/// Language code the worker understands, or `None` for automatic detection.
pub fn worker_language(selected: &str) -> Option<String> {
    match selected {
        "" | "auto" => None,
        s if s.starts_with("zh") => Some("zh".to_string()),
        s => Some(s.to_string()),
    }
}

/// Transcribe 16 kHz mono samples with the selected library model.
pub fn transcribe(app: &AppHandle, samples: &[f32]) -> Result<String, String> {
    let model = selected(app).ok_or("No library model selected")?;
    let (backend, runtime_id) = backend_for(&model).ok_or("No worker exists for this model")?;
    let reg = load_registry(app)?;
    let rt = reg
        .runtimes
        .iter()
        .find(|r| r.id == runtime_id)
        .ok_or("Runtime slot missing")?;
    // Re-checked on every spawn: a changed executable revokes the approval.
    if !store::approval_valid(rt) {
        return Err(
            "The approved Python executable changed or was removed; approve it again in Library"
                .into(),
        );
    }
    let python = PathBuf::from(rt.executable.clone().ok_or("No executable approved")?);
    let runtime_sha = rt.approved_sha256.clone().unwrap_or_default();
    let script = write_worker_script()?;
    let settings = get_settings(app);

    let mut guard = SESSION.lock().map_err(|_| "worker lock poisoned")?;
    let need_new = match guard.as_mut() {
        Some(s) => s.model_path != model.path || !s.proc.is_alive(),
        None => true,
    };
    if need_new {
        *guard = None;
        let mut proc = worker::WorkerProcess::spawn(&python, &script, &std::env::temp_dir())?;
        proc.call(
            "load",
            serde_json::json!({
                "backend": backend,
                "model_path": model.path,
                "device": "auto",
                // Where backends may keep unpacked copies; never the model folder.
                "cache_dir": store::file_path(app)?
                    .parent()
                    .map(|p| p.join("model-cache").to_string_lossy().to_string()),
            }),
            LOAD_TIMEOUT,
        )?;
        *guard = Some(Session {
            model_path: model.path.clone(),
            proc,
            last_used: Instant::now(),
        });
    }
    start_idle_watcher(app);
    let session = guard.as_mut().ok_or("worker not running")?;

    let audio_path = std::env::temp_dir().join(format!("bolai-asr-{}.f32", std::process::id()));
    std::fs::write(&audio_path, worker::f32_bytes(samples)).map_err(|e| e.to_string())?;
    let result = session.proc.call(
        "transcribe",
        serde_json::json!({
            "audio_path": audio_path.to_string_lossy(),
            "language": worker_language(&settings.selected_language),
            "task": if settings.translate_to_english { "translate" } else { "transcribe" },
        }),
        RUN_TIMEOUT,
    );
    let _ = std::fs::remove_file(&audio_path);
    // Real text from this model and runtime is what "Verified" means.
    let spoke = result.as_ref().is_ok_and(|v| {
        v.get("text")
            .and_then(|t| t.as_str())
            .is_some_and(|t| !t.trim().is_empty())
    });
    if spoke {
        if let Err(e) = store::file_path(app)
            .and_then(|p| super::validated::record(&p, &model.path, &runtime_sha))
        {
            log::warn!("Could not record the model validation: {e}");
        }
    }
    // The idle clock runs from the end of the work, not its start.
    session.last_used = Instant::now();
    if settings.model_unload_timeout == crate::settings::ModelUnloadTimeout::Immediately {
        let text = result.as_ref().ok().map(|v| {
            v.get("text")
                .and_then(|t| t.as_str())
                .unwrap_or_default()
                .to_string()
        });
        if let Some(text) = text {
            *guard = None;
            return Ok(text);
        }
    }
    match result {
        Ok(v) => Ok(v
            .get("text")
            .and_then(|t| t.as_str())
            .unwrap_or_default()
            .to_string()),
        Err(e) => {
            *guard = None; // restart cleanly next time
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_map_for_the_worker() {
        assert_eq!(worker_language("auto"), None);
        assert_eq!(worker_language(""), None);
        assert_eq!(worker_language("ur").as_deref(), Some("ur"));
        assert_eq!(worker_language("zh-Hans").as_deref(), Some("zh"));
    }
}
