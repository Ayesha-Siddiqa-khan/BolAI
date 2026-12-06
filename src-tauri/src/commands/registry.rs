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
                let (status, runtime_ids) = compat::model_status(m, &r.runtimes);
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
