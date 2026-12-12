//! Tauri commands for the BOL AI registry. NOT COMPILED yet; see registry/mod.rs.

use crate::registry::{self, compat, discover, store, ModelView, RegistrySnapshot, RuntimeView};
use std::path::PathBuf;
use tauri::AppHandle;

fn snapshot(r: &registry::Registry) -> RegistrySnapshot {
    RegistrySnapshot {
        roots: r.roots.clone(),
        models: r
            .models
            .iter()
            .map(|m| {
                let (mut status, mut runtime_ids) = compat::model_status(m, &r.runtimes);
                // "Compatible" must mean a worker exists and its own slot is set
                // up, not just that some runtime slot covers the format.
                let runnable = match registry::external::backend_for(m) {
                    Some((_, slot)) => runtime_ids.iter().any(|id| id == slot),
                    None => registry::tts::supported(m),
                };
                if status == registry::ModelStatus::CompatibleTestingRequired && !runnable {
                    status = registry::ModelStatus::RuntimeMissing;
                    runtime_ids = vec![];
                } else if let Some((_, slot)) = registry::external::backend_for(m) {
                    // Show the model's own slot, not another that shares its format.
                    runtime_ids.retain(|id| id == slot);
                }
                ModelView {
                    model: m.clone(),
                    status,
                    runtime_ids,
                }
            })
            .collect(),
        runtimes: r
            .runtimes
            .iter()
            .map(|rt| RuntimeView {
                runtime: rt.clone(),
                status: compat::runtime_status(rt),
            })
            .collect(),
    }
}

#[tauri::command]
#[specta::specta]
pub async fn registry_snapshot(app: AppHandle) -> Result<RegistrySnapshot, String> {
    let path = store::file_path(&app)?;
    Ok(snapshot(&store::load(&path)))
}

/// Read-only scan of a user-chosen library folder. Nothing is copied or executed.
#[tauri::command]
#[specta::specta]
pub async fn registry_scan_root(app: AppHandle, root: String) -> Result<RegistrySnapshot, String> {
    let path = store::file_path(&app)?;
    tokio::task::spawn_blocking(move || {
        let mut r = store::load(&path);
        let canon = std::fs::canonicalize(PathBuf::from(&root)).map_err(|e| e.to_string())?;
        let canon_s = canon.to_string_lossy().to_string();
        if !r.roots.contains(&canon_s) {
            r.roots.push(canon_s);
        }
        let found = discover::scan_root(&canon);
        store::prune_under_root(&mut r, &canon, &found);
        store::merge_models(&mut r, found);
        store::save(&path, &r)?;
        Ok(snapshot(&r))
    })
    .await
    .map_err(|e| format!("scan task panicked: {e}"))?
}

/// Stop listing a library folder. Its files are left exactly as they are.
#[tauri::command]
#[specta::specta]
pub async fn registry_remove_root(
    app: AppHandle,
    root: String,
) -> Result<RegistrySnapshot, String> {
    let path = store::file_path(&app)?;
    tokio::task::spawn_blocking(move || {
        let mut r = store::load(&path);
        store::remove_root(&mut r, &root);
        store::save(&path, &r)?;
        let selected = crate::settings::get_settings(&app).selected_library_model;
        if selected.is_some_and(|id| !r.models.iter().any(|m| m.id == id)) {
            registry::external::clear(&app);
        } else {
            registry::external::release_worker();
        }
        Ok(snapshot(&r))
    })
    .await
    .map_err(|e| format!("remove task panicked: {e}"))?
}

/// Explicit user approval of an external executable for a runtime slot.
#[tauri::command]
#[specta::specta]
pub async fn registry_approve_runtime(
    app: AppHandle,
    runtime_id: String,
    executable: String,
) -> Result<RegistrySnapshot, String> {
    let path = store::file_path(&app)?;
    tokio::task::spawn_blocking(move || {
        let mut r = store::load(&path);
        store::approve_runtime(&mut r, &runtime_id, &PathBuf::from(executable))?;
        store::save(&path, &r)?;
        Ok(snapshot(&r))
    })
    .await
    .map_err(|e| format!("approve task panicked: {e}"))?
}

/// Use a library model for dictation (validates; runs nothing).
#[tauri::command]
#[specta::specta]
pub async fn registry_select_library_model(
    app: AppHandle,
    model_id: String,
    approve_python: Option<String>,
) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        crate::registry::external::select(&app, &model_id, approve_python.as_deref())
    })
    .await
    .map_err(|e| format!("select task panicked: {e}"))?
}

/// Whether using this model needs a Python approved, and a candidate found in
/// the library (directory listing only; nothing is run).
#[tauri::command]
#[specta::specta]
pub async fn registry_propose_python(
    app: AppHandle,
    model_id: String,
) -> Result<crate::registry::external::PythonProposal, String> {
    tokio::task::spawn_blocking(move || crate::registry::external::propose_python(&app, &model_id))
        .await
        .map_err(|e| format!("propose task panicked: {e}"))?
}

/// Python environments in the library that are ready for each runtime slot
/// (directory listings only; nothing is run or approved).
#[tauri::command]
#[specta::specta]
pub async fn registry_detect_runtimes(
    app: AppHandle,
) -> Result<Vec<crate::registry::external::DetectedRuntime>, String> {
    tokio::task::spawn_blocking(move || crate::registry::external::detect_runtimes(&app))
        .await
        .map_err(|e| format!("detect task panicked: {e}"))?
}

/// Approve every detected interpreter after the user confirmed the list.
#[tauri::command]
#[specta::specta]
pub async fn registry_approve_detected(app: AppHandle) -> Result<RegistrySnapshot, String> {
    tokio::task::spawn_blocking(move || {
        crate::registry::external::approve_detected(&app)?;
        let path = store::file_path(&app)?;
        Ok(snapshot(&store::load(&path)))
    })
    .await
    .map_err(|e| format!("approve task panicked: {e}"))?
}

/// Speak text with a library text-to-speech model and play it.
#[tauri::command]
#[specta::specta]
pub async fn registry_speak(
    app: AppHandle,
    model_id: String,
    text: String,
    language: Option<String>,
) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        crate::registry::tts::speak(&app, &model_id, &text, language.as_deref())
    })
    .await
    .map_err(|e| format!("speak task panicked: {e}"))?
}

/// Turn automatic, language-based model picking on or off.
#[tauri::command]
#[specta::specta]
pub async fn registry_set_auto_pick(app: AppHandle, enabled: bool) -> Result<(), String> {
    crate::registry::external::set_auto_pick(&app, enabled);
    Ok(())
}

/// Return to the built-in model selection.
#[tauri::command]
#[specta::specta]
pub async fn registry_clear_library_model(app: AppHandle) -> Result<(), String> {
    crate::registry::external::clear(&app);
    Ok(())
}
