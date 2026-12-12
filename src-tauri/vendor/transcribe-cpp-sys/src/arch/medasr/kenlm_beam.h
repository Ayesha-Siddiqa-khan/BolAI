#pragma once

#include <cstdint>
#include <string>
#include <vector>

namespace transcribe {
class Tokenizer;
}

namespace transcribe::medasr {

struct MedAsrDecoderConfig {
    std::string kenlm_path;
    int         beam_width = 8;
    float       alpha      = 0.5f;
    float       beta       = 1.5f;
};

/// Configure the MedASR CTC decoder for subsequent runs.
/// Passing an empty or null `kenlm_path` restores Standard greedy CTC decoding.
void set_medasr_decoder_config(const char * kenlm_path, int beam_width, float alpha, float beta);

/// Snapshot the current MedASR decoder configuration.
MedAsrDecoderConfig get_medasr_decoder_config();

/// Decode CTC logits `[T_enc, vocab]` using KenLM-guided prefix beam search
/// when `kenlm_path` is configured and loads successfully.
/// Returns false on failure. The caller selects Standard separately.
bool decode_ctc_beam_kenlm(const float *               logits,
                           int                         vocab,
                           int                         T_enc,
                           int                         blank_id,
                           const transcribe::Tokenizer & tok,
                           std::vector<int> &          out_tokens,
                           std::vector<int> &          out_frames);

}  // namespace transcribe::medasr
