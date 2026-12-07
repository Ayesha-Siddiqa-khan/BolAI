# BOL AI development status

Last updated: 2026-12-07. Nothing in this repository has been compiled, launched or run by the assistant. "Verified" below means checked by static tooling only.

## Completed (static checks only)
- Identity: product name, identifier `com.bolai.desktop`, executable `bolai`, log file name, window title, tray version label, CLI name, portable-mode marker, LLM client headers.
- Upstream updater isolation: updater plugin no longer registered, `createUpdaterArtifacts` off, upstream public key and endpoint removed, Azure signing command removed. Update checks are forced off (`BOLAI_UPDATER_AVAILABLE = false`).
- Branding: icons, tray/state icons, in-app logo and mark, NSIS header and sidebar images (see `BOL_AI_BRANDING_ASSETS.md`). Handy logo components removed.
- Locales: "Handy" replaced by "BOL AI" in all 29 locale files (values only). Hungarian suffix forms and Danish/Swedish genitives are approximate and need native review.
- Attribution kept in About ("Based on Handy"); donate action removed.
- Registry module `src-tauri/src/registry/` (models, runtimes, discovery, compatibility, approvals, persistence) and three commands; "Library" sidebar page.
- Documents: inventory, branding, status, integration guide, licences, compatibility matrix, plan; audit written by a separate agent.

Static checks that passed: `bun run lint`, `bunx tsc --noEmit`, `bun run check:translations`, Prettier on the frontend, rustfmt on new Rust files.

## In progress / pending
- Task assignment for discovered models (currently "unknown" until the user sets it; no name-based guessing).
- GGUF architecture read via `managers/gguf_meta.rs` for discovered files.
- Worker scripts and adapter traits for LLM, translation, TTS and OCR.
- Projecting built-in transcribe-cpp models into `ModelManager` via `ModelSource::Local`.
- Translating the new `registry.*` strings (currently English in every locale).

## Requires testing (prepared, not executed)
- Rust unit tests in `registry/compat.rs`, `registry/discover.rs`, `registry/store.rs`, and the existing `portable.rs` tests (marker string changed).
- Everything in the Rust backend: **not compiled**.
- Installer: NSIS template edits, header/sidebar images, coexistence with an installed Handy.
- Single-instance behaviour with Handy running (suspected to key on the identifier).
- Both apps default to `ctrl+space`; running both may double-trigger.

## Blocked / requires owner approval
- `cargo check`, `cargo clippy`, `cargo test` (native build, git dependency fetches).
- Debug launch, needed to regenerate `src/bindings.ts` (the registry block in it is hand-written and must be replaced).
- Version probes of the owner's runtimes and virtual environments.
- `.github/workflows/` is protected: it still builds and publishes as Handy and must be reviewed by the owner.
- Model downloads still use Handy's hosting (`blob.handy.computer`, `handy-computer/*` Hugging Face repos), user-triggered only. An upstream dependency.

## Not claimed
No model has been run. No runtime has been probed. No model or runtime is claimed as supported.

## Risks reported by the architecture audit (not yet fixed)
- **Shared Hugging Face cache:** in non-portable mode BOL AI reads and writes the same cache as Handy, and `delete_model` removes the file from every HF cache. Deleting a model in BOL AI can delete Handy's copy. Needs a BOL AI-specific cache or a no-delete rule for shared caches.
- **Linux layout:** `/usr/lib/Handy` is hard-coded in `tauri.conf.json` and the `build.rs` rpath, so deb/rpm installs of both apps would collide.
- **CI:** smoke tests hard-code the name `handy` and will fail after the rename; no workflow has a repository guard; `main-build.yml` and `release.yml` run with signing secrets. Workflows are protected, so these need owner review.
- **Capabilities:** both capability files still grant `updater:default` although the plugin is unregistered.
- **Security config:** CSP is null and the asset protocol scope is `**` (inherited from Handy).
- **Tests:** none of the Rust tests can run without the native transcribe-cpp build (CMake).

## Execution log (2026-12-07, after owner approval)
- `cargo check` (full crate): **failed before reaching any BOL AI code.** The `transcribe-cpp-sys` CMake configure step could not compile its test program, with the Visual Studio generator (`MSB1009 project file does not exist`) and with Ninja (`build.ninja` not found). The scratch directory is writable, so this looks like an environment problem in the assistant's shell, not a code problem. Not retried further.
- Registry module in an isolated scratch crate (`cargo test --offline`, no native dependencies, command layer and `file_path` stubbed out): **11 of 11 tests passed.** This covers `compat`, `discover` and `store`, not `commands/registry.rs`, `lib.rs` wiring or specta bindings.
- Not executed: `cargo clippy`, full `cargo test`, debug launch (all need the native build), Context7 lookups (not needed so far).
- Runtime version probes: done, see the compatibility matrix.

## Identifier rename (2026-12-07, owner-approved)
Runtime environment variables `HANDY_*` are now `BOLAI_*` in `src-tauri/src`, `src`, the locale strings, `AGENTS.md` and `README.md` (including `__BOLAI_SYSTEM_LANGUAGES__`). **Not compiled**; lint, `tsc`, translation check and `cargo fmt --check` pass.
Deliberately left unchanged:
- Build-time variables `HANDY_VC_REDIST_DIRS` and `HANDY_FORCE_AI_STUB` (`build.rs`, set by protected CI workflows).
- `flake.nix` still sets `HANDY_DISABLE_UPDATER`; harmless, because updates are forced off in code.
- External names: the `handy-keys` and `handy-recorder` crates, `@handy-computer/models`, catalogue URLs and Hugging Face repo ids, and the persisted `handy_keys` setting value.
- Internal file and module names (`handy_keys.rs`, `handy.png`, `handy_warning.png`).

## Owner-run build results (2026-12-07, run by the owner in their own terminal)
- `cargo check`: **passed** (about 16 min first build). The backend compiles, including `registry/`, `commands/registry.rs` and the `BOLAI_*` renames.
- `cargo clippy`: **passed.** One new warning of ours: `approval_valid` unused (until the worker launcher uses it). Other warnings are upstream.
- `cargo test`: the harness could not start the test program (`STATUS_DLL_NOT_FOUND`) until the DLLs from `src-tauri/transcribe-libs` were copied next to it. Running the test program directly with `registry::`: **11 passed, 0 failed** (362 other tests filtered out, not yet run).
- Full test program (owner-run, DLLs copied next to it): **353 passed, 0 failed, 20 ignored.** The ignored tests are upstream engine tests needing a worker exe, a model and a WAV; they were not run.
- Still pending: debug launch (regenerates `src/bindings.ts`), end-to-end inference tests, running the 20 ignored engine tests.

## First debug launch (owner-run, 2026-12-07)
- `bun run tauri dev` started `bolai.exe` after the DLLs from `src-tauri/transcribe-libs` and the `resources` folder were copied into `target/debug` by hand (`tauri dev` did not copy them). **Dev-setup issue to fix.**
- Data directory is `%APPDATA%\com.bolai.desktop` (separate from Handy). Verified from the log.
- transcribe-cpp initialised with two devices (Vulkan0, CPU); Whisper large-v3 Q8_0 loaded; Silero VAD, microphone, shortcuts initialised; a 1.4 s recording started a transcription. **The transcription result and paste were not shown in the log, so dictation end to end is still unverified.**
- Autostart warning in dev is expected (not an installed build).
- Not yet checked by eye: the BOL AI window, logo, tray icon, "Library" page, `bindings.ts` regeneration.

## Library speech-recognition path (2026-12-07) — compiled, NOT run
Built: `resources/bolai_asr_worker.py` (bundled worker, JSON lines over stdin/stdout, `python -I -u`, offline, no remote code), `registry/worker.rs` (protocol, process handling), `registry/external.rs` (selection and dispatch), setting `selected_library_model`, commands `registry_select_library_model` / `registry_clear_library_model`, hooks in `actions.rs` and `TranscriptionManager::complete`, a "From your library" list on the Models page and a footer label.
- `cargo check --no-default-features`: **passes** (the dev build's feature set; the default-feature build still fails in CMake in the assistant's shell).
- Protocol and registry tests (29) pass in an isolated scratch crate. `external.rs` and the dispatch hooks have no automated test.
- **Never executed:** the worker script has not been run, `faster_whisper` has not been imported, and no audio has been decoded.
- `faster-whisper-large-v3` is OpenAI's Whisper large-v3 converted to CTranslate2: the same model as the built-in Whisper Large v3 (graded D for Urdu in the UI). It proves the pipeline; it will not improve Urdu. Urdu-specific ONNX models sit in the hidden `.hf-cache` folder, which Library skips.
- Skipped on this path: live streaming, language-detection model, custom-word correction, Chinese-script conversion.
- `bindings.ts` hand-edits (AppSettings field, two commands) are replaced when the app next runs in debug.
- Built-in selection still shows its tick on the Models page while a library model is active.

### First dictation attempt (user-run) and fix
The first library dictation failed with "worker exited unexpectedly": the bundled worker script had not been copied into the dev resource folder, so Python could not open it. The script is now compiled into the app (`include_str!`) and written to a content-addressed temp file at start. Setup is now one step: "Use for dictation" looks for a Python in the library whose site-packages has `faster_whisper` (directory listing only), shows that exact path in one confirmation dialog, then records its path and hash and selects the model. Compiles (`cargo check --no-default-features`); lint, `tsc` and translation check pass; `pyenv` tests pass in the scratch crate. The worker itself has still not run successfully.

## ONNX dictation, OmniVoice text-to-speech and runtime auto-detection

Status: **built and compiled; not yet run.** Nothing here may be called supported until a real inference succeeds on the owner's machine.

- **ONNX transducer dictation** (e.g. `parakeet-v2-int8`): new `sherpa_transducer` backend in `resources/bolai_asr_worker.py`, chosen by `external::backend_for` from format, task and architecture (`onnx-transducer`) only. Needs a Python that already has `sherpa_onnx`.
- **OmniVoice text-to-speech**: `resources/bolai_tts_worker.py`, `registry/tts.rs`, command `registry_speak`, and a "Text to speech" card on My Models. Runtime slot `external-python-omnivoice`. Audio is played by the existing output-device code. Text is limited to 2,000 characters.
- **Model cards**: `discover::task_from_front_matter` reads `pipeline_tag` when the file layout does not decide the task.
- **Runtime auto-detection**: `registry_detect_runtimes` lists ready Python environments found in the library roots (directory listings only). `registry_approve_detected` approves them after one confirmation that shows every path; path and SHA-256 are recorded and re-checked on each start. Nothing is approved silently.
- **Not done**: Shruti (Cactus engine not installed; Hindi/English only), `indic-transcribe-core-onnx` (custom Canary-style pipeline), GGUF text models, OCR.
- **Verification**: `cargo check --no-default-features`, `tsc`, ESLint and the translation check pass. No inference has been run. New strings are English in all locales.

## Hidden caches, Bark, Vosk and onnx-asr models

Status: **listed and compiled; nothing has been run.**

- **Hugging Face caches**: `.hf-cache/hub/models--*/snapshots/*` is now scanned. Links are followed only when they stay inside the cache. Zero-byte weight files mark a model "Incomplete package" (this is how the empty `udgamlabs/Shruti-ONNX` and IndicConformer downloads are reported).
- **Wrapper folders**: a folder with a `models/` sub-folder is looked into one level (for example `transcribe/models/underdog-bark-3.0`).
- **Underdog Bark 3.0** (`.bark`, a compressed Parakeet TDT, speech recognition, English): listed from its header (read as data). **No worker**: it needs `bark_loader.py` from the model folder, which BOL AI does not run. Weights are **CC BY-NC 4.0 (non-commercial)**; the NOTICE also requires attribution to NVIDIA and Moondream (CC BY 4.0). Review before any commercial use.
- **Vosk small English** (Kaldi layout): listed as `kaldi`, with a `vosk` worker backend and runtime slot `external-python-vosk`. No `vosk` Python package was found in any environment, so it stays "Runtime missing" until the owner installs it.
- **indicconformer-urdu-onnx** (NeMo Conformer CTC, Urdu, MIT): complete package. New `onnx_asr` worker backend and runtime slot `external-python-onnx-asr`; `onnx_asr` and `onnxruntime` exist in `models/.venv`. Untested.

## Automatic model picking by language, and Phonon-2.5 English

Status: **built and compiled; not run.**

- **Auto-pick** (`library_auto_pick` setting, checkbox on the Models page): on each dictation, when a specific language is selected, `external::pick_for_language` chooses the best usable library speech model. Usable means a worker exists, its Python is approved and the package is complete. A model qualifies when its model card lists the language (fewer listed languages rank first), or when it is a CTranslate2 Whisper-family checkpoint (assumed multilingual; an English-only `.en` checkpoint would be mis-picked for other languages). Models with no declared language and no multilingual family are never picked automatically. If nothing fits, or the language is "auto", the manual choice or the built-in model applies.
- **Phonon-2.5 English** (`.fsq`, Fermion Research, English, CC BY 4.0): listed as `fermion`, speech recognition from its model card. **No worker**: it needs the `fermion-research` Python package, which is not installed in any environment found. Its card also states Apple-silicon and CPU support; neither was tested. Attribution to NVIDIA (base model) is required by CC BY 4.0.

## Fermion Research runtime and Phonon-2.5 English

Status: **registered and compiled; no inference run yet, so the model stays "Compatible – testing required".**

- **Runtime**: `fermion-research` 0.2.15 was installed by the owner in `models/phonon-runtime` (Python 3.11.15). Runtime slot `external-python-fermion` ("Python + Fermion Research"); detection looks for the `fermion` package. Approval is path + SHA-256, re-checked on every start.
- **Compatibility, from files only** (nothing executed): the model's `config.json` asks for `fermion-research >= 0.2.13` (0.2.15 is installed); the package ships the Windows x64 `.fsq` decoder and CPU engine libraries; both model archives match the SHA-256 values in `config.json`.
- **Loading mechanism**: the package's own `fetch.unpack_any` rebuilds the `.fsq` (every record and file hash-checked) into BOL AI's `model-cache/fermion/` folder, then `backends.load` runs the CPU engine over that directory. The model folder is never written to. The unpacked copy (about 170 MB, derived locally, nothing downloaded) is reused on later starts.
- **Offline and CPU**: the worker sets `FERMION_DEVICE=cpu` and `HF_HUB_OFFLINE=1` before importing the package. This has not been proven offline-clean by a real run.
- **Next**: dictate once with Phonon-2.5 English; only a successful transcription may change its status.

## Bark and Indic Transcribe Core workers (built, not yet run)

- `bolai_asr_worker.py` gained `BarkBackend` (runs the model's own `bark_loader.py` only if its SHA-256 matches the reviewed file; weights are CC BY-NC 4.0) and `CanaryOnnxBackend` (NeMo-style 128-bin log-mel, ONNX encoder, greedy full-sequence decoder, text from `bodhan_vocab.json`; needs `onnxruntime` and `numpy`).
- New runtime slot `external-python-canary-onnx`; the model is recognised by the `indic_canary` model type in `config/config.json`.
- Status: compiled, linted, Python syntax-checked. No inference has been run. With language "auto" the Canary worker assumes English; choose Urdu (or enable auto-pick with a language set) for Urdu.
- Attribution required for Indic Transcribe Core: "Built with Indic-Transcribe-Core from Bodhan AI / AI4Bharat."

## Product refinement phase (7 December 2026)

### Implemented and covered by automated checks only
`tsc`, ESLint, Prettier, the translation check and `cargo check --no-default-features`
pass. Two new unit tests pass (recording path guard, validation fingerprint). Nothing
below has yet been exercised in the running application.

- **History:** "Clear all history" with confirmation and "keep starred entries"
  (deletes transcripts and recordings together; an entry whose recording cannot be
  removed is kept). Only plain file names inside the recordings folder are ever
  deleted.
- **History durations:** rows showed 0:00 because audio was loaded only on playback.
  The length is now read from the WAV header.
- **Recording names:** now use milliseconds, so two continuous-dictation phrases in the
  same second no longer overwrite each other.
- **General:** a "Speech recognition" section (active model, engine, language,
  readiness, local processing) with a model switcher. Model settings now follow the
  active library model instead of the built-in one.
- **Status:** a library model becomes "Verified" after it transcribes text on this
  computer; a change to its files or runtime executable revokes this (`validated.json`).
- **About:** links to the BOL AI repository; Handy's MIT attribution moved to
  Acknowledgements.
- New strings are in English in every locale and still need translation.

### Licence finding
The local Bark 3.0 Clean `README.md`, `LICENSE` and `NOTICE` state **CC BY-NC 4.0**, not
CC BY 4.0. BOL AI must not bundle or commercially distribute it without written
permission (license@conway.tech). Phonon 2.5 English states CC BY 4.0 weights and
Apache-2.0 code. The upstream pages have not been re-checked online.

### Managed installation: implemented, not yet run end to end
No model or runtime has been downloaded by this code. Do not describe it as working
until the owner's fresh-install test passes.

- **Catalogue:** Phonon 2.5 English and Underdog Bark 3.0 Clean are catalogue rows with
  the usual download, cancel, select and remove controls. The earlier placeholder panel
  is gone and the original catalogue is unchanged.
- **Licence:** shown before each download and acknowledged explicitly; the backend
  refuses a download without a record (`model-licences.json`: revision, licence, time).
  Upstream licence files were re-checked online: Bark is CC BY-NC 4.0.
- **Files:** commit-pinned Hugging Face URLs, size and SHA-256 checked (`src/managed.rs`).
- **Runtime:** one shared environment built by a pinned `uv` 0.13.8, CPython 3.11.15 and
  a hash-locked wheel list (`resources/managed/requirements-win64.lock`). Windows x64 only.
- **Storage:** `%LOCALAPPDATA%\com.bolai.desktop` (or a chosen folder) with `models`,
  `runtimes`, `model-cache` and `downloads`. No system Python, outside virtual
  environment or existing Hugging Face cache is used, and a load is refused if the
  worker reports a path outside this folder.
- **Folders:** a "Remove folder" button makes BOL AI forget a models folder without
  deleting anything.

Unverified risks: the shared runtime uses torch 2.15.0, while Bark was last tried by
hand with 2.8.0; installation is validated on one second of silence, which a backend
might reject; runtime progress and size are estimates until installed; licences of
transitive Python packages were not each reviewed. History re-transcription does not
use managed or library models.

### Pending
History search, filters, export and per-entry model or processing time; My Models
default and advanced views and duplicate detection; storage management and CPU thread
limits; further Advanced settings; colour and layout refinement; production packaging.
The updater still names Handy's release page for portable installs
(`src/components/update-checker/portableInstaller.ts`) and must be changed or disabled
before any release.

## Computer Audio page (built, not yet run)
Transcribes what the computer is playing (loopback of the default output device) or an
audio or video file with the selected model, into an editable text box; optionally also
typed into another app or appended to a `.txt` file. Unit tests cover the phrase
cutting only. Capture, typing and file transcription have not been tried in the
running application. English first; Urdu is planned for the next phase.

## Developer shared runtime (tested 7 December 2026)

For the owner's development computer only. Public builds are unchanged: they never use
it and install their own models and runtime ("Managed installation" above).

- Interpreter: `F:\AI-Runtime\shared-env\Scripts\python.exe` (CPython 3.11.15, torch
  2.15.0+cpu, transformers 5.26.0, onnxruntime 1.32.0). Package list:
  `F:\AI-Runtimeackups\shared-ai-runtime-v1.txt`. Nothing was installed for the test.
- Model weights stay in the existing library folder; none were copied.
- To use it: My Models, add the library folder, then "Approve executable" for the
  Fermion Research, Bark loader and onnx-asr runtimes and choose the interpreter above.
  Do not use "Set up detected runtimes", which finds the old environments instead.

### Results
Each worker ran offline (network calls blocked; none attempted), CPU only, on an
i7-7700K. Clips are **synthetic speech** (Windows voices for English, OmniVoice base
samples for Urdu: 25 s and 56 s), so error rates are indicative, not real-world accuracy.

| Model | Word error | Speed (x real time) | Peak memory | Shared vs old |
|---|---|---|---|---|
| Phonon 2.5 English | 4.1% (number formatting only) | 5.7-8.6 | 0.86 GB | same text |
| Underdog Bark 3.0 Clean | 0.0% | 1.4-2.6 | 5.1 GB | same error rate |
| IndicConformer Urdu | 5.2% | 3.9-4.6 | 0.29 GB | same error rate |
| Shruti Urdu (ONNX, 4-bit) | 14.3% | 7.3-7.5 | 0.64 GB | same error rate |
| Indic-Transcribe Core | fails | - | 3.7 GB | fails on both |

Speed differences between runtimes changed sign when the run order was reversed.

### Compatibility and remaining work
- **Indic-Transcribe Core:** the local `encoder_fp32.onnx` accepts only 160 mel frames
  (1.6 s); longer input fails with a broadcast error. This is the export, not the
  runtime. It needs a corrected encoder from the publisher or a re-export.
- **Shruti:** runs through the `shruti-onnx` package, but BOL AI has no Shruti worker
  yet. The Cactus `.cact` copy was not tested (no `cactus` package).
- **Bark:** the Parakeet processor files are found in
  `transcribe/models/underdog-bark-3.0/hf`; keep that folder.
- **Storage:** after approval, `phonon-runtime` (1.0 GB), `bark-runtime` (3.7 GB) and
  `.venv` (0.3 GB) could be removed, about 4.9 GB; the shared runtime uses 1.1 GB.
  Check first that no other project uses them. Nothing has been removed.
- Not covered by the shared runtime: faster-whisper, sherpa-onnx, Vosk, OmniVoice and
  translation environments.

## Indic-Transcribe Core: what is known (7 December 2026)

- The local package is not the one its model card describes. `metadata/manifest.json`
  lists `model/encoder.onnx` (INT8, 1,121,847,999 bytes, SHA-256 `d25b1a9f…`),
  which is absent. The folder holds `encoder_fp32.onnx` instead, which is in
  neither the manifest nor the checksum list. `decoder.onnx` matches its checksum.
- `encoder_fp32.onnx` accepted only 160 mel frames in testing. That is a fault of
  this re-export, not evidence about the published model.
- The listed encoder is publicly available, ungated, from
  `adidsh/indic-transcribe-core-int8-onnx` (size and SHA-256 match). Not downloaded.
- The original `bodhan-ai/indic-transcribe-core` code is gated behind its licence
  form, so its feature extraction and long-audio chunking are **not verified**.
  The worker's pre-processing therefore remains unconfirmed.

## Testing with your own voice

`scripts/asr-eval/evaluate.py` scores each model on the same recordings, offline:
word and character error rate, load time, latency, speed against real time, CPU
share, peak memory and, for mixed speech, English words written in Latin script.

1. In BOL AI, dictate the six sentences of one set from
   `scripts/asr-eval/sentences.json`, in order, one recording each.
2. Run, with the recordings folder opened from BOL AI's History page:

       <python> -I scripts/asr-eval/evaluate.py --models <library folder> --recordings <folder> --set en

3. Repeat with `--set ur` and `--set mixed`.

Shruti is scored only after its worker is added. Timings are meaningful only on an
otherwise idle computer.
