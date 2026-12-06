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
