//! Pinned IndicTrans2 translation models used by Computer Audio output.
//!
//! Two small ONNX bundles, one for each direction: English into Urdu and Urdu
//! into English. They share the ONNX Runtime environment the Urdu speech models
//! install, and the tokenizer is read from the bundle itself, so no extra
//! Python package is needed. File sizes and LFS hashes come from the pinned
//! publisher revisions.
use super::{ManagedModel, RemoteFile, Runtime};

const EN_UR_REPO: &str = "hari31416/indictrans2-en-indic-dist-200M-ONNX-int8";
const EN_UR_REV: &str = "1eaa43a3fb76f382f1b22c76e56f6ab4926ad68b";
const UR_EN_REPO: &str = "hari31416/indictrans2-indic-en-dist-200M-ONNX-int8";
const UR_EN_REV: &str = "a7ecdc0ba73148c6e1d051ca372332471d8aff4f";

pub(super) const MODELS: &[ManagedModel] = &[
    {
        const REPO: &str = EN_UR_REPO;
        const REV: &str = EN_UR_REV;
        ManagedModel {
            id: "indictrans2-en-ur-int8",
            name: "IndicTrans2 English → Urdu",
            description: "Translates English into Urdu, in Urdu script. Used by Computer Audio translation output.",
            backend: "indictrans_onnx",
            licence: "MIT",
            runtime_licence: "MIT (ONNX Runtime)",
            permitted_use: "Local inference subject to the MIT licence and its copyright notice.",
            licence_url: "https://huggingface.co/hari31416/indictrans2-en-indic-dist-200M-ONNX-int8/blob/1eaa43a3fb76f382f1b22c76e56f6ab4926ad68b/README.md",
            requirements: "Runs on the shared CPU ONNX runtime. No GPU is needed.",
            revision: REV,
            language: "ur",
            languages: &["en", "ur"],
            runtime: Runtime::Onnx,
            assets: &[],
            local_files: &[],
            source_url: "",
            obsolete_files: &[],
            files: &[
                pinned!(REPO, REV, "config.json", 1371,
                    "1429519f3b36f8bab631ed632b328a3422c19c4225c825dcde27c545746f475e"),
                pinned!(REPO, REV, "generation_config.json", 163,
                    "6c8b29ae72e680d5a2d9e849567f6f556d3f4e9bbd42434964a646f49b556972"),
                pinned!(REPO, REV, "tokenizer_meta.json", 70,
                    "9f18574a040d815695f98ac53e7d8ca18ae38b90a339eb59301690fccfc62437"),
                pinned!(REPO, REV, "tokenizer_src.json", 3906621,
                    "ac1930c411028ba3a7929f35bc7f62d2e5e837ca24150b661de4f4606469eeca"),
                pinned!(REPO, REV, "tokenizer_tgt.json", 23869629,
                    "51b05cd37636765e158146534d54452be558df32c6ab06ba4caeecdd0266a580"),
                pinned!(REPO, REV, "encoder_model.onnx", 831399,
                    "87c3d6c6fbc48d9d7081927f3bd59915d5443a06cb63460e0d3705bae74de5a9"),
                pinned!(REPO, REV, "encoder_model.onnx.data", 73791488,
                    "71a4d119514411a3cb3f9d76d2d88d5c4eac7c8e907397d62d5b29e2468a0c16"),
                pinned!(REPO, REV, "decoder_model.onnx", 2037502,
                    "58c0fafb7ba0f343acba8643a386fab08143d49ef24472cefaecc87080f44e75"),
                pinned!(REPO, REV, "decoder_with_past_model.onnx", 1850479,
                    "a2e9a87ff7563f5fc87fe8102188be37fb66771cf30970e649ca67be7f895497"),
                pinned!(REPO, REV, "decoder_shared.onnx.data", 203048944,
                    "902314746ac629ae2ff584709c03eecdb0b3f7be4fb70ce0ff1bfbe66f14e574"),
            ],
        }
    },
    {
        const REPO: &str = UR_EN_REPO;
        const REV: &str = UR_EN_REV;
        ManagedModel {
            id: "indictrans2-ur-en-int8",
            name: "IndicTrans2 Urdu → English",
            description: "Translates Urdu into English. Used by Computer Audio translation output.",
            backend: "indictrans_onnx",
            licence: "MIT",
            runtime_licence: "MIT (ONNX Runtime)",
            permitted_use: "Local inference subject to the MIT licence and its copyright notice.",
            licence_url: "https://huggingface.co/hari31416/indictrans2-indic-en-dist-200M-ONNX-int8/blob/a7ecdc0ba73148c6e1d051ca372332471d8aff4f/README.md",
            requirements: "Runs on the shared CPU ONNX runtime. No GPU is needed.",
            revision: REV,
            language: "en",
            languages: &["ur", "en"],
            runtime: Runtime::Onnx,
            assets: &[],
            local_files: &[],
            source_url: "",
            obsolete_files: &[],
            files: &[
                pinned!(REPO, REV, "config.json", 1370,
                    "7268e8cc0fb12d2791d5380595eb44039d03a2066c995f99a1bcc9da8d1100a6"),
                pinned!(REPO, REV, "generation_config.json", 163,
                    "6c8b29ae72e680d5a2d9e849567f6f556d3f4e9bbd42434964a646f49b556972"),
                pinned!(REPO, REV, "tokenizer_meta.json", 70,
                    "3e4a3e3131ae95cfd8a84d0de5ca1b00a06752fcebae44b3e641c909166d7d1d"),
                pinned!(REPO, REV, "tokenizer_src.json", 23876630,
                    "d15ba1265a61b3b66122aab74e888442093a2c711f51b0f9896108661e1d346c"),
                pinned!(REPO, REV, "tokenizer_tgt.json", 3899748,
                    "053e948b03403ad9adc43a08e7e5c5d83854fffeddf1aae85e3ca82258698575"),
                pinned!(REPO, REV, "encoder_model.onnx", 831436,
                    "79dd1c3d9f90f8bbd48effcc2d150616ac3a97525c8081481f14cd5095567ca6"),
                pinned!(REPO, REV, "encoder_model.onnx.data", 120068096,
                    "6c402df00dfc45a69607e0231e1e5fd884508b19ca664836c94dd61bfa1ba137"),
                pinned!(REPO, REV, "decoder_model.onnx", 1585382,
                    "845cdbaf0ee97d3c8ddff249a2e2d6e475d7ae1781157fcc6d0d651405bb8dd6"),
                pinned!(REPO, REV, "decoder_with_past_model.onnx", 1398395,
                    "bcc818db56bc681fab2d50ca31b99dbcb5f82abbce4dccc92946edf5906fa86e"),
                pinned!(REPO, REV, "decoder_shared.onnx.data", 110052040,
                    "abe939ce4d60bcbb9744790640188686c8af084083eb50d63bdbb7266a325d9a"),
            ],
        }
    },
];

/// The language tags the bundle expects in its input, as (source, target).
pub fn language_pair(id: &str) -> Option<(&'static str, &'static str)> {
    match id {
        "indictrans2-en-ur-int8" => Some(("eng_Latn", "urd_Arab")),
        "indictrans2-ur-en-int8" => Some(("urd_Arab", "eng_Latn")),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_translation_model_has_a_direction() {
        for model in MODELS {
            let (src, tgt) = language_pair(model.id).expect("translation direction");
            assert_ne!(src, tgt);
            assert!(model.files.iter().any(|f| f.path == "encoder_model.onnx"));
            assert!(model.files.iter().any(|f| f.path == "tokenizer_src.json"));
            assert!(model.files.iter().any(|f| f.path == "tokenizer_tgt.json"));
        }
    }
}
