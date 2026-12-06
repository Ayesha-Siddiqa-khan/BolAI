# Adding models and runtimes to BOL AI

## Principles
- Models are registered by absolute path. BOL AI never copies or moves them.
- Discovery reads directory listings, `config.json` and (planned) GGUF headers. It never executes anything in a model folder, never imports model code and never enables `trust_remote_code`.
- Compatibility comes from file-format metadata and runtime capabilities, not model names.
- The strongest static status is **Compatible – testing required**. **Verified** requires a recorded successful inference.

## Adding a model
1. Open **Library** and choose **Add library folder**. Each sub-folder (and each loose `.gguf`) becomes a candidate.
2. Read the status:
   - Compatible – testing required: format and task match an enabled runtime.
   - Runtime missing: a matching runtime exists but is disabled or unconfigured.
   - Incomplete package: required files are missing.
   - Unsupported on this profile: raw PyTorch/safetensors checkpoints, or no runtime covers the format and task.
   - Architecture unverified: task or architecture is not known.
   - Not a model: unrecognised content.

## Adding a runtime
External runtimes are never auto-detected or executed. Use **Approve executable**: BOL AI records the canonical path and its SHA-256. If the file changes the approval stops being valid. BOL AI's own worker scripts (JSON-lines over stdin/stdout) are shipped with the app; scripts found in model folders are ignored.

## Adapter contract (planned)
One adapter per task (speech recognition, text generation, translation, text to speech, OCR): `load(model, runtime) -> handle`, `run(handle, input) -> output`, `unload(handle)`, with structured arguments and no shell.

## Registry file
`registry.json` in the app data directory, versioned (`schema_version`). A file from a newer version is not adopted.
