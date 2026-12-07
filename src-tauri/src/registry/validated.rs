//! Remembers which library models have actually transcribed speech on this
//! computer (`validated.json` beside `registry.json`). A record holds a
//! fingerprint of the model files and the approved runtime executable, so any
//! change to either makes the model "testing required" again.

use super::{Registry, RegistryModel};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::UNIX_EPOCH;

type Records = BTreeMap<String, String>;

fn file(registry: &Path) -> std::path::PathBuf {
    registry.with_file_name("validated.json")
}

fn read(registry: &Path) -> Records {
    std::fs::read_to_string(file(registry))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Total size and newest change time of the files at `path`, two folders deep.
fn stamp(path: &Path, depth: u8, size: &mut u64, newest: &mut u64) {
    let Ok(meta) = std::fs::metadata(path) else {
        return;
    };
    if meta.is_file() {
        *size += meta.len();
        let changed = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs());
        *newest = (*newest).max(changed);
    } else if depth > 0 {
        for entry in std::fs::read_dir(path).into_iter().flatten().flatten() {
            // Download caches and bytecode change without the model changing.
            let name = entry.file_name();
            if name != ".cache" && name != "__pycache__" {
                stamp(&entry.path(), depth - 1, size, newest);
            }
        }
    }
}

fn fingerprint(model_path: &str, runtime_sha: &str) -> String {
    let (mut size, mut newest) = (0, 0);
    stamp(Path::new(model_path), 2, &mut size, &mut newest);
    format!("{size}:{newest}:{runtime_sha}")
}

/// Record a successful transcription.
pub fn record(registry: &Path, model_path: &str, runtime_sha: &str) -> Result<(), String> {
    let mut records = read(registry);
    let value = fingerprint(model_path, runtime_sha);
    if records.get(model_path) == Some(&value) {
        return Ok(());
    }
    records.insert(model_path.to_string(), value);
    let text = serde_json::to_string_pretty(&records).map_err(|e| e.to_string())?;
    std::fs::write(file(registry), text).map_err(|e| e.to_string())
}

/// Set each model's `verified` flag from the records.
pub fn apply(registry: &Path, r: &mut Registry) {
    let records = read(registry);
    let shas: Vec<&str> = r
        .runtimes
        .iter()
        .filter_map(|rt| rt.approved_sha256.as_deref())
        .collect();
    let verified = |m: &RegistryModel| {
        records
            .get(&m.path)
            .is_some_and(|v| shas.iter().any(|sha| *v == fingerprint(&m.path, sha)))
    };
    for m in &mut r.models {
        m.verified = verified(m);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprint_changes_with_files_and_runtime() {
        let t = tempfile::tempdir().unwrap();
        let weights = t.path().join("model.bin");
        std::fs::write(&weights, b"one").unwrap();
        let dir = t.path().to_string_lossy().to_string();
        let first = fingerprint(&dir, "a");
        assert_ne!(first, fingerprint(&dir, "b"));
        std::fs::write(&weights, b"longer").unwrap();
        assert_ne!(first, fingerprint(&dir, "a"));
    }
}
