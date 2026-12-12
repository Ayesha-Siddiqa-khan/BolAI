//! Pinned medical catalogue. File sizes and LFS hashes are taken from the
//! exact publisher revisions below; native runtime archives are pinned to the
//! publisher's own GitHub release asset and its SHA-256 digest.
//!
//! No medical model has its own Python environment: all four run in the shared
//! runtime the English models already install.
use super::{ManagedModel, NativeAsset, RemoteFile, Runtime};

const OMI_REPO: &str = "omi-health/omi-med-stt-v1-gguf";
const OMI_REV: &str = "30d74219feead34843fae59e855f740db78ed2bd";
const OMI_RUNTIME_URL: &str = "https://github.com/Omi-Health/omi-med-stt-runtime/releases/download/parakeet-cpp-b11fe5bc-omi-med-adapter-v2/omi-med-stt-parakeet-cpp-windows-x86_64-cpu.zip";

const VIBEVOICE_REPO: &str = "ggml-org/VibeVoice-ASR-GGUF";
const VIBEVOICE_REV: &str = "e010fe1a89c48d696c11e57816c1da1b8406c305";
const LLAMA_URL: &str = "https://github.com/ggml-org/llama.cpp/releases/download/b13079/llama-b13079-bin-win-cpu-x64.zip";

const WHISPER_MED_REPO: &str = "yehiazak/whisper-largev3-medical";
const WHISPER_MED_REV: &str = "28d0cedf80a88d438153d5d024ef633672b705e7";

const PARROTLET_REPO: &str = "ekacare/parrotlet-a-2.5-pro";
const PARROTLET_REV: &str = "520dad753507b5480cccb3d5f6709c05fc5b2485";

pub(super) const MODELS: &[ManagedModel] = &[
    // Omi Med STT: Parakeet-TDT 0.6B medical fine-tune in GGUF, run through the
    // publisher's pinned parakeet.cpp C API bundle.
    {
        ManagedModel {
            id: "omi-med-stt-q8",
            name: "Omi Med STT v1 Q8",
            description: "English medical dictation for medication and clinical terms. The publisher reports 7.10% WER and 2.16% medical WER for this CPU GGUF on 7.18 hours of clinical audio.",
            backend: "omi_med",
            licence: "CC BY 4.0",
            runtime_licence: "MIT (omi-med-stt-runtime, parakeet.cpp, ggml)",
            permitted_use: "Local inference under CC BY 4.0; keep the Omi Health and NVIDIA attribution.",
            licence_url: "https://huggingface.co/omi-health/omi-med-stt-v1-gguf",
            requirements: "Windows x64, CPU only. About 1 GB of model files plus the shared runtime; 2 GB free memory. Not clinically validated; transcripts need review.",
            revision: OMI_REV,
            language: "en",
            languages: &["en"],
            runtime: Runtime::English,
            files: &[RemoteFile {
                repo: OMI_REPO,
                revision: OMI_REV,
                name: "omi-med-stt-v1-q8_0.gguf",
                path: "omi-med-stt-v1-q8_0.gguf",
                size: 929_205_888,
                sha256: "c4f364a730df7aa9bb0714cda1b1ad5e3104331db9919bb0e2a379d0fb64dbab",
            }],
            local_files: &[],
            source_url: "",
            obsolete_files: &[],
            assets: &[NativeAsset {
                url: OMI_RUNTIME_URL,
                size: 58_318_999,
                sha256: "11ed13b50ec01c6da1ff1e0f172714f2be17d5cdb0912a900e1adac9dedc9e33",
                dir: "omi-med-stt",
                marker: "build/Release/parakeet.dll",
            }],
        }
    },
    // VibeVoice-ASR Q4_K_M with the Q8_0 audio projector, run by the pinned
    // llama.cpp multimodal CLI (llama.cpp PR 32329).
    {
        ManagedModel {
            id: "vibevoice-asr-q4",
            name: "VibeVoice-ASR Q4",
            description: "General multilingual ASR with speaker turns and timestamps for code-switched clinical notes. Microsoft reports 7.99% WER on English MLC-Challenge for the 7B model; this Q4 quantisation may differ.",
            backend: "vibevoice_asr",
            licence: "MIT",
            runtime_licence: "MIT (llama.cpp)",
            permitted_use: "Use subject to the MIT licence; keep the Microsoft and llama.cpp notices.",
            licence_url: "https://huggingface.co/microsoft/VibeVoice-ASR",
            requirements: "64-bit CPU with AVX2; 12 GB RAM recommended (about 8 GB free while running). This llama.cpp build is CPU-only (no CUDA/Vulkan), and older CPUs are much slower. About 5.5 GB of model files. General-purpose, not clinically validated.",
            revision: VIBEVOICE_REV,
            language: "en",
            languages: &[
                "en", "zh", "es", "pt", "de", "ja", "ko", "fr", "ru", "id", "sv", "it",
                "he", "nl", "pl", "no", "tr", "th", "ar", "hu", "ca", "cs", "da", "fa",
                "af", "hi", "fi", "et", "aa", "el", "ro", "vi", "bg", "is", "sl", "sk",
                "lt", "sw", "uk", "kl", "lv", "hr", "ne", "sr", "tl", "yi", "ms", "ur",
                "mn", "hy", "jv",
            ],
            runtime: Runtime::English,
            files: &[
                RemoteFile {
                    repo: VIBEVOICE_REPO,
                    revision: VIBEVOICE_REV,
                    name: "VibeVoice-ASR-Q4_K_M.gguf",
                    path: "VibeVoice-ASR-Q4_K_M.gguf",
                    size: 4_683_072_192,
                    sha256: "63249da322c675e0c41a70d62097a0f7f346af5f31bdf5cba47f6adf0d89628e",
                },
                RemoteFile {
                    repo: VIBEVOICE_REPO,
                    revision: VIBEVOICE_REV,
                    name: "mmproj-VibeVoice-ASR-Q8_0.gguf",
                    path: "mmproj-VibeVoice-ASR-Q8_0.gguf",
                    size: 840_093_952,
                    sha256: "407164bebeda21fb6fc574ffcde3802dd58699819a47337b1ec6428f356861d6",
                },
            ],
            local_files: &[],
            source_url: "",
            obsolete_files: &[],
            assets: &[NativeAsset {
                url: LLAMA_URL,
                size: 25_640_506,
                sha256: "a34830c6a18f9a3409eebf5ad83d64d06acb74e252612a26b9e10cf4f0f36451",
                dir: "llama-b13079",
                marker: "llama-mtmd-cli.exe",
            }],
        }
    },
    // Whisper large-v3 medical fine-tune. The publisher ships no GGUF or
    // CTranslate2 build, so its original safetensors and tokenizer are run
    // as-is by the shared Transformers runtime: nothing is converted, and the
    // fine-tune, vocabulary and tokenizer stay byte-identical.
    {
        ManagedModel {
            id: "whisper-large-v3-medical",
            name: "Whisper Large V3 Medical",
            description: "English and Arabic medical dictation from a Whisper large-v3 fine-tune. The publisher reports 4.12% WER (not Semantic WER) on the Paul Mooney medical ASR set.",
            backend: "whisper_transformers",
            licence: "Apache-2.0",
            runtime_licence: "Apache-2.0 (PyTorch, Transformers); shared runtime",
            permitted_use: "Use under the Apache-2.0 licence; keep the model card and OpenAI notice.",
            licence_url: "https://huggingface.co/yehiazak/whisper-largev3-medical",
            requirements: "12 GB RAM recommended (about 8 GB free while running) for the fp32 weights; an NVIDIA GPU (CUDA) is used when PyTorch finds one. About 6.2 GB of weights; audio is processed in 30-second chunks. Not clinically validated; transcripts need review.",
            revision: WHISPER_MED_REV,
            language: "en",
            languages: &["en", "ar"],
            runtime: Runtime::English,
            files: &[
                pinned_file(WHISPER_MED_REPO, WHISPER_MED_REV, "config.json", 1312,
                    "5c677695bf7032e4beac971dc5ff0380efb60154ccdd4e75aa75844428a8517e"),
                pinned_file(WHISPER_MED_REPO, WHISPER_MED_REV, "generation_config.json", 3898,
                    "3d430c0dcfa480b22e6e9922d74e597ee6a0ca2df949469584fdcf9ccaf4c7f7"),
                pinned_file(WHISPER_MED_REPO, WHISPER_MED_REV, "preprocessor_config.json", 340,
                    "7ccc62c6f2765af1f3b46c00c9b5894426835a05021c8b9c01eecb6dfb542711"),
                pinned_file(WHISPER_MED_REPO, WHISPER_MED_REV, "tokenizer_config.json", 282_843,
                    "844b642c73a91359722f47b35705f7174686df33d252695d8572cf9ac03a6389"),
                pinned_file(WHISPER_MED_REPO, WHISPER_MED_REV, "added_tokens.json", 34_648,
                    "3c51f66c4c21f9e126970078f11ae77a78c74aee8df606ee9daba86e467108e0"),
                pinned_file(WHISPER_MED_REPO, WHISPER_MED_REV, "merges.txt", 493_869,
                    "2df2990a395e35e8dfbc7511e08c12d56018d8d04691e0133e5d63b21e154dc6"),
                pinned_file(WHISPER_MED_REPO, WHISPER_MED_REV, "normalizer.json", 52_666,
                    "bf1c507dc8724ca9cf9903640dacfb69dae2f00edee4f21ceba106a7392f26dd"),
                pinned_file(WHISPER_MED_REPO, WHISPER_MED_REV, "special_tokens_map.json", 2186,
                    "baea4ea09372eb4fca86b4e4346139fd73cb807d5087e9de0948e971739c3e74"),
                pinned_file(WHISPER_MED_REPO, WHISPER_MED_REV, "vocab.json", 1_036_558,
                    "e2aa043ef015641d363d8288e7c241c85e36a5c761fb303598e0710233344387"),
                pinned_file(WHISPER_MED_REPO, WHISPER_MED_REV, "model.safetensors.index.json", 111_598,
                    "42cd1e689ab096987f668b944b9440547114e00ecfe49304e3bc70167234d5b3"),
                pinned_file(WHISPER_MED_REPO, WHISPER_MED_REV, "model-00001-of-00002.safetensors",
                    4_993_448_880,
                    "66284281a485dbc900cc90487efcceeb25df4fa5d0fddbfc4037d067643f6caa"),
                pinned_file(WHISPER_MED_REPO, WHISPER_MED_REV, "model-00002-of-00002.safetensors",
                    1_180_663_192,
                    "1ddfbb4e610f74e25c74ce057efea28b021c5fb1ccbfa2854d382c6dcfb88baf"),
            ],
            local_files: &[],
            source_url: "",
            obsolete_files: &[],
            assets: &[],
        }
    },
    // Parrotlet-a 2.5 Pro: a Whisper large-v3 encoder, a projector and a
    // MedGemma 4B decoder. Its publisher's loader is hash-pinned and run
    // locally; the decoder dominates memory, so GPU is recommended.
    {
        ManagedModel {
            id: "parrotlet-a-2.5-pro",
            name: "EkaCare Parrotlet 2.5 Pro",
            description: "Medical speech-LLM for Indian English, Hindi, Marathi, Kannada and Telugu with code-switching. The publisher reports 9.15 Semantic WER on Indian English medical conversations.",
            backend: "parrotlet",
            licence: "Health AI Developer Foundations Terms",
            runtime_licence: "Apache-2.0 (Whisper encoder, projector); shared runtime",
            permitted_use: "Local use only under the Health AI Developer Foundations Terms; derivatives keep the same terms.",
            licence_url: "https://developers.google.com/health-ai-developer-foundations/terms",
            requirements: "16 GB RAM recommended for the 4B decoder; an NVIDIA GPU with 12 GB+ VRAM is strongly recommended. CPU inference is supported but very slow. About 10 GB of weights. Audio is capped at 30 seconds per pass. Not clinically validated.",
            revision: PARROTLET_REV,
            language: "en",
            languages: &["en", "hi", "mr", "kn", "te"],
            runtime: Runtime::English,
            files: &[
                pinned_file(PARROTLET_REPO, PARROTLET_REV, "config.json", 6186,
                    "1db6d82ac828140df4026f03885a79fe65e1ef9a86ec7ae3154bb2fd6c22972a"),
                pinned_file(PARROTLET_REPO, PARROTLET_REV, "modelling_speech-llm.py", 9399,
                    "9d4b5d3fb55905b86a18294839313a20eb88cc3d8f62da1c9adf10486867acad"),
                pinned_file(PARROTLET_REPO, PARROTLET_REV, "encoder/added_tokens.json", 34_648,
                    "3c51f66c4c21f9e126970078f11ae77a78c74aee8df606ee9daba86e467108e0"),
                pinned_file(PARROTLET_REPO, PARROTLET_REV, "encoder/config.json", 1273,
                    "6530605ff466a4ad6ad1e259f16e82bc7ce0ff33117af1eb32a31df55e0d629b"),
                pinned_file(PARROTLET_REPO, PARROTLET_REV, "encoder/merges.txt", 493_869,
                    "2df2990a395e35e8dfbc7511e08c12d56018d8d04691e0133e5d63b21e154dc6"),
                pinned_file(PARROTLET_REPO, PARROTLET_REV, "encoder/model.safetensors", 1_273_988_176,
                    "c33870544b38bb32550137735480ca28b5cd5af7db586bc14bb7eb7e0334b707"),
                pinned_file(PARROTLET_REPO, PARROTLET_REV, "encoder/normalizer.json", 52_666,
                    "bf1c507dc8724ca9cf9903640dacfb69dae2f00edee4f21ceba106a7392f26dd"),
                pinned_file(PARROTLET_REPO, PARROTLET_REV, "encoder/preprocessor_config.json", 357,
                    "654cf18d3e163b948ceaf9766da56ce0b52de265d58673cf61c9376f126bd499"),
                pinned_file(PARROTLET_REPO, PARROTLET_REV, "encoder/special_tokens_map.json", 2186,
                    "baea4ea09372eb4fca86b4e4346139fd73cb807d5087e9de0948e971739c3e74"),
                pinned_file(PARROTLET_REPO, PARROTLET_REV, "encoder/tokenizer_config.json", 282_894,
                    "625aafb28868f8c5f42edeab9fa55150c5b68e82ddf1a5417d8035645e6913b9"),
                pinned_file(PARROTLET_REPO, PARROTLET_REV, "encoder/vocab.json", 1_036_558,
                    "e2aa043ef015641d363d8288e7c241c85e36a5c761fb303598e0710233344387"),
                pinned_file(PARROTLET_REPO, PARROTLET_REV, "decoder/chat_template.jinja", 1532,
                    "7de1c58e208eda46e9c7f86397df37ec49883aeece39fb961e0a6b24088dd3c4"),
                pinned_file(PARROTLET_REPO, PARROTLET_REV, "decoder/config.json", 2727,
                    "8caadca019c5a4b9e156ca50f8a7c3d72cd7ddae12fac0a69f3556f8e94e7384"),
                pinned_file(PARROTLET_REPO, PARROTLET_REV, "decoder/generation_config.json", 158,
                    "39112abdd0cf567284fc91d7a18fb209555d427b587d4cf8d90bdd153d4c9c6b"),
                pinned_file(PARROTLET_REPO, PARROTLET_REV, "decoder/model-00001-of-00004.safetensors",
                    2_454_853_248,
                    "04051dde812dd5a6927d85c1de1416b82fc9795f9f078985eeef68c89606cf4b"),
                pinned_file(PARROTLET_REPO, PARROTLET_REV, "decoder/model-00002-of-00004.safetensors",
                    2_453_969_464,
                    "95f410ae2868f4b564739e88b2518f3b8d88c2edf5b7b8686e2728476f025c1c"),
                pinned_file(PARROTLET_REPO, PARROTLET_REV, "decoder/model-00003-of-00004.safetensors",
                    2_453_969_584,
                    "d5e9a0612904c20aaff3977f3b0b1baa22842c9850459eb27909b5beb225c59e"),
                pinned_file(PARROTLET_REPO, PARROTLET_REV, "decoder/model-00004-of-00004.safetensors",
                    1_237_485_400,
                    "8595ee0a84e27e7d34bc9dc488fe95c7406b5c25ed41540c8460b65d5959fac8"),
                pinned_file(PARROTLET_REPO, PARROTLET_REV, "decoder/model.safetensors.index.json", 90_593,
                    "a9ea19c50f3cac59cb704ca06df674fd170e896ee930557cf437ead2a806dc0e"),
                pinned_file(PARROTLET_REPO, PARROTLET_REV, "decoder/preprocessor_config.json", 570,
                    "f688d6bb20c5017601c4011de7ca656da8485b540b05013efdaf986c0fcc918d"),
                pinned_file(PARROTLET_REPO, PARROTLET_REV, "decoder/processor_config.json", 70,
                    "3ffd5f11778dc73e2b69b3c00535e4121e1badf7018136263cd17b5b34fbaa53"),
                pinned_file(PARROTLET_REPO, PARROTLET_REV, "decoder/special_tokens_map.json", 662,
                    "2f7b0adf4fb469770bb1490e3e35df87b1dc578246c5e7e6fc76ecf33213a397"),
                pinned_file(PARROTLET_REPO, PARROTLET_REV, "decoder/tokenizer.json", 33_385_132,
                    "b2b0e6a9cfe8541b0cf6b7c39acba652c96c6d816fc6568f82c664a8f750636e"),
                pinned_file(PARROTLET_REPO, PARROTLET_REV, "decoder/tokenizer_config.json", 1_155_925,
                    "5ded104eaa31941a3f914d02c9fa3f1654a9825ff6830e5c1bcb4cbf806a2fda"),
                pinned_file(PARROTLET_REPO, PARROTLET_REV, "projector/config.json", 469,
                    "c7f6cc6589d662e2ad1bd32a09d780e308ece14cbe216e3900e8ae79606b5f14"),
                pinned_file(PARROTLET_REPO, PARROTLET_REV, "projector/pytorch_model.bin", 41_958_809,
                    "cbf17931ebe657af24b5bd4a37e28d9309679c167ee30e3d37f7a56109a496ae"),
            ],
            local_files: &[],
            source_url: "",
            obsolete_files: &[],
            assets: &[],
        }
    },
];

const fn pinned_file(
    repo: &'static str,
    revision: &'static str,
    name: &'static str,
    size: u64,
    sha256: &'static str,
) -> RemoteFile {
    RemoteFile {
        repo,
        revision,
        name,
        path: name,
        size,
        sha256,
    }
}
