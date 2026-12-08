//! Pinned Windows Urdu catalogue. File sizes and LFS hashes come from the pinned publisher revisions.
use super::{ManagedModel, RemoteFile, Runtime};

pub(super) const MODELS: &[ManagedModel] = &[
    {
        const REPO: &str = "Henil1/indic-lekhan";
        const REV: &str = "d13a34654cf84f5db266d3e36737f9f22e1183f4";
        ManagedModel {
            id: "indic-lekhan-urdu-int8",
            name: "Indic Lekhan Urdu INT8",
            description: "Streaming Zipformer for Urdu dictation.",
            backend: "lekhan",
            licence: "CC BY 4.0",
            runtime_licence: "Apache-2.0 (Sherpa ONNX)",
            permitted_use: "Use with attribution, subject to the licence terms.",
            licence_url: "https://huggingface.co/Henil1/indic-lekhan/blob/d13a34654cf84f5db266d3e36737f9f22e1183f4/README.md",
            revision: REV,
            language: "ur",
            runtime: Runtime::UrduOnnx,
            files: &[
                pinned!(REPO, REV, "640ms/encoder.int8.onnx", 26600262, "ff41c9251933ae3623b014ce42b502b9ade32d7646330286bdf3992d6aee85b9"),
                pinned!(REPO, REV, "640ms/decoder.int8.onnx", 1052689, "ffd6830adb9da04c91dfea514a8a5b546ee55dd3b0d61e82cb61ed1966db4100"),
                pinned!(REPO, REV, "640ms/joiner-ur.int8.onnx", 781479, "efa060b0ab8e8bdef184584445931b39d6f8a22b20d3796950a18dd655da9711"),
                pinned!(REPO, REV, "640ms/tokens.txt", 20578, "7b954984d94ed30f54a41e1f24e397f97c81d77bf0436f1102b05fe2d5605c67"),
                pinned!(REPO, REV, "README.md", 3405, "259a0106995a53e432ba45fe085e5df72a7240cf1ea25951325c2e6de5996151"),
            ],
        }
    },
    {
        const REPO: &str = "antoineheureux/Urdu_ASR";
        const REV: &str = "fc1e312dd425f8f1b55b3c25635c604aa4079cc8";
        ManagedModel {
            id: "espnet-urdu-asr",
            name: "ESPnet Urdu ASR Conformer",
            description: "Conformer with joint attention and CTC decoding for Urdu.",
            backend: "espnet",
            licence: "CC BY 4.0",
            runtime_licence: "Apache-2.0 (ESPnet)",
            permitted_use: "Use with attribution, subject to the licence terms.",
            licence_url: "https://huggingface.co/antoineheureux/Urdu_ASR/blob/fc1e312dd425f8f1b55b3c25635c604aa4079cc8/README.md",
            revision: REV,
            language: "ur",
            runtime: Runtime::Espnet,
            files: &[
                pinned!(REPO, REV, "data/ur_token_list/bpe_bpe_ur3000_en1000/bpe.model", 358928, "2ee40f9ec774db6f2a4b2d9365dbeee9ec4479fcc81327f813898f40defc6d29"),
                pinned!(REPO, REV, "exp/asr_cs_bpe2000_RTX4000_aug0.3/config.yaml", 48399, "19adfb3a3333825c3aed7dc36cc618c6ecc2b9e464b13754722258fb3c8b2e23"),
                pinned!(REPO, REV, "exp/asr_cs_bpe2000_RTX4000_aug0.3/valid.acc.ave_5best.pth", 184450030, "a471e0f54dbfd0d43508b5dc256a861c662fa0c531c827a0b41c259704c3a043"),
                pinned!(REPO, REV, "exp/asr_stats_raw_ur_bpe_split3000-1000_sp/train/feats_stats.npz", 1402, "7fda22ce589793f8b841724494275691b031bc9d944faa941c109a079f3c20b0"),
                pinned!(REPO, REV, "README.md", 51043, "177745cac6419b51f26203624d1361d8cad59f67c8ce57dd9258dc51ff1aae09"),
            ],
        }
    },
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
            revision: REV,
            language: "ur",
            runtime: Runtime::UrduOnnx,
            files: &[
                pinned!(REPO, REV, "LICENSE", 25546, "b39f2a9cb2d5ace3a03f4425cbc6db38ebd9a53ab7a7648d67dc1e0998ad75c2"),
                pinned!(REPO, REV, "NOTICE.md", 1651, "55fb4eb04ebf745ee274b60a26a7bd9c8beeab2f74391f62ae1fd3a0781b8230"),
                pinned!(REPO, REV, "config/config.json", 923, "0c4a21e4b492c8351bc7c2a5f134e9afab4ff88e0933b41cd90a4ddbbc8e02e7"),
                pinned!(REPO, REV, "config/generation_config.json", 175, "c4f8a41e1aaa29582d74bd8ad959ebca2ed5fd16e5081fa203624c65fcbb5ef0"),
                pinned!(REPO, REV, "config/tokenizer_config.json", 3446, "171cea93b631eeaaf468911568602ae9c917dc340de375573244e59fb3c79d3a"),
                pinned!(REPO, REV, "model/bodhan_vocab.json", 86885, "571fa2fac0efa0cb7c4196cb17e899560cf0c91510f7f2d739243d3766d5fb44"),
                pinned!(REPO, REV, "model/encoder.onnx", 1121847999, "d25b1a9fcba2888c44428a0df46a2574b17692e937124a8f6328acf330e29de1"),
                pinned!(REPO, REV, "model/decoder.onnx", 448247830, "1a32e97e950ad2ccbcb65057f490a8c5b8170f7e4268b0fa9c650dad77e7e47d"),
            ],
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
            revision: REV,
            language: "ur",
            runtime: Runtime::UrduOnnx,
            files: &[
                pinned!(REPO, REV, "README.md", 815, "36b766bc96c43b62bf3c66ddd4ef5c58170e997f813f8e33318bd1f43f2c7bf8"),
                pinned!(REPO, REV, "config.json", 119, "4bfb1d53736f8b675b784d6ece61f5b8e7ae73ca2c0ed4c232e9135ac44ab909"),
                pinned!(REPO, REV, "model.int8.onnx", 137677313, "e4e3ac4b30544c1f2b3531c791d4986341df61f40ea25d93050f135e02f6faac"),
                pinned!(REPO, REV, "vocab.txt", 2066, "9ff846180aaf3aa1821dd04a4eaee49c08660d83a56a3760e4ae7a08f0ae50dd"),
            ],
        }
    },
];
