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

/// Size of a file reached through a link, only if the link stays inside
/// `within` (a Hugging Face cache keeps its files as links to its own blobs).
fn linked_file_size(path: &Path, within: &Path) -> Option<u64> {
    let target = fs::canonicalize(path).ok()?;
    if !target.starts_with(within) {
        return None;
    }
    let md = fs::metadata(&target).ok()?;
    md.is_file().then(|| md.len())
}

fn list(dir: &Path, depth: usize, rel: &str, out: &mut Listing, within: Option<&Path>) {
    if depth > MAX_DEPTH {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_symlink() {
            // Never follow links out of the library; inside a Hugging Face
            // cache, links to its own blobs are how files are stored.
            if let Some(w) = within {
                if let Some(size) = linked_file_size(&e.path(), w) {
                    let name = e.file_name().to_string_lossy().to_lowercase();
                    out.files.push((format!("{rel}{name}"), size));
                }
            }
            continue;
        }
        let name = e.file_name().to_string_lossy().to_lowercase();
        if ft.is_dir() {
            if matches!(
                name.as_str(),
                ".git" | "__pycache__" | ".cache" | "node_modules"
            ) {
                continue;
            }
            list(&e.path(), depth + 1, &format!("{rel}{name}/"), out, within);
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
        let nemo_conformer = declared
            .as_deref()
            .is_some_and(|d| d.starts_with("nemo-conformer"));
        let (task, arch, missing) = if nemo_conformer && has_base("vocab.txt") {
            // onnx-asr layout: model.onnx + vocab.txt, declared by config.json.
            (Task::SpeechRecognition, "nemo-conformer", vec![])
        } else if has_prefix_ext("encoder", ".onnx")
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

    // Kaldi / Vosk: acoustic model, decoding graph and feature config together.
    if files.iter().any(|f| f.ends_with("am/final.mdl"))
        && files.iter().any(|f| f.ends_with("conf/mfcc.conf"))
    {
        let missing = if files.iter().any(|f| f.contains("graph/")) {
            vec![]
        } else {
            vec!["graph folder".to_string()]
        };
        notes.push("Architecture inferred from file layout, not declared.".into());
        return Some(Inferred {
            format: Format::Kaldi,
            task: Task::SpeechRecognition,
            architecture: Some("kaldi-vosk".to_string()),
            missing,
            notes,
        });
    }

    if has_ext(".fsq") {
        notes.push("Runs through the fermion-research package (CPU, offline).".into());
        return Some(Inferred {
            format: Format::Fermion,
            task: Task::Unknown, // taken from the model card's pipeline_tag
            architecture: declared,
            missing: vec![],
            notes,
        });
    }

    if has_ext(".bark") {
        // The checkpoint header declares the model class (read as data).
        let arch = declared.clone();
        let task = match arch.as_deref() {
            Some(a) if a.to_lowercase().contains("parakeet") => Task::SpeechRecognition,
            _ => Task::Unknown,
        };
        notes.push(
            "Runs through its own bark_loader.py, only if it matches the reviewed version.".into(),
        );
        return Some(Inferred {
            format: Format::Bark,
            task,
            architecture: arch,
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

/// Task declared by the model card's `pipeline_tag:` (a fallback when the file
/// layout does not decide it). Only well-known tags are mapped.
pub fn task_from_front_matter(readme: &str) -> Option<Task> {
    let rest = readme.strip_prefix("---")?;
    let end = rest.find("\n---")?;
    let tag = rest[..end].lines().find_map(|l| {
        l.trim()
            .strip_prefix("pipeline_tag:")
            .map(|v| v.trim().trim_matches('"').to_lowercase())
    })?;
    match tag.as_str() {
        "automatic-speech-recognition" => Some(Task::SpeechRecognition),
        "text-to-speech" => Some(Task::TextToSpeech),
        "translation" => Some(Task::Translation),
        "text-generation" => Some(Task::TextGeneration),
        "image-to-text" => Some(Task::Ocr),
        _ => None,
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
        if name == ".hf-cache" && ft.is_dir() {
            out.extend(scan_hf_cache(&p));
            continue;
        }
        if name.starts_with('.') {
            continue;
        }
        if ft.is_dir() {
            if let Some(m) = classify_dir(&p, &name, None) {
                out.push(m);
            } else if p.join("models").is_dir() {
                // A wrapper folder (e.g. `transcribe/models/<model>`): look one level in.
                if let Ok(inner) = fs::read_dir(p.join("models")) {
                    for ie in inner.flatten() {
                        let iname = ie.file_name().to_string_lossy().to_string();
                        let is_dir = ie.file_type().map(|t| t.is_dir()).unwrap_or(false);
                        if is_dir && !iname.starts_with('.') {
                            out.extend(classify_dir(&ie.path(), &iname, None));
                        }
                    }
                }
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
        languages: vec![],
    }
}

/// `language:` entries of a model card's YAML front matter (inline or list),
/// lower-cased. Empty when the card does not declare any.
pub fn languages_from_front_matter(readme: &str) -> Vec<String> {
    let Some(rest) = readme.strip_prefix("---") else {
        return vec![];
    };
    let Some(end) = rest.find("\n---") else {
        return vec![];
    };
    let clean = |s: &str| s.trim().trim_matches('"').trim_matches('\'').to_lowercase();
    let mut out = vec![];
    let mut in_list = false;
    for l in rest[..end].lines() {
        let t = l.trim();
        if in_list {
            if let Some(v) = t.strip_prefix("- ") {
                out.push(clean(v));
                continue;
            }
            in_list = false;
        }
        if let Some(v) = t.strip_prefix("language:") {
            let v = v.trim();
            if v.is_empty() {
                in_list = true;
            } else {
                for p in v.trim_matches(|c| c == '[' || c == ']').split(',') {
                    let p = clean(p);
                    if !p.is_empty() {
                        out.push(p);
                    }
                }
            }
        }
    }
    out.retain(|s| !s.is_empty());
    out
}

/// The model config stored in a `.bark` header: 8-byte little-endian length,
/// then JSON whose `config` field is a JSON string. Only the header is read.
fn bark_config(path: &Path) -> Option<serde_json::Value> {
    use std::io::Read;
    let mut f = fs::File::open(path).ok()?;
    let mut len = [0u8; 8];
    f.read_exact(&mut len).ok()?;
    let n = u64::from_le_bytes(len);
    if n == 0 || n > 8 * 1024 * 1024 {
        return None;
    }
    let mut buf = vec![0u8; n as usize];
    f.read_exact(&mut buf).ok()?;
    let head: serde_json::Value = serde_json::from_slice(&buf).ok()?;
    serde_json::from_str(head.get("config")?.as_str()?).ok()
}

/// "models--org--name" -> "org/name".
pub fn hf_display_name(folder: &str) -> String {
    folder
        .strip_prefix("models--")
        .map(|s| s.replacen("--", "/", 1))
        .unwrap_or_else(|| folder.to_string())
}

/// Models inside a Hugging Face cache: `hub/models--*/snapshots/<revision>`.
/// Read-only; links are followed only when they stay inside the cache.
fn scan_hf_cache(cache: &Path) -> Vec<RegistryModel> {
    let Ok(within) = fs::canonicalize(cache) else {
        return vec![];
    };
    let mut out = vec![];
    let Ok(rd) = fs::read_dir(within.join("hub")) else {
        return out;
    };
    for e in rd.flatten() {
        let folder = e.file_name().to_string_lossy().to_string();
        if !folder.starts_with("models--") {
            continue;
        }
        let snaps = e.path().join("snapshots");
        // Newest revision folder.
        let newest = fs::read_dir(&snaps)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|s| s.file_type().map(|t| t.is_dir()).unwrap_or(false))
            .max_by_key(|s| s.metadata().and_then(|m| m.modified()).ok());
        if let Some(s) = newest {
            if let Some(m) = classify_dir(&s.path(), &hf_display_name(&folder), Some(&within)) {
                out.push(m);
            }
        }
    }
    out
}

fn classify_dir(dir: &Path, name: &str, within: Option<&Path>) -> Option<RegistryModel> {
    let mut l = Listing { files: vec![] };
    list(dir, 0, "", &mut l, within);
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

    let mut config = fs::read_to_string(dir.join("config.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok());
    if config.is_none() {
        // Some packages keep their configuration in a `config/` sub-folder.
        config = fs::read_to_string(dir.join("config").join("config.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok());
    }
    if config.is_none() {
        if let Some(b) = names.iter().find(|n| n.ends_with(".bark")) {
            config = bark_config(&dir.join(b));
        }
    }
    let inf = infer_from_layout(&names, config.as_ref())?;
    let readme = fs::read_to_string(dir.join("README.md")).ok();
    let mut licence = readme.as_deref().and_then(licence_from_front_matter);
    let mut inf = inf;
    // A non-commercial licence matters for a product; flag it from the licence text.
    if let Ok(text) = fs::read_to_string(dir.join("LICENSE")) {
        if text
            .trim_start()
            .starts_with("Attribution-NonCommercial 4.0")
        {
            licence.get_or_insert_with(|| "CC-BY-NC-4.0".to_string());
            inf.notes.push(
                "Licence is non-commercial (CC BY-NC 4.0); check before any commercial use.".into(),
            );
        }
    }
    // An interrupted download leaves weight files at zero bytes.
    for (f, size) in &l.files {
        let is_weights = [
            ".onnx",
            ".onnx_data",
            ".safetensors",
            ".cact",
            ".bin",
            ".pt",
        ]
        .iter()
        .any(|e| f.ends_with(e));
        if is_weights && *size == 0 {
            inf.missing.push(format!("{} (empty file)", base(f)));
        }
    }
    // A Kaldi model folder is the one that holds `am/final.mdl`, which may be
    // a sub-folder of what the user added (e.g. the unzipped archive).
    let mut model_path = dir.to_path_buf();
    if inf.format == Format::Kaldi {
        if let Some(f) = names.iter().find(|n| n.ends_with("am/final.mdl")) {
            let prefix = f.trim_end_matches("am/final.mdl").trim_end_matches('/');
            if !prefix.is_empty() {
                model_path = dir.join(prefix);
            }
        }
    }
    if inf.task == Task::Unknown {
        if let Some(t) = readme.as_deref().and_then(task_from_front_matter) {
            inf.task = t;
            inf.notes
                .push("Task taken from the model card's pipeline_tag.".into());
        }
    }

    Some(RegistryModel {
        id: model_id(dir),
        name: name.to_string(),
        path: model_path.to_string_lossy().to_string(),
        task: inf.task,
        format: inf.format,
        size_bytes: size as f64,
        licence,
        architecture: inf.architecture,
        notes: inf.notes,
        missing_files: inf.missing,
        verified: false,
        languages: readme
            .as_deref()
            .map(languages_from_front_matter)
            .unwrap_or_default(),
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
        assert_eq!(
            hf_display_name("models--udgamlabs--Shruti-ONNX"),
            "udgamlabs/Shruti-ONNX"
        );
        assert_eq!(hf_display_name("plain"), "plain");
        assert_eq!(
            languages_from_front_matter("---\nlanguage:\n- ur\n- EN\nlicense: mit\n---\n"),
            vec!["ur", "en"]
        );
        assert_eq!(
            languages_from_front_matter("---\nlanguage: [en, de]\n---\n"),
            vec!["en", "de"]
        );
        assert!(languages_from_front_matter("# none").is_empty());
        assert_eq!(
            task_from_front_matter("---\npipeline_tag: automatic-speech-recognition\n---\n"),
            Some(Task::SpeechRecognition)
        );
        assert_eq!(
            task_from_front_matter("---\npipeline_tag: text-to-speech\n---\n"),
            Some(Task::TextToSpeech)
        );
        assert_eq!(task_from_front_matter("---\nlicense: mit\n---\n"), None);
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
