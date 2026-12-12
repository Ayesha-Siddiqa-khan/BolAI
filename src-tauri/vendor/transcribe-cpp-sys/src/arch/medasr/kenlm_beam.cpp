#include "kenlm_beam.h"

#include "transcribe-log.h"
#include "transcribe-tokenizer.h"

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <limits>
#include <memory>
#include <mutex>
#include <string>
#include <unordered_map>
#include <vector>

#ifdef _WIN32
#    ifndef NOMINMAX
#        define NOMINMAX
#    endif
#    ifndef WIN32_LEAN_AND_MEAN
#        define WIN32_LEAN_AND_MEAN
#    endif
#    include <windows.h>
#else
#    include <fcntl.h>
#    include <sys/mman.h>
#    include <sys/stat.h>
#    include <unistd.h>
#endif

namespace transcribe::medasr {

namespace {

constexpr float kNegInf       = -std::numeric_limits<float>::infinity();
constexpr float kLog10ToLn    = 2.30258509299404568402f;
constexpr int   kMaxLmOrder   = 6;

inline float log_add_exp(float a, float b) {
    if (a == kNegInf) {
        return b;
    }
    if (b == kNegInf) {
        return a;
    }
    if (a > b) {
        return a + std::log1p(std::exp(b - a));
    }
    return b + std::log1p(std::exp(a - b));
}

inline uint64_t combine_word_hash(uint64_t current, uint32_t next) {
    return (current * 8978948897894561157ULL) ^ (static_cast<uint64_t>(1u + next) * 17894857484156487943ULL);
}

inline float kenlm_prob_from_raw(float raw) {
    uint32_t bits = 0;
    std::memcpy(&bits, &raw, sizeof(bits));
    bits |= 0x80000000u;
    float out = 0.0f;
    std::memcpy(&out, &bits, sizeof(out));
    return out;
}

/// Replace UTF-8 U+2581 ("▁", E2 96 81) with '#' to match Google's lm_6.kenlm vocabulary.
std::string sp_token_to_kenlm_word(const std::string & piece) {
    std::string out;
    out.reserve(piece.size());
    for (size_t i = 0; i < piece.size();) {
        if (i + 2 < piece.size() && static_cast<unsigned char>(piece[i]) == 0xE2 &&
            static_cast<unsigned char>(piece[i + 1]) == 0x96 &&
            static_cast<unsigned char>(piece[i + 2]) == 0x81) {
            out.push_back('#');
            i += 3;
        } else {
            out.push_back(piece[i]);
            ++i;
        }
    }
    return out;
}

bool has_right_extension(float backoff) {
    // KenLM uses negative zero exclusively for contexts with no continuation.
    return backoff != 0.0f || !std::signbit(backoff);
}

/// Memory-mapped read-only KenLM Probing (format version 5, model_type=0) reader.
class KenLmProbingModel {
  public:
    struct State {
        uint32_t words[kMaxLmOrder - 1]{};
        float    backoff[kMaxLmOrder - 1]{};
        uint8_t  len = 0;

        bool operator==(const State & other) const {
            if (len != other.len) {
                return false;
            }
            for (uint8_t i = 0; i < len; ++i) {
                if (words[i] != other.words[i]) {
                    return false;
                }
            }
            return true;
        }
    };

    ~KenLmProbingModel() { close(); }

    KenLmProbingModel()                                     = default;
    KenLmProbingModel(const KenLmProbingModel &)            = delete;
    KenLmProbingModel & operator=(const KenLmProbingModel &) = delete;

    bool load(const std::string & path) {
        close();
        if (!map_file(path)) {
            return false;
        }
        if (size_ < 256) {
            log_msg(TRANSCRIBE_LOG_LEVEL_ERROR, "medasr kenlm: file too small (%zu bytes)", size_);
            close();
            return false;
        }

        // Verify header line: "mmap lm http://kheafield.com/code format version 5\n"
        const char * hdr    = reinterpret_cast<const char *>(base_);
        const char * prefix = "mmap lm http://kheafield.com/code format version 5\n";
        const size_t plen   = std::strlen(prefix);
        if (std::memcmp(hdr, prefix, plen) != 0) {
            log_msg(TRANSCRIBE_LOG_LEVEL_ERROR, "medasr kenlm: unsupported KenLM binary header");
            close();
            return false;
        }

        // FixedWidthParameters starts at offset 88 in KenLM v5 (after 50-byte header + 6-byte pad + 32-byte Sanity).
        // Validate Sanity floats at offset 60 (1.0f) and 64 (-0.5f) just to be sure.
        float f_one = 0.0f;
        float f_neg = 0.0f;
        std::memcpy(&f_one, base_ + 60, sizeof(float));
        std::memcpy(&f_neg, base_ + 64, sizeof(float));
        if (f_one != 1.0f || f_neg != -0.5f) {
            log_msg(TRANSCRIBE_LOG_LEVEL_ERROR, "medasr kenlm: binary sanity check failed");
            close();
            return false;
        }

        uint32_t order_u32       = 0;
        float    probing_mult    = 0.0f;
        uint32_t model_type      = 0;
        uint32_t has_vocab_u32   = 0;
        uint32_t search_ver      = 0;
        std::memcpy(&order_u32, base_ + 88, sizeof(uint32_t));
        std::memcpy(&probing_mult, base_ + 92, sizeof(float));
        std::memcpy(&model_type, base_ + 96, sizeof(uint32_t));
        std::memcpy(&has_vocab_u32, base_ + 100, sizeof(uint32_t));
        std::memcpy(&search_ver, base_ + 104, sizeof(uint32_t));

        if (order_u32 != kMaxLmOrder || model_type != 0 || has_vocab_u32 != 1 || search_ver != 0 ||
            !std::isfinite(probing_mult) || probing_mult <= 1.0f) {
            log_msg(TRANSCRIBE_LOG_LEVEL_ERROR,
                    "medasr kenlm: unsupported model parameters (order=%u type=%u vocab=%u)", order_u32, model_type,
                    has_vocab_u32);
            close();
            return false;
        }
        order_ = static_cast<int>(order_u32);

        std::vector<uint64_t> counts(static_cast<size_t>(order_));
        std::memcpy(counts.data(), base_ + 108, static_cast<size_t>(order_) * sizeof(uint64_t));

        for (uint64_t count : counts) {
            if (count == 0 || count > size_ / 12 || static_cast<float>(count) * probing_mult > size_ / 12) {
                close();
                return false;
            }
        }
        // After the order counts, the header aligns to 8 bytes and the
        // probing vocabulary starts with its 64-bit bound.
        const size_t vocab_buckets = static_cast<size_t>(static_cast<float>(counts[0]) * probing_mult);
        const size_t vocab_offset  = 108 + static_cast<size_t>(order_) * 8 + 12;  // 168 for order=6
        const size_t unigram_off   = vocab_offset + vocab_buckets * 12;
        const size_t unigram_bytes = static_cast<size_t>(counts[0]) * 8;

        // Probing search stores an extra unigram slot before the 2-gram table.
        size_t cur_off = unigram_off + unigram_bytes + 8;

        if (unigram_off + unigram_bytes > size_) {
            log_msg(TRANSCRIBE_LOG_LEVEL_ERROR, "medasr kenlm: truncated unigram table");
            close();
            return false;
        }
        unigrams_  = base_ + unigram_off;
        n_unigrams_ = static_cast<uint32_t>(counts[0]);

        tables_.clear();
        tables_.resize(static_cast<size_t>(order_ - 1));
        for (int k = 1; k < order_; ++k) {
            const size_t nb   = static_cast<size_t>(static_cast<float>(counts[k]) * probing_mult);
            const size_t esz  = (k == order_ - 1) ? 12 : 16;
            if (cur_off > size_ || nb <= counts[k] || nb > (size_ - cur_off) / esz) {
                log_msg(TRANSCRIBE_LOG_LEVEL_ERROR, "medasr kenlm: truncated order-%d table", k + 1);
                close();
                return false;
            }
            tables_[static_cast<size_t>(k - 1)] = { base_ + cur_off, nb, esz };
            cur_off += nb * esz;
        }

        // Parse null-terminated vocabulary strings at EOF (from cur_off to size_).
        word_to_id_.clear();
        const char * str_cur = reinterpret_cast<const char *>(base_ + cur_off);
        const char * str_end = reinterpret_cast<const char *>(base_ + size_);
        uint32_t     wid     = 0;
        while (str_cur < str_end && wid < n_unigrams_) {
            const size_t len = strnlen(str_cur, static_cast<size_t>(str_end - str_cur));
            if (len == 0) {
                break;
            }
            word_to_id_.emplace(std::string(str_cur, len), wid);
            str_cur += len + 1;
            ++wid;
        }
        if (wid != n_unigrams_ || str_cur != str_end || word_to_id_.size() != n_unigrams_ ||
            find_word("<unk>", 3) != 0 || find_word("<s>", 3) != 1 || find_word("</s>", 3) != 2) {
            log_msg(TRANSCRIBE_LOG_LEVEL_ERROR, "medasr kenlm: invalid probing vocabulary");
            close();
            return false;
        }

        unk_id_ = find_word("<unk>", 0);
        bos_id_ = find_word("<s>", 1);
        eos_id_ = find_word("</s>", 2);

#ifdef _WIN32
        // Beam lookups touch widely separated pages. Queue reads together
        // before decoding so a cold file does not fault one disk seek at a time.
        WIN32_MEMORY_RANGE_ENTRY range{const_cast<uint8_t *>(base_), size_};
        PrefetchVirtualMemory(GetCurrentProcess(), 1, &range, 0);
#else
        ::madvise(const_cast<uint8_t *>(base_), size_, MADV_WILLNEED);
#endif

        log_msg(TRANSCRIBE_LOG_LEVEL_INFO,
                "medasr kenlm: loaded '%s' (order=%d, vocab=%u, bos=%u, eos=%u, unk=%u)", path.c_str(), order_,
                n_unigrams_, bos_id_, eos_id_, unk_id_);
        return true;
    }

    uint32_t find_word(const std::string & w, uint32_t fallback = 0) const {
        auto it = word_to_id_.find(w);
        return (it != word_to_id_.end()) ? it->second : fallback;
    }

    uint32_t bos_id() const { return bos_id_; }
    uint32_t eos_id() const { return eos_id_; }
    uint32_t unk_id() const { return unk_id_; }

    State begin_sentence_state() const {
        State st{};
        st.words[0] = bos_id_;
        std::memcpy(&st.backoff[0], unigrams_ + static_cast<size_t>(bos_id_) * 8 + 4, sizeof(float));
        st.len = 1;
        return st;
    }

    float score(const State & in, uint32_t word_id, State & out) const {
        if (word_id >= n_unigrams_) {
            word_id = unk_id_;
        }
        float raw_prob = 0.0f;
        float uni_bo   = 0.0f;
        std::memcpy(&raw_prob, unigrams_ + static_cast<size_t>(word_id) * 8, sizeof(float));
        std::memcpy(&uni_bo, unigrams_ + static_cast<size_t>(word_id) * 8 + 4, sizeof(float));

        float prob = kenlm_prob_from_raw(raw_prob);
        out.words[0]   = word_id;
        out.backoff[0] = uni_bo;
        out.len        = has_right_extension(uni_bo) ? 1 : 0;

        uint64_t h      = static_cast<uint64_t>(word_id);
        uint8_t  matched = 0;
        for (uint8_t i = 0; i < in.len && !std::signbit(raw_prob); ++i) {
            h = combine_word_hash(h, in.words[i]);
            float next_prob = 0.0f;
            float next_bo   = 0.0f;
            if (!lookup_table(static_cast<size_t>(i), h, next_prob, next_bo)) {
                break;
            }
            matched = i + 1;
            raw_prob = next_prob;
            prob = kenlm_prob_from_raw(raw_prob);
            if (static_cast<int>(i + 2) < order_) {
                out.words[i + 1]   = in.words[i];
                out.backoff[i + 1] = next_bo;
                if (has_right_extension(next_bo)) {
                    out.len            = static_cast<uint8_t>(i + 2);
                }
            }
        }
        for (uint8_t i = matched; i < in.len; ++i) {
            prob += in.backoff[i];
        }
        return prob;
    }

  private:
    struct ProbingTable {
        const uint8_t * ptr     = nullptr;
        size_t          buckets = 0;
        size_t          esz     = 0;
    };

    bool lookup_table(size_t table_idx, uint64_t h, float & out_prob, float & out_bo) const {
        const ProbingTable & t = tables_[table_idx];
        size_t               b = static_cast<size_t>(h % t.buckets);
        for (size_t probes = 0; probes < t.buckets; ++probes) {
            const uint8_t * entry = t.ptr + b * t.esz;
            uint64_t        k     = 0;
            std::memcpy(&k, entry, sizeof(uint64_t));
            if (k == 0) {
                return false;
            }
            if (k == h) {
                float raw_p = 0.0f;
                std::memcpy(&raw_p, entry + 8, sizeof(float));
                out_prob = raw_p;
                if (t.esz == 16) {
                    std::memcpy(&out_bo, entry + 12, sizeof(float));
                } else {
                    out_bo = 0.0f;
                }
                return true;
            }
            ++b;
            if (b == t.buckets) {
                b = 0;
            }
        }
        return false;
    }

    bool map_file(const std::string & path) {
#ifdef _WIN32
        int wlen = MultiByteToWideChar(CP_UTF8, 0, path.c_str(), -1, nullptr, 0);
        if (wlen <= 0) {
            return false;
        }
        std::wstring wpath(static_cast<size_t>(wlen), L'\0');
        MultiByteToWideChar(CP_UTF8, 0, path.c_str(), -1, wpath.data(), wlen);

        HANDLE fh = CreateFileW(wpath.c_str(), GENERIC_READ, FILE_SHARE_READ, nullptr, OPEN_EXISTING,
                                FILE_ATTRIBUTE_NORMAL, nullptr);
        if (fh == INVALID_HANDLE_VALUE) {
            log_msg(TRANSCRIBE_LOG_LEVEL_ERROR, "medasr kenlm: failed to open '%s' (err=%lu)", path.c_str(),
                    GetLastError());
            return false;
        }
        LARGE_INTEGER fsz{};
        if (!GetFileSizeEx(fh, &fsz) || fsz.QuadPart <= 0) {
            CloseHandle(fh);
            return false;
        }
        HANDLE mh = CreateFileMappingW(fh, nullptr, PAGE_READONLY, 0, 0, nullptr);
        if (mh == nullptr) {
            CloseHandle(fh);
            return false;
        }
        void * view = MapViewOfFile(mh, FILE_MAP_READ, 0, 0, 0);
        if (view == nullptr) {
            CloseHandle(mh);
            CloseHandle(fh);
            return false;
        }
        file_handle_ = fh;
        map_handle_  = mh;
        base_        = static_cast<const uint8_t *>(view);
        size_        = static_cast<size_t>(fsz.QuadPart);
        return true;
#else
        int fd = ::open(path.c_str(), O_RDONLY);
        if (fd < 0) {
            return false;
        }
        struct stat st{};
        if (::fstat(fd, &st) != 0 || st.st_size <= 0) {
            ::close(fd);
            return false;
        }
        void * view = ::mmap(nullptr, static_cast<size_t>(st.st_size), PROT_READ, MAP_PRIVATE, fd, 0);
        ::close(fd);
        if (view == MAP_FAILED) {
            return false;
        }
        base_ = static_cast<const uint8_t *>(view);
        size_ = static_cast<size_t>(st.st_size);
        return true;
#endif
    }

    void close() {
#ifdef _WIN32
        if (base_ != nullptr) {
            UnmapViewOfFile(base_);
            base_ = nullptr;
        }
        if (map_handle_ != nullptr) {
            CloseHandle(static_cast<HANDLE>(map_handle_));
            map_handle_ = nullptr;
        }
        if (file_handle_ != nullptr) {
            CloseHandle(static_cast<HANDLE>(file_handle_));
            file_handle_ = nullptr;
        }
#else
        if (base_ != nullptr) {
            ::munmap(const_cast<uint8_t *>(base_), size_);
            base_ = nullptr;
        }
#endif
        size_       = 0;
        order_      = 0;
        unigrams_   = nullptr;
        n_unigrams_ = 0;
        tables_.clear();
        word_to_id_.clear();
    }

#ifdef _WIN32
    void * file_handle_ = nullptr;
    void * map_handle_  = nullptr;
#endif
    const uint8_t *                        base_       = nullptr;
    size_t                                 size_       = 0;
    int                                    order_      = 0;
    const uint8_t *                        unigrams_   = nullptr;
    uint32_t                               n_unigrams_ = 0;
    std::vector<ProbingTable>              tables_;
    std::unordered_map<std::string, uint32_t> word_to_id_;
    uint32_t                               unk_id_ = 0;
    uint32_t                               bos_id_ = 1;
    uint32_t                               eos_id_ = 2;
};

struct DecoderState {
    std::mutex                        mu;
    MedAsrDecoderConfig               cfg;
    std::string                       loaded_path;
    std::shared_ptr<KenLmProbingModel> model;
};

DecoderState & decoder_state() {
    static DecoderState s;
    return s;
}

std::shared_ptr<KenLmProbingModel> get_or_load_model(const MedAsrDecoderConfig & cfg) {
    if (cfg.kenlm_path.empty()) {
        return nullptr;
    }
    auto & st = decoder_state();
    std::lock_guard<std::mutex> lock(st.mu);
    if (st.model && st.loaded_path == cfg.kenlm_path) {
        return st.model;
    }
    auto m = std::make_shared<KenLmProbingModel>();
    if (!m->load(cfg.kenlm_path)) {
        return nullptr;
    }
    st.model       = m;
    st.loaded_path = cfg.kenlm_path;
    return st.model;
}

struct Beam {
    std::vector<int>        tokens;
    std::vector<int>        frames;
    float                   p_b        = kNegInf;
    float                   p_nb       = kNegInf;
    float                   lm_log10   = 0.0f;
    KenLmProbingModel::State lm_state{};

    float p_total() const { return log_add_exp(p_b, p_nb); }

    float score(float alpha, float beta) const {
        return p_total() + alpha * kLog10ToLn * lm_log10 + beta * static_cast<float>(tokens.size());
    }
};

struct Transition {
    KenLmProbingModel::State state;
    uint32_t token;

    bool operator==(const Transition & other) const {
        return token == other.token && state == other.state;
    }
};

struct TransitionHash {
    size_t operator()(const Transition & key) const noexcept {
        uint64_t h = key.token + 1u;
        for (uint8_t i = 0; i < key.state.len; ++i) {
            h = combine_word_hash(h, key.state.words[i]);
        }
        return static_cast<size_t>(h);
    }
};

}  // namespace

void set_medasr_decoder_config(const char * kenlm_path, int beam_width, float alpha, float beta) {
    auto & st = decoder_state();
    std::lock_guard<std::mutex> lock(st.mu);
    st.cfg.kenlm_path = (kenlm_path != nullptr) ? kenlm_path : "";
    st.cfg.beam_width = (beam_width > 0) ? beam_width : 8;
    st.cfg.alpha      = alpha;
    st.cfg.beta       = beta;
    if (st.cfg.kenlm_path.empty()) {
        st.model.reset();
        st.loaded_path.clear();
    }
}

MedAsrDecoderConfig get_medasr_decoder_config() {
    auto & st = decoder_state();
    std::lock_guard<std::mutex> lock(st.mu);
    return st.cfg;
}

bool decode_ctc_beam_kenlm(const float *               logits,
                           int                         vocab,
                           int                         T_enc,
                           int                         blank_id,
                           const transcribe::Tokenizer & tok,
                           std::vector<int> &          out_tokens,
                           std::vector<int> &          out_frames) {
    const MedAsrDecoderConfig cfg = get_medasr_decoder_config();
    if (cfg.kenlm_path.empty() || logits == nullptr || vocab <= 0 || T_enc <= 0) {
        return false;
    }
    std::shared_ptr<KenLmProbingModel> lm = get_or_load_model(cfg);
    if (!lm) {
        return false;
    }

    // Google's reference treats each SentencePiece token as one KenLM word.
    std::vector<uint32_t> tok_to_lm(static_cast<size_t>(vocab), lm->unk_id());
    for (int id = 0; id < vocab; ++id) {
        const std::string & piece = tok.token(id);
        if (!piece.empty()) {
            tok_to_lm[static_cast<size_t>(id)]     = lm->find_word(sp_token_to_kenlm_word(piece), lm->unk_id());
        }
    }

    const int   beam_width = std::max(1, cfg.beam_width);
    const float alpha      = cfg.alpha;
    const float beta       = cfg.beta;
    constexpr float kTokenLogPFloor = -5.0f;
    constexpr float kBeamLogPFloor = -10.0f;

    std::vector<Beam> beams;
    beams.reserve(static_cast<size_t>(beam_width));
    {
        Beam init;
        init.p_b      = 0.0f;
        init.p_nb     = kNegInf;
        init.lm_state = lm->begin_sentence_state();
        beams.push_back(std::move(init));
    }

    std::vector<int> candidates;
    candidates.reserve(static_cast<size_t>(vocab));

    std::vector<Beam> next_beams;
    next_beams.reserve(static_cast<size_t>(beam_width * 4));
    // The same prefix survives several acoustic frames. Reuse its language
    // transition rather than probing the mapped tables for every frame.
    struct LmScore {
        float log10;
        KenLmProbingModel::State state;
    };
    std::unordered_map<Transition, LmScore, TransitionHash> transitions;
    size_t lm_lookups = 0;
    auto extend = [&](const Beam & beam, int token, Beam & next) {
        const auto index = static_cast<size_t>(token);
        if (transitions.size() >= 32768) {
            transitions.clear();
        }
        auto [it, inserted] = transitions.try_emplace(Transition{beam.lm_state, tok_to_lm[index]});
        if (inserted) {
            it->second.log10 = lm->score(beam.lm_state, tok_to_lm[index], it->second.state);
            if (tok_to_lm[index] == lm->unk_id()) {
                it->second.log10 -= 10.0f;
            }
            ++lm_lookups;
        }
        next.lm_log10 = beam.lm_log10 + it->second.log10;
        next.lm_state = it->second.state;
    };

    auto find_or_add = [&](const std::vector<int> & key, const Beam & proto) -> Beam & {
        for (Beam & cand : next_beams) {
            if (cand.tokens.size() == key.size() && cand.tokens == key) {
                return cand;
            }
        }
        Beam b;
        b.tokens     = key;
        b.frames     = proto.frames;
        b.lm_log10   = proto.lm_log10;
        b.lm_state   = proto.lm_state;
        next_beams.push_back(std::move(b));
        return next_beams.back();
    };

    for (int t = 0; t < T_enc; ++t) {
        const float * frame_logits = logits + static_cast<size_t>(t) * vocab;

        float max_l = frame_logits[0];
        int best_token = 0;
        for (int v = 1; v < vocab; ++v) {
            if (frame_logits[v] > max_l) {
                max_l = frame_logits[v];
                best_token = v;
            }
        }
        double sum_exp = 0.0;
        for (int v = 0; v < vocab; ++v) {
            sum_exp += std::exp(static_cast<double>(frame_logits[v] - max_l));
        }
        const float log_z = max_l + static_cast<float>(std::log(sum_exp));
        candidates.clear();
        for (int v = 0; v < vocab; ++v) {
            if (v != blank_id && v != 1 && v != 2 && v != 3 &&
                (v == best_token || frame_logits[v] - log_z >= kTokenLogPFloor)) {
                candidates.push_back(v);
            }
        }

        const float log_p_blank = (blank_id >= 0 && blank_id < vocab) ? frame_logits[blank_id] - log_z : kNegInf;

        next_beams.clear();

        for (const Beam & b : beams) {
            const float p_tot = b.p_total();

            // 1. Blank transition: always keep prefix alive (never prune blank).
            if (log_p_blank > kNegInf) {
                Beam & nb = find_or_add(b.tokens, b);
                nb.p_b    = log_add_exp(nb.p_b, p_tot + log_p_blank);
            }

            // 2. Non-blank transitions.
            for (int tok_id : candidates) {
                const float log_p = frame_logits[tok_id] - log_z;

                if (!b.tokens.empty() && b.tokens.back() == tok_id) {
                    // Repeat without intervening blank keeps prefix unchanged.
                    if (b.p_nb > kNegInf) {
                        Beam & nb = find_or_add(b.tokens, b);
                        nb.p_nb   = log_add_exp(nb.p_nb, b.p_nb + log_p);
                    }
                    // Repeat after blank extends prefix by tok_id.
                    if (b.p_b > kNegInf) {
                        std::vector<int> ext = b.tokens;
                        ext.push_back(tok_id);
                        Beam * existing = nullptr;
                        for (Beam & cand : next_beams) {
                            if (cand.tokens == ext) {
                                existing = &cand;
                                break;
                            }
                        }
                        if (existing != nullptr) {
                            existing->p_nb = log_add_exp(existing->p_nb, b.p_b + log_p);
                        } else {
                            Beam nb;
                            nb.tokens = std::move(ext);
                            nb.frames = b.frames;
                            nb.frames.push_back(t);
                            nb.p_nb       = b.p_b + log_p;
                            extend(b, tok_id, nb);
                            next_beams.push_back(std::move(nb));
                        }
                    }
                } else {
                    std::vector<int> ext = b.tokens;
                    ext.push_back(tok_id);
                    Beam * existing = nullptr;
                    for (Beam & cand : next_beams) {
                        if (cand.tokens == ext) {
                            existing = &cand;
                            break;
                        }
                    }
                    if (existing != nullptr) {
                        existing->p_nb = log_add_exp(existing->p_nb, p_tot + log_p);
                    } else {
                        Beam nb;
                        nb.tokens = std::move(ext);
                        nb.frames = b.frames;
                        nb.frames.push_back(t);
                        nb.p_nb       = p_tot + log_p;
                        extend(b, tok_id, nb);
                        next_beams.push_back(std::move(nb));
                    }
                }
            }
        }

        if (next_beams.size() > static_cast<size_t>(beam_width)) {
            std::partial_sort(next_beams.begin(), next_beams.begin() + beam_width, next_beams.end(),
                              [&](const Beam & a, const Beam & b) { return a.score(alpha, beta) > b.score(alpha, beta); });
            next_beams.resize(static_cast<size_t>(beam_width));
        } else {
            std::sort(next_beams.begin(), next_beams.end(),
                      [&](const Beam & a, const Beam & b) { return a.score(alpha, beta) > b.score(alpha, beta); });
        }
        if (!next_beams.empty()) {
            const float floor = next_beams.front().score(alpha, beta) + kBeamLogPFloor;
            next_beams.erase(std::find_if(next_beams.begin(), next_beams.end(), [&](const Beam & b) {
                return b.score(alpha, beta) < floor;
            }), next_beams.end());
        }
        beams.swap(next_beams);
    }

    if (beams.empty()) {
        out_tokens.clear();
        out_frames.clear();
        return true;
    }

    // Add </s> end-of-sentence LM transition before selecting the winning beam.
    size_t best_idx   = 0;
    float  best_score = kNegInf;
    for (size_t i = 0; i < beams.size(); ++i) {
        KenLmProbingModel::State eos_out{};
        const float eos_lm = lm->score(beams[i].lm_state, lm->eos_id(), eos_out);
        const float s      = beams[i].score(alpha, beta) + alpha * kLog10ToLn * eos_lm;
        if (s > best_score) {
            best_score = s;
            best_idx   = i;
        }
    }

    out_tokens = std::move(beams[best_idx].tokens);
    out_frames = std::move(beams[best_idx].frames);
    log_msg(TRANSCRIBE_LOG_LEVEL_INFO,
            "medasr kenlm decode: T=%d beams=%zu best=%zu tokens=%zu score=%.2f (p=%.2f lm=%.2f lookups=%zu)",
            T_enc, beams.size(), best_idx, out_tokens.size(), best_score,
            beams[best_idx].p_total(), beams[best_idx].lm_log10, lm_lookups);
    return true;
}

}  // namespace transcribe::medasr
