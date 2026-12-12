//! On-demand management of Google's official 6-gram KenLM language model
//! (`lm_6.kenlm`) for Enhanced MedASR CTC beam-search decoding.
//!
//! The 704 MB language model is never bundled into the installer. Public users
//! accept Google's Health AI Developer Foundations Terms and either import a
//! locally obtained `lm_6.kenlm` file or download it on demand from
//! `https://huggingface.co/google/medasr`.

use crate::engine_supervisor::MedAsrDecoderOptions;
use crate::managed;
use crate::settings::{get_settings, write_settings, MedAsrDecodingMode};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use tauri::AppHandle;

pub const MEDASR_LM_MODEL_ID: &str = "medasr-lm";
pub const MEDASR_LM_FILENAME: &str = "lm_6.kenlm";
pub const MEDASR_LM_REPO_URL: &str = "https://huggingface.co/google/medasr";
pub const MEDASR_LM_DOWNLOAD_URL: &str =
    "https://huggingface.co/google/medasr/resolve/ae1e4845b4b07479735d93e1e591e566435b7104/lm_6.kenlm";
const MEDASR_LM_REVISION: &str = "ae1e4845b4b07479735d93e1e591e566435b7104";
const MEDASR_LM_SHA256: &str = "e559df5485675c47f3191f81dd6314160dc4e743f2f6a09dd455d5ac97e928f2";
pub const MEDASR_LM_LICENCE_URL: &str =
    "https://developers.google.com/health-ai-developer-foundations/terms";
pub const MEDASR_LM_SIZE_BYTES: u64 = 704_341_068;

pub const MEDASR_DEFAULT_BEAM_WIDTH: u32 = 8;
pub const MEDASR_DEFAULT_ALPHA: f32 = 0.5;
pub const MEDASR_DEFAULT_BETA: f32 = 1.5;

const KENLM_V5_HEADER: &[u8] = b"mmap lm http://kheafield.com/code format version 5\n";

#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct MedAsrLmStatus {
    pub installed: bool,
    pub path: Option<String>,
    pub size_bytes: u64,
    pub expected_size_bytes: u64,
    pub licence_accepted: bool,
    pub licence_url: String,
    pub repo_url: String,
    pub filename: String,
}

pub fn kenlm_storage_path(app: &AppHandle) -> Result<PathBuf, String> {
    let base = managed::base_dir(app)?;
    Ok(base
        .join("models")
        .join(MEDASR_LM_MODEL_ID)
        .join(MEDASR_LM_FILENAME))
}

/// Resolve an existing, valid `lm_6.kenlm` file for Enhanced MedASR decoding.
/// Checks `BOLAI_MEDASR_KENLM_PATH` first (so developers/testers can reuse an
/// existing file without duplicating 704 MB), then BOL AI's own model storage.
pub fn resolve_kenlm_path(app: &AppHandle) -> Option<PathBuf> {
    if let Some(env_path) = cfg!(debug_assertions)
        .then(|| std::env::var_os("BOLAI_MEDASR_KENLM_PATH"))
        .flatten()
    {
        let p = PathBuf::from(env_path);
        if p.is_file() && validate_kenlm_file(&p).is_ok() {
            return Some(p);
        }
    }
    if !licence_accepted(app) {
        return None;
    }
    get_settings(app)
        .medasr_kenlm_path
        .filter(|path| validate_kenlm_file(path).is_ok())
}

pub fn validate_kenlm_file(path: &Path) -> Result<(), String> {
    let meta = fs::metadata(path).map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
    if !meta.is_file() || meta.len() != MEDASR_LM_SIZE_BYTES {
        return Err(format!(
            "Expected Google's lm_6.kenlm ({MEDASR_LM_SIZE_BYTES} bytes)"
        ));
    }
    let mut f = File::open(path).map_err(|e| format!("Cannot open {}: {e}", path.display()))?;
    let mut buf = [0u8; 64];
    let n = f
        .read(&mut buf)
        .map_err(|e| format!("Failed reading {}: {e}", path.display()))?;
    if n < KENLM_V5_HEADER.len() || &buf[..KENLM_V5_HEADER.len()] != KENLM_V5_HEADER {
        return Err(
            "File does not have a valid KenLM format version 5 header (expected lm_6.kenlm)"
                .to_string(),
        );
    }
    Ok(())
}

fn verify_kenlm_file(path: &Path) -> Result<(), String> {
    validate_kenlm_file(path)?;
    if crate::registry::store::sha256_file(path)? != MEDASR_LM_SHA256 {
        return Err("SHA-256 does not match Google's lm_6.kenlm".into());
    }
    Ok(())
}

fn licence_accepted(app: &AppHandle) -> bool {
    managed::asset_licence_accepted(app, MEDASR_LM_MODEL_ID, MEDASR_LM_REVISION)
}

pub fn status(app: &AppHandle) -> MedAsrLmStatus {
    let resolved = resolve_kenlm_path(app);
    let size_bytes = resolved
        .as_ref()
        .and_then(|p| fs::metadata(p).ok())
        .map(|m| m.len())
        .unwrap_or(0);
    MedAsrLmStatus {
        installed: resolved.is_some(),
        path: resolved.map(|p| p.to_string_lossy().into_owned()),
        size_bytes,
        expected_size_bytes: MEDASR_LM_SIZE_BYTES,
        licence_accepted: licence_accepted(app),
        licence_url: MEDASR_LM_LICENCE_URL.to_string(),
        repo_url: MEDASR_LM_REPO_URL.to_string(),
        filename: MEDASR_LM_FILENAME.to_string(),
    }
}

pub fn accept_licence(app: &AppHandle) -> Result<(), String> {
    managed::accept_asset_licence(
        app,
        MEDASR_LM_MODEL_ID,
        MEDASR_LM_REVISION,
        "Health AI Developer Foundations Terms",
    )
}

pub fn import_kenlm_file(app: &AppHandle, source: &Path) -> Result<MedAsrLmStatus, String> {
    if !licence_accepted(app) {
        return Err(
            "Accept Google's Health AI Developer Foundations Terms before importing lm_6.kenlm"
                .to_string(),
        );
    }
    let source = fs::canonicalize(source).map_err(|e| e.to_string())?;
    verify_kenlm_file(&source)?;
    let mut settings = get_settings(app);
    settings.medasr_kenlm_path = Some(source);
    write_settings(app, settings);
    Ok(status(app))
}

pub async fn download_kenlm_file(
    app: &AppHandle,
    hf_token: Option<String>,
) -> Result<MedAsrLmStatus, String> {
    if !licence_accepted(app) {
        return Err(
            "Accept Google's Health AI Developer Foundations Terms before downloading lm_6.kenlm"
                .to_string(),
        );
    }
    let dest = kenlm_storage_path(app)?;
    if dest.exists() {
        return Err(
            "A managed KenLM file already exists. Import the verified copy to use it.".into(),
        );
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create {}: {e}", parent.display()))?;
    }

    let client = reqwest::Client::builder()
        .user_agent("BOL-AI/0.10.2")
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let mut req = client.get(MEDASR_LM_DOWNLOAD_URL);
    if let Some(token) = hf_token.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
        req = req.bearer_auth(token);
    }
    let resp = req
        .send()
        .await
        .map_err(|e| format!("Failed to reach Hugging Face: {e}"))?;

    if resp.status() == reqwest::StatusCode::UNAUTHORIZED
        || resp.status() == reqwest::StatusCode::FORBIDDEN
    {
        return Err(
            "google/medasr requires accepting Google's Health AI Developer Foundations Terms on Hugging Face. Provide a Hugging Face access token or import a locally downloaded lm_6.kenlm file."
                .to_string(),
        );
    }
    if !resp.status().is_success() {
        return Err(format!("Download failed with HTTP {}", resp.status()));
    }

    let tmp = dest.with_extension("kenlm.part");
    let mut file =
        File::create_new(&tmp).map_err(|e| format!("Failed to create {}: {e}", tmp.display()))?;
    let result = async {
        let mut stream = resp.bytes_stream();
        let mut received = 0;
        while let Some(chunk) = stream.next().await {
            let bytes = chunk.map_err(|e| format!("Download interrupted: {e}"))?;
            received += bytes.len() as u64;
            if received > MEDASR_LM_SIZE_BYTES {
                return Err("Download exceeded the expected lm_6.kenlm size".into());
            }
            file.write_all(&bytes).map_err(|e| e.to_string())?;
        }
        file.flush().map_err(|e| e.to_string())
    }
    .await;
    drop(file);
    let result = match result {
        Ok(()) => {
            let path = tmp.clone();
            tokio::task::spawn_blocking(move || verify_kenlm_file(&path))
                .await
                .map_err(|e| e.to_string())?
        }
        Err(e) => Err(e),
    };
    if let Err(e) = result {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    fs::rename(&tmp, &dest).map_err(|e| format!("Failed to finalize {}: {e}", dest.display()))?;
    let mut settings = get_settings(app);
    settings.medasr_kenlm_path = Some(dest);
    write_settings(app, settings);
    Ok(status(app))
}

pub fn remove_kenlm_file(app: &AppHandle) -> Result<MedAsrLmStatus, String> {
    let mut settings = get_settings(app);
    settings.medasr_kenlm_path = None;
    settings.medasr_decoding_mode = MedAsrDecodingMode::Standard;
    write_settings(app, settings);
    Ok(status(app))
}

/// Resolve the effective MedASR decoding mode (respecting `BOLAI_MEDASR_MODE`
/// runtime override for CLI/testing) and build `MedAsrDecoderOptions` when
/// Enhanced mode is active and `lm_6.kenlm` is available.
pub fn resolve_decoder_options(
    app: &AppHandle,
    configured_mode: MedAsrDecodingMode,
) -> Result<Option<MedAsrDecoderOptions>, String> {
    let effective_mode = match std::env::var("BOLAI_MEDASR_MODE")
        .ok()
        .as_deref()
        .map(str::trim)
    {
        Some("enhanced") => MedAsrDecodingMode::Enhanced,
        Some("standard") => MedAsrDecodingMode::Standard,
        _ => configured_mode,
    };

    if effective_mode != MedAsrDecodingMode::Enhanced {
        return Ok(None);
    }

    let kenlm_path = resolve_kenlm_path(app).ok_or(
        "Enhanced MedASR requires a verified lm_6.kenlm. Import it on the Models page or select Standard.",
    )?;

    let beam_width = std::env::var("BOLAI_MEDASR_BEAM_WIDTH")
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
        .filter(|w| (1..=128).contains(w))
        .unwrap_or(MEDASR_DEFAULT_BEAM_WIDTH);
    let alpha = std::env::var("BOLAI_MEDASR_ALPHA")
        .ok()
        .and_then(|v| v.parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(MEDASR_DEFAULT_ALPHA);
    let beta = std::env::var("BOLAI_MEDASR_BETA")
        .ok()
        .and_then(|v| v.parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(MEDASR_DEFAULT_BETA);

    Ok(Some(MedAsrDecoderOptions {
        kenlm_path: Some(kenlm_path),
        beam_width,
        alpha,
        beta,
    }))
}
