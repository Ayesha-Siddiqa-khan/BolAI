# BOL AI: Architecture Audit of the Inherited Handy v0.10.2 Code Base

Status: read-only audit. Nothing was compiled, run, installed or fetched. Every statement below was read from the
repository; anything inferred is marked **(inferred)**, and anything that could not be checked is listed in section 10.

- Audit date: 2026-12-06.
- Baseline: git `HEAD` = `a822741` ("feat: add Armenian translation (#2550)"), i.e. unmodified Handy 0.10.2.
- **The working tree is moving.** While this audit was being written, other contributors were already rebranding the tree
  (uncommitted): `tauri.conf.json` (`productName` "BOL AI", `mainBinaryName` "bolai", `identifier` `com.bolai.desktop`,
  updater endpoint, public key and `signCommand` removed, `createUpdaterArtifacts` false), `Cargo.toml` (`[[bin]] name =
  "bolai"`, `default-run = "bolai"`, package still `handy`), `cli.rs`, `portable.rs`, `installer.nsi`, `lib.rs` (updater plugin
  no longer registered), `settings.rs` (`BOLAI_UPDATER_AVAILABLE = false`), `llm_client.rs` and `tray.rs`. Where this matters,
  tables give both "HEAD" and "working tree (WIP)". Line numbers are from the working tree as read and **will drift**; use the
  function names as the stable anchor.
- Paths are relative to `E:\github\BolAI`. Rust paths are relative to `src-tauri/src/` unless stated.

---

## 1. Executive summary

BOL AI starts from Handy 0.10.2, a Tauri 2 desktop dictation app (Rust backend, React/TypeScript frontend). The code base is
mature, heavily commented and unusually well tested at the Rust unit level (about 383 `#[test]`/`#[tokio::test]` functions
across 43 files). It is, however, built around **one inference family**: every speech model runs through `transcribe-cpp`
(GGUF/ggml), isolated in a worker child process (the app's own executable re-launched with `--transcribe-worker`).

Key findings for the BOL AI goals:

1. **There is exactly one dispatch seam.** All dictation, streaming, file and retry transcription go through
   `TranscriptionManager` (`managers/transcription.rs`), which owns a concrete `EngineSupervisor` field (`engine`, line 248). It
   is not behind a trait. Engine calls are confined to about eight sites (load, unload, loaded, transcribe, start_stream,
   cancel, devices, GPU retry). A pluggable "external STT backend" has a narrow, well-defined place to attach (section 4a).
2. **The model registry is coupled to local files.** `ModelInfo`/`ModelSource` (`managers/model.rs:28,45`) have no notion of a
   runtime, and `load_model_with_device` (line 528) requires `is_downloaded` and a `PathBuf` before it will do anything.
   Discovery only recognises flat `*.bin`/`*.gguf` files in one folder plus the shared Hugging Face cache. A user cannot register
   an arbitrary folder or endpoint today (section 4c).
3. **Settings are forgiving and extensible.** `AppSettings` has a container-level `#[serde(default)]`, a field-salvage loader and
   a numbered schema migration (currently version 3). New fields are cheap and backwards compatible (section 4d).
4. **Post-processing can already talk to a local llama-server.** The `custom` provider has an editable base URL, defaults to
   `http://localhost:11434/v1`, speaks OpenAI Chat Completions (or Anthropic Messages), does not require an API key, and has no
   host allow-list or scheme check (section 4f).
5. **Identity: the rebrand is only partly complete, and two residual risks are serious** (section 5): the shared Hugging Face model
   cache (BOL AI's "delete model" hard-deletes files that an installed Handy also uses), and several hard-coded `Handy` strings
   in CI, the Linux package layout (`/usr/lib/Handy`), network endpoints and the Nix flake.
6. **Security posture is permissive**: CSP is `null`, the asset protocol scope is `**`, and the webview may read files under
   `$APPDATA` (section 2.5). These should be tightened before BOL AI loads anything it does not own.
7. **Publishing risk is contained but real**: no workflow has a repository guard; `release.yml` creates a *draft* release in
   whichever repository runs it; the only git remote is `upstream` (cjpais/Handy). See section 8.
8. **Tests**: roughly 383 Rust unit tests, 3 bun test scripts, 2 trivial Playwright tests. Most Rust tests compile only with the
   native engine because `transcribe-cpp` is an unconditional dependency; the end-to-end engine tests are `#[ignore]`d and need a
   model, a WAV and a built worker (section 9).

---

## 2. Current architecture

### 2.1 Module map (backend, `src-tauri/src/`)

| Module | Responsibility | Notes |
|---|---|---|
| `main.rs` | Process entry. Sets Linux GDK/WebKit and Windows Vulkan-layer environment, then dispatches: worker invocation (`--transcribe-worker`) exits into `engine_supervisor::run_worker()` before Tauri, CLI parsing or single-instance; otherwise `CliArgs::parse()` and `lib::run`. | Worker check runs before everything else (lines 31-33). |
| `lib.rs` | Composition root. Declares modules; builds the `tauri-specta` command/event registry (lines 689-833); exports `bindings.ts` in debug builds (835-841); installs plugins; `setup` builds the main window programmatically, calls `initialize_core_logic` (201-404). | Headless one-shot path (`--transcribe-file/--list-devices/--list-models`) at 983-1014 builds only `ModelManager` + `TranscriptionManager`. |
| `cli.rs` | `clap` definitions. | Name `handy` at HEAD, `bolai` in WIP. |
| `settings.rs` (2174 lines) | `AppSettings`, enums, defaults, migrations, store access (`get_settings`, `write_settings`). | See 4d. |
| `managers/model.rs` (3387) | `ModelManager`: registry (`HashMap<String, ModelInfo>`), discovery, download (hf-hub and plain HTTP with mirrors), delete, path resolution. | Core of the registry (section 3). |
| `managers/model/download.rs`, `.../download/tests.rs` | Resumable HTTP downloader (`.partial` files, stall timeout 60 s, SHA-256 verification). | |
| `catalog/mod.rs`, `catalog/catalog.json` | Bundled offline catalogue (schema 2, `transcribeCpp` 0.4.0) rendered into `ModelDescriptor`s; editorial ranking const `HANDY_RANKING`; mirror fallbacks. | Synced from the npm package `@handy-computer/models` by `scripts/sync-catalog.ts`; CI checks it. |
| `managers/gguf_meta.rs`, `managers/model_capabilities.rs` | Header-only GGUF key/value parser and `GgufHeaderProber`/`CapabilityProbe` (is this GGUF a transcribe-cpp architecture; languages, streaming, translate). | Pure Rust, no native engine. Reusable. |
| `managers/transcription.rs` (2519) + `transcription/{chunked,job,live,policy}.rs` | `TranscriptionManager`: model load/unload, idle watcher, batch decode, live streaming, long-form chunking, language planning, accelerator selection. | The dispatch seam (4a). |
| `managers/transcription_jobs.rs` | File-transcription job queue (drag-and-drop, history retry). | Uses `transcribe_in_chunks`. |
| `engine_supervisor/{mod,protocol,supervisor,worker}.rs` | Process isolation for transcribe.cpp (section 2.4). | Must stay untouched (section 3). |
| `managers/audio.rs` (1418) | `AudioRecordingManager`: microphone via `handy-recorder` (device selection, 16 kHz mono resampling, failure kinds), always-on vs on-demand mode, VAD wiring, mute, cancel generations. | |
| `audio_toolkit/` | `audio/` (sink with VAD/levels/live feed, WAV I/O, decode via symphonia + libopus, visualiser), `vad/` (Silero via transcribe-cpp, Earshot), `chunking.rs`, `text.rs` (custom-word correction, filler removal), `lang_id.rs`, `cpu_engine.rs`. | |
| `language_detection/` | Spoken-language planner/detector (uses a separate language-ID model). | |
| `shortcut/{mod,handler,handy_keys,tauri_impl}.rs` | Global shortcuts; two implementations (`Tauri` plugin or `handy-keys`) chosen by `keyboard_implementation`; **also holds almost every `change_*_setting` command** (about 55). | `shortcut/mod.rs` is the de facto settings-command file. |
| `transcription_coordinator.rs` (1737) | Single-threaded state machine for press/release/debounce/hold-threshold. `ShortcutActivation` = `Toggle`, `PushToTalk`, `HoldOrToggle` (default). 30 ms debounce, 50 ms release grace. | Cancel binding (`escape`) is registered dynamically while recording (`shortcut::register_cancel_shortcut`, `mod.rs:73`). |
| `actions.rs` (1307) | `ShortcutAction` trait and `ACTION_MAP` (line 1090): `transcribe`, `transcribe_with_post_process`, `cancel`, test. `TranscribeAction::start` (517) / `stop` (700) orchestrate the whole dictation. | |
| `clipboard.rs`, `paste_tx/{mod,macos,windows}.rs`, `input.rs`, `primary_selection.rs`, `secure_input.rs` | Paste (clipboard + Ctrl/Cmd+V, Shift+Insert, direct typing via `enigo`, external script), receipt-sequenced clipboard restore, macOS secure-input detection. | `clipboard::paste` at line 902. |
| `transcription_hook.rs` | Optional executable `<app data>/hooks/transcription` that rewrites text before paste (30 s timeout). | Run from `actions.rs:877`. |
| `llm_client.rs` (1001) | Post-processing HTTP client (OpenAI-compatible and Anthropic protocols). | 4f. |
| `tray.rs`, `tray_i18n.rs`, `overlay.rs`, `notices.rs` | Tray icon/menu, recording overlay window, unified background-error notices. `tray_i18n` and the notice titles are generated at compile time by `build.rs` from the locale JSON files. | |
| `managers/history.rs` | SQLite history (`history.db` via `rusqlite` bundled, `rusqlite_migration`). | 2.6. |
| `portable.rs` | Portable-mode detection (marker file `portable` beside the executable, `Data/` directory), HF cache redirection. | |
| `autostart.rs`, `signal_handle.rs`, `memory.rs`, `webkit_renderer.rs`, `system_languages.rs`, `utils.rs`, `helpers/clamshell.rs`, `apple_intelligence.rs` | Platform helpers. | |
| `commands/{audio,history,models,transcription}.rs`, `commands/mod.rs` | Tauri commands that are not `change_*_setting`. | |

### 2.2 Frontend (`src/`)

- `main.tsx`, `App.tsx` (onboarding flow, `renderSettingsContent`, sidebar section state), `bindings.ts` (generated).
- `components/Sidebar.tsx`: `SECTIONS_CONFIG` record (general, history, models, advanced, postprocessing, debug, about); `SidebarSection` is
  `keyof typeof SECTIONS_CONFIG`.
- `components/settings/*`: one component per setting plus section folders (`general`, `advanced`, `models`, `history`, `post-processing`, `debug`, `about`).
- `components/model-selector/*` (footer/header selector) and `components/settings/models/*` (full model table), `components/shared/modelTable/*` (uses `@handy-computer/models`).
- Stores (Zustand): `stores/settingsStore.ts` (settings + per-key updater map), `stores/modelStore.ts` (models, downloads, events), `stores/noticeStore.ts`, `stores/transcriptionJobsStore.ts`.
- `hooks/useSettings.ts`, `hooks/useModelCatalog.ts`, `hooks/useLanguageDetector.ts`, etc.
- `i18n/` (29 locales: ar bg ca cs da de en es fr he hi hu hy id it ja ko ne nl pl pt ru sv th tr uk vi zh zh-TW + en), `overlay/` (separate overlay window entry), `lib/notices.ts`.

### 2.3 Data flow: audio to text to paste

1. Shortcut (or CLI flag / SIGUSR2 via `signal_handle::send_transcription_input`) reaches `TranscriptionCoordinator`, which calls
   `TranscribeAction::start` (`actions.rs:517`).
2. `start`: `tm.initiate_model_load(true)` (`transcription.rs:698`) loads `settings.selected_model` on a background thread;
   `rm.preload_vad()`; refuses to open the microphone if no model is selected or loadable (538-556); picks a `VadPolicy` from the
   model's advertised `supports_streaming`; may start a live decode (`tm.start_stream()`, 595); shows the overlay;
   `rm.try_start_recording()` (621).
3. Microphone: `handy-recorder` yields 16 kHz mono f32 frames in VAD-sized chunks; `CaptureVad` (Silero 32 ms or Earshot 16 ms
   frames, wrapped by `SmoothedVad` with 450 ms pre-roll, 60 ms onset, 450 ms offline / 1650 ms streaming hangover) drops
   silence; frames are also pushed to `StreamRouter::feed` for live decode.
4. `stop` (700): `rm.stop_recording()` returns `Vec<f32>`; the WAV is saved concurrently to `<data>/recordings/handy-<ts>.wav`
   (`actions.rs:777`); then `tm.transcribe_recording(samples)` (790; defined `transcription.rs:986`).
5. `transcribe_recording` -> `finalize_live` (live result, if any) -> `complete` (994) -> `decode_batch` (1063) ->
   `batch_context` (language plan, run setup) -> `transcribe_cpp` (1167) -> either `ChunkedDecode::decode_clip`
   (`transcription/chunked.rs:81`) or `run_batch` (1210) -> `self.engine.transcribe_since(mark, pcm, run_options)` (1218) ->
   IPC to the worker -> `transcribe_cpp::Transcript`.
6. `finish_text` (1262) applies filler-word removal, custom-word correction, Chinese script conversion; then back in `actions.rs`:
   `process_transcription_output` (458) optionally calls the LLM (`post_process_transcription`, 221, bounded by `POST_PROCESS_TIMEOUT` = 60 s, `actions.rs:106`), `HistoryManager::save_entry`, `transcription_hook::apply` (877), then a dedicated `paste` thread calls
   `utils::paste` -> `clipboard::paste` (902).
7. `FinishGuard` (actions.rs, dropped at the end of the spawned task) resets tray/overlay and calls `notify_processing_finished`.

### 2.4 Threading and process model

- **Processes.** The GUI process, plus **at most one** transcription worker holding a model, plus (transiently) a model-less worker to list
  compute devices. The worker is the same executable with `--transcribe-worker [--cpu-only]` (`engine_supervisor/mod.rs`,
  `supervisor.rs:1177-1186`); on Linux it runs from `/proc/self/exe`; on Windows with `CREATE_NO_WINDOW`. Protocol: framed
  `[u32 len][json][u32 len][pcm f32 LE]` over stdin/stdout (`protocol.rs`), strict request/response. Requests: `Hello`, `Load`,
  `Run`, `StreamBegin`, `Feed`, `Finalize`, `StreamReset`. The worker exits when the parent's stdin closes.
- **Crash/hang/GPU fallback.** Deadlines differ for GPU and CPU (`GPU_DEADLINES`, `supervisor.rs:68`). A crash or hang on a GPU
  worker is retried once in a `--cpu-only` worker; a backend error is first retried on the GPU, then the GPU is marked unavailable
  (`Shared::mark_gpu_unavailable`, `supervisor.rs:299`) until the user changes the accelerator (`retry_gpu`). Fault injection via
  `HANDY_WORKER_FAULT*` (debug only).
- **Threads in the GUI process.** Tauri main/event loop; coordinator thread; per-recording stream worker thread
  (`run_stream_worker`, `transcription.rs:842`); model-load thread (`initiate_model_load`); idle-watcher thread (10 s poll,
  `transcription.rs:309-372`); paste thread; Tokio runtime for post-processing, downloads and the hook; audio capture callback
  threads from `cpal` inside `handy-recorder`.
- **Model lifecycle.** `ModelUnloadTimeout` (settings.rs:150): `Never`, `Immediately`, `Min2`, `Min5` (default), `Min10`, `Min15`,
  `Hour1`, `Sec15` (debug). Idle watcher unloads after the limit; `Immediately` unloads after each transcription
  (`maybe_unload_immediately`, 504). Unloading terminates the worker process, returning all CPU/GPU memory.
- **GPU/CPU selection.** `TranscribeAcceleratorSetting` { Auto, Cpu, Gpu } plus `transcribe_gpu_device: Option<String>` (stable device
  key). `load_model_with_device` (528) resolves them into `(Backend, DeviceSelector)` at load time; `Gpu` without a device is
  normalised to `Auto` by migration. Cargo features: Windows x86_64 and Linux `dynamic-backends` + `vulkan`; Windows ARM64
  static CPU only; macOS ARM64 `metal`; macOS x86_64 CPU only (`Cargo.toml` target tables).

### 2.5 Tauri configuration and permissions

Working-tree `tauri.conf.json` unless noted.

- `app.security.csp: null` (no Content-Security-Policy).
- `app.security.assetProtocol`: `enable: true`, `scope.allow: ["**"]`, `requireLiteralLeadingDot: false`. Combined with `tauri` feature
  `protocol-asset`, the webview can load **any local file** through `asset://`. Used by `HistorySettings.tsx:260`
  (`convertFileSrc(path, "asset")`) for audio playback.
- `app.windows: []` (windows are created in Rust), `macOSPrivateApi: true`.
- `capabilities/default.json` (windows `main` and `recording_overlay`): `core:default`, `opener:default`, `store:default`,
  `updater:default`, `process:default` (includes restart/exit), `dialog:default`, `global-shortcut:allow-{is-registered,register,unregister,unregister-all}`,
  `macos-permissions:default`, `fs:read-files`, `fs:allow-resource-read-recursive`, and `fs:scope` allow `$APPDATA` and `$APPDATA/**/*`.
- `capabilities/desktop.json` (window `main`, desktop platforms): `autostart:default`, `global-shortcut:default`, `updater:default`
  (several duplicates). **In the WIP tree the updater plugin is no longer registered in `lib.rs`, yet both capability files still
  grant `updater:default`** (works at build time because `tauri-plugin-updater` remains a Cargo dependency; runtime effect not verified).
- `fs:scope` limits reads to `$APPDATA`, but the asset protocol scope `**` is wider than that scope; they are independent mechanisms.
- Bundle: `resources/**/*` (tray icons, sounds, `default_settings.json`, `models/silero-vad-v6.2-F32.gguf`), Linux deb/rpm/AppImage map
  `transcribe-libs` to `/usr/lib/Handy` (`/usr/lib` for AppImage), `tauri.windows.conf.json` stages `transcribe-libs` beside the exe.
  HEAD also had `signCommand` (Azure Trusted Signing: account `CJ-Signing`, profile `cjpais-dev`) and an updater pubkey and endpoint; both are removed in the WIP tree.
- `src-tauri/resources/default_settings.json` exists but is **not referenced** by any Rust, TS or build file found (grep); defaults come
  from `settings::get_default_settings()`. **(inferred: dead file)**

### 2.6 Persistence locations

| Data | Location (non-portable) | Portable | Code |
|---|---|---|---|
| Settings | Tauri store `settings_store.json` under the app data dir (`SETTINGS_STORE_PATH`, `settings.rs:957`); single key `"settings"` | `<exe dir>/Data/settings_store.json` via `portable::store_path` | `get_settings` (1130), `write_settings` |
| Models | `<app data>/models/` (`ModelManager::new`, `model.rs:883`) plus **shared HF cache** (`hf_hub::Cache::from_env()`, `model.rs:319`; default `~/.cache/huggingface/hub` **(inferred from hf-hub defaults)**) | `Data/models`, and `HF_HOME` is set to `Data/huggingface` (`portable.rs`); the pre-portable HF home is also scanned | `hf_caches()` (318) |
| History DB + recordings | `<app data>/history.db`, `<app data>/recordings/` | `Data/...` | `HistoryManager::new` (`history.rs:103-105`) |
| Logs | `tauri_plugin_log` `LogDir`, file name `handy` (HEAD) / `bolai` (WIP), 500 kB, `KeepOne` rotation | `Data/logs` | `lib.rs:875-884` |
| WebView data | OS default per identifier **(inferred)** | `Data/webview` | `lib.rs:1027` |
| User hook | `<app data>/hooks/transcription` | `Data/hooks/...` | `transcription_hook.rs:19` |

Directory name = the Tauri `identifier` on all platforms **(inferred from Tauri path resolution; README.md documents `com.pais.handy` for macOS, Windows `%APPDATA%\com.pais.handy\` and Linux `~/.config/com.pais.handy/`)**.

History schema (`managers/history.rs:20-60`): table `transcription_history` created by migration 1, then three `ALTER TABLE` migrations
(`post_processed_text`, `post_process_prompt`, `post_process_requested`): four `M::up` entries in total (counted by grep). Migrations use `rusqlite_migration` over `PRAGMA user_version`, and a
legacy-conversion step handles the old `_sqlx_migrations` table written by `tauri-plugin-sql`.

### 2.7 i18n

- 29 locale folders under `src/i18n/locales/<code>/translation.json`; auto-discovered with `import.meta.glob` (`i18n/index.ts:13`),
  metadata in `i18n/languages.ts` (a missing entry logs a warning and falls back to the raw code).
- `bun run check:translations` (`scripts/check-translations.ts`) compares every locale against `en` and `process.exit(1)` on missing or
  extra keys; run in CI by `code-quality.yml`.
- ESLint rule `i18next/no-literal-string` (`eslint.config.js:20`) forbids literal strings in JSX.
- `build.rs` generates `TrayStrings` and notice-title tables from the same JSON (`tray_i18n.rs`): keys named `errors.<name>Title` become `strings.<name>_title`.
- `en/translation.json` contains 34 occurrences of the word "Handy" (user-visible product name).

### 2.8 Updater

HEAD: `tauri-plugin-updater`, endpoint `https://github.com/cjpais/Handy/releases/latest/download/latest.json`, minisign pubkey in config,
`createUpdaterArtifacts: true`. Frontend `components/update-checker/UpdateChecker.tsx` calls `check()` (lines 85, 136) and
`downloadAndInstall`, gated by `settings.update_checks_enabled && updateChecksLocked === false` (line 43). The backend gate is
`settings::update_checks_forced_disabled()` (true when `HANDY_DISABLE_UPDATER` is set, or when a Linux build cannot self-install).
`portableInstaller.ts` picks the Windows setup `.exe` URL out of `latest.json` for portable users (fallback
`https://github.com/cjpais/Handy/releases/latest`, line 12). WIP: updater plugin unregistered, config removed,
`BOLAI_UPDATER_AVAILABLE = false` forces the lock on (`settings.rs`), `update_checks_enabled` still persists as a user setting.

---

## 3. Reusable components (and what must stay untouched)

### 3.1 Safe to extend

| Component | Where | Why it is reusable for a universal model/runtime registry |
|---|---|---|
| `ModelInfo` | `managers/model.rs:45` | Already the single frontend DTO (`specta::Type`). Adding fields with a safe default (for example `runtime: String`, `endpoint_label`, `requires_download`) is additive; the rest of the UI keys off `id`, `is_downloaded`, `supports_*`. Every constructor must be updated (about 8 sites: the 5 legacy literals at `model.rs:908-1058`, `render_model_info` 190, the two discovery functions). |
| `ModelSource` | `model.rs:28` | Enum with `Url`, `HuggingFace`, `Local`. New variants (for example `External { runtime, endpoint }`) are possible but touch `get_model_path`, `delete_model`, `update_download_status`, `download_model` matches and the frontend (`lib/models/retired.ts:13` tests `"HuggingFace" in model.source`). |
| `ModelManager` registry + `rescan_local_models` | `model.rs:1096-1198` | The additive-merge discipline (only insert new ids; existing entries keep runtime-probed capabilities) is exactly what a multi-runtime registry needs. `models-updated` event already refreshes the UI. |
| `GgufHeaderProber`, `parse_header`, `CapabilityProbe` | `managers/model_capabilities.rs`, `managers/gguf_meta.rs` | Pure header parsing (64 KiB), no native code. Usable to classify GGUFs found in an arbitrary folder (transcribe-cpp architectures only; LLM GGUFs are rejected by `Compatibility`). |
| Catalogue machinery | `catalog/mod.rs` | Descriptor/quant/mirror model with SHA-256 pinning is a good template for a signed BOL AI manifest. Currently tied to `handy-computer/*` HF repos and `blob.handy.computer`. |
| Download stack | `managers/model.rs:1817-2330`, `model/download.rs` | Resumable, cancellable, stall-detecting, hash-verifying; reusable for any HTTP-sourced artefact. |
| `AppSettings` + store plumbing | `settings.rs` | Cheap additive fields (4d). |
| `PostProcessProvider` list | `settings.rs:110, 731-829` | Add a built-in "Local (llama-server)" provider next to `custom`; `ensure_post_process_defaults` (890) back-fills it into existing stores. |
| `llm_client` | `llm_client.rs` | Already protocol-pluggable (`PostProcessApiFormat`). Could also host a future OpenAI-compatible **audio transcription** call (not present today). |
| `notices::raise` | `notices.rs` | The sanctioned way to report background failures (AGENTS.md "Error notices"). |
| `transcription_hook` | `transcription_hook.rs` | An existing, documented user extension point for text rewriting. |
| Sidebar `SECTIONS_CONFIG` + `renderSettingsContent` | `components/Sidebar.tsx`, `App.tsx` | Add sections declaratively. |

### 3.2 Must stay untouched (or only wrapped)

| Component | Reason |
|---|---|
| `engine_supervisor/*` (`EngineSupervisor`, worker, protocol) | Carefully tuned crash/hang/GPU-fallback logic with 20+ tests and fault injection; the parent/worker pair must be the same binary so the protocol and backend libraries agree (`worker_exe`, `supervisor.rs:1444`). Wrap it; do not generalise it into a multi-runtime supervisor. |
| `TranscriptionCoordinator` and `ShortcutAction` plumbing | Encodes many field-found races (X11 auto-repeat, busy presses, release grace). Independent of the engine. |
| `managers/audio.rs`, `audio_toolkit/audio/sink*`, VAD | Tied to `handy-recorder` and to VAD policies derived from `supports_streaming`. Independent of the engine; keep as the single audio front end for every backend. |
| `paste_tx/*`, `clipboard.rs`, `secure_input.rs` | Platform-specific and fragile. |
| `settings::apply_settings_migrations` ordering | Several migrations depend on each other (comments at 1255-1262). Append, never reorder. |
| `tauri-specta` registration pattern | Bindings are generated, not hand-edited (section 4d). |
| `portable.rs` | Behaviour is relied on by the NSIS installer; change the marker string only together with `installer.nsi` (already done in the WIP tree). |

---

## 4. Integration points

### 4a. Where a transcription request reaches the engine, and what an external STT backend must replace

Single owner: `TranscriptionManager` (`managers/transcription.rs:245`), field `engine: EngineSupervisor` (248), constructed at line 286
(`EngineSupervisor::new(!transcribe_gpu_disabled_for_host())`) and created once in `lib.rs:212` (`initialize_core_logic`) and `lib.rs:988` (headless path).

Every call into the engine from the application layer:

| # | File : function : line | Engine call | Purpose |
|---|---|---|---|
| 1 | `managers/transcription.rs` `load_model_with_device` : 619-631 | `self.engine.load(LoadSpec { path, backend, device })` returns `LoadedInfo` | Load. Needs `ModelInfo.is_downloaded` and `ModelManager::get_model_path` (a `PathBuf`). Capabilities are then copied back with `set_runtime_capabilities` (637). |
| 2 | same file `begin_unload` : 469 | `self.engine.unload()` | Unload; also unloads the language detector. |
| 3 | `run_batch` : 1210-1232, call at 1218 | `self.engine.transcribe_since(mark, pcm, run_options)` returns `Transcript` | **The batch transcription call.** All batch, chunked, file and retry runs end here. |
| 4 | `managers/transcription/live.rs:191` | `tm.engine.start_stream(...)` | Live streaming preview and long-form chunk decoding (`LiveSession::begin`, `live.rs:39,156`). |
| 5 | `cancel_transcription` : 966; `decode_batch` : 1066; `live.rs:66`; `job.rs:89` | `engine.cancel()` / `engine.cancel_mark()` | Cancellation. |
| 6 | `is_model_loaded` : 381; `forget_model_if_engine_dropped` : 403; `current_backend` : 778; `run_stream_worker` : 867; `batch_context` : 1082 | `engine.loaded()` returns `Option<LoadedInfo>` | Source of truth for run-path capabilities (`LoadedInfo.capabilities`, `arch`, `variant`, `backend`, `device`). |
| 7 | `report_compute_devices` : 1856; `describe_compute_devices` : 1874; `gpu_device_options` : 1967 | `engine.devices()` | Accelerator UI (`get_available_accelerators`, line 1992). |
| 8 | `retry_transcribe_gpu` : 394 | `engine.retry_gpu` | Accelerator change. |

Callers above the manager (the **public** surface a backend abstraction must preserve):

- `TranscribeAction::start` (`actions.rs:517`): `tm.initiate_model_load(true)` (529), `tm.is_model_loaded()` (540), `tm.start_stream()` (595).
- `TranscribeAction::stop` (`actions.rs:700`): `tm.transcribe_recording(samples)` (790).
- `TranscriptionManager::transcribe` (980): history retry and the headless CLI (`lib.rs:615`).
- `transcribe_in_chunks` (`transcription/job.rs:38`): file jobs from `transcription_jobs.rs:318`.
- `switch_active_model` (`commands/models.rs:151`): `tm.load_model(model_id)`.

What a pluggable external STT backend would have to **replace or wrap**:

1. **Introduce a backend trait** (names illustrative) at the `engine` field: `load(&ModelInfo) -> LoadedInfo-like`, `unload`, `loaded`,
   `transcribe(pcm, options) -> Transcript-like`, `start_stream`, `cancel`, `devices`. Keep `EngineSupervisor` as the first implementation
   unchanged. Minimum viable external backend: implement `transcribe` only (batch), report `supports_streaming = false`.
2. **Type coupling to remove or adapt.** The pipeline uses `transcribe_cpp` types directly: `RunOptions` (built by `run_setup`, 1332,
   including language, translate task, vocabulary), `Transcript` (consumed by `join_chunks`, 1412, and `agreed_language`, 1424), `Capabilities`
   inside `LoadedInfo`, `StreamOptions`/`StreamUpdate`/`StreamText` (protocol.rs). An external backend needs either adapter structs
   (recommended) or a neutral `SttRequest`/`SttResult` pair that `engine_error` (1401) and `finish_text` (1262) accept.
3. **Model path assumption.** Entry 1 requires an on-disk path. For an HTTP/loopback backend there is none; `ModelInfo.is_downloaded` and
   `get_model_path` need a "no file required" notion, or a synthetic always-present entry.
4. **Capability gating.** `actions.rs:569-586` decides VAD policy and streaming from `ModelInfo.supports_streaming`; language planning
   (`language_plan`, 1107, `language_detection::plan_for`) uses `ModelInfo.supported_languages`/`supports_language_detection`.
   An external model entry must fill these honestly or the app will force a language (`effective_language`, `model.rs:251`).
5. **Where to attach with the least blast radius:** `run_batch` (1210) for batch and `LiveSession::begin` (`live.rs:39`) for streaming; chunking
   (`batch_decode` policy, `transcription/policy.rs`) is decided from `ModelTraits::of(&info)` and will chunk external audio too, which is
   usually desirable (bounded request size).
6. **Privacy note.** Today no audio leaves the process (worker is local). An external backend must make network use explicit; no code path
   currently sends audio anywhere (policy requirement from `.agent-policy`).

### 4b. How the selected model is stored and how `ModelInfo` reaches the frontend

- Storage: `AppSettings.selected_model: String` (`settings.rs:439`, default `""` at 1024; serde default via `default_model()`, 577).
  Value is the **registry id**: legacy short ids (`small`, `medium`, `turbo`, `large`, `breeze-asr`), catalogue ids (for example
  `parakeet-unified-en-0.6b`, i.e. `ModelDescriptor.id`), alternate-quant ids `"{repo_id}/{filename}"`, custom ids = filename stem.
- Selection: frontend `modelStore.selectModel` -> `commands.setActiveModel` -> `commands::models::set_active_model` (`commands/models.rs:221`)
  -> `switch_active_model` (151): `ensure_model_unlocked`, `try_start_loading` guard, existence + `is_downloaded` checks, write setting, then
  `tm.load_model`; on failure the old selection is restored and `notices::raise` is called. The tray menu (`lib.rs:339-357`,
  `model_select:<id>`) uses the same function. Startup self-heal: `auto_select_model_if_needed` (`model.rs:1448`) clears a selection whose files vanished and, after
  onboarding, picks the first downloaded model in ranked order.
- Delivery to the frontend: commands `get_available_models`, `get_model_info`, `get_current_model`, `get_transcription_model_status`,
  `is_model_loading`, `rescan_local_models`, `download_model`, `delete_model`, `cancel_download`, `get_retired_models`
  (`lib.rs:775-788`). `ModelInfo` derives `specta::Type`, so it appears in `src/bindings.ts`.
- Events (plain `app.emit`, string names, **not** typed specta events): `models-updated` (`model.rs:1196, 2507`), `model-state-changed`
  (payload `ModelStateEvent` {event_type: `loading_started|loading_completed|loading_failed|unloaded|selection_changed`, model_id, model_name, error};
  `transcription.rs:58`), `model-download-progress`, `model-download-complete`, `model-download-failed`, `model-download-cancelled`,
  `model-verification-started/completed`, `model-deleted`. Frontend: `stores/modelStore.ts:264-347` listens and calls `loadModels()` / `loadCurrentModel()`;
  `ModelSelector.tsx:77,105`, `RecordingOverlay.tsx:184` and `settingsStore.ts:705` listen to `model-state-changed`.
- Typed specta events (registered at `lib.rs:825-833`): `HistoryUpdatePayload`, `TranscriptionJob`, `StreamTextEvent`, `StreamPhaseEvent`,
  `RecordingStateEvent`, `TranscriptionCompleteEvent`, `NoticesChanged`.
- **Consequence for BOL AI:** a new registry source only has to insert `ModelInfo` values into `available_models` and emit `models-updated`;
  the existing frontend refreshes itself.

### 4c. How custom and local models are discovered today, and what stops an arbitrary folder

Discovery runs at `ModelManager::new` (`model.rs:1067-1073`) and on `rescan_local_models` (1160), both **additive**.

1. `discover_custom_transcribe_models(models_dir, ...)` (`model.rs:1512`): `fs::read_dir` of `<app data>/models/` only, **non-recursive**, regular
   files only, skips dot-files, accepts only suffix `.bin` (legacy GGML) or `.gguf`; skips filenames already used by predefined entries or the language
   detector; a file matching a catalogue quant surfaces as that catalogue model; otherwise an anonymous entry: id = file stem, display name from GGUF
   metadata or title-cased stem, `ModelSource::Local`, `is_custom: true`, description "Not officially supported", scores 0.0. `.bin` files get no header probe.
2. `discover_hf_cache_models` / `_in` (1676, 1685): every `hf_caches()` root, folders `models--*`, `snapshots/<rev>/*.gguf`; id `"{org}/{repo}/{file}"`;
   **only architectures `GgufHeaderProber` reports as `Compatibility::Compatible`** are listed (so LLM GGUFs in the same cache are ignored).
3. Catalogue seed (`seed_catalog_models`, 1124) from the embedded `catalog.json`.

What stops registering an arbitrary folder:

- There is **no setting or command that adds a path**. The only user-controlled discovery inputs are "drop a file into the app's `models` directory"
  and "have it in the HF cache". `get_app_dir_path` / `open_app_data_dir` only help the user find that directory.
- Discovery is flat and extension-bound (`.bin`, `.gguf`); directory-style models (ONNX bundles, Cactus, NeMo, faster-whisper folders) are invisible.
- Registration implies a runnable `transcribe-cpp` GGUF; anything else would be listed but fail at `engine.load`. There is no runtime/format field to route elsewhere.
- Path resolution (`get_model_path`, 2510) hard-wires `models_dir.join(filename)` or the HF cache, so an out-of-tree file cannot be referenced even if a `ModelInfo` were synthesised.
- `delete_model` (2371) deletes by the same assumptions and, for HF-sourced entries, from **every** HF cache (see 5, item 7).
- Retired models: five legacy ONNX ids (`RETIRED_ONNX_MODELS`, `model.rs:778`) are listed so the UI can offer replacements; they cannot load.

### 4d. How a new Tauri command and a new settings field are added

**New command** (project convention in `AGENTS.md` and observed code):

1. Write `#[tauri::command] #[specta::specta] pub fn/async fn name(app: AppHandle, ...) -> Result<_, String>`. Inputs/outputs must derive `serde` + `specta::Type`.
2. Register it in `collect_commands![...]` at `lib.rs:689-833`. If it is missing there it is not callable and not in `bindings.ts`.
3. New typed events go into `collect_events![...]` (`lib.rs:825-833`) and `derive(tauri_specta::Event)`; untyped events are plain `emit` and need a manual `listen` string on the frontend.
4. Settings-changing commands live by convention in `shortcut/mod.rs` as `change_<field>_setting`, read-modify-write through `settings::get_settings`/`write_settings`,
   and emit `settings-changed` (see `change_update_checks_setting`, `mod.rs:849-870`).
5. `src/bindings.ts` is **committed** (`git ls-files` lists it) and **generated by tauri-specta only in debug builds**: `lib.rs:835-841`
   (`#[cfg(debug_assertions)] specta_builder.export(Typescript::default().bigint(BigIntExportBehavior::Number), "../src/bindings.ts")`).
   It regenerates **every time a debug build of the app starts** (`bun run tauri dev` or running the debug binary), before the window is created; it is **not**
   regenerated by `bun run build`, `cargo check`, `cargo test` or release builds. Never hand-edit it; commit the regenerated file with the Rust change. Frontend type-checking (`tsc`) fails until it is regenerated.
6. Frontend wiring for a setting: add a key to `settingUpdaters` in `stores/settingsStore.ts:88+` mapping the key to `commands.changeXxxSetting(value)`;
   `updateSetting(key, value)` (line ~351) looks it up.

**New settings field (backwards compatible):**

1. Add the field to `AppSettings` (`settings.rs:400`) with `#[serde(default)]` or `#[serde(default = "fn")]`, and to the literal in `get_default_settings()` (`settings.rs:959`, struct built from line 1011) and to `impl Default` (1082).
2. Because the struct carries a container-level `#[serde(default)]` (documented at lines 388-399), a stored object missing the key deserialises to the default; a stored object with an invalid value is repaired by `salvage_settings` (1183), which keeps every valid field and drops only the bad one (issue #1619 in comments).
3. Migrations: `apply_settings_migrations` (1216) runs on every `get_settings` call and persists the result; style is "run only while the new key is absent in the raw JSON" or numbered by `settings_schema_version` (`CURRENT_SETTINGS_SCHEMA_VERSION = 3`, line 581). Bump the constant and add an `if stored_schema_version < N` block only for *transforming* migrations; plain additions need none.
4. Unknown extra keys in the stored object are ignored by serde (no `deny_unknown_fields` seen), so downgrades do not fail **(inferred from absence of the attribute; verified by reading the struct attributes only)**.
5. Collection-valued settings that need backfilling (providers, keys, models) use an `ensure_*_defaults` function called from `get_settings` (1171); copy that pattern for a runtime/endpoint registry.
6. Secrets: API keys are stored in the same JSON store inside `SecretMap` (settings.rs, near line 360-390; custom `Debug` that redacts, **plain text on disk** **(inferred: serialised as ordinary strings)**).

### 4e. Registering settings UI sections, routes and i18n keys

- There is **no router**. `App.tsx` holds `currentSection` state (`useState<SidebarSection>("general")`) and `renderSettingsContent` (App.tsx ~50-77) maps it to a component.
- Add a section: (1) create the component under `src/components/settings/<name>/` and export from `components/settings/index.ts`; (2) add an entry to `SECTIONS_CONFIG` in
  `src/components/Sidebar.tsx` with `labelKey`, `icon` (lucide or custom), `component`, and `enabled(settings)` predicate (as `postprocessing` does with `post_process_enabled`);
  the `SidebarSection` type updates itself. Sections that need handlers from `App` are special-cased in `renderSettingsContent` with `component: null` (as `debug`); `models` is also special-cased to receive `onChangeLanguages`.
- Add a single setting to an existing page: create a component, export it from `components/settings/index.ts`, mount it in the relevant page (`general/GeneralSettings.tsx`, `advanced/AdvancedSettings.tsx`).
- i18n for a new key: (1) add to `src/i18n/locales/en/translation.json` (source of truth); (2) add the same key path to **all 28 other locales** (`ar bg ca cs da de es fr he hi hu hy id it ja ko ne nl pl pt ru sv th tr uk vi zh zh-TW`);
  `bun run check:translations` fails otherwise (it compares each locale with `en`, both missing and extra keys); (3) use `t('key.path')`; ESLint (`i18next/no-literal-string`) rejects literals in JSX. A sidebar label key is `sidebar.<name>`.
  Notice titles must end in `Title` (`errors.<name>Title`) so `build.rs` generates the tray string. New locale folders also need an entry in `i18n/languages.ts`.

### 4f. Post-processing LLM client: endpoint selection and local llama-server

- Provider list: `AppSettings.post_process_providers` (defaults `settings.rs:731-829`): `openai`, `zai`, `openrouter`, `anthropic`, `groq`, `cerebras`, (macOS ARM64) `apple_intelligence`,
  `bedrock_mantle`, and **`custom`** (last). Only `custom` has `allow_base_url_edit: true`; `change_post_process_base_url_setting` (`shortcut/mod.rs:1143`) rejects every other id and performs **no URL validation** (any scheme/host).
  `custom` default base URL is `http://localhost:11434/v1` (Ollama).
- Selection: `settings.active_post_process_provider()` (`settings.rs:1099`) uses `post_process_provider_id`; model = `post_process_models[provider.id]`; key = `post_process_api_keys[provider.id]`
  (`actions.rs:230-289`). `disable_reasoning` is requested for `custom` and `openrouter` (`actions.rs:294`).
- Protocols: `PostProcessApiFormat::OpenAi` (`POST {base}/chat/completions`, `llm_client.rs:419-420`) and `Anthropic` (`POST {base}/messages`, 564). Model listing: `GET {base}/models` (`fetch_models`, 624-629).
  Structured output (JSON schema) only when `supports_structured_output` (false for `custom`), otherwise legacy prompt with `${output}` substitution (`actions.rs:413-423`).
- Authentication: the `Authorization: Bearer` header is added **only if the key is non-empty** (`build_headers`, 184+), so keyless local servers work.
- **Can it point at a local llama-server on 127.0.0.1? Yes, with no code change:** set the custom provider's base URL to `http://127.0.0.1:<port>/v1`, pick OpenAI format, leave the key empty, choose a model name (llama-server largely ignores it). Existing unit tests already use `127.0.0.1` listeners.
  Caveats: reqwest honours system proxy environment variables by default **(inferred; the client builder in `shared_client`, 241+, sets no `no_proxy`)**, so loopback traffic may be proxied on some machines; post-processing has a hard timeout (`POST_PROCESS_TIMEOUT` in `actions.rs`); the post-processing sidebar section is shown only when `post_process_enabled` is true.
- WIP: `Referer` header removed and `User-Agent` set to `BOLAI/1.0`, `X-Title: BOL AI` (HEAD sent `https://github.com/cjpais/Handy`).

---

## 5. Identity and coexistence risks

"HEAD" = Handy 0.10.2 as committed. "WIP" = uncommitted working tree at audit time. "Collide?" = could clash with an installed Handy on the same machine/user if the value were unchanged.

| # | Item | File : line | Affects | HEAD | WIP | Collide? |
|---|---|---|---|---|---|---|
| 1 | Tauri `identifier` | `tauri.conf.json:6` | App-data, config, local-data, log and WebView directories; store file location; macOS bundle id and TCC (Accessibility/Microphone) grants; installer `$APPDATA\${BUNDLEID}` / `$LOCALAPPDATA\${BUNDLEID}` cleanup; single-instance key **(inferred)**; `README.md:326-339`, `BUILD.md:144-145` documentation | `com.pais.handy` | `com.bolai.desktop` | **Yes at HEAD** (shared settings, models, history DB, hooks; uninstalling either would delete the other's data). Resolved in WIP. |
| 2 | NSIS uninstaller data deletion | `nsis/installer.nsi:983-985` | `RmDir /r "$APPDATA\${BUNDLEID}"` and `"$LOCALAPPDATA\${BUNDLEID}"` when the user ticks "delete app data" | Handy's data | BOL AI's data | Only via identifier (row 1). |
| 3 | Process image name kill | `installer.nsi:732, 884` (`CheckIfAppIsRunning "${MAINBINARYNAME}.exe" "${PRODUCTNAME}"`) | Installer/uninstaller checks for, and (via Tauri's `utils.nsh`, not in repo) stops, the process named `<mainBinaryName>.exe` **(inferred behaviour; macro body not in repository)** | `handy.exe` | `bolai.exe` (`mainBinaryName` set) | **Yes at HEAD**: installing or uninstalling one would close the other. Also, the worker child is the same image, so it matches too. |
| 4 | Single-instance plugin | `lib.rs:912-932` (`tauri_plugin_single_instance::init`) | Second launch forwards args and exits. The plugin keys on the Tauri identifier (named mutex / window class on Windows, socket/D-Bus name elsewhere) **(inferred; plugin source is outside the repository)** | derived from `com.pais.handy` | derived from `com.bolai.desktop` | **Yes at HEAD** (Handy running would swallow a BOL AI launch and vice versa). |
| 5 | Executable / binary name | `Cargo.toml` `[[bin]]` (WIP), `tauri.conf.json:4` `mainBinaryName`, `main.rs`, `supervisor.rs:1177` (worker = `current_exe`) | Process name, install path, `default-run`, deb `/usr/bin/handy` | `handy` | `bolai` (package still `handy`, lib `handy_app_lib`) | Resolved in WIP; Cargo package name `handy` still appears in `CARGO_PKG_NAME`, `Cargo.lock`, Nix `pname`. |
| 6 | Log file name | `lib.rs:875-884` | `<log dir>/<file_name>.log` | `handy` | `bolai` | Only via identifier-derived log dir. |
| 7 | **Shared Hugging Face cache** | `managers/model.rs:318-330` (`hf_caches`, `Cache::from_env()`), `model.rs:2384-2393` (delete), `1676-1779` (discovery) | Non-portable BOL AI reads and writes `~/.cache/huggingface/hub` **(inferred default of hf-hub)**, the same place Handy (and other tools) use. Discovery will list any compatible GGUF found there; **`delete_model` hard-removes the file from every HF cache, including one shared with other apps** (code comment: "Per product decision ..."), so deleting a model in BOL AI deletes Handy's copy. Portable mode redirects `HF_HOME` to `Data/huggingface` (`portable.rs`). | shared | shared | **Yes, independent of identifier. Highest data-loss risk.** |
| 8 | Portable marker | `portable.rs` (string in `init` ~line 36 and `is_valid_portable_marker` ~line 126); `installer.nsi:597-604, 768-775` | Marker file `portable` beside the exe, magic string; `Data/` directory | `Handy Portable Mode` | `BOL AI Portable Mode` (Rust and NSIS updated together) | A Handy portable folder is no longer detected; the legacy-empty-marker upgrade path (`portable.rs` ~32-39) rewrites an empty `portable` + existing `Data/` as BOL AI's: acceptable but note it. |
| 9 | `productName` | `tauri.conf.json:3`; NSIS `PRODUCTNAME` (`installer.nsi:49`) | Install dir `$LOCALAPPDATA\${PRODUCTNAME}` (222, 229, 577), uninstall key `...\Uninstall\${PRODUCTNAME}` (`UNINSTKEY`, line 70), Start-menu/Desktop shortcuts, `HKCU\...\Run` value (967), macOS `.app` name, Linux package/desktop-entry names **(inferred)**, `MANUKEY = Software\${MANUFACTURER}` (manufacturer derived by Tauri; not set in config **(inferred)**) | `Handy` | `BOL AI` | **Yes at HEAD**; resolved in WIP. NSIS reinstall detection also loops HKLM uninstall keys matching `DisplayName`+`Publisher` (`installer.nsi:258-264`): harmless with distinct names. |
| 10 | Autostart entry | `autostart.rs` (`apply_autostart`), `lib.rs` plugin init (`MacosLauncher::LaunchAgent`), `installer.nsi:967` | Windows `HKCU\...\Run` value name, macOS launch agent / `SMAppService` main app, Linux autostart `.desktop` — all derived from the app name/bundle **(inferred for plugin naming)**. Uninstaller removes the Run value named `${PRODUCTNAME}`. | `Handy` | `BOL AI` | Resolved by row 9. |
| 11 | Linux library directory | `tauri.conf.json:55,67` (`/usr/lib/Handy`), AppImage `/usr/lib`, `build.rs:19` rpath `$ORIGIN/../lib/Handy:$ORIGIN/../lib`, `build.yml:577-622` | deb/rpm payload path and runtime library search path | `/usr/lib/Handy` | **unchanged** | **Yes**: installing both packages would overwrite `libtranscribe`/ggml files in the same directory. Not yet renamed. |
| 12 | `HANDY_*` environment variables | `settings.rs:1476` (`HANDY_DISABLE_UPDATER`), `main.rs:22` and `lib.rs` (`HANDY_KEEP_VULKAN_IMPLICIT_LAYERS`), `utils.rs` (`HANDY_GDK_BACKEND`, `HANDY_NO_GTK_LAYER_SHELL`), `lib.rs:669` (`HANDY_METAL_RESIDENCY`), `engine_supervisor/mod.rs` (`HANDY_TRANSCRIBE_WORKER_LOG`), `worker.rs` (`HANDY_WORKER_FAULT*`, debug), `transcription.rs:1001` (`HANDY_FORCE_TRANSCRIPTION_FAILURE`, debug), `actions.rs:640` (`HANDY_DEBUG_MIC_READY_DELAY_MS`, debug), tests (`HANDY_TEST_*`, `HANDY_TRANSCRIBE_WORKER_EXE`), CI/`build.rs` (`HANDY_VC_REDIST_DIRS`) | Behaviour toggles read from the user environment | `HANDY_*` | unchanged | Soft collision: a user's Handy settings (for example `HANDY_DISABLE_UPDATER`) silently affect BOL AI. Nix package also sets `HANDY_DISABLE_UPDATER`. |
| 13 | Hidden worker flags | `engine_supervisor/mod.rs` (`--transcribe-worker`, `--cpu-only`) | Child process command line | same | same | No collision (same-binary design). |
| 14 | Window labels / title | `lib.rs:1019` (`"main"`), `overlay.rs:439,494` (`"recording_overlay"`); title `Handy` (HEAD) / `BOL AI` | Per-process; no `FindWindow`/named mutex in Rust (grep) | `Handy` | `BOL AI` | None found. Window class names come from tao/Tauri (identifier-derived **(inferred)**). |
| 15 | Registry access in Rust | `commands/audio.rs:12-88`, `overlay.rs:319`, `tray.rs:197-200` | **Read-only** (microphone consent store, app theme). No registry writes by app code; only the installer writes. | | | None. |
| 16 | Temp and file names | `clipboard.rs:1163` (`handy-external-script-*.sh`), `actions.rs:777` / `history.rs:773` (`handy-<ts>.wav`), `tray.rs:966` | Cosmetic; files live under the per-identifier data dir or temp | | | None. |
| 17 | Network identity and endpoints | `catalog/mod.rs:36` (`MIRRORS`: `https://blob.handy.computer`), `managers/model.rs:916,947,977,1007,1038` (five legacy `ModelSource::Url` models on `blob.handy.computer`), `catalog.json` (HF repos `handy-computer/*`, revision-pinned), `tauri.conf.json` HEAD updater endpoint, `llm_client.rs` HEAD headers | Outbound traffic to the Handy maintainer's infrastructure; model supply chain dependent on an organisation BOL AI does not control | present | updater and LLM headers removed; model endpoints **remain** | Not a local collision; a supply-chain and privacy matter (section 6). |
| 18 | Frontend URLs and names | `components/settings/about/AboutSettings.tsx:34,74` (`handy.computer/donate`, `github.com/cjpais/Handy`), `components/onboarding/LinuxGuide.tsx:7` (`handy.computer/docs/linux`), `components/SecureInputWarning.tsx:10`, `components/update-checker/portableInstaller.ts:12`, `HandyTextLogo`/`HandyHand` icons, 34 "Handy" strings in `en/translation.json`, similar counts in other locales | User-visible branding and outbound links | present | `index.html` title only | None technically; brand and link hygiene. |
| 19 | Packaging and CI names | `flake.nix` (`pname = "handy"`, `programs.handy`, `services.handy`, homepage cjpais/Handy), `nix/module.nix`, `nix/hm-module.nix`, `build.yml` (`asset-prefix: handy`, `usr/bin/handy`, `Handy.AppImage`, `handy.exe`), `release.yml`/`pr-test-build.yml`/`build-test.yml` asset prefixes, `nix-check.yml` (Cachix cache `handy-computer`) | Build outputs, smoke tests, release asset names | `handy` | unchanged (protected workflows) | CI smoke tests will fail once the binary is `bolai` (they look for `handy`). |
| 20 | Windows code signing | HEAD `signCommand` (Azure Trusted Signing, `-a CJ-Signing -c cjpais-dev -d Handy`) | Would try to sign BOL AI builds under Handy's identity | present | removed | `build.yml` still installs `trusted-signing-cli` and passes Azure secrets when `sign-binaries` is true. |
| 21 | Windows App Paths / mic consent | `commands/audio.rs` | Reads `HKCU\...\CapabilityAccessManager\ConsentStore\microphone` which is keyed by executable path for desktop apps **(inferred)** | path | path | None (different path). |

Three most dangerous coexistence findings (for the report): (a) row 7 shared HF cache with hard-delete; (b) rows 3 and 4 (process-name kill and
single-instance key) at HEAD, now mitigated only in the uncommitted tree; (c) row 11 `/usr/lib/Handy` still hard-coded on Linux.

---

## 6. Limitations and risks of the existing design for BOL AI

1. **One engine family, one file format.** Registry, loader, capability probe, accelerator UI, VAD policy and long-form chunking all assume a `transcribe-cpp` GGUF model. ONNX, Cactus, NeMo, faster-whisper or remote engines cannot be represented (4a, 4c).
2. **Identity not yet abstracted.** The product name appears in code, strings, packaging, CI and URLs (section 5). There is no central "brand" constant; the rebrand is a scattered edit.
3. **Model registry mixes identity and location.** `ModelInfo.id` doubles as filename stem or `repo/file`; `get_model_path` re-derives paths from `filename`; deletion logic is path-based. Two runtimes with a same-named file would collide.
4. **Shared HF cache semantics** (5, row 7) are unsafe for a product that must coexist with other tools.
5. **Network dependencies on a third party.** Model catalogue (`handy-computer/*` HF repos, `blob.handy.computer` mirrors, npm `@handy-computer/models`) is owned by the Handy maintainer. BOL AI is "local-first", but first-run model download goes there unless re-pointed. Revisions are pinned and files SHA-256-verified (positive), but availability is not under BOL AI's control.
6. **Permissive webview.** CSP `null` plus asset scope `**` plus `process:default`, `opener:default`, `dialog:default`, `fs:read-files` means any XSS or injected remote content could read local files and restart/exit the app. `react-markdown` renders What's New content (`MarkdownContent.tsx`); the content is bundled, but any future remote content (model cards, docs) would widen the exposure.
7. **Secrets in plain JSON.** Post-processing API keys sit in `settings_store.json` **(inferred)**. A BOL AI endpoint registry should avoid adding more secrets to it (OS keychain preferable).
8. **Settings command sprawl.** About 55 `change_*_setting` commands in `shortcut/mod.rs` plus a mirrored `settingUpdaters` map; adding registry-related settings the same way adds boilerplate in four places (Rust command, `lib.rs` registration, `bindings.ts`, store map).
9. **Updater removed in WIP** but frontend and capabilities still reference it (`UpdateChecker.tsx`, `updater:default`). Behaviour of `check()` when the plugin is not registered was not verified.
10. **CI assumes upstream.** Workflows hard-code `handy` artefact names, sign with upstream secrets, use the upstream Cachix cache, and have no repository guard (section 8).
11. **Platform scope.** Cross-platform code paths (macOS Apple Intelligence Swift bridge, Linux GTK layer shell, Wayland workarounds, Nix) add maintenance cost if BOL AI targets only Windows.
12. **Single global active model.** One loaded model, one worker; no concurrent STT + TTS + LLM runtime manager. A universal runtime registry will need its own lifecycle manager (memory budget, idle unload per runtime) rather than extending `TranscriptionManager`'s single `current_model_id`.
13. **Worker model is tied to the app binary.** The supervisor requires `current_exe` to be the same build (`worker_exe`); third-party runtimes cannot reuse it without a separate supervisor.

---

## 7. Proposed changes at a high level (seams only)

1. **`SttBackend` seam in `TranscriptionManager`.** Replace the concrete `engine: EngineSupervisor` field (line 248) with a trait object or enum whose first implementation wraps `EngineSupervisor` unchanged. Scope: `load`, `unload`, `loaded`, `transcribe`, `start_stream` (optional), `cancel`, `devices`. Adapter types for `RunOptions`/`Transcript`/`LoadedInfo`.
2. **Registry fields on `ModelInfo`.** Add `runtime` (default `"transcribe-cpp"`), `location_kind` (file, folder, endpoint) and a stable `source_id`; keep `id` strings backwards compatible so `selected_model` in existing stores keeps resolving.
3. **Path-free "model reference".** Separate `get_model_path` (file-bound) from a new `resolve_model(model_id) -> ModelRef` so endpoint and folder models need no file.
4. **User-registered locations.** New settings (for example `model_sources: Vec<...>`) plus `commands::models::add_model_source/remove_model_source` and an extension of `rescan_local_models`; keep the additive-merge rule and the `models-updated` event.
5. **Make deletion explicit about ownership.** Never delete from the shared HF cache or from user-registered folders by default; tag entries `owned_by_app` and delete only those.
6. **Isolate the HF cache.** Point BOL AI's `HF_HOME`/cache at its own data directory (or make read-only sharing opt-in) to remove coexistence risk row 7.
7. **Local LLM seam.** Add a built-in "Local llama-server" provider (`127.0.0.1`, no key, OpenAI format) beside `custom`; validate scheme and warn on non-loopback hosts when "offline-only" is on.
8. **Settings UI.** Add a "Runtimes" or "Sources" section through `SECTIONS_CONFIG`; add keys to all 29 locales in the same change.
9. **Finish the identity pass.** Introduce one brand source of truth (constants for product name, binary, data-dir name, env prefix); rename `/usr/lib/Handy`, CI artefact names and Nix package; decide on `BOLAI_*` env prefix (keep reading `HANDY_*` only as a deprecated alias if at all).
10. **Tighten the webview.** Set a real CSP, narrow the asset scope to the recordings directory, trim `process:default`/`opener:default`, and drop `updater:default` while the updater is absent.
11. **Network policy.** Make every outbound destination (HF, mirrors, LLM endpoint) visible and disable-able; supply BOL AI's own catalogue manifest or vendor a pinned copy.
12. **CI.** Add `if: github.repository == '<owner>/<repo>'` guards to release and signing paths, parameterise artefact names, and remove upstream-only steps (Cachix, Azure) before any workflow is enabled for BOL AI. (Workflows are protected: change only with owner approval.)
13. **Git hygiene.** Rename `upstream` to something unmistakable or remove push rights, and add `origin` for the BOL AI repository, before anyone pushes.

---

## 8. GitHub workflows: publishing-risk table

Only remote: `upstream` = `https://github.com/cjpais/Handy.git` (fetch and push). No workflow uses `pull_request_target`. No workflow contains a
`github.repository` guard (the only occurrence is an API call inside `nix-check.yml:117`).

| Workflow | Trigger | Publishes / releases / signs | Secrets referenced | Could run on a fork or on BOL AI's own repo | Risk notes |
|---|---|---|---|---|---|
| `build-test.yml` | `workflow_dispatch` | Calls `build.yml` for 7 targets with `sign-binaries: true`, `upload-artifacts: true`, `asset-prefix: handy-test`, no `release-id`: signs and uploads Actions artefacts; no release **(inferred: tauri-action creates releases only when `tagName`/`releaseId` are non-empty)** | `secrets: inherit` (everything below) | Yes, manually | Needs Apple/Azure/Tauri secrets to sign; without them signing steps run with empty values and may fail. |
| `build.yml` | `workflow_call` only | Reusable build. `tauri-apps/tauri-action@v0` (line 450) with `GITHUB_TOKEN` (`contents: write`); uploads release assets when `release-id` is given; macOS certificate import and notarisation; Windows Azure Trusted Signing via `cargo install trusted-signing-cli` (network install); AppImage tooling downloaded with `curl` from `linuxdeploy/releases/continuous` (unpinned) | `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `KEYCHAIN_PASSWORD`, `APPLE_ID`, `APPLE_ID_PASSWORD`, `APPLE_PASSWORD`, `APPLE_TEAM_ID`, `AZURE_CLIENT_ID`, `AZURE_CLIENT_SECRET`, `AZURE_TENANT_ID`, `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, `GITHUB_TOKEN` | Only via callers | Hard-codes `handy` binary/package names in smoke tests (lines 577-642, 750-763): will fail after the rename. Asset-prefix default `handy`. |
| `code-quality.yml` | `workflow_dispatch`; `push` to `main`; `pull_request` (path-filtered to src, catalogue, scripts, configs, workflows) | None (lint/format/translations/catalogue/keyboard tests) | none | Yes, including fork PRs (no secrets needed) | Safe. Runs `bun run check:translations`, `check:model-languages`, `check:catalog`, `test:keyboard`, `lint`, `format:check`. |
| `main-build.yml` | `push` to `main` | Builds 7 targets, **signs** (`sign-binaries: true`), uploads artefacts (30 days) | `secrets: inherit` | Yes on any repository that pushes to `main` | The most likely accidental secret-using trigger. Does not create a release. |
| `nix-check.yml` | `workflow_dispatch`; `push` to `main` and `pull_request` (path-filtered) | Pushes build outputs to Cachix cache named `handy-computer` | `CACHIX_AUTH_TOKEN` | Yes; without the token the push cannot authenticate **(inferred)** | Pulls binary substitutes from and pushes to the upstream-named cache: trust and publishing surface. |
| `playwright.yml` | `workflow_dispatch`; `pull_request` (path-filtered) | Uploads a report artefact on failure | none | Yes | Needs `bunx playwright install chromium` (network). |
| `pr-test-build.yml` | `workflow_dispatch` with `pr_number` | Builds `refs/pull/<n>/merge` with **signing secrets** and `asset-prefix handy-pr-<n>`; posts a comment on the PR (`pull-requests: write`) | `secrets: inherit` | Yes, manually | Builds **untrusted PR code with signing secrets** if a maintainer dispatches it. Never run on foreign PRs. |
| `release.yml` | `workflow_dispatch` | Creates a **draft** GitHub release `v<version from tauri.conf.json>` with `generate_release_notes`, builds 7 targets signed, uploads assets with prefix `handy`; no auto-publish | `secrets: inherit` (all signing secrets) + `GITHUB_TOKEN` (`contents: write`) | Yes, in whichever repository it is dispatched | Draft only; a human must click publish. Version is read by `grep` from `tauri.conf.json`. Do not dispatch before identity, signing and artefact names are BOL AI's own. |
| `test.yml` | `workflow_dispatch`; `push` to `main` and `pull_request` (path `src-tauri/**`) | None (`cargo test` on `ubuntu-24.04`) | none | Yes | Installs apt packages and builds the whole native stack (Vulkan SDK headers, cmake). |

Also: `.github/FUNDING.yml` (upstream sponsorship) and `.github/copilot-instructions.md` (owner-added, untracked) exist. `.github/workflows` is protected: this audit only read it.

---

## 9. Existing test inventory

| Area | What exists | Where | Runnable offline **without** compiling the native engine? | Notes |
|---|---|---|---|---|
| Rust unit tests | About 383 `#[test]`/`#[tokio::test]` functions in 43 files. Largest: `audio_toolkit/text.rs` (44), `transcription_coordinator.rs` (37), `settings.rs` (31), `managers/transcription.rs` (23), `managers/model.rs` (22), `engine_supervisor/supervisor.rs` (20, 19 ignored), `managers/model/download/tests.rs` (19), `llm_client.rs` (18), `actions.rs` (13), `catalog/mod.rs` (12), `clipboard.rs` (12), `tray.rs` (12) | `src-tauri/src/**` (`#[cfg(test)]` modules; `tests.rs` files under `audio_toolkit/audio/sink/` and `managers/model/download/`) | **No.** `transcribe-cpp` is an unconditional dependency (`Cargo.toml`), so `cargo test` compiles ggml via CMake (CI installs Vulkan headers, `glslc`, GTK, WebKit, ALSA, OpenSSL dev packages). Everything is one crate (lib `handy_app_lib`). | Pure-logic modules (settings migrations, catalogue, GGUF parser, text clean-up, coordinator state machine, download resume, llm_client against loopback sockets) need no model or GPU once the crate builds. |
| Engine end-to-end | 19 `#[ignore]`d tests in `engine_supervisor/supervisor.rs` (crash/hang/fallback/stream); 1 ignored in `audio_toolkit/vad/silero.rs:119` | same | **No.** Need `HANDY_TRANSCRIBE_WORKER_EXE` (a built debug app), `HANDY_TEST_MODEL` (GGUF), `HANDY_TEST_WAV`; run with `-- --ignored --test-threads=1` (comment at `supervisor.rs:1548-1552`). | Fault injection is compiled out of release builds. |
| Protocol tests | 5 in `engine_supervisor/protocol.rs` | same | No (same crate), but need no model | Framing round-trips. |
| Bun test scripts | `src/lib/utils/keyboard.test.ts` (`bun run test:keyboard`), `src/components/update-checker/portableInstaller.test.ts` (run directly with `bun`), `src/components/settings/history/clipboard.test.ts` (run directly) | frontend | **Yes** (bun only; no native build). Only `test:keyboard` is wired into CI. | Plain assertion scripts, not a test framework. |
| Playwright | `tests/app.spec.ts`: 2 tests (dev server returns 200; page has `<html>`/`<body>`), config `playwright.config.ts` starts `bunx vite dev` on 1420 | `tests/` | Yes after Chromium is installed (network/owner-run); does not exercise Tauri, so no backend coverage | Describes the app as "Handy App". |
| Repository checks | `bun run check:translations`, `check:model-languages`, `check:catalog`, `check:cjk-font`, `lint` (ESLint with i18next rule), `format:check` (prettier + `cargo fmt --check`), `tsc` through `bun run build` | `scripts/`, `package.json` | **Yes** for the bun-only ones; `format:check` also needs `cargo fmt` (no compile); `check:catalog` compares `catalog.json` with `@handy-computer/models` in `node_modules` | `postinstall` runs `scripts/check-nix-deps.ts`. |
| Fixtures | `src-tauri/tests/fixtures/{tone_440hz_mono.opus, tone_440hz_stereo_120ms.webm}` | | Used by `audio_toolkit/audio/decode.rs` tests | |
| Not covered | Frontend component tests (no React testing library); Tauri IPC integration; real-microphone paths; paste on real OSs; installer (NSIS) behaviour; updater | | | |

---

## 10. Open questions and things that could not be verified

1. **Tauri/NSIS internals outside the repository.** The behaviour of `CheckIfAppIsRunning` (Tauri's `utils.nsh`), the single-instance plugin's use of the identifier, autostart entry naming and the default `manufacturer` were not read (the sources are not in the repository). They are marked inferred above and should be confirmed against the pinned crate/CLI versions.
2. **`hf-hub` default cache location and `Cache::from_env()`** (inferred `~/.cache/huggingface/hub`, `HF_HOME`/`HF_HUB_CACHE` overrides) is a fork (`cjpais/hf-hub`, branch `cancellable-downloads`) and was not read.
3. **Whether `updater:default` permissions without a registered updater plugin cause a runtime or build error** after the WIP change; and what `UpdateChecker.tsx` `check()` does when the plugin is absent (it is gated by `updateChecksLocked`, which the WIP forces true, so it should not run).
4. **Secret storage format.** `SecretMap` redaction is clear; on-disk plaintext is inferred from `serde_json::to_value(&settings)`.
5. **History schema detail.** Only the `M::up` statements were read; the table's full column list and the legacy `_sqlx_migrations` conversion code were not read line by line.
6. **Whether every `change_*_setting` command emits `settings-changed`** and how the frontend consumes it (only `change_update_checks_setting` was read in full).
7. **Windows installer behaviour** for coexistence cannot be confirmed without building and running the NSIS installer; the claims in section 5 rows 2-3 and 9-10 are from reading the template and config only.
8. **Linux/macOS packaging names** (deb package name, `.desktop` file, bundle id for TCC) derive from `productName`/`identifier` by Tauri rules and were not verified.
9. **Test counts** come from grepping attributes; the number that actually compiles on a given platform (`cfg` gated modules) differs. No test was run.
10. **GPU/driver behaviour and model performance** were not examined; nothing was executed.
11. **The master development prompt and model inventory** in `docs/` were not used as inputs for this audit beyond awareness that they exist; section 7 does not design the registry (another document does).
12. **Moving target.** The uncommitted rebrand edits may change line numbers, remove items listed as residual, or add new ones (in particular `.github/workflows`, `flake.nix`, `en/translation.json`). Re-run the greps listed in section 5 before acting on any row.
