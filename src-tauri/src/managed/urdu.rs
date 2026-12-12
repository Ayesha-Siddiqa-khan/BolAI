//! Pinned Windows Urdu catalogue. File sizes and LFS hashes come from the pinned publisher revisions.
use super::{LocalFile, ManagedModel, RemoteFile, Runtime};

pub(super) const MODELS: &[ManagedModel] = &[
    {
        const REPO: &str = "adidsh/indic-transcribe-core-int8-onnx";
        const REV: &str = "6c9aa2419eecb30d49b68170e5b5bfe4075e94a7";
        ManagedModel {
            id: "indic-transcribe-core-onnx",
            name: "Indic Transcribe Core ONNX",
            description: "Canary encoder-decoder for native-script Urdu dictation.",
            backend: "canary_onnx",
            licence: "Indic Open Model License v1.0",
            runtime_licence: "MIT (ONNX Runtime)",
            permitted_use: "Local inference subject to the licence terms and commercial thresholds.",
            licence_url: "https://huggingface.co/adidsh/indic-transcribe-core-int8-onnx/blob/6c9aa2419eecb30d49b68170e5b5bfe4075e94a7/LICENSE",
            requirements: "Needs the FP32 encoder (encoder_fp32.onnx and encoder_fp32.onnx.data). No public repository hosts those two files: the publisher ships safetensors and .nemo, and the ONNX package ships only an INT8 encoder that does not reproduce the model. Import both files from a folder that already has them; the catalogue checks them byte for byte, downloads the rest and sets up the runtime.",
            revision: REV,
            language: "ur",
            languages: &["ur"],
            runtime: Runtime::Onnx,
            assets: &[],
            files: &[
                pinned!(REPO, REV, "LICENSE", 25546, "b39f2a9cb2d5ace3a03f4425cbc6db38ebd9a53ab7a7648d67dc1e0998ad75c2"),
                pinned!(REPO, REV, "NOTICE.md", 1651, "55fb4eb04ebf745ee274b60a26a7bd9c8beeab2f74391f62ae1fd3a0781b8230"),
                pinned!(REPO, REV, "config/config.json", 923, "0c4a21e4b492c8351bc7c2a5f134e9afab4ff88e0933b41cd90a4ddbbc8e02e7"),
                pinned!(REPO, REV, "config/generation_config.json", 175, "c4f8a41e1aaa29582d74bd8ad959ebca2ed5fd16e5081fa203624c65fcbb5ef0"),
                pinned!(REPO, REV, "config/tokenizer_config.json", 3446, "171cea93b631eeaaf468911568602ae9c917dc340de375573244e59fb3c79d3a"),
                pinned!(REPO, REV, "model/bodhan_vocab.json", 86885, "571fa2fac0efa0cb7c4196cb17e899560cf0c91510f7f2d739243d3766d5fb44"),
                pinned!(REPO, REV, "model/tokenizer_multilingual.model", 342090, "caac4b6023fe90422bd2658f89e18b9eda53b78bb54be85a212ebba480dc29bd"),
                pinned!(REPO, REV, "model/tokenizer_spl_tokens.model", 270087, "9284f78edfa1f1ffa27d392ff83808f201159054866e07ea07584254718445b1"),
                // The decoder is published here and is the one the FP32 export
                // is used with: the encoder is the only quantised part that
                // had to be replaced.
                pinned!(REPO, REV, "model/decoder.onnx", 448247830, "1a32e97e950ad2ccbcb65057f490a8c5b8170f7e4268b0fa9c650dad77e7e47d"),
            ],
            // The package's own `model/encoder.onnx` is the INT8 encoder, which
            // does not reproduce the published model: its hidden states barely
            // correlate with the FP32 export, so the decoder ignores the audio
            // and repeats a few tokens. The FP32 export (`encoder_fp32.onnx`
            // plus its external weights) is the working encoder, and it is not
            // published by any repository, so the user imports it.
            local_files: &[
                LocalFile {
                    path: "model/encoder_fp32.onnx",
                    size: 1_635_900,
                    sha256: "02172cb902ed4045f83b028a1ceb53bd083e851fc9f23f16d8c3628152629b65",
                },
                LocalFile {
                    path: "model/encoder_fp32.onnx.data",
                    size: 3_243_675_648,
                    sha256: "d9030ef5eba063e85f938af879b93283b61ba9fc31a6b41ab36618da01692478",
                },
            ],
            source_url: "https://huggingface.co/bodhan-ai/indic-transcribe-core",
            // Keep any previously downloaded INT8 encoder on disk. The worker
            // selects the imported FP32 encoder when both are present.
            obsolete_files: &[],
        }
    },
    {
        const REPO: &str = "OpenVoiceOS/ai4bharat-indicconformer-ur-onnx";
        const REV: &str = "c93610bb4c08642b1e48b6f17b2141d5446898fc";
        ManagedModel {
            id: "indicconformer-urdu-onnx",
            name: "IndicConformer Urdu ONNX",
            description: "AI4Bharat Conformer with CTC decoding for Urdu.",
            backend: "onnx_asr",
            licence: "MIT",
            runtime_licence: "MIT (onnx-asr and ONNX Runtime)",
            permitted_use: "Use subject to the licence and copyright notice requirements.",
            licence_url: "https://huggingface.co/OpenVoiceOS/ai4bharat-indicconformer-ur-onnx/blob/c93610bb4c08642b1e48b6f17b2141d5446898fc/README.md",
            requirements: "",
            revision: REV,
            language: "ur",
            languages: &["ur"],
            runtime: Runtime::Onnx,
            assets: &[],
            local_files: &[],
            source_url: "",
            obsolete_files: &[],
            files: &[
                pinned!(REPO, REV, "README.md", 815, "36b766bc96c43b62bf3c66ddd4ef5c58170e997f813f8e33318bd1f43f2c7bf8"),
                pinned!(REPO, REV, "config.json", 119, "4bfb1d53736f8b675b784d6ece61f5b8e7ae73ca2c0ed4c232e9135ac44ab909"),
                pinned!(REPO, REV, "model.int8.onnx", 137677313, "e4e3ac4b30544c1f2b3531c791d4986341df61f40ea25d93050f135e02f6faac"),
                pinned!(REPO, REV, "vocab.txt", 2066, "9ff846180aaf3aa1821dd04a4eaee49c08660d83a56a3760e4ae7a08f0ae50dd"),
            ],
        }
    },
];
