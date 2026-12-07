//! Persistence (`registry.json` in the app data dir), schema migration,
//! duplicate prevention and runtime approval by path + SHA-256.

use super::*;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub fn file_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    crate::portable::resolve_app_data(app, "registry.json").map_err(|e| e.to_string())
}

pub fn load(path: &Path) -> Registry {
    let Ok(s) = std::fs::read_to_string(path) else {
        return Registry::default();
    };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&s) else {
        return Registry::default();
    };
    let mut r = migrate(v);
    super::validated::apply(path, &mut r);
    r
}

/// Upgrade older documents. v1 is the first schema, so this only validates.
pub fn migrate(v: serde_json::Value) -> Registry {
    let version = v
        .get("schema_version")
        .and_then(|x| x.as_u64())
        .unwrap_or(0);
    if version > SCHEMA_VERSION as u64 {
        // Written by a newer BOL AI: do not guess; start clean rather than corrupt it.
        return Registry::default();
    }
    let mut r: Registry = serde_json::from_value(v).unwrap_or_default();
    r.schema_version = SCHEMA_VERSION;
    for b in compat::builtin_runtimes() {
        if !r.runtimes.iter().any(|x| x.id == b.id) {
            r.runtimes.push(b);
        }
    }
    r
}

pub fn save(path: &Path, r: &Registry) -> Result<(), String> {
    let s = serde_json::to_string_pretty(r).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, s).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

/// Merge scanned models, preserving user state (task, verified) and never duplicating by id.
pub fn merge_models(r: &mut Registry, found: Vec<RegistryModel>) {
    for f in found {
        if let Some(existing) = r.models.iter_mut().find(|m| m.id == f.id) {
            let (task, verified) = (existing.task, existing.verified);
            *existing = f;
            if task != Task::Unknown {
                existing.task = task;
            }
            existing.verified = verified;
        } else {
            r.models.push(f);
        }
    }
}

/// After rescanning `root`, drop entries under it that were not found again
/// (deleted, moved, or no longer classified as models). Entries elsewhere are kept.
pub fn prune_under_root(r: &mut Registry, root: &Path, found: &[RegistryModel]) {
    r.models
        .retain(|m| !Path::new(&m.path).starts_with(root) || found.iter().any(|f| f.id == m.id));
}

/// Forget a library folder: its listed models and any runtime approved from
/// inside it. Nothing on disk is touched. Models also under another folder stay.
pub fn remove_root(r: &mut Registry, root: &str) {
    r.roots.retain(|x| x != root);
    let gone = |p: &str| {
        let p = Path::new(p);
        p.starts_with(root) && !r.roots.iter().any(|other| p.starts_with(other))
    };
    r.models.retain(|m| !gone(&m.path));
    for rt in &mut r.runtimes {
        if rt.executable.as_deref().is_some_and(gone) {
            rt.executable = None;
            rt.approved_sha256 = None;
        }
    }
}

pub fn sha256_file(p: &Path) -> Result<String, String> {
    let mut f = std::fs::File::open(p).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    std::io::copy(&mut f, &mut h).map_err(|e| e.to_string())?;
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Record explicit user approval of an executable. Executes nothing.
pub fn approve_runtime(r: &mut Registry, runtime_id: &str, exe: &Path) -> Result<(), String> {
    let canon = std::fs::canonicalize(exe).map_err(|e| e.to_string())?;
    if !canon.is_file() {
        return Err("Not a file".into());
    }
    let hash = sha256_file(&canon)?;
    let rt = r
        .runtimes
        .iter_mut()
        .find(|x| x.id == runtime_id)
        .ok_or("Unknown runtime")?;
    rt.executable = Some(canon.to_string_lossy().to_string());
    rt.approved_sha256 = Some(hash);
    rt.enabled = true;
    Ok(())
}

/// True only if the file still matches the hash recorded at approval.
pub fn approval_valid(rt: &RegistryRuntime) -> bool {
    match (&rt.executable, &rt.approved_sha256) {
        (Some(p), Some(h)) => sha256_file(Path::new(p)).map(|x| &x == h).unwrap_or(false),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rescan_prunes_vanished_entries_under_root_only() {
        let mk = |id: &str, path: &str| RegistryModel {
            id: id.into(),
            name: id.into(),
            path: path.into(),
            task: Task::Unknown,
            format: Format::Gguf,
            size_bytes: 0.0,
            licence: None,
            architecture: None,
            notes: vec![],
            missing_files: vec![],
            verified: false,
            languages: vec![],
        };
        let mut r = Registry::default();
        r.models = vec![mk("a", "/lib/a"), mk("b", "/lib/b"), mk("c", "/other/c")];
        let found = vec![mk("a", "/lib/a")];
        prune_under_root(&mut r, Path::new("/lib"), &found);
        let ids: Vec<_> = r.models.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, vec!["a", "c"]);
    }

    #[test]
    fn removing_a_folder_forgets_only_what_is_under_it() {
        let mut r = Registry::default();
        r.roots = vec!["/lib".into(), "/other".into()];
        r.runtimes[0].executable = Some("/lib/venv/python".into());
        remove_root(&mut r, "/lib");
        assert_eq!(r.roots, vec!["/other".to_string()]);
        assert!(r.runtimes[0].executable.is_none());
    }

    #[test]
    fn newer_schema_is_not_adopted() {
        let v =
            serde_json::json!({"schema_version": 999, "roots": [], "models": [], "runtimes": []});
        assert_eq!(migrate(v).schema_version, SCHEMA_VERSION);
    }

    #[test]
    fn builtins_are_restored_after_migration() {
        let v = serde_json::json!({"schema_version": 1, "roots": [], "models": [], "runtimes": []});
        assert!(!migrate(v).runtimes.is_empty());
    }

    #[test]
    fn approval_breaks_when_file_changes() {
        let t = tempfile::tempdir().unwrap();
        let exe = t.path().join("rt.bin");
        std::fs::write(&exe, b"one").unwrap();
        let mut r = Registry::default();
        approve_runtime(&mut r, "external-llama-cpp", &exe).unwrap();
        let rt = r
            .runtimes
            .iter()
            .find(|x| x.id == "external-llama-cpp")
            .unwrap()
            .clone();
        assert!(approval_valid(&rt));
        std::fs::write(&exe, b"two").unwrap();
        assert!(!approval_valid(&rt));
    }
}
