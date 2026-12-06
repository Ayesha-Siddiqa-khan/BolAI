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
