# Repository architecture and layout policy

## What this repository is

Handy / BolAI is a Tauri 2 desktop speech-to-text app: Rust backend in
`src-tauri/`, React + TypeScript frontend in `src/`.

```
src/                      Frontend (React 18, Vite, Zustand, Tailwind)
  components/             UI grouped by domain (settings, onboarding, overlay,
                          model-selector, notices, footer, update-checker, ...)
  hooks/                  Reusable hooks (useSettings)
  stores/                 Zustand stores (settings, notices)
  lib/                    Pure helpers and shared types
  i18n/                   i18next setup + locales
  overlay/                Overlay window entry point
  content/                Static content
  utils/, assets/, styles/
  App.tsx, main.tsx, bindings.ts   App shell + generated Tauri bindings

src-tauri/src/            Rust backend
  managers/               audio, model, transcription, history
  audio_toolkit/          audio capture, resampling, VAD
  commands/               Tauri command handlers
  catalog/                model catalog
  settings.rs, shortcut.rs, overlay.rs, notices.rs,
  signal_handle.rs, cli.rs, utils.rs, lib.rs

scripts/                  Bun/Node/Python maintenance scripts
tests/                    Playwright E2E
docs/                     Platform troubleshooting
.agent-policy/            Shared agent rules (this directory)
.githooks/                Project-local Git guards
```

## Feature-based policy (incremental)

The current code is layered, with domain folders already inside
`src/components/`. A full move to `src/features/` would be a large, risky
refactor of working functionality and is explicitly out of scope without an
owner request.

Rule going forward:

- New, self-contained frontend features go in `src/features/<feature>/`
  (components, hooks, tests, types owned by that feature).
- Keep cross-feature primitives in `src/components/ui/`, `src/lib/` and
  `src/stores/`.
- Move existing code into `src/features/` only when the feature is already
  being substantially rewritten, and do it in its own commit.
- Backend features follow `src-tauri/src/managers/` + `commands/` +
  `lib.rs` wiring; add a manager module rather than sprawling `lib.rs`.

## Change rules

- Match existing naming, error handling and i18n conventions.
- All user-facing strings go through i18next; add keys to
  `src/i18n/locales/en/translation.json` and every other locale
  (`bun run check:translations`).
- Run `bun run lint`, `bun run format:check`, and targeted tests before
  reporting completion. Run `cargo fmt` / `cargo clippy` for Rust changes.
- Do not restructure directories that are unrelated to the task.

## Model integrations

These requirements apply to every new or updated ASR, translation, medical,
TTS, and other AI model integration.

1. Reuse the existing model catalogue components. Extend shared components when
   needed instead of building a category-specific catalogue UI.
2. Match the catalogue's row layout, typography, spacing, colours, alignment,
   and hover behaviour across categories.
3. Use the standard download icon, empty circle for installed inactive models,
   and pink checkmark for active models.
4. Configure the required runtime automatically through the app.
5. Store models and runtimes in app-managed model storage.
6. Show model size, download progress and speed when measured, and installation
   status. Provide the standard cancellation and removal controls.
7. Persist model selection and preferences across app restarts.
8. Keep category state and runtime routing independent while sharing the
   catalogue UI. Selecting a translation model must preserve the active ASR
   model.
9. Verify model compatibility, licences, actual file sizes, and runtime
   requirements against the artifacts being integrated.
10. Share compatible weights, dependencies, and runtime environments to avoid
    duplicate downloads and installations.
11. Preserve existing features and selections when adding models.
12. Verify the actual desktop application, including the model's normal user
    flow. Compilation and mocked previews supplement desktop verification.
13. Keep unsupported models disabled with an Unavailable status and a reason.
    Report what was tested and what remains unverified. Reserve fully operational
    status for supported functionality verified in the desktop application.
