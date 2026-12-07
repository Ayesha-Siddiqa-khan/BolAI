//! Installs a [`crate::managed`] model with the same progress, cancellation and
//! completion events as every other catalogue download.

use super::download::HttpDownloadOutcome;
use super::{DownloadProgress, ModelManager, ProgressTarget};
use crate::managed::{self, ManagedModel};
use anyhow::{anyhow, bail, Context, Result};
use hf_hub::api::tokio::CancellationToken;
use log::info;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tauri::Emitter;

/// The runtime is shared, so only one install or removal touches it at a time.
pub(super) static INSTALLING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

impl ModelManager {
    pub(super) async fn download_managed(&self, id: &str) -> Result<()> {
        let spec = managed::model(id).ok_or_else(|| anyhow!("Unknown model"))?;
        if !managed::licence_accepted(&self.app_handle, id) {
            bail!("Accept the {} licence before downloading", spec.name);
        }
        if !cfg!(all(windows, target_arch = "x86_64")) {
            bail!("{} can only be installed on Windows x64 for now", spec.name);
        }
        let base = managed::base_dir(&self.app_handle).map_err(|e| anyhow!(e))?;
        if managed::installed(&base, id).is_some() {
            return self.finish_managed(id);
        }

        let token = CancellationToken::new();
        {
            let mut flags = self.cancel_flags.lock().unwrap();
            if flags.contains_key(id) {
                bail!("Already downloading");
            }
            flags.insert(id.to_string(), token.clone());
        }
        self.set_downloading(id, true);

        // A second model waits its turn; cancelling stops the wait too.
        let result = tokio::select! {
            _ = token.cancelled() => Ok(false),
            _turn = INSTALLING.lock() => self.install_managed(spec, &base, &token).await,
        };

        self.set_downloading(id, false);
        self.cancel_flags.lock().unwrap().remove(id);
        match result {
            Ok(true) => self.finish_managed(id),
            Ok(false) => Ok(()), // cancelled; verified downloads are kept
            Err(e) => Err(e),
        }
    }

    fn set_downloading(&self, id: &str, downloading: bool) {
        if let Some(model) = self.available_models.lock().unwrap().get_mut(id) {
            model.is_downloading = downloading;
        }
    }

    fn finish_managed(&self, id: &str) -> Result<()> {
        if let Some(model) = self.available_models.lock().unwrap().get_mut(id) {
            model.is_downloading = false;
            model.is_downloaded = true;
        }
        let _ = self.app_handle.emit("model-download-complete", id);
        Ok(())
    }

    fn managed_progress(&self, id: &str, downloaded: u64, total: u64) {
        let _ = self.app_handle.emit(
            "model-download-progress",
            DownloadProgress {
                model_id: id.to_string(),
                downloaded: downloaded.min(total),
                total,
                percentage: downloaded.min(total) as f64 / total.max(1) as f64 * 100.0,
                bytes_per_sec: None,
            },
        );
    }

    /// `Ok(false)` means cancelled.
    async fn install_managed(
        &self,
        spec: &'static ManagedModel,
        base: &Path,
        token: &CancellationToken,
    ) -> Result<bool> {
        let need_runtime = !base.join("runtimes").join("runtime.ok").is_file();
        let needed = spec.weight_bytes()
            + if need_runtime {
                managed::RUNTIME_ESTIMATE + managed::INSTALL_HEADROOM
            } else {
                200_000_000
            };
        if let Some(free) = managed::free_space(base) {
            if free < needed {
                bail!(
                    "Not enough disk space: {:.1} GB needed, {:.1} GB free in {}",
                    needed as f64 / 1e9,
                    free as f64 / 1e9,
                    base.display()
                );
            }
        }

        // One bar: model files, then the runtime.
        let total = spec.weight_bytes()
            + if need_runtime {
                managed::RUNTIME_ESTIMATE
            } else {
                0
            };

        // Files land in a staging folder and move into place when complete.
        let staging = base.join("downloads").join(spec.id);
        let target = managed::model_dir(base, spec.id);
        let mut offset = 0;
        for file in spec.files {
            let progress = ProgressTarget {
                model_id: spec.id.to_string(),
                offset,
                total: Some(total),
            };
            let done = target.join(file.path);
            let partial = staging.join(file.path);
            if !done.is_file() {
                fs::create_dir_all(partial.parent().context("no parent")?)?;
                let outcome = self
                    .download_http_resumable(
                        &progress,
                        &file.url(),
                        &partial,
                        Some(file.size),
                        Some(file.sha256),
                        token,
                    )
                    .await?;
                if matches!(outcome, HttpDownloadOutcome::Cancelled) {
                    return Ok(false);
                }
                fs::create_dir_all(done.parent().context("no parent")?)?;
                fs::rename(&partial, &done)?;
            }
            offset += file.size;
        }
        // Lets `from_pretrained` resolve the pinned snapshot offline.
        for file in spec.files {
            if let Some((repo_dir, _)) = file.path.split_once("/snapshots/") {
                let refs = target.join(repo_dir).join("refs");
                fs::create_dir_all(&refs)?;
                fs::write(refs.join("main"), file.revision)?;
            }
        }

        if need_runtime && !self.install_runtime(spec, base, total, token).await? {
            return Ok(false);
        }
        if token.is_cancelled() {
            return Ok(false);
        }

        // Load the model and run it once before calling it installed.
        let _ = self.app_handle.emit("model-verification-started", spec.id);
        let python = managed::runtime_python(base);
        let (check_base, check_python) = (base.to_path_buf(), python.clone());
        let checked = tokio::task::spawn_blocking(move || {
            crate::registry::external::validate_managed(spec, &check_base, &check_python)
        })
        .await?;
        let _ = self
            .app_handle
            .emit("model-verification-completed", spec.id);
        checked.map_err(|e| anyhow!("The model did not run after installing: {e}"))?;

        let record = managed::Installed {
            revision: spec.revision.to_string(),
            python_sha256: crate::registry::store::sha256_file(&python).map_err(|e| anyhow!(e))?,
        };
        fs::write(
            target.join("installed.json"),
            serde_json::to_string(&record)?,
        )?;
        let _ = fs::remove_dir_all(&staging);
        info!("Installed managed model {}", spec.id);
        Ok(true)
    }

    /// The shared CPU runtime: pinned `uv`, a private CPython and hash-locked
    /// wheels. Everything, including caches, stays under `base`.
    async fn install_runtime(
        &self,
        spec: &'static ManagedModel,
        base: &Path,
        total: u64,
        token: &CancellationToken,
    ) -> Result<bool> {
        let runtimes = base.join("runtimes");
        let uv_dir = runtimes.join("uv");
        let uv = uv_dir.join("uv.exe");
        let downloads = base.join("downloads");
        fs::create_dir_all(&uv_dir)?;
        fs::create_dir_all(&downloads)?;

        if !uv.is_file() {
            let archive = downloads.join("uv.zip");
            let progress = ProgressTarget {
                model_id: spec.id.to_string(),
                offset: spec.weight_bytes(),
                total: Some(total),
            };
            let outcome = self
                .download_http_resumable(
                    &progress,
                    managed::UV_URL,
                    &archive,
                    Some(managed::UV_SIZE),
                    Some(managed::UV_SHA256),
                    token,
                )
                .await?;
            if matches!(outcome, HttpDownloadOutcome::Cancelled) {
                return Ok(false);
            }
            // Windows' own bsdtar, by absolute path, reads zip files.
            let system = std::env::var_os("SystemRoot").context("SystemRoot is not set")?;
            let mut tar = tokio::process::Command::new(
                PathBuf::from(system).join("System32").join("tar.exe"),
            );
            tar.arg("-xf").arg(&archive).arg("-C").arg(&uv_dir);
            if !self
                .run_step(spec.id, tar, "unpack uv", base, &downloads, total, token)
                .await?
            {
                return Ok(false);
            }
            // Accept the archive with or without a top-level folder.
            let nested = uv_dir.join("uv-x86_64-pc-windows-msvc").join("uv.exe");
            if !uv.is_file() && nested.is_file() {
                fs::rename(nested, &uv)?;
            }
            if !uv.is_file() {
                bail!("The uv download did not contain uv.exe");
            }
        }

        let venv = managed::runtime_dir(base);
        // A half-built environment from an earlier attempt is rebuilt.
        if venv.exists() {
            fs::remove_dir_all(&venv)?;
        }
        let lock = downloads.join("requirements.lock");
        fs::write(&lock, managed::LOCK)?;
        let (cache, own_cache) = managed::uv_cache_dir(base);

        let uv_command = |args: &[&std::ffi::OsStr]| {
            let mut cmd = tokio::process::Command::new(&uv);
            // No user or system configuration, indexes or Pythons.
            for (name, _) in std::env::vars_os() {
                let upper = name.to_string_lossy().to_uppercase();
                if upper.starts_with("UV_")
                    || upper.starts_with("PIP_")
                    || upper.starts_with("PYTHON")
                    || upper == "VIRTUAL_ENV"
                    || upper == "CONDA_PREFIX"
                {
                    cmd.env_remove(&name);
                }
            }
            cmd.env("UV_NO_CONFIG", "1")
                .env("UV_CACHE_DIR", &cache)
                .env("UV_PYTHON_INSTALL_DIR", runtimes.join("python"))
                .env("UV_PYTHON_PREFERENCE", "only-managed")
                .args(args);
            cmd
        };
        let os = std::ffi::OsStr::new;
        let python = managed::runtime_python(base);
        let steps = [
            (
                "install Python",
                uv_command(&[
                    os("python"),
                    os("install"),
                    os(managed::PYTHON_VERSION),
                    os("--no-bin"),
                    os("--no-registry"),
                ]),
            ),
            (
                "create the environment",
                uv_command(&[
                    os("venv"),
                    os("--python"),
                    os(managed::PYTHON_VERSION),
                    venv.as_os_str(),
                ]),
            ),
            (
                "install the inference engine",
                uv_command(&[
                    os("pip"),
                    os("install"),
                    os("--python"),
                    python.as_os_str(),
                    os("--require-hashes"),
                    os("--only-binary"),
                    os(":all:"),
                    os("-r"),
                    lock.as_os_str(),
                ]),
            ),
        ];
        for (what, command) in steps {
            if !self
                .run_step(spec.id, command, what, base, &cache, total, token)
                .await?
            {
                return Ok(false);
            }
        }
        fs::write(runtimes.join("runtime.ok"), managed::PYTHON_VERSION)?;
        // BOL AI's own wheel cache is only needed while installing. The user's
        // shared cache is kept, so the next install reuses it.
        if own_cache {
            let _ = fs::remove_dir_all(&cache);
        }
        Ok(true)
    }

    /// Run one installer process, reporting growth on disk as progress: the
    /// runtime folder plus whatever the package cache gained during this step.
    /// Cancelling kills it. `Ok(false)` means cancelled.
    async fn run_step(
        &self,
        id: &str,
        mut command: tokio::process::Command,
        what: &str,
        base: &Path,
        cache: &Path,
        total: u64,
        token: &CancellationToken,
    ) -> Result<bool> {
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        #[cfg(windows)]
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        info!("Managed install: {what}");
        let child = command
            .spawn()
            .with_context(|| format!("Could not {what}"))?;
        let output = child.wait_with_output();
        tokio::pin!(output);
        let runtimes = base.join("runtimes");
        let weights = total.saturating_sub(managed::RUNTIME_ESTIMATE);
        // The cache may be the user's large shared one, so only growth counts.
        let cache_dir = cache.to_path_buf();
        let cache_before = {
            let dir = cache_dir.clone();
            tokio::task::spawn_blocking(move || managed::dir_size(&dir)).await?
        };
        loop {
            tokio::select! {
                _ = token.cancelled() => return Ok(false),
                done = &mut output => {
                    let done = done?;
                    if done.status.success() {
                        return Ok(true);
                    }
                    let log = String::from_utf8_lossy(&done.stderr);
                    let tail: Vec<&str> = log.lines().rev().take(6).collect();
                    let tail = tail.into_iter().rev().collect::<Vec<_>>().join("\n");
                    bail!("Could not {what}: {tail}");
                }
                _ = tokio::time::sleep(Duration::from_secs(2)) => {
                    let dir = runtimes.clone();
                    let cached = cache_dir.clone();
                    let (runtime, cache_now) = tokio::task::spawn_blocking(move || {
                        (managed::dir_size(&dir), managed::dir_size(&cached))
                    })
                    .await?;
                    let size = runtime + cache_now.saturating_sub(cache_before);
                    // Never reads as finished before it is.
                    let size = size.min(managed::RUNTIME_ESTIMATE * 95 / 100);
                    self.managed_progress(id, weights + size, total);
                }
            }
        }
    }
}
