# Implementation plan

| Phase | Scope | State |
|---|---|---|
| 1 Audit | Architecture audit, model inventory | Inventory done; audit in `BOL_AI_ARCHITECTURE_AUDIT.md` |
| 2 Architecture | Registry, runtime manager, adapter contracts | Registry written, uncompiled |
| 3 Rebrand | Identity, assets, locales, updater isolation | Done (static checks) |
| 4 Model manager | Discovery, status, GGUF header read, task assignment | Partly |
| 5 Runtime manager | Approval by path and hash, worker protocol | Approval done; workers pending |
| 6 Speech recognition | Project transcribe-cpp models into `ModelManager`; Urdu via ONNX/faster-whisper workers | Pending |
| 7 Other tasks | LLM, translation, TTS, OCR adapters | Pending |
| 8 QA | Compile, tests, per-model inference tests | Requires owner approval |
| 9 Packaging | Installer, CI isolation | Workflows protected: owner review |

Order of next work: compile and fix → GGUF header read → ASR worker (ONNX Urdu) → LLM worker → remaining tasks.
