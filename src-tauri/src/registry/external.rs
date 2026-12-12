//! Runs a library speech-recognition model through BOL AI's bundled external
//! worker. Also runs the models in [`crate::managed`] with their own installed runtime.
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
use crate::managed;
use crate::settings::{get_settings, write_settings};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, Once};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

/// The worker is compiled into the app, so it is always present and always the
/// exact reviewed text (no resource-folder lookup, in dev or when packaged).
const WORKER_SOURCE: &str = include_str!("../../resources/bolai_asr_worker.py");
const LOAD_TIMEOUT: Duration = Duration::from_secs(600);
const RUN_TIMEOUT: Duration = Duration::from_secs(300);
/// Slower CPU runtimes (VibeVoice, Parrotlet, Whisper large) can need far
/// longer than a realtime model; the allowance grows with the recording.
const RUN_TIMEOUT_PER_AUDIO_SECOND: u64 = 30;
const RUN_TIMEOUT_MAX: Duration = Duration::from_secs(4 * 3_600);
/// One second of silence, run once after installing. A large decoder on a CPU
/// still has to load and prefill its 30-second window.
const CHECK_TIMEOUT: Duration = Duration::from_secs(1_800);

struct Session {
    model_path: String,
    runtime_sha: String,
    managed_base: Option<PathBuf>,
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
                if app
                    .try_state::<std::sync::Arc<crate::managers::audio::AudioRecordingManager>>()
                    .is_some_and(|audio| audio.is_recording())
                    || crate::computer_audio::is_running()
                {
                    continue;
                }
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

/// An opt-in development interpreter must still have the Library's explicit
/// approval for this file and hash. The public build always provisions its own.
pub(crate) fn development_python(app: &AppHandle) -> Option<PathBuf> {
    if !cfg!(debug_assertions) {
        return None;
    }
    let wanted = std::fs::canonicalize(std::env::var_os("BOLAI_DEV_ASR_PYTHON")?).ok()?;
    let approved = load_registry(app).ok()?.runtimes.into_iter().any(|rt| {
        rt.enabled
            && rt.kind == super::RuntimeKind::PythonEnv
            && rt
                .executable
                .as_deref()
                .is_some_and(|p| Path::new(p) == wanted)
            && store::approval_valid(&rt)
    });
    approved.then_some(wanted)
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

/// The model the external worker runs for dictation right now, if any. With
/// auto-pick on and a specific language chosen, it is the best library match
/// for that language, else whatever the Models page has selected. Otherwise it
/// is the library model picked by hand, else a selected managed model.
pub fn selected(app: &AppHandle) -> Option<RegistryModel> {
    let s = get_settings(app);
    if s.library_auto_pick && !s.selected_language.is_empty() && s.selected_language != "auto" {
        return load_registry(app)
            .ok()
            .and_then(|reg| pick_for_language(&reg, &s.selected_language))
            .or_else(|| managed_selected(app, &s.selected_model));
    }
    match s.selected_library_model {
        Some(id) => load_registry(app)
            .ok()?
            .models
            .into_iter()
            .find(|m| m.id == id),
        None => managed_selected(app, &s.selected_model),
    }
}

/// A managed model, described the way the worker routing expects. Returned even
/// when its files are missing, so dictation reports that instead of falling
/// through to the bundled engine.
fn managed_selected(app: &AppHandle, id: &str) -> Option<RegistryModel> {
    let spec = managed::model(id)?;
    let base = managed::base_dir(app).ok()?;
    Some(RegistryModel {
        id: spec.id.to_string(),
        name: spec.name.to_string(),
        path: managed::model_dir(&base, spec.id)
            .to_string_lossy()
            .to_string(),
        task: Task::SpeechRecognition,
        format: match spec.backend {
            "bark" => Format::Bark,
            _ => Format::Onnx,
        },
        // What the model takes on disk, including files the user has to bring
        // in themselves; the download alone would understate it.
        size_bytes: spec.footprint_bytes() as f64,
        licence: Some(spec.licence.to_string()),
        architecture: None,
        notes: vec![],
        missing_files: vec![],
        verified: false,
        languages: spec.languages.iter().map(|l| l.to_string()).collect(),
    })
}

/// Environment that keeps every cache a managed worker touches in app storage.
pub(crate) fn managed_env(base: &Path) -> [(&'static str, OsString); 2] {
    let hf = base.join("model-cache").join("huggingface");
    [
        ("HF_HUB_CACHE", hf.join("hub").into_os_string()),
        ("HF_HOME", hf.into_os_string()),
    ]
}

fn load_request(
    backend: &str,
    model_path: &str,
    cache_dir: Option<PathBuf>,
    assets_dir: Option<PathBuf>,
) -> serde_json::Value {
    serde_json::json!({
        "backend": backend,
        "model_path": model_path,
        "device": "auto",
        // Where backends may keep unpacked copies; never the model folder.
        "cache_dir": cache_dir.map(|p| p.to_string_lossy().to_string()),
        // Native DLL/CLI runtimes installed next to the shared Python.
        "assets_dir": assets_dir.map(|p| p.to_string_lossy().to_string()),
    })
}

/// Refuse a managed model that was loaded using anything outside app storage:
/// the interpreter, its base Python, or any model file.
#[cfg(test)]
fn ensure_inside(base: &Path, loaded: &serde_json::Value) -> Result<(), String> {
    ensure_worker_paths(base, loaded, false)
}

pub(crate) fn ensure_worker_paths(
    base: &Path,
    loaded: &serde_json::Value,
    development: bool,
) -> Result<(), String> {
    let root = std::fs::canonicalize(base).map_err(|e| e.to_string())?;
    let paths = loaded
        .get("paths")
        .and_then(|p| p.as_array())
        .filter(|p| p.len() > 2)
        .ok_or("The worker did not report which files it used")?;
    for path in paths.iter().skip(if development { 2 } else { 0 }) {
        let path = path.as_str().unwrap_or_default();
        if !std::fs::canonicalize(path).is_ok_and(|p| p.starts_with(&root)) {
            return Err(format!("The model used a path outside app storage: {path}"));
        }
        log::info!("Managed worker uses {path}");
    }
    Ok(())
}

/// Load a freshly installed model and run it once on a second of silence.
/// Proves the files and runtime work together, not recognition quality.
pub fn validate_managed(
    spec: &managed::ManagedModel,
    base: &Path,
    python: &Path,
    development: bool,
) -> Result<(), String> {
    release_worker();
    let script = write_worker_script()?;
    let mut proc = worker::WorkerProcess::spawn_with_env(
        python,
        &script,
        &std::env::temp_dir(),
        &managed_env(base),
    )?;
    let model_path = managed::model_dir(base, spec.id);
    let loaded = proc.call(
        "load",
        load_request(
            spec.backend,
            &model_path.to_string_lossy(),
            Some(managed::model_dir(base, spec.id).join("cache")),
            Some(base.join("runtimes").join("native")),
        ),
        LOAD_TIMEOUT,
    )?;
    ensure_worker_paths(base, &loaded, development)?;
    // A translation model proves itself on a short sentence instead of audio.
    if spec.is_translation() {
        let (src, tgt) = managed::translation::language_pair(spec.id)
            .ok_or("The translation model has no language direction")?;
        let result = proc.call(
            "translate",
            serde_json::json!({ "text": "Good morning.", "src_lang": src, "tgt_lang": tgt }),
            CHECK_TIMEOUT,
        )?;
        return match result.get("text").and_then(|t| t.as_str()) {
            Some(text) if !text.trim().is_empty() => Ok(()),
            _ => Err("The translation model returned no text".to_string()),
        };
    }
    let audio = std::env::temp_dir().join(format!("bolai-check-{}.f32", std::process::id()));
    std::fs::write(&audio, worker::f32_bytes(&[0.0; 16_000])).map_err(|e| e.to_string())?;
    let result = proc.call(
        "transcribe",
        serde_json::json!({
            "audio_path": audio.to_string_lossy(),
            "language": spec.language,
            "task": "transcribe",
        }),
        CHECK_TIMEOUT,
    );
    let _ = std::fs::remove_file(&audio);
    result.map(|_| ())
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

/// Stop the worker, releasing its memory and any files it holds open.
pub fn release_worker() {
    if let Ok(mut g) = SESSION.lock() {
        *g = None; // Drop kills the child process.
    }
}

/// Write the bundled worker to a content-addressed temp file and return it.
pub(crate) fn write_worker_script() -> Result<PathBuf, String> {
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
    let candidate = candidate_python(&reg, package);
    Ok(PythonProposal {
        needs_approval: true,
        candidate,
    })
}

/// An interpreter to *propose* for `package`; the user still has to approve it.
/// An existing shared environment wins over one inside the library, so the same
/// libraries are not set up twice.
fn candidate_python(reg: &super::Registry, package: &str) -> Option<String> {
    shared_envs(reg)
        .iter()
        .filter(|v| super::pyenv::venv_has_package(v, package))
        .find_map(|v| super::pyenv::python_in_venv(v))
        .or_else(|| {
            reg.roots
                .iter()
                .flat_map(|r| super::pyenv::find_pythons_with(Path::new(r), package))
                .next()
        })
        .map(|p| p.to_string_lossy().to_string())
}

/// Environments outside the library worth looking at: `BOLAI_SHARED_ENV`, the
/// and the ones already approved for another slot.
fn shared_envs(reg: &super::Registry) -> Vec<PathBuf> {
    let named = std::env::var_os("BOLAI_SHARED_ENV").map(PathBuf::from);
    let approved = reg
        .runtimes
        .iter()
        .filter(|r| store::approval_valid(r))
        // <venv>/Scripts/python.exe -> <venv>
        .filter_map(|r| {
            Some(
                Path::new(r.executable.as_deref()?)
                    .parent()?
                    .parent()?
                    .into(),
            )
        });
    named
        .into_iter()
        .chain(approved)
        // Only real virtual environments.
        .filter(|v: &PathBuf| v.join("pyvenv.cfg").is_file())
        .collect()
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
    release_worker();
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
                candidate_python(&reg, package)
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
    release_worker();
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

fn session_for(
    app: &AppHandle,
    model: &RegistryModel,
) -> Result<(MutexGuard<'static, Option<Session>>, Option<Duration>), String> {
    let spec = managed::model(&model.id);
    let (backend, runtime_id) = spec
        .map(|spec| (spec.backend, ""))
        .or_else(|| backend_for(model))
        .ok_or("No worker exists for this model")?;
    let managed_base = match spec {
        Some(_) => Some(managed::base_dir(app)?),
        None => None,
    };
    // The interpreter is re-hashed on every use: a changed one is refused.
    let (python, runtime_sha, cache_dir) = match (&managed_base, spec) {
        (Some(base), Some(spec)) => {
            let record = managed::installed(base, &model.id)
                .ok_or("This model is not installed; download it on the Models page")?;
            let python = record.python(spec, base);
            if record.development_python.is_some()
                && development_python(app).as_ref() != Some(&python)
            {
                return Err("The development Python is no longer approved".into());
            }
            if store::sha256_file(&python)? != record.python_sha256 {
                return Err(
                    "The installed runtime changed; remove and download the model again".into(),
                );
            }
            let cache = managed::model_dir(base, &model.id).join("cache");
            (python, record.python_sha256, Some(cache))
        }
        _ => {
            let reg = load_registry(app)?;
            let rt = reg
                .runtimes
                .iter()
                .find(|r| r.id == runtime_id)
                .ok_or("Runtime slot missing")?;
            if !store::approval_valid(rt) {
                return Err("The approved Python executable changed or was removed; approve it again in Library".into());
            }
            (
                PathBuf::from(rt.executable.clone().ok_or("No executable approved")?),
                rt.approved_sha256.clone().unwrap_or_default(),
                store::file_path(app)?
                    .parent()
                    .map(|p| p.join("model-cache")),
            )
        }
    };
    let script = write_worker_script()?;
    let mut guard = SESSION.lock().map_err(|_| "worker lock poisoned")?;
    let need_new = match guard.as_mut() {
        Some(s) => s.model_path != model.path || s.runtime_sha != runtime_sha || !s.proc.is_alive(),
        None => true,
    };
    let started = need_new.then(Instant::now);
    if need_new {
        *guard = None;
        if let (Some(base), Some(spec)) = (&managed_base, spec) {
            if spec.verify_files_on_start() {
                spec.verify_files(base)?;
            }
        }
        let env = managed_base.as_deref().map(managed_env);
        log::info!(
            "Starting speech worker: model {} runtime {}",
            model.path,
            python.display()
        );
        let mut proc = worker::WorkerProcess::spawn_with_env(
            &python,
            &script,
            &std::env::temp_dir(),
            env.as_ref().map_or(&[], |e| &e[..]),
        )?;
        let loaded = proc.call(
            "load",
            load_request(
                backend,
                &model.path,
                cache_dir,
                managed_base
                    .as_ref()
                    .map(|base| base.join("runtimes").join("native")),
            ),
            LOAD_TIMEOUT,
        )?;
        if let Some(base) = &managed_base {
            let development = development_python(app).as_ref() == Some(&python);
            ensure_worker_paths(base, &loaded, development)?;
        }
        *guard = Some(Session {
            model_path: model.path.clone(),
            runtime_sha,
            managed_base,
            proc,
            last_used: Instant::now(),
        });
    }
    start_idle_watcher(app);
    Ok((guard, started.map(|started| started.elapsed())))
}

/// Load the approved worker and its model before opening an audio stream.
pub(crate) fn prepare(app: &AppHandle, model: &RegistryModel) -> Result<Option<Duration>, String> {
    let (mut guard, load_time) = session_for(app, model)?;
    guard.as_mut().ok_or("worker not running")?.last_used = Instant::now();
    Ok(load_time)
}

/// Transcribe 16 kHz mono samples with the selected library model.
pub fn transcribe(app: &AppHandle, samples: &[f32]) -> Result<String, String> {
    let model = selected(app).ok_or("No library model selected")?;
    transcribe_model(app, &model, samples)
}

pub(crate) fn explicit_cli_model(app: &AppHandle, id: &str) -> Option<RegistryModel> {
    managed_selected(app, id).or_else(|| {
        load_registry(app).ok()?.models.into_iter().find(|model| {
            model.id == id && model.task == Task::SpeechRecognition && backend_for(model).is_some()
        })
    })
}

pub(crate) fn transcribe_model(
    app: &AppHandle,
    model: &RegistryModel,
    samples: &[f32],
) -> Result<String, String> {
    let spec = managed::model(&model.id);
    let settings = get_settings(app);
    let (mut guard, _) = session_for(app, model)?;
    let session = guard.as_mut().ok_or("worker not running")?;

    let audio_path = std::env::temp_dir().join(format!("bolai-asr-{}.f32", std::process::id()));
    std::fs::write(&audio_path, worker::f32_bytes(samples)).map_err(|e| e.to_string())?;
    // Installed models may run a large decoder on the CPU, where a minute of
    // speech can take many minutes; allow for it rather than cutting the run.
    let timeout = spec.map_or(RUN_TIMEOUT, |_| {
        let audio_seconds = (samples.len() / 16_000) as u64;
        (RUN_TIMEOUT + Duration::from_secs(audio_seconds * RUN_TIMEOUT_PER_AUDIO_SECOND))
            .min(RUN_TIMEOUT_MAX)
    });
    let started = Instant::now();
    let result = session.proc.call(
        "transcribe",
        serde_json::json!({
            "audio_path": audio_path.to_string_lossy(),
            "vad_enabled": settings.vad_enabled,
            "language": match spec {
                Some(spec) if spec.language == "ur" => Some("ur".to_string()),
                // Automatic detection stays automatic; an explicit language
                // the model was not built for falls back to its own.
                Some(spec) => worker_language(&settings.selected_language).map(|language| {
                    if spec.languages.contains(&language.as_str()) {
                        language
                    } else {
                        spec.language.to_string()
                    }
                }),
                None => worker_language(&settings.selected_language),
            },
            "task": if settings.translate_to_english { "translate" } else { "transcribe" },
        }),
        timeout,
    );
    let _ = std::fs::remove_file(&audio_path);
    log::debug!(
        "Library ASR: model={} vad={} samples={} inference_ms={} success={}",
        model.id,
        settings.vad_enabled,
        samples.len(),
        started.elapsed().as_millis(),
        result.is_ok()
    );
    // Real text from this model and runtime is what "Verified" means.
    let spoke = result.as_ref().is_ok_and(|v| {
        v.get("text").and_then(|t| t.as_str()).is_some_and(|t| {
            if spec.is_some_and(|spec| spec.language == "ur") {
                t.chars()
                    .any(|c| c.is_alphabetic() && matches!(c, '\u{0600}'..='\u{06ff}'))
            } else {
                !t.trim().is_empty()
            }
        })
    });
    if spoke {
        let recorded = match &session.managed_base {
            Some(base) => managed::mark_verified(base, &model.id),
            None => store::file_path(app)
                .and_then(|p| super::validated::record(&p, &model.path, &session.runtime_sha)),
        };
        if let Err(e) = recorded {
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
    fn a_path_outside_app_storage_is_refused() {
        let base = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let inside = base.path().to_string_lossy().to_string();
        let ok = serde_json::json!({ "paths": [inside, inside, inside] });
        assert!(ensure_inside(base.path(), &ok).is_ok());
        let bad = serde_json::json!({ "paths": [inside, inside, outside.path()] });
        assert!(ensure_inside(base.path(), &bad).is_err());
    }

    #[test]
    fn an_approved_environment_is_proposed_for_other_slots() {
        let t = tempfile::tempdir().unwrap();
        let venv = t.path().join("env");
        std::fs::create_dir_all(venv.join("Scripts")).unwrap();
        std::fs::create_dir_all(venv.join("Lib/site-packages/only_here_pkg")).unwrap();
        std::fs::write(venv.join("pyvenv.cfg"), "home = x").unwrap();
        let python = venv.join("Scripts").join("python.exe");
        std::fs::write(&python, b"x").unwrap();
        let mut reg = store::load(&t.path().join("none.json"));
        reg.runtimes = super::super::compat::builtin_runtimes();
        assert!(candidate_python(&reg, "only_here_pkg").is_none());
        store::approve_runtime(&mut reg, "external-python-vosk", &python).unwrap();
        assert!(candidate_python(&reg, "only_here_pkg").is_some());
    }

    #[test]
    fn languages_map_for_the_worker() {
        assert_eq!(worker_language("auto"), None);
        assert_eq!(worker_language(""), None);
        assert_eq!(worker_language("ur").as_deref(), Some("ur"));
        assert_eq!(worker_language("zh-Hans").as_deref(), Some("zh"));
    }
}
