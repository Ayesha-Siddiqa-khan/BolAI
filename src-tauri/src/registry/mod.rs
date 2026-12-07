//! BOL AI model and runtime registry.
//!
//! STATUS: written but NOT COMPILED and NOT TESTED. Requires `cargo check`
//! and `cargo test` approval from the owner (see docs/BOL_AI_DEVELOPMENT_STATUS.md).
//!
//! Principles:
//! * Models are registered by absolute path. Files are never copied.
//! * Discovery only reads directory listings and small JSON/GGUF headers. It
//!   never executes anything found in a model folder and never enables
//!   `trust_remote_code`.
//! * Compatibility is derived from file-format metadata, not model names.
//! * A model is never labelled "supported" until an inference has succeeded;
//!   the strongest static status is `CompatibleTestingRequired`.

pub mod compat;
pub mod discover;
pub mod external;
pub mod pyenv;
pub mod store;
pub mod tts;
pub mod validated;
pub mod worker;

use serde::{Deserialize, Serialize};
use specta::Type;

/// Bump when the persisted shape changes; add a step to `store::migrate`.
pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum Task {
    SpeechRecognition,
    TextGeneration,
    Translation,
    TextToSpeech,
    Ocr,
    Unknown,
}

/// On-disk weight/packaging format, detected from files present.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    Gguf,
    Onnx,
    CTranslate2,
    Safetensors,
    PyTorch,
    /// Cactus `.cact` packages (no runtime shipped).
    Cactus,
    /// Compressed `.bark` checkpoints (need their own loader; no worker yet).
    Bark,
    /// Kaldi / Vosk model folders (`am/final.mdl`, `graph/`, `conf/`).
    Kaldi,
    /// Fermion `.fsq` packages (need the `fermion-research` package; no worker yet).
    Fermion,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum RuntimeKind {
    /// Bundled `transcribe-cpp` worker (ASR GGML/GGUF).
    TranscribeCpp,
    /// External `llama.cpp` style server/CLI chosen by the user.
    LlamaCpp,
    /// External Python environment (onnxruntime / ctranslate2 / faster-whisper …).
    PythonEnv,
    /// Any other executable the user explicitly approved.
    CustomExecutable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum ModelStatus {
    CompatibleTestingRequired,
    RuntimeMissing,
    IncompletePackage,
    UnsupportedOnThisProfile,
    ArchitectureUnverified,
    NotAModel,
    /// Only set after a recorded successful inference.
    Verified,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum RuntimeStatus {
    Available,
    Installed,
    NotInstalled,
    ConfigurationRequired,
    Incompatible,
    Disabled,
    Error,
    TestingRequired,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct RegistryModel {
    /// Stable id: hash of the canonical absolute path.
    pub id: String,
    pub name: String,
    /// Canonical absolute path. The registry never copies or moves it.
    pub path: String,
    pub task: Task,
    pub format: Format,
    pub size_bytes: f64,
    /// Declared licence if a model card/config states one, else `None`.
    pub licence: Option<String>,
    /// Architecture string from GGUF header or config.json, if present.
    pub architecture: Option<String>,
    pub notes: Vec<String>,
    /// Files the packaging needs but which are missing.
    pub missing_files: Vec<String>,
    /// Set when a real inference has succeeded (user-run test only).
    pub verified: bool,
    /// Languages the model card declares (lower-case codes); empty when unknown.
    #[serde(default)]
    pub languages: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct RegistryRuntime {
    pub id: String,
    pub name: String,
    pub kind: RuntimeKind,
    /// Absolute path to an approved executable/environment, if external.
    pub executable: Option<String>,
    /// SHA-256 of the executable at approval time. A mismatch revokes approval.
    pub approved_sha256: Option<String>,
    pub enabled: bool,
    pub formats: Vec<Format>,
    pub tasks: Vec<Task>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct Registry {
    pub schema_version: u32,
    /// Library roots the user has pointed BOL AI at (read-only).
    pub roots: Vec<String>,
    pub models: Vec<RegistryModel>,
    pub runtimes: Vec<RegistryRuntime>,
}

impl Default for Registry {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            roots: vec![],
            models: vec![],
            runtimes: compat::builtin_runtimes(),
        }
    }
}

/// A model plus its computed status, for the UI.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct ModelView {
    pub model: RegistryModel,
    pub status: ModelStatus,
    /// Ids of runtimes that could run it.
    pub runtime_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct RuntimeView {
    pub runtime: RegistryRuntime,
    pub status: RuntimeStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct RegistrySnapshot {
    pub roots: Vec<String>,
    pub models: Vec<ModelView>,
    pub runtimes: Vec<RuntimeView>,
}
