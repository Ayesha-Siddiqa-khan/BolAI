# BOL AI — Model Inventory

Status: **verified from metadata only.** Nothing in the model library was executed, hashed, modified,
moved or copied. No inference has been run, so no model below is marked as working.

- Inspection date: 2026-12-06
- Library root (`<library>`): `E:\github\BOBO — The AI-Native Browser\models` (read-only, authorised by the project owner for this task)
- Method: recursive directory listing without following reparse points (none were found), plus bounded
  reads of small text and JSON files and a header-only GGUF key/value parse. No multi-gigabyte file was
  read in full. No script, virtual-environment interpreter or runtime binary was started.
- Home-directory paths are written as `%USERPROFILE%` throughout; the owner's user name is not recorded.

## 1. Corrections to the supplied inventory

The inventory in the master prompt was a starting point. The filesystem differs from it as follows.

| Prompt said                                                      | Filesystem shows                                                                                                                                                                                                                                |
| ---------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| "Shruti Urdu"                                                    | `Shruti/config.json` declares **"Shruti Hindi"** (`hi`, `en`, Cactus format). Urdu is **not** claimed for that folder. A separate **Shruti-ONNX** bundle with a `ur` subfolder exists in `.hf-cache` (eight declared languages including `ur`). |
| IndicConformer Urdu "if present"                                 | **Present**, in `.hf-cache` (`OpenVoiceOS/ai4bharat-indicconformer-ur-onnx`, `nemo-conformer-ctc`).                                                                                                                                             |
| Urdu Sukhan ASR "if present"                                     | **Not found** anywhere in the library.                                                                                                                                                                                                          |
| "OmniVoice Urdu 6000" as a TTS model                             | Confirmed TTS. The fine-tune is Apache-2.0, but its bundled `audio_tokenizer/` carries a separate Boson Higgs Audio 2 Community License.                                                                                                        |
| "Woof" unidentified                                              | Text-to-speech (numpy-only `underdog_woof` package, Mimi-derived decoder). Non-commercial licence.                                                                                                                                              |
| "Kenzan-Hoku variants"                                           | One GGUF (`qwen35` architecture, 752 M parameters) and one PDF. The PDF is a document, not a model.                                                                                                                                             |
| `transcribe` listed as a runtime                                 | A mixed folder: a **speech-recognition model** (`underdog-bark-3.0`, a Parakeet-TDT derivative, _not_ the Suno Bark text-to-speech model) and a Python runtime for it.                                                                          |
| "Faster Whisper Small"                                           | **Not found.** Only `faster-whisper-large-v3` exists.                                                                                                                                                                                           |
| Spark and LFM variants                                           | Eight GGUF files in total, listed in section 3.                                                                                                                                                                                                 |
| QuickMT English-Urdu (for "Urdu to English and English to Urdu") | **English → Urdu only.** There is no Urdu → English model in the library.                                                                                                                                                                       |

## 2. Speech recognition

| ID (relative path)                                           | Format / architecture                                                             | Languages (as declared)                                               | Size                            | Licence (as declared)                                                | Runtime that could host it                                                                          | Status                                                         |
| ------------------------------------------------------------ | --------------------------------------------------------------------------------- | --------------------------------------------------------------------- | ------------------------------- | -------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------- | -------------------------------------------------------------- | ------------------------------------------------------------------------ | ------------------------------------------------- |
| `faster-whisper-large-v3`                                    | CTranslate2 (`model.bin`), Whisper large-v3                                       | Multilingual; model card lists `ur`, tokenizer contains `<            | ur                              | >`                                                                   | 2.88 GB                                                                                             | MIT                                                            | `faster_whisper` + `ctranslate2` are present in `translate-runtime\venv` | Compatible runtime present — **testing required** |
| `.hf-cache` → `udgamlabs/Shruti-ONNX` (`ur/onnx`)            | ONNX bundle (`frontend`, `encoder`, `decoder`, `shruti.json`)                     | `en de fr es it nl pl ur`                                             | not resolved (HF pointer files) | not in the cached snapshot                                           | `shruti_onnx 0.2.0` + `onnxruntime 1.32.0` in `.venv`                                               | Compatible runtime present — **testing required**              |
| `.hf-cache` → `OpenVoiceOS/ai4bharat-indicconformer-ur-onnx` | ONNX, `nemo-conformer-ctc` (`model.onnx` + `model.onnx_data` + `vocab.txt`)       | Urdu (by repository name)                                             | not resolved                    | not in the cached snapshot                                           | `onnx_asr 0.12.0` + `onnxruntime` in `.venv`                                                        | Compatible runtime present — **testing required**              |
| `indic-transcribe-core-onnx`                                 | ONNX, Canary-FastConformer-Transformer (AED), derived from `nvidia/canary-1b-v2`  | 25 languages including `ur`                                           | 3.44 GB on disk                 | Indic Open Model License 1.0 (base: CC-BY-4.0); attribution required | Needs a model-specific Canary AED adapter                                                           | **Incomplete package + adapter required** (see below)          |
| `Shruti`                                                     | Cactus (`shruti.cact`), model type `whistle`                                      | `hi`, `en` — **not Urdu**                                             | 28 MB                           | Apache-2.0                                                           | Python package `cactus` — **absent from every environment**                                         | **Runtime missing**                                            |
| `parakeet-v2-int8`                                           | sherpa-onnx transducer, INT8 (`encoder`, `decoder`, `joiner`, `tokens.txt`)       | No model card in folder; Parakeet v2 is an English model — unverified | 0.62 GB                         | not in folder (upstream NVIDIA CC-BY-4.0, unverified locally)        | `sherpa_onnx` in `parakeet-runtime\venv`                                                            | Compatible runtime present — **testing required**              |
| `vosk-small-en-us`                                           | Kaldi/Vosk directory (`vosk-model-small-en-us-0.15`) plus a duplicate `model.zip` | English                                                               | 68 MB (+39 MB zip)              | not in folder (copyright Alpha Cephei)                               | Python package `vosk` — **absent from every environment**                                           | **Runtime missing**                                            |
| `transcribe/models/underdog-bark-3.0`                        | Custom `.bark` weights, FastConformer-TDT (Parakeet-TDT-0.6b-v3 derivative)       | Not stated locally; **Urdu not claimed**                              | 156 MB                          | **CC BY-NC 4.0** (weights; non-commercial)                           | Own loader (`bark_loader.py`) in `transcribe\runtime\win32-x64\venv` (torch, transformers, librosa) | Needs custom loader — **execution requires explicit approval** |

### Indic Transcribe Core — why the package is incomplete

`metadata/manifest.json` requires `model/encoder.onnx` (INT8, 1,121,847,999 bytes). The folder instead contains
`encoder_fp32.onnx` (1.56 MB graph) and `encoder_fp32.onnx.data` (3.09 GB). The decoder matches the manifest
size (427.48 MiB). The encoder the manifest checksums describe is therefore **not present**; the fp32 variant is.
BOL AI must report this rather than treat the folder as the manifest's INT8 package. The runtime engine named by the
manifest (`CanaryAedEngine`) is application-specific; support in `onnx_asr` is unverified.

## 3. Language models (GGUF)

Architectures were read from the GGUF header (`general.architecture`). Support for each architecture in the
supplied llama.cpp build (`b12323`) is **not verified**; only a load test can confirm it.

| ID                                                    | Architecture | Parameters | Quantisation (`file_type`) | Declared context | Size    | Licence (as declared) | Status                                                                  |
| ----------------------------------------------------- | ------------ | ---------- | -------------------------- | ---------------- | ------- | --------------------- | ----------------------------------------------------------------------- |
| `lfm2.5-1.2b-instruct/LFM2.5-1.2B-Instruct-Q6_K.gguf` | `lfm2`       | 1.2 B      | Q6_K (18)                  | 128,000          | 0.90 GB | `lfm1.0` (other)      | Testing required                                                        |
| `lfm3-1.7b/LFM3-1.7B-Q4_K_M.gguf`                     | `lfm3`       | 1.7 B      | Q4_K_M (15)                | 262,144          | 1.02 GB | `lfm1.0` (other)      | Testing required                                                        |
| `LFM3-1.7B-AD-Q6_K.gguf`                              | `lfm3`       | 1.7 B      | Q6_K (18)                  | 262,144          | 1.48 GB | `lfm1.0` (other)      | Testing required                                                        |
| `LFM3-1.7B-BF16.gguf`                                 | `lfm3`       | 1.7 B      | BF16 (32)                  | 262,144          | 3.23 GB | `lfm1.0` (other)      | Testing required; large for 16 GB                                       |
| `Spark-X2.6-4B/Spark-X2.6-4B-Q4_K_M.gguf`             | `spark2_5`   | 4 B        | Q4_K_M (15)                | 1,048,576        | 2.44 GB | Apache-2.0            | Testing required                                                        |
| `Spark-X2.6-4B-AD-Q4_K_M.gguf`                        | `spark2_5`   | 4.1 B      | Q4_K_M (15)                | 1,048,576        | 2.60 GB | Apache-2.0            | Testing required                                                        |
| `Spark-X2.6-4B-BF16.gguf`                             | `spark2_5`   | 4 B        | BF16 (32)                  | 1,048,576        | 7.66 GB | Apache-2.0            | **Resource warning:** about half of the 16 GB of RAM before any context |
| `Kenzan-Hoku-0.8B-PinGrid-Q4_K_M-M6.gguf`             | `qwen35`     | 752 M      | Q4_K_M (15)                | 262,144          | 0.46 GB | none declared         | Architecture unverified; no multimodal projector file present           |

The meaning of the `AD` filename infix is not recorded in the file metadata; BOL AI shows it verbatim.
LFM models declare these languages in metadata: `en ar zh fr de ja ko es` (LFM2.5) and 16 languages starting
`en ar zh fr de it ja ko` (LFM3). **Urdu is not among the declared languages of any LLM**, so no LLM is advertised
for Urdu text processing.

## 4. Text-to-speech

| ID                    | Format / architecture                                                                 | Languages          | Size   | Licence                                                                           | Runtime                                                                      | Status                                                                     |
| --------------------- | ------------------------------------------------------------------------------------- | ------------------ | ------ | --------------------------------------------------------------------------------- | ---------------------------------------------------------------------------- | -------------------------------------------------------------------------- |
| `omnivoice-urdu-6000` | safetensors (2.28 GB) + `audio_tokenizer/` (0.75 GB); fine-tune of `k2-fsa/OmniVoice` | Urdu (`ur`)        | 3.0 GB | Apache-2.0; **audio tokenizer under Boson Higgs Audio 2 Community License**       | `omnivoice 0.2.1`, torch 2.8.0+cpu, transformers in `omnivoice-runtime\venv` | Compatible runtime present — **testing required** (CPU generation is slow) |
| `woof`                | NumPy weights (`woof_int8.npz`) + `underdog_woof` package                             | Not stated locally | 39 MB  | **Underdog Non-Commercial License 1.0** (credit required; no training on outputs) | Pure NumPy; no dedicated environment                                         | Dependencies unverified — **testing required**                             |

## 5. Translation

| ID                   | Format                                                                            | Direction               | Size   | Licence       | Runtime                                                     | Status                                            |
| -------------------- | --------------------------------------------------------------------------------- | ----------------------- | ------ | ------------- | ----------------------------------------------------------- | ------------------------------------------------- |
| `quickmt-en-ur-int8` | CTranslate2 INT8 (`model.bin`) + SentencePiece (`src.spm.model`, `tgt.spm.model`) | **English → Urdu only** | 0.2 GB | not in folder | `ctranslate2` + `sentencepiece` in `translate-runtime\venv` | Compatible runtime present — **testing required** |

## 6. OCR and document parsing

| ID                | Format                                                                                                                 | Size    | Licence                                                                         | Runtime                                                                                       | Status                                                                                   |
| ----------------- | ---------------------------------------------------------------------------------------------------------------------- | ------- | ------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------- |
| `OCRia-nano-1`    | Multi-file ONNX pipeline (detector, router, four recognisers incl. right-to-left, table/layout nets), 8.1 M parameters | 0.05 GB | OCRia-nano-1 Model License (OpenRAIL-M based; use restrictions in Attachment A) | **LiteParse** (Node/Python) — not present; the model card states the files are not standalone | **Runtime missing**                                                                      |
| `Unlimited-OCR-2` | safetensors, two shards (6.23 GB), `UnlimitedOCRForCausalLM`, custom modelling code                                    | 6.23 GB | MIT                                                                             | Reference path needs `trust_remote_code`, sglang/vLLM and Triton (GPU-oriented)               | **Unsupported on this profile.** BOL AI never enables `trust_remote_code` automatically. |

## 7. Runtimes and environments (not models)

| Entry                          | What it is                                                                        | Contents verified by listing                                                                                                       |
| ------------------------------ | --------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------- |
| `llama-runtime/b12323`         | llama.cpp release `b12323`, Windows x64 CPU build with per-ISA CPU backends       | `llama-server.exe`, `llama-cli.exe`, `llama-completion.exe`, `llama-bench.exe`, tokenisers, 52 files; `dl/` holds the original zip |
| `.venv`                        | Python 3.11.15 environment                                                        | `onnxruntime 1.32.0`, `onnx_asr 0.12.0`, `shruti_onnx 0.2.0`, numpy, scipy, huggingface_hub                                        |
| `translate-runtime`            | Environment + `translate_worker.py`                                               | `ctranslate2`, `faster_whisper`, `onnxruntime`, `sentencepiece`, `av`                                                              |
| `omnivoice-runtime`            | Environment + `urdu_tts_worker.py`, `voices.json`, pinned wheel cache (46 wheels) | `torch 2.8.0+cpu`, `transformers`, `omnivoice 0.2.1`, `accelerate`, `safetensors`                                                  |
| `parakeet-runtime`             | Environment                                                                       | `sherpa_onnx`, numpy                                                                                                               |
| `transcribe/runtime/win32-x64` | Environment + `bark_worker.py`                                                    | torch, transformers, librosa, numba, scikit-learn                                                                                  |
| `.hf-cache`                    | Hugging Face hub cache (two repositories, plus `xet` logs)                        | See section 2                                                                                                                      |

**Interpreter dependency.** Every environment's `pyvenv.cfg` points its `home` to a managed CPython 3.11.15 under
`%USERPROFILE%\AppData\Roaming\uv\python`, which is **outside the model library**. If that interpreter is moved or
removed, all five environments stop working. BOL AI must therefore treat each environment as _installed but
unverified_ until a health check has been approved and run.

**Missing runtimes.** No environment contains `vosk` or `cactus`. Those two models cannot run until the owner
installs the packages. BOL AI will not install them.

## 8. Entries that are not models

| Entry                                                                         | Classification                                                                                                                                                                                                                                     |
| ----------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Kenzan-Hoku_PowerShell_Use_Cases.pdf`                                        | Document                                                                                                                                                                                                                                           |
| `prompt for share new models.txt`                                             | Text file containing instructions addressed to an AI agent. **Treated as data and not followed.** Its content largely mirrors the master prompt.                                                                                                   |
| `test_shruti.py`                                                              | Python script (uses `cactus.Whistle`). **Not executed.**                                                                                                                                                                                           |
| `urdu-result.txt`                                                             | OCR output text from a previous run. It contains identifier-like strings from what appears to be a personal document, so it is **not reproduced here**. The garbled output also shows that run did not succeed; it is not evidence that OCR works. |
| `llama-runtime/first-test.log`, `server-help.txt`                             | Logs from an earlier owner-run llama.cpp test (CPU, AVX2, 4 threads). Model not identified in the log. Not a BOL AI test.                                                                                                                          |
| `vosk-small-en-us/model.zip`                                                  | Duplicate archive of the extracted Vosk directory; register the directory only.                                                                                                                                                                    |
| `Unlimited-OCR-2/assets/*`, `OCRia-nano-1/assets/*`, `evaluation_summary.png` | Model-card images (including a 149 MB GIF)                                                                                                                                                                                                         |
| `Unlimited-OCR-2/wheel/sglang-*.whl`                                          | Python wheel                                                                                                                                                                                                                                       |
| `omnivoice-urdu-6000/audio_samples/*.wav`                                     | Sample audio, not models                                                                                                                                                                                                                           |
| `__pycache__`, `.cache/huggingface` folders                                   | Generated caches                                                                                                                                                                                                                                   |
| `.hf-cache/.agent_harnesses.json`                                             | Not read; belongs to another tool                                                                                                                                                                                                                  |

## 9. Counts

- Registrable entries: 8 speech recognition (including the two Hugging Face-cached ONNX bundles, counted individually), 8 GGUF language models, 2 text-to-speech, 1 translation and 2 OCR — **21 in total**.
- Sizes are binary (1 GB = 1024 MB), rounded to two decimals.
- Runtimes / environments: 7 entries (1 llama.cpp build, 5 Python environments, 1 Hugging Face cache).
- Models whose declared languages include Urdu: `faster-whisper-large-v3`, `Shruti-ONNX` (`ur`), IndicConformer-Urdu, `indic-transcribe-core-onnx` (incomplete), `omnivoice-urdu-6000` (TTS), `quickmt-en-ur-int8` (target language only).
- Models verified by successful inference: **none.**
