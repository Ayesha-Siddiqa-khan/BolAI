//! Read-only discovery. Lists directories and reads small metadata files.
//! Never executes, imports or copies anything from the library.

use super::*;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

const MAX_DEPTH: usize = 3;

pub fn model_id(path: &Path) -> String {
    let mut h = Sha256::new();
    h.update(path.to_string_lossy().to_lowercase().as_bytes());
    let d = h.finalize();
    d.iter().take(8).map(|b| format!("{b:02x}")).collect()
}

struct Listing {
    files: Vec<(String, u64)>, // relative lowercase name, size
}

fn list(dir: &Path, depth: usize, rel: &str, out: &mut Listing) {
    if depth > MAX_DEPTH {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_symlink() {
            continue; // do not follow links out of the library
        }
        let name = e.file_name().to_string_lossy().to_lowercase();
        if ft.is_dir() {
            if matches!(
                name.as_str(),
                ".git" | "__pycache__" | ".cache" | "node_modules"
            ) {
                continue;
            }
            list(&e.path(), depth + 1, &format!("{rel}{name}/"), out);
        } else if let Ok(md) = e.metadata() {
            out.files.push((format!("{rel}{name}"), md.len()));
        }
    }
}

/// Scan `root`: each immediate sub-folder (and loose `.gguf` file) becomes a candidate.
pub fn scan_root(root: &Path) -> Vec<RegistryModel> {
    let Ok(canon) = fs::canonicalize(root) else {
        return vec![];
    };
    let Ok(rd) = fs::read_dir(&canon) else {
        return vec![];
    };
    let mut out = vec![];
    for e in rd.flatten() {
        let p: PathBuf = e.path();
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_symlink() {
            continue;
        }
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        if ft.is_dir() {
            if let Some(m) = classify_dir(&p, &name) {
                out.push(m);
            }
        } else if name.to_lowercase().ends_with(".gguf") {
            let size = e.metadata().map(|m| m.len()).unwrap_or(0);
            out.push(gguf_model(&p, &name, size, vec![]));
        }
    }
    out
}

fn gguf_model(p: &Path, name: &str, size: u64, notes: Vec<String>) -> RegistryModel {
    // GGUF architecture could be read with managers::gguf_meta::parse_header;
    // left as a follow-up so this module stays dependency-free. Until then the
    // architecture is unknown and the status is ArchitectureUnverified.
    RegistryModel {
        id: model_id(p),
        name: name.to_string(),
        path: p.to_string_lossy().to_string(),
        task: Task::Unknown,
        format: Format::Gguf,
        size_bytes: size as f64,
        licence: None,
        architecture: None,
        notes,
        missing_files: vec![],
        verified: false,
    }
}

fn classify_dir(dir: &Path, name: &str) -> Option<RegistryModel> {
    let mut l = Listing { files: vec![] };
    list(dir, 0, "", &mut l);
    if l.files.is_empty() {
        return None;
    }
    let size: u64 = l.files.iter().map(|f| f.1).sum();
    let has = |suffix: &str| l.files.iter().any(|f| f.0.ends_with(suffix));
    let has_name = |n: &str| {
        l.files
            .iter()
            .any(|f| f.0 == n || f.0.ends_with(&format!("/{n}")))
    };

    let format = if has(".gguf") {
        Format::Gguf
    } else if has(".onnx") {
        Format::Onnx
    } else if has_name("model.bin") && has_name("config.json") && has_name("vocabulary.json")
        || has_name("model.bin") && has_name("shared_vocabulary.json")
    {
        Format::CTranslate2
    } else if has(".safetensors") {
        Format::Safetensors
    } else if has(".bin") || has(".pt") || has(".pth") {
        Format::PyTorch
    } else {
        return None; // not a model folder
    };

    let mut notes = vec![];
    let mut missing = vec![];
    // Architecture from config.json only (declared data, parsed as JSON).
    let architecture = fs::read_to_string(dir.join("config.json"))
        .ok()
        .and_then(|s| {
            let v: serde_json::Value = serde_json::from_str(&s).ok()?;
            v.get("model_type")
                .and_then(|x| x.as_str())
                .or_else(|| v.get("architectures")?.get(0)?.as_str())
                .map(String::from)
        });
    if has_name("modeling.py") || has_name("custom_code.py") {
        notes.push("Contains custom code; BOL AI will never run it.".into());
    }
    if format == Format::Onnx
        && !has_name("tokenizer.json")
        && !has_name("vocab.txt")
        && !has_name("tokens.txt")
    {
        missing.push("tokenizer/vocabulary file".into());
    }

    Some(RegistryModel {
        id: model_id(dir),
        name: name.to_string(),
        path: dir.to_string_lossy().to_string(),
        task: Task::Unknown, // user assigns, or a later metadata pass infers
        format,
        size_bytes: size as f64,
        licence: None,
        architecture,
        notes,
        missing_files: missing,
        verified: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gguf_folder_is_detected_and_not_copied() {
        let t = tempfile::tempdir().unwrap();
        let m = t.path().join("some-model");
        fs::create_dir(&m).unwrap();
        fs::write(m.join("w.gguf"), b"GGUF").unwrap();
        let found = scan_root(t.path());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].format, Format::Gguf);
        assert!(m.join("w.gguf").exists());
    }

    #[test]
    fn empty_and_non_model_folders_are_skipped() {
        let t = tempfile::tempdir().unwrap();
        fs::create_dir(t.path().join("empty")).unwrap();
        let d = t.path().join("docs");
        fs::create_dir(&d).unwrap();
        fs::write(d.join("readme.md"), b"x").unwrap();
        assert!(scan_root(t.path()).is_empty());
    }

    #[test]
    fn id_is_stable() {
        assert_eq!(model_id(Path::new("/a/b")), model_id(Path::new("/A/B")));
    }
}
