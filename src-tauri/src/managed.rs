//! Models BOL AI downloads and runs entirely from its own storage: a pinned
//! manifest per model, one shared CPU Python runtime installed by a pinned
//! `uv`, and the licence the user accepted.
//!
//! Nothing here reads another model folder, virtual environment, system Python
//! or Hugging Face cache. Layout under the storage folder:
//! `models/<id>`, `runtimes/{uv,python,asr}`, `model-cache`, `downloads`.

use crate::settings::get_settings;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

/// One file to fetch. `path` is relative to the model's folder.
pub struct RemoteFile {
    pub repo: &'static str,
    pub revision: &'static str,
    pub name: &'static str,
    pub path: &'static str,
    pub size: u64,
    pub sha256: &'static str,
}

/// One file the catalogue cannot download because no public repository
/// publishes it. The user imports it from a folder they saved, and it is
/// checked against the pinned size and SHA-256 before it is used.
pub struct LocalFile {
    /// Path relative to the model's folder, exactly as the worker expects it.
    pub path: &'static str,
    pub size: u64,
    pub sha256: &'static str,
}

/// A pinned native archive (a runtime binary, not a Python wheel) unpacked
/// under `<base>/runtimes/native/<dir>`. Its publisher's release asset is
/// fetched directly, so it cannot be substituted by a mirror.
pub struct NativeAsset {
    pub url: &'static str,
    pub size: u64,
    pub sha256: &'static str,
    /// Folder under `<base>/runtimes/native`.
    pub dir: &'static str,
    /// File that must exist after unpacking, relative to `dir`.
    pub marker: &'static str,
}

pub struct ManagedModel {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub backend: &'static str,
    pub revision: &'static str,
    pub licence: &'static str,
    pub runtime_licence: &'static str,
    pub permitted_use: &'static str,
    pub licence_url: &'static str,
    /// What the machine needs, shown before and after installing. Empty when
    /// the model has no special requirement.
    pub requirements: &'static str,
    pub files: &'static [RemoteFile],
    /// Files the catalogue cannot download, imported by the user instead.
    pub local_files: &'static [LocalFile],
    /// Where the user gets `local_files`. Empty when nothing has to be imported.
    pub source_url: &'static str,
    /// Files an earlier catalogue entry installed that this one no longer uses.
    /// They are deleted once the install finishes, so an update does not leave
    /// the old weights behind.
    pub obsolete_files: &'static [&'static str],
    /// Native binaries the model needs, installed next to the shared runtime.
    pub assets: &'static [NativeAsset],
    /// The main language, used to route dictation to this model.
    pub language: &'static str,
    /// Every language the publisher documents, for the Models page.
    pub languages: &'static [&'static str],
    pub runtime: Runtime,
}

const BARK_REPO: &str = "ConwayResearch/Underdog-Bark-3.0-Clean";
const BARK_REV: &str = "73775471a9410b75ceb2401e837861dac12bd76d";
const PARAKEET_REPO: &str = "nvidia/parakeet-tdt-0.6b-v3";
const PARAKEET_REV: &str = "541d1f99c6b0c3cd0b11a95167540bb8edefd82b";

macro_rules! pinned {
    ($repo:expr, $rev:expr, $name:literal, $size:literal, $sha:literal) => {
        RemoteFile {
            repo: $repo,
            revision: $rev,
            name: $name,
            path: $name,
            size: $size,
            sha256: $sha,
        }
    };
}

/// The Parakeet processor and tokenizer the Bark loader asks for by name,
/// placed as a Hugging Face cache inside the model's own folder.
macro_rules! parakeet {
    ($name:literal, $size:literal, $sha:literal) => {
        RemoteFile {
            repo: PARAKEET_REPO,
            revision: PARAKEET_REV,
            name: $name,
            path: concat!(
                "hf/hub/models--nvidia--parakeet-tdt-0.6b-v3/snapshots/541d1f99c6b0c3cd0b11a95167540bb8edefd82b/",
                $name
            ),
            size: $size,
            sha256: $sha,
        }
    };
}

mod medical;
pub mod translation;
mod urdu;

const ENGLISH_MODELS: &[ManagedModel] = &[
    ManagedModel {
        id: "underdog-bark-3.0-clean",
        name: "Underdog Bark 3.0 Clean",
        description: "English dictation with speech clean-up. Non-commercial use only (CC BY-NC 4.0).",
        backend: "bark",
        language: "en",
        languages: &["en"],
        runtime: Runtime::English,
        assets: &[],
        local_files: &[],
        source_url: "",
        obsolete_files: &[],
        revision: BARK_REV,
        licence: "CC BY-NC 4.0",
        runtime_licence: "See About: runtime components",
        permitted_use: "Personal and non-commercial use only, subject to the CC BY-NC 4.0 licence. Commercial use requires separate permission.",
        licence_url: "https://huggingface.co/ConwayResearch/Underdog-Bark-3.0-Clean/blob/73775471a9410b75ceb2401e837861dac12bd76d/LICENSE",
        requirements: "",
        files: &[
            pinned!(BARK_REPO, BARK_REV, "model.bark", 179458613,
                "b67ca90d94b79a36af4616f1cb3f241884925de7aa9f3e673a8d5c6c4cfd3436"),
            pinned!(BARK_REPO, BARK_REV, "bark_loader.py", 5819,
                "97ee639ccfc9359a2ea8d9e9d253a630149932e9da629ce0d1363b9b44ec21ba"),
            pinned!(BARK_REPO, BARK_REV, "LICENSE", 19347,
                "41003d4a74749c0220e33dd415042164b5a1093ed401f36277234f772d22d3d0"),
            pinned!(BARK_REPO, BARK_REV, "NOTICE", 759,
                "3c4f7900f3f85b8d76684b6ac632fe511482291fad9ebf9e6cb9b2aa52192165"),
            parakeet!("config.json", 1153,
                "e747b85e1bdfd300c8b8ac63bac8dd5221f8fe9bc275b48d06c735fcd6971b6e"),
            parakeet!("generation_config.json", 289,
                "b141de6ec6d7f982ece13f98f604e3fe1807ea9c0e839185d0ab7064604209d0"),
            parakeet!("processor_config.json", 392,
                "8346a93a3b987fa1dec57a78f045cd0817d21786589a5a096b41a57a446fd1d7"),
            parakeet!("tokenizer.json", 1159960,
                "bd321b096832a3f270bd3b2a88823957920f1a5c5ada71114a26ea729d0cbe91"),
            parakeet!("tokenizer_config.json", 290,
                "0b2fe0037599ee335f0b972fa682bf0ece74e4ccfec755cb7daa3405d3d3e874"),
        ],
    },
];

pub const UV_URL: &str =
    "https://github.com/astral-sh/uv/releases/download/0.13.8/uv-x86_64-pc-windows-msvc.zip";
pub const UV_SIZE: u64 = 15_529_884;
pub const UV_SHA256: &str = "529e78a9cec6cd7e3e014f7ecd8bda0c113969d4ed0f2efeedb85c30943325b8";
pub const UV_EXE_SHA256: &str = "03fa174894b9d0cbe08762d40d1c2c64d10e875bd56f1a1e334ee1e00d60cdbe";
pub const PYTHON_VERSION: &str = "3.11.15";
/// Hash-locked Windows x64 dependencies of the shared runtime.
pub const LOCK: &str = include_str!("../resources/managed/requirements-win64.lock");

#[derive(Clone, Copy)]
pub enum Runtime {
    English,
    /// The shared CPU ONNX environment, first shipped for the Urdu speech
    /// models. Its folder keeps that name so existing installs are reused and
    /// the translation models do not need a second environment.
    Onnx,
}

impl Runtime {
    fn name(self) -> &'static str {
        match self {
            Self::English => "asr",
            Self::Onnx => "asr-urdu-onnx",
        }
    }

    pub fn lock(self) -> &'static str {
        match self {
            Self::English => LOCK,
            Self::Onnx => {
                include_str!("../resources/managed/requirements-urdu-onnx-win64.lock")
            }
        }
    }

    pub fn marker(self, base: &Path) -> PathBuf {
        match self {
            Self::English => base.join("runtimes").join("runtime.ok"),
            _ => self.dir(base).join("runtime.ok"),
        }
    }

    pub fn dir(self, base: &Path) -> PathBuf {
        base.join("runtimes").join(self.name())
    }

    pub fn python(self, base: &Path) -> PathBuf {
        self.dir(base).join("Scripts").join("python.exe")
    }
}

/// Rough installed size of the shared runtime, for the progress bar and the
/// disk check. The real size is reported after installation.
pub const RUNTIME_ESTIMATE: u64 = 1_300_000_000;
/// Extra room for the download cache while installing, removed afterwards.
pub const INSTALL_HEADROOM: u64 = 1_200_000_000;

pub fn models() -> impl Iterator<Item = &'static ManagedModel> {
    ENGLISH_MODELS
        .iter()
        .chain(urdu::MODELS)
        .chain(medical::MODELS)
        .chain(translation::MODELS)
}

/// The models dictation and file transcription can run. Translation models are
/// installed the same way but never offered as a speech model.
pub fn asr_models() -> impl Iterator<Item = &'static ManagedModel> {
    models().filter(|model| !model.is_translation())
}

pub fn model(id: &str) -> Option<&'static ManagedModel> {
    models().find(|m| m.id == id)
}

impl ManagedModel {
    /// A text-to-text model used by Computer Audio output, not a speech model.
    pub fn is_translation(&self) -> bool {
        self.backend == "indictrans_onnx"
    }

    pub fn weight_bytes(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }

    pub fn asset_bytes(&self) -> u64 {
        self.assets.iter().map(|a| a.size).sum()
    }

    /// Everything the app fetches itself, before the shared runtime.
    pub fn download_bytes(&self) -> u64 {
        self.weight_bytes() + self.asset_bytes()
    }

    /// Bytes the user has to bring in themselves.
    pub fn import_bytes(&self) -> u64 {
        self.local_files.iter().map(|f| f.size).sum()
    }

    /// Everything this model puts on disk, before the shared runtime.
    pub fn footprint_bytes(&self) -> u64 {
        self.download_bytes() + self.import_bytes()
    }

    /// Imported files that are absent or the wrong size.
    pub fn missing_imports(&self, base: &Path) -> Vec<&'static LocalFile> {
        self.local_files
            .iter()
            .filter(|file| {
                !std::fs::metadata(model_dir(base, self.id).join(file.path))
                    .is_ok_and(|metadata| metadata.is_file() && metadata.len() == file.size)
            })
            .collect()
    }

    /// Urdu models and every model that needs an installed native binary are
    /// checked down to the byte; the Bark model keeps its older, looser check.
    pub fn checks_sizes(&self) -> bool {
        self.backend != "bark"
    }

    /// A full SHA-256 pass per start is only affordable for the small models.
    pub fn verify_files_on_start(&self) -> bool {
        self.language == "ur" && !self.is_translation()
    }

    pub fn verify_files(&self, base: &Path) -> Result<(), String> {
        let root = std::fs::canonicalize(base).map_err(|e| e.to_string())?;
        for file in self.files {
            let path = model_dir(base, self.id).join(file.path);
            let canonical =
                std::fs::canonicalize(&path).map_err(|e| format!("{}: {e}", file.path))?;
            if !canonical.starts_with(&root)
                || crate::registry::store::sha256_file(&canonical)? != file.sha256
            {
                return Err(format!("Model file failed verification: {}", file.path));
            }
        }
        // Imported files are hashed when they are imported; re-reading several
        // gigabytes on every start would only slow the first dictation down.
        if let Some(file) = self.missing_imports(base).first() {
            return Err(format!("Model file failed verification: {}", file.path));
        }
        Ok(())
    }
}

impl NativeAsset {
    /// Written only after the whole archive is unpacked, so an extraction cut
    /// short by a quit or a crash is not mistaken for a complete runtime.
    pub const STAMP: &str = ".bolai-complete";

    pub fn target(&self, base: &Path) -> PathBuf {
        base.join("runtimes").join("native").join(self.dir)
    }

    pub fn is_installed(&self, base: &Path) -> bool {
        let dir = self.target(base);
        dir.join(self.marker).is_file() && dir.join(Self::STAMP).is_file()
    }
}

impl RemoteFile {
    /// Pinned to a commit, from the publisher's own repository only.
    pub fn url(&self) -> String {
        format!(
            "https://huggingface.co/{}/resolve/{}/{}",
            self.repo, self.revision, self.name
        )
    }
}

/// Copy the files a model cannot download from a folder the user chose. Each
/// file is checked against its pinned size and SHA-256 before it is moved into
/// place, so a wrong or partial copy is refused instead of loaded.
pub fn import_local_files(spec: &ManagedModel, base: &Path, folder: &Path) -> Result<(), String> {
    let missing = spec.missing_imports(base);
    if missing.is_empty() {
        return Ok(());
    }
    if !folder.is_dir() {
        return Err(format!("{} is not a folder", folder.display()));
    }
    let target = model_dir(base, spec.id);
    for file in missing {
        let name = Path::new(file.path)
            .file_name()
            .ok_or_else(|| format!("bad file path: {}", file.path))?;
        // Accept the folder as downloaded (the file may sit one level down, as
        // in `model/`) as well as the file picked on its own.
        let source = [folder.join(file.path), folder.join(name)]
            .into_iter()
            .find(|candidate| candidate.is_file());
        let source = source.ok_or_else(|| {
            format!(
                "{} was not found in {}",
                name.to_string_lossy(),
                folder.display()
            )
        })?;
        let size = std::fs::metadata(&source).map_err(|e| e.to_string())?.len();
        if size != file.size {
            return Err(format!(
                "{} is {size} bytes, expected {}",
                name.to_string_lossy(),
                file.size
            ));
        }
        let destination = target.join(file.path);
        if let Some(parent) = destination.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let partial = destination.with_extension("partial");
        std::fs::copy(&source, &partial).map_err(|e| e.to_string())?;
        let hash = crate::registry::store::sha256_file(&partial)?;
        if hash != file.sha256 {
            let _ = std::fs::remove_file(&partial);
            return Err(format!(
                "{} does not match the published file (SHA-256)",
                name.to_string_lossy()
            ));
        }
        std::fs::rename(&partial, &destination).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// The storage folder: the chosen one, else `%LOCALAPPDATA%\<app id>`.
pub fn base_dir(app: &AppHandle) -> Result<PathBuf, String> {
    if let Some(dir) = get_settings(app).managed_storage_dir {
        return Ok(PathBuf::from(dir));
    }
    if crate::portable::is_portable() {
        return crate::portable::app_data_dir(app).map_err(|e| e.to_string());
    }
    app.path().app_local_data_dir().map_err(|e| e.to_string())
}

pub fn model_dir(base: &Path, id: &str) -> PathBuf {
    base.join("models").join(id)
}

/// The uv package cache the runtime install writes wheels into. It reuses the
/// user's own cache (`UV_CACHE_DIR`, else uv's default `%LOCALAPPDATA%\uv\cache`)
/// so wheels already downloaded are not fetched again. The bool is true only for
/// BOL AI's own fallback folder, the one it removes after installing.
pub fn uv_cache_dir(base: &Path) -> (PathBuf, bool) {
    if let Some(dir) = std::env::var_os("UV_CACHE_DIR").filter(|d| !d.is_empty()) {
        return (PathBuf::from(dir), false);
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA").filter(|d| !d.is_empty()) {
        return (PathBuf::from(local).join("uv").join("cache"), false);
    }
    (base.join("downloads").join("uv-cache"), true)
}

/// Written only after a successful validation run.
#[derive(Serialize, Deserialize, Clone)]
pub struct Installed {
    pub revision: String,
    /// SHA-256 of the runtime's `python.exe`, re-checked before every start.
    pub python_sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub development_python: Option<PathBuf>,
}

impl Installed {
    pub fn python(&self, spec: &ManagedModel, base: &Path) -> PathBuf {
        self.development_python
            .clone()
            .unwrap_or_else(|| spec.runtime.python(base))
    }
}

pub fn installed(base: &Path, id: &str) -> Option<Installed> {
    let spec = model(id)?;
    let text = std::fs::read_to_string(model_dir(base, id).join("installed.json")).ok()?;
    let record: Installed = serde_json::from_str(&text).ok()?;
    (record.revision == spec.revision
        && record.python(spec, base).is_file()
        && (!spec.checks_sizes()
            || spec.files.iter().all(|file| {
                std::fs::metadata(model_dir(base, id).join(file.path))
                    .is_ok_and(|metadata| metadata.is_file() && metadata.len() == file.size)
            }))
        && spec.missing_imports(base).is_empty()
        && spec.assets.iter().all(|asset| asset.is_installed(base)))
    .then_some(record)
}

pub fn is_installed(app: &AppHandle, id: &str) -> bool {
    base_dir(app).is_ok_and(|base| {
        installed(&base, id).is_some_and(|record| {
            record.development_python.as_ref().is_none_or(|python| {
                crate::registry::external::development_python(app).as_ref() == Some(python)
            })
        })
    })
}

#[derive(Serialize, Deserialize)]
struct Acceptance {
    revision: String,
    licence: String,
    accepted_at: String,
}

fn acceptance_file(app: &AppHandle) -> Result<PathBuf, String> {
    crate::portable::resolve_app_data(app, "model-licences.json").map_err(|e| e.to_string())
}

fn acceptances(path: &Path) -> std::collections::BTreeMap<String, Acceptance> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Whether the licence of exactly this revision was accepted here.
pub fn licence_accepted(app: &AppHandle, id: &str) -> bool {
    model(id).is_some_and(|spec| asset_licence_accepted(app, id, spec.revision))
}

pub(crate) fn asset_licence_accepted(app: &AppHandle, id: &str, revision: &str) -> bool {
    acceptance_file(app).is_ok_and(|path| {
        acceptances(&path)
            .get(id)
            .is_some_and(|a| a.revision == revision)
    })
}

pub fn accept_licence(app: &AppHandle, id: &str) -> Result<(), String> {
    let spec = model(id).ok_or("Unknown model")?;
    accept_asset_licence(app, id, spec.revision, spec.licence)
}

pub(crate) fn accept_asset_licence(
    app: &AppHandle,
    id: &str,
    revision: &str,
    licence: &str,
) -> Result<(), String> {
    let path = acceptance_file(app)?;
    let mut all = acceptances(&path);
    all.insert(
        id.to_string(),
        Acceptance {
            revision: revision.to_string(),
            licence: licence.to_string(),
            accepted_at: chrono::Utc::now().to_rfc3339(),
        },
    );
    let text = serde_json::to_string_pretty(&all).map_err(|e| e.to_string())?;
    std::fs::write(path, text).map_err(|e| e.to_string())
}

pub fn dir_size(path: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    entries
        .flatten()
        .map(|e| match e.metadata() {
            Ok(m) if m.is_dir() => dir_size(&e.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        })
        .sum()
}

/// Free bytes on the drive holding `path` (or its nearest existing parent).
pub fn free_space(path: &Path) -> Option<u64> {
    let existing = path.ancestors().find(|p| p.exists())?;
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows::core::PCWSTR;
        use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
        let wide: Vec<u16> = existing.as_os_str().encode_wide().chain([0]).collect();
        let mut free = 0u64;
        // SAFETY: `wide` is NUL-terminated and `free` outlives the call.
        unsafe { GetDiskFreeSpaceExW(PCWSTR(wide.as_ptr()), Some(&mut free), None, None) }.ok()?;
        Some(free)
    }
    #[cfg(not(windows))]
    {
        let _ = existing;
        None
    }
}

/// Recorded once dictation has produced real text with an installed model.
pub fn mark_verified(base: &Path, id: &str) -> Result<(), String> {
    std::fs::write(model_dir(base, id).join("verified"), "").map_err(|e| e.to_string())
}

/// What the Models page shows before and after installing.
#[derive(Serialize, Type, Clone)]
pub struct ManagedModelDetails {
    pub id: String,
    pub name: String,
    pub licence: String,
    pub runtime_licence: String,
    pub permitted_use: String,
    pub licence_url: String,
    pub requirements: String,
    pub licence_accepted: bool,
    pub installed: bool,
    /// Dictation has produced text with this installation.
    pub verified: bool,
    /// Model folder plus the shared runtime, measured.
    pub installed_bytes: f64,
    pub weight_bytes: f64,
    /// Bytes the user has to import themselves, and which ones are still absent.
    pub import_bytes: f64,
    pub missing_imports: Vec<String>,
    /// Where the imported files come from. Empty when nothing is imported.
    pub source_url: String,
    pub runtime_bytes: f64,
    /// True when `runtime_bytes` is measured rather than estimated.
    pub runtime_measured: bool,
    pub free_bytes: Option<f64>,
    pub model_path: String,
    pub runtime_path: String,
}

pub fn details(app: &AppHandle, id: &str) -> Result<ManagedModelDetails, String> {
    let spec = model(id).ok_or("Unknown model")?;
    let base = base_dir(app)?;
    let record = installed(&base, id);
    let python = record.as_ref().map_or_else(
        || spec.runtime.python(&base),
        |record| record.python(spec, &base),
    );
    let measured = python.is_file();
    let runtime_size = dir_size(&spec.runtime.dir(&base))
        + spec
            .assets
            .iter()
            .map(|asset| dir_size(&asset.target(&base)))
            .sum::<u64>();
    let model_size = dir_size(&model_dir(&base, id));
    Ok(ManagedModelDetails {
        id: id.to_string(),
        name: spec.name.to_string(),
        licence: spec.licence.to_string(),
        runtime_licence: spec.runtime_licence.to_string(),
        permitted_use: spec.permitted_use.to_string(),
        licence_url: spec.licence_url.to_string(),
        requirements: spec.requirements.to_string(),
        licence_accepted: licence_accepted(app, id),
        installed: is_installed(app, id),
        verified: model_dir(&base, id).join("verified").is_file(),
        installed_bytes: (model_size
            + if installed(&base, id).is_some() {
                runtime_size
            } else {
                0
            }) as f64,
        weight_bytes: spec.weight_bytes() as f64,
        import_bytes: spec.import_bytes() as f64,
        missing_imports: spec
            .missing_imports(&base)
            .iter()
            .map(|file| file.path.to_string())
            .collect(),
        source_url: spec.source_url.to_string(),
        runtime_bytes: if measured {
            runtime_size as f64
        } else {
            RUNTIME_ESTIMATE as f64
        },
        runtime_measured: measured,
        free_bytes: free_space(&base).map(|b| b as f64),
        model_path: model_dir(&base, id).to_string_lossy().to_string(),
        runtime_path: python.to_string_lossy().to_string(),
    })
}

/// Remove a model. The shared runtime goes only with the last one.
pub fn remove(base: &Path, id: &str) -> std::io::Result<()> {
    let spec = model(id).ok_or(std::io::ErrorKind::NotFound)?;
    let gone = |p: PathBuf| match std::fs::remove_dir_all(p) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    };
    gone(model_dir(base, id))?;
    gone(base.join("downloads").join(id))?;
    // A native binary another installed model still needs stays.
    for asset in spec.assets {
        let shared = models().any(|m| {
            m.id != id
                && m.assets.iter().any(|a| a.dir == asset.dir)
                && installed(base, m.id).is_some()
        });
        if !shared {
            gone(asset.target(base))?;
        }
    }
    if models().all(|m| installed(base, m.id).is_none()) {
        gone(base.join("runtimes"))?;
        gone(base.join("downloads"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_file_is_pinned_and_hashed() {
        for m in models() {
            for f in m.files {
                assert_eq!(f.sha256.len(), 64, "{}", f.name);
                assert_eq!(f.revision.len(), 40, "{}", f.name);
                assert!(f.url().contains(f.revision));
                assert!(!f.path.contains(".."));
            }
            for f in m.local_files {
                assert_eq!(f.sha256.len(), 64, "{}", f.path);
                assert!(f.size > 0, "{}", f.path);
                assert!(!f.path.contains(".."));
                assert!(!f.path.starts_with('/') && !f.path.contains(':'));
            }
            // A model that needs an import says where it comes from.
            assert!(
                m.local_files.is_empty() || m.source_url.starts_with("https://"),
                "{} needs a source for its imported files",
                m.id
            );
        }
        assert!(LOCK.contains("--hash=sha256:"));
    }

    #[test]
    fn an_imported_file_is_checked_before_it_is_used() {
        const TEST: ManagedModel = ManagedModel {
            id: "import-test",
            name: "Import test",
            description: "",
            backend: "canary_onnx",
            revision: "0000000000000000000000000000000000000000",
            licence: "",
            runtime_licence: "",
            permitted_use: "",
            licence_url: "",
            requirements: "",
            files: &[],
            local_files: &[LocalFile {
                path: "model/encoder_fp32.onnx",
                size: 5,
                sha256: "528fbb598516a34a6bf4cf94993d48f36d7804a687efbdfacf0af4bc8fd6ec0c",
            }],
            source_url: "https://example.invalid/model",
            obsolete_files: &[],
            assets: &[],
            language: "ur",
            languages: &["ur"],
            runtime: Runtime::Onnx,
        };
        let base = tempfile::tempdir().unwrap();
        let saved = tempfile::tempdir().unwrap();
        assert_eq!(TEST.missing_imports(base.path()).len(), 1);

        // A wrong file is refused and nothing is left behind.
        std::fs::write(saved.path().join("encoder_fp32.onnx"), b"wrong").unwrap();
        assert!(import_local_files(&TEST, base.path(), saved.path()).is_err());
        assert_eq!(TEST.missing_imports(base.path()).len(), 1);

        // The right one is accepted from a folder that also holds its parent
        // directories, as the model is downloaded.
        std::fs::create_dir_all(saved.path().join("model")).unwrap();
        std::fs::write(saved.path().join("model/encoder_fp32.onnx"), b"bolai").unwrap();
        import_local_files(&TEST, base.path(), saved.path()).unwrap();
        assert!(TEST.missing_imports(base.path()).is_empty());
        assert!(model_dir(base.path(), TEST.id)
            .join("model/encoder_fp32.onnx")
            .is_file());
    }

    #[test]
    fn medical_models_are_pinned_and_complete() {
        assert_eq!(medical::MODELS.len(), 4);
        let mut ids = std::collections::HashSet::new();
        for m in medical::MODELS {
            assert!(ids.insert(m.id), "duplicate model id {}", m.id);
            assert!(!m.requirements.is_empty(), "{} has no requirements", m.id);
            assert!(
                m.languages.contains(&m.language),
                "{} does not list its main language",
                m.id
            );
            assert!(
                matches!(m.runtime, Runtime::English),
                "{} should share the English runtime",
                m.id
            );
            assert!(!m.files.is_empty(), "{} has no files", m.id);
            for f in m.files {
                assert_eq!(f.sha256.len(), 64, "{}", f.name);
                assert_eq!(f.revision.len(), 40, "{}", f.name);
                assert!(!f.revision.is_empty());
                assert!(f.url().starts_with("https://huggingface.co/"));
            }
            for a in m.assets {
                assert!(a.url.starts_with("https://github.com/"));
                assert_eq!(a.sha256.len(), 64, "{}", a.dir);
                assert!(!a.marker.is_empty());
                assert!(!a.dir.contains(".."));
            }
            assert_eq!(
                m.download_bytes(),
                m.weight_bytes() + m.asset_bytes(),
                "{}",
                m.id
            );
        }
    }

    #[test]
    fn shared_runtime_survives_while_another_model_needs_it() {
        let t = tempfile::tempdir().unwrap();
        let base = t.path();
        let python = Runtime::English.python(base);
        std::fs::create_dir_all(python.parent().unwrap()).unwrap();
        std::fs::write(&python, b"x").unwrap();
        let bark = model("underdog-bark-3.0-clean").unwrap();
        let omi = model("omi-med-stt-q8").unwrap();
        for m in [bark, omi] {
            let dir = model_dir(base, m.id);
            std::fs::create_dir_all(&dir).unwrap();
            // Sparse files are enough: only their lengths are checked.
            for f in m.files {
                let path = dir.join(f.path);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::File::create(&path)
                    .unwrap()
                    .set_len(f.size)
                    .unwrap();
            }
            for a in m.assets {
                let path = a.target(base).join(a.marker);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, b"x").unwrap();
                std::fs::write(a.target(base).join(NativeAsset::STAMP), b"").unwrap();
            }
            let record = Installed {
                revision: m.revision.into(),
                python_sha256: "h".into(),
                development_python: None,
            };
            std::fs::write(
                dir.join("installed.json"),
                serde_json::to_string(&record).unwrap(),
            )
            .unwrap();
        }
        remove(base, bark.id).unwrap();
        assert!(python.is_file());
        remove(base, omi.id).unwrap();
        assert!(!python.exists());
    }
}
