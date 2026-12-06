# Runtime compatibility matrix

Static compatibility only. **No cell means "works".** Every pairing needs a recorded inference.

| Runtime | Formats | Tasks | Static status | Needs |
|---|---|---|---|---|
| transcribe.cpp (bundled) | GGUF | Speech recognition | Testing required | Compile and run |
| llama.cpp (external) | GGUF | Text generation, translation | Configuration required | User-approved executable |
| Python + ONNX Runtime (external) | ONNX | Speech recognition, OCR, TTS | Configuration required | Approved interpreter and packages |
| Python + CTranslate2 (external) | CTranslate2 | Speech recognition, translation | Configuration required | Approved interpreter and packages |

## Known gaps from the inventory
- LLM GGUF architectures `lfm2`, `lfm3`, `spark2_5`, `qwen35`: support in the owner's llama.cpp build (`b12323`) is unverified.
- `indic-transcribe-core-onnx` is incomplete (INT8 encoder missing).
- Models needing `trust_remote_code` or sglang are unsupported by design.
- No `vosk` or `cactus` package exists in any inspected virtual environment.

## Version probes (executed 2026-12-07, owner-approved, `--version` only)
| Runtime | Result |
|---|---|
| `models/.venv` interpreter | Python 3.11.15 |
| `omnivoice-runtime/venv` interpreter | Python 3.11.15 |
| `parakeet-runtime/venv` interpreter | Python 3.11.15 |
| `translate-runtime/venv` interpreter | Python 3.11.15 |
| `llama-runtime/b12323/llama-server.exe` | version 0.9.0-dev (build 12323, commit 93cf736a8), Clang 20.1.8, Windows x86_64 |

These confirm the executables start and report a version. They do **not** show that any package imports or any model loads. No inference has been run.
