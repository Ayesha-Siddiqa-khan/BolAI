//! Read-only discovery. Lists directories and reads small metadata files.
//! Never executes, imports or copies anything from the library.
//!
//! Task and architecture are inferred from *metadata and file layout only*
//! (GGUF header, `config.json`, the set of files present), never from the
//! folder name. When the evidence is not conclusive the task stays `Unknown`.

use super::*;
use crate::managers::model_capabilities::{CapabilityProber, GgufHeaderProber, KNOWN_ARCHES};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

const MAX_DEPTH: usize = 3;

/// `general.architecture` families that are text-generation models. This is a
/// list of architecture identifiers read from the GGUF header, not model names.
const TEXT_ARCH_PREFIXES: &[&str] = &[
    "llama",
    "qwen",
    "lfm",
    "spark",
    "gemma",
    "mistral",
    "mixtral",
    "phi",
    "falcon",
    "gpt",
    "smollm",
    "olmo",
    "deepseek",
    "granite_text",
    "starcoder",
    "command",
    "stablelm",
    "baichuan",
    "internlm",
    "nemotron",
];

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

/// What the layout and metadata say about a model. Pure data in, pure data out.
#[derive(Debug, Clone, PartialEq)]
pub struct Inferred {
    pub format: Format,
    pub task: Task,
    pub architecture: Option<String>,
    pub missing: Vec<String>,
    pub notes: Vec<String>,
}

fn base(f: &str) -> &str {
    f.rsplit('/').next().unwrap_or(f)
}

/// Task for a GGUF `general.architecture` value.
pub fn task_for_gguf_arch(arch: &str) -> Task {
    if KNOWN_ARCHES.contains(&arch) {
        Task::SpeechRecognition
    } else if TEXT_ARCH_PREFIXES.iter().any(|p| arch.starts_with(p)) {
        Task::TextGeneration
    } else {
        Task::Unknown
    }
}

/// Infer format, task and architecture for a non-GGUF folder from its files
/// (lower-case relative paths) and an optional parsed `config.json`.
pub fn infer_from_layout(files: &[String], config: Option<&serde_json::Value>) -> Option<Inferred> {
    let has_base = |n: &str| files.iter().any(|f| base(f) == n);
    let has_ext = |e: &str| files.iter().any(|f| f.ends_with(e));
    let has_prefix_ext = |p: &str, e: &str| {
        files
            .iter()
            .any(|f| base(f).starts_with(p) && base(f).ends_with(e))
    };
    let declared = config.and_then(|v| {
        v.get("model_type")
            .and_then(|x| x.as_str())
            .or_else(|| v.get("architectures")?.get(0)?.as_str())
            .map(String::from)
    });
    let mut notes = vec![];
    if files.iter().any(|f| {
        let b = base(f);
        b.ends_with(".py") && (b.starts_with("modeling") || b.starts_with("configuration"))
    }) {
        notes.push("Contains custom Python code; BOL AI never runs it.".into());
    }

    if has_ext(".onnx") {
        let (task, arch, missing) = if has_prefix_ext("encoder", ".onnx")
            && has_prefix_ext("decoder", ".onnx")
            && has_prefix_ext("joiner", ".onnx")
        {
            let missing = if has_base("tokens.txt") || has_base("vocab.txt") {
                vec![]
            } else {
                vec!["tokens.txt".to_string()]
            };
            (Task::SpeechRecognition, "onnx-transducer", missing)
        } else if has_prefix_ext("det", ".onnx") && has_prefix_ext("rec", ".onnx") {
            let missing = if files.iter().any(|f| base(f).contains("charset")) {
                vec![]
            } else {
                vec!["charset file".to_string()]
            };
            (Task::Ocr, "onnx-det-rec", missing)
        } else if has_prefix_ext("encoder", ".onnx") && has_prefix_ext("decoder", ".onnx") {
            (Task::Unknown, "onnx-encoder-decoder", vec![])
        } else {
            (Task::Unknown, "onnx", vec![])
        };
        notes.push("Architecture inferred from file layout, not declared.".into());
        return Some(Inferred {
            format: Format::Onnx,
            task,
            architecture: declared.or(Some(arch.to_string())),
            missing,
            notes,
        });
    }

    if has_base("model.bin") && has_base("config.json") {
        let (task, arch) =
            if has_base("source_vocabulary.json") && has_base("target_vocabulary.json") {
                (Task::Translation, "ctranslate2-seq2seq")
            } else if has_base("vocabulary.json") || has_base("preprocessor_config.json") {
                (Task::SpeechRecognition, "ctranslate2-whisper")
            } else {
                (Task::Unknown, "ctranslate2")
            };
        notes.push("Architecture inferred from file layout, not declared.".into());
        return Some(Inferred {
            format: Format::CTranslate2,
            task,
            architecture: Some(arch.to_string()),
            missing: vec![],
            notes,
        });
    }

    if has_ext(".safetensors") {
        return Some(Inferred {
            format: Format::Safetensors,
            task: Task::Unknown,
            architecture: declared,
            missing: vec![],
            notes,
        });
    }
    if has_ext(".cact") {
        return Some(Inferred {
            format: Format::Cactus,
            task: Task::Unknown,
            architecture: declared,
            missing: vec![],
            notes,
        });
    }
    if has_ext(".pt") || has_ext(".pth") || has_ext(".bin") {
        return Some(Inferred {
            format: Format::PyTorch,
            task: Task::Unknown,
            architecture: declared,
            missing: vec![],
            notes,
        });
    }
    None // not a model folder
}

/// True when the listing contains a Python virtual environment.
pub fn is_python_environment(files: &[String]) -> bool {
    files.iter().any(|f| {
        base(f) == "pyvenv.cfg" || f.ends_with("scripts/python.exe") || f.ends_with("bin/python")
    })
}

/// `license:` from a README's YAML front matter, if the model card declares one.
pub fn licence_from_front_matter(readme: &str) -> Option<String> {
    let rest = readme.strip_prefix("---")?;
    let end = rest.find("\n---")?;
    rest[..end].lines().find_map(|l| {
        let l = l.trim();
        l.strip_prefix("license:")
            .map(|v| v.trim().trim_matches('"').to_string())
            .filter(|v| !v.is_empty())
    })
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
            out.push(gguf_model(&p, &name, size));
        }
    }
    out
}

fn gguf_model(p: &Path, name: &str, size: u64) -> RegistryModel {
    let probe = GgufHeaderProber.probe_file(p);
    let mut notes = vec![];
    let (task, architecture) = match probe.architecture {
        Some(arch) => {
            let t = task_for_gguf_arch(&arch);
            if t == Task::Unknown {
                notes.push(format!("GGUF architecture '{arch}' is not recognised."));
            }
            (t, Some(arch))
        }
        None => {
            notes.push("GGUF header could not be read.".into());
            (Task::Unknown, None)
        }
    };
    RegistryModel {
        id: model_id(p),
        // The file name is what the owner recognises; header names are often generic.
        name: name.trim_end_matches(".gguf").to_string(),
        path: p.to_string_lossy().to_string(),
        task,
        format: Format::Gguf,
        size_bytes: size as f64,
        licence: None,
        architecture,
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
    let names: Vec<String> = l.files.iter().map(|f| f.0.clone()).collect();

    // A Python virtual environment is a runtime, not a model.
    if is_python_environment(&names) {
        return None;
    }

    // A folder holding GGUF file(s): classify from the first file's header.
    if let Some(g) = names.iter().find(|n| n.ends_with(".gguf")) {
        let gp = dir.join(g);
        let mut m = gguf_model(&gp, name, size);
        m.id = model_id(dir);
        m.path = dir.to_string_lossy().to_string();
        m.name = name.to_string();
        return Some(m);
    }

    let config = fs::read_to_string(dir.join("config.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok());
    let inf = infer_from_layout(&names, config.as_ref())?;
    let licence = fs::read_to_string(dir.join("README.md"))
        .ok()
        .and_then(|r| licence_from_front_matter(&r));

    Some(RegistryModel {
        id: model_id(dir),
        name: name.to_string(),
        path: dir.to_string_lossy().to_string(),
        task: inf.task,
        format: inf.format,
        size_bytes: size as f64,
        licence,
        architecture: inf.architecture,
        notes: inf.notes,
        missing_files: inf.missing,
        verified: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(xs: &[&str]) -> Vec<String> {
        xs.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn transducer_onnx_is_speech_recognition() {
        let i = infer_from_layout(
            &v(&[
                "encoder.int8.onnx",
                "decoder.int8.onnx",
                "joiner.int8.onnx",
                "tokens.txt",
            ]),
            None,
        )
        .unwrap();
        assert_eq!(i.format, Format::Onnx);
        assert_eq!(i.task, Task::SpeechRecognition);
        assert!(i.missing.is_empty());
    }

    #[test]
    fn transducer_without_tokens_is_incomplete() {
        let i =
            infer_from_layout(&v(&["encoder.onnx", "decoder.onnx", "joiner.onnx"]), None).unwrap();
        assert_eq!(i.missing, vec!["tokens.txt".to_string()]);
    }

    #[test]
    fn det_rec_onnx_is_ocr() {
        let i = infer_from_layout(
            &v(&["det.onnx", "rec_latin.onnx", "rec_latin.charset.json"]),
            None,
        )
        .unwrap();
        assert_eq!(i.task, Task::Ocr);
        assert!(i.missing.is_empty());
    }

    #[test]
    fn ctranslate2_whisper_layout() {
        let i = infer_from_layout(
            &v(&[
                "model.bin",
                "config.json",
                "vocabulary.json",
                "tokenizer.json",
            ]),
            None,
        )
        .unwrap();
        assert_eq!(i.format, Format::CTranslate2);
        assert_eq!(i.task, Task::SpeechRecognition);
    }

    #[test]
    fn ctranslate2_translation_layout() {
        let i = infer_from_layout(
            &v(&[
                "model.bin",
                "config.json",
                "source_vocabulary.json",
                "target_vocabulary.json",
            ]),
            None,
        )
        .unwrap();
        assert_eq!(i.task, Task::Translation);
    }

    #[test]
    fn name_alone_never_decides_task() {
        // Only a safetensors file: no evidence of task, whatever the folder is called.
        let i = infer_from_layout(&v(&["model.safetensors", "config.json"]), None).unwrap();
        assert_eq!(i.task, Task::Unknown);
    }

    #[test]
    fn custom_code_is_noted_not_run() {
        let i = infer_from_layout(
            &v(&["model.safetensors", "modeling_x.py", "configuration_x.py"]),
            None,
        )
        .unwrap();
        assert!(i.notes.iter().any(|n| n.contains("never runs")));
    }

    #[test]
    fn cactus_and_non_model_layouts() {
        assert_eq!(
            infer_from_layout(&v(&["shruti.cact", "config.json"]), None)
                .unwrap()
                .format,
            Format::Cactus
        );
        assert!(infer_from_layout(&v(&["readme.md"]), None).is_none());
    }

    #[test]
    fn gguf_arch_to_task() {
        assert_eq!(task_for_gguf_arch("whisper"), Task::SpeechRecognition);
        assert_eq!(task_for_gguf_arch("lfm3"), Task::TextGeneration);
        assert_eq!(task_for_gguf_arch("spark2_5"), Task::TextGeneration);
        assert_eq!(task_for_gguf_arch("qwen35"), Task::TextGeneration);
        assert_eq!(task_for_gguf_arch("zzz"), Task::Unknown);
    }

    #[test]
    fn licence_front_matter() {
        assert_eq!(
            licence_from_front_matter("---\nlicense: mit\ntags: [a]\n---\n# x").as_deref(),
            Some("mit")
        );
        assert_eq!(licence_from_front_matter("# no front matter"), None);
    }

    #[test]
    fn python_environment_is_not_a_model() {
        assert!(is_python_environment(&v(&[
            "venv/pyvenv.cfg",
            "venv/lib/x.py"
        ])));
        assert!(is_python_environment(&v(&["venv/scripts/python.exe"])));
        assert!(!is_python_environment(&v(&["model.bin", "config.json"])));
    }

    #[test]
    fn id_is_stable() {
        assert_eq!(model_id(Path::new("/a/b")), model_id(Path::new("/A/B")));
    }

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
}
