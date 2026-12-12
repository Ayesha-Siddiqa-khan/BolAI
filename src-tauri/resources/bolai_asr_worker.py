"""BOL AI external speech-recognition worker.

Shipped with BOL AI and started by it as:   python -I -u bolai_asr_worker.py
It speaks JSON lines on stdin/stdout (one request per line, one response per
line) and is never pointed at scripts stored inside a model folder. It runs
offline, loads weights from the model path it is given, and does not enable
any remote-code option.

Requests (all carry "id"):
  {"id":1,"op":"load","backend":"faster_whisper","model_path":"...","device":"auto"}
  {"id":2,"op":"transcribe","audio_path":"...f32","language":"ur"|null,"task":"transcribe"}
  {"id":3,"op":"shutdown"}
Responses: {"id":N,"ok":true,...} or {"id":N,"ok":false,"error":"..."}.

Audio is a raw little-endian float32 mono 16 kHz file.
"""
import glob
import json
import os
import re
import sys
import unicodedata

# Keep the real stdout private for protocol lines; anything a library prints
# to "stdout" goes to stderr instead. json.dumps escapes non-ASCII by default,
# so Urdu text is safe on any console encoding.
_PROTO = sys.stdout
sys.stdout = sys.stderr
# BOL AI sends UTF-8. In isolated mode (-I) PYTHONUTF8 is ignored, so without
# this a path such as "...BOBO — The AI-Native Browser..." arrives garbled.
sys.stdin.reconfigure(encoding="utf-8")


def clean_path(p):
    # Drop the Windows verbatim prefix; libraries expect a normal path.
    if p.startswith("\\\\?\\") and not p.startswith("\\\\?\\UNC\\"):
        return p[4:]
    return p
os.environ.setdefault("HF_HUB_OFFLINE", "1")
os.environ.setdefault("TRANSFORMERS_OFFLINE", "1")


def send(obj):
    _PROTO.write(json.dumps(obj) + "\n")
    _PROTO.flush()


class FasterWhisperBackend:
    name = "faster_whisper"

    def __init__(self, model_path, device):
        from faster_whisper import WhisperModel  # imported lazily, inside the venv

        attempts = [(device, "default")] if device != "cpu" else []
        attempts.append(("cpu", "int8"))
        last = None
        for dev, compute in attempts:
            try:
                self.model = WhisperModel(
                    model_path,
                    device=dev,
                    compute_type=compute,
                    local_files_only=True,
                )
                self.device = dev
                return
            except Exception as e:  # fall back to CPU int8
                last = e
        raise last

    def transcribe(self, audio, language, task, vad_enabled=True):
        segments, info = self.model.transcribe(
            audio,
            language=language,
            task=task,
            beam_size=5,
            vad_filter=vad_enabled,
        )
        text = " ".join(s.text.strip() for s in segments).strip()
        return text, getattr(info, "language", None)


class SherpaTransducerBackend:
    """Transducer models (encoder/decoder/joiner + tokens.txt) through sherpa-onnx.

    Covers offline NeMo exports (e.g. Parakeet) and streaming ones (e.g.
    Zipformer), which are fed the whole recording at once.
    """

    name = "sherpa_transducer"

    def __init__(self, model_path, device):
        import sherpa_onnx  # imported lazily, inside the approved environment

        encoder = find_part(model_path, "encoder", ".onnx")
        files = dict(
            encoder=encoder,
            decoder=find_part(model_path, "decoder", ".onnx"),
            joiner=find_part(model_path, "joiner", ".onnx"),
            tokens=find_part(model_path, "tokens", ".txt"),
            num_threads=max(1, (os.cpu_count() or 2) // 2),
            sample_rate=16000,
            decoding_method="greedy_search",
            provider="cpu",
        )
        self.files = [files[key] for key in ("encoder", "decoder", "joiner", "tokens")]
        # Decided from the encoder's own metadata: giving sherpa-onnx the wrong
        # kind of model can end the process instead of raising.
        self.streaming = is_streaming(encoder)
        if self.streaming:
            self.recognizer = sherpa_onnx.OnlineRecognizer.from_transducer(**files)
        else:
            self.recognizer = sherpa_onnx.OfflineRecognizer.from_transducer(
                model_type="nemo_transducer", **files
            )
        self.device = "cpu"

    def transcribe(self, audio, language, task, vad_enabled=True):
        # The language is fixed by the model; `language` and `task` are ignored.
        stream = self.recognizer.create_stream()
        stream.accept_waveform(16000, audio)
        if not self.streaming:
            self.recognizer.decode_stream(stream)
            return stream.result.text.strip(), None
        import numpy as np

        # Trailing silence pushes the last words through the chunked encoder.
        stream.accept_waveform(16000, np.zeros(32000, dtype="float32"))
        stream.input_finished()
        while self.recognizer.is_ready(stream):
            self.recognizer.decode_stream(stream)
        text = self.recognizer.get_result(stream).strip()
        # Multilingual exports open with a language tag such as "ur>".
        return re.sub(r"<(?:hi|ta|te|ur)>|^(?:hi|ta|te|ur)>", "", text).strip(), None


def find_part(model_path, part, ext):
    """The `<part>*<ext>` file of a transducer package, int8 first.

    Looks in the folder itself, then the `onnx/` and `tokenizer/` sub-folders.
    """
    for sub in ("", "onnx", "tokenizer"):
        d = os.path.join(model_path, sub)
        if not os.path.isdir(d):
            continue
        names = sorted(
            n for n in os.listdir(d) if n.startswith(part) and n.endswith(ext)
        )
        if not names:
            continue
        # Plain name first, then the language-independent variant; never let
        # the int8 preference pick one language over those.
        for want in (part + ".int8" + ext, part + ext, part + "-auto.int8" + ext, part + "-auto" + ext):
            if want in names:
                return os.path.join(d, want)
        names = [n for n in names if ".int8." in n] or names
        if len(names) > 1:
            raise RuntimeError("several %s files in %s: %s" % (part, d, ", ".join(names)))
        return os.path.join(d, names[0])
    raise FileNotFoundError("no %s*%s in %s" % (part, ext, model_path))


def is_streaming(encoder):
    """Streaming exports record their chunk length in the ONNX metadata."""
    import mmap

    with open(encoder, "rb") as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as m:
        # icefall exports, then NeMo cache-aware ones.
        keys = (b"decode_chunk_len", b"cache_last_channel_dim1")
        return any(m.find(k) >= 0 for k in keys)


class OnnxAsrBackend:
    """Models for the onnx-asr library (e.g. NeMo Conformer CTC/RNNT/TDT exports)."""

    name = "onnx_asr"

    def __init__(self, model_path, device):
        import onnx_asr

        model_type = "nemo-conformer-ctc"
        cfg = os.path.join(model_path, "config.json")
        if os.path.isfile(cfg):
            with open(cfg, encoding="utf-8") as f:
                model_type = json.load(f).get("model_type", model_type)
        quant = "int8" if os.path.isfile(os.path.join(model_path, "model.int8.onnx")) else None
        self.model = onnx_asr.load_model(
            model_type,
            path=model_path,
            quantization=quant,
            providers=["CPUExecutionProvider"],
        )
        self.files = [
            os.path.join(model_path, name) for name in (
                "config.json", "vocab.txt", "model.int8.onnx" if quant else "model.onnx"
            )
            if os.path.isfile(os.path.join(model_path, name))
        ]
        self.device = "cpu"

    def transcribe(self, audio, language, task, vad_enabled=True):
        text = self.model.recognize(audio, sample_rate=16000)
        return str(text).strip(), None


class VoskBackend:
    """Kaldi / Vosk model folders."""

    name = "vosk"

    def __init__(self, model_path, device):
        import vosk

        vosk.SetLogLevel(-1)
        self.vosk = vosk
        self.model = vosk.Model(model_path)
        self.device = "cpu"

    def transcribe(self, audio, language, task, vad_enabled=True):
        import numpy as np

        rec = self.vosk.KaldiRecognizer(self.model, 16000)
        pcm = (np.clip(audio, -1.0, 1.0) * 32767).astype("<i2").tobytes()
        for i in range(0, len(pcm), 8000):
            rec.AcceptWaveform(pcm[i : i + 8000])
        return json.loads(rec.FinalResult()).get("text", "").strip(), None


class FermionBackend:
    """Phonon models through the Fermion Research package (CPU engine, offline).

    The model folder holds a packed download (`.fsq` or `.bps.tar.zst`). The
    package's own unpacker rebuilds it, with every file hash-checked, into
    BOL AI's cache folder (never into the model folder); the unpacked copy is
    reused on later starts.
    """

    name = "fermion"

    def __init__(self, model_path, device):
        # Offline, CPU only: set before the package is imported.
        os.environ["FERMION_DEVICE"] = "cpu"
        os.environ.setdefault("HF_HUB_OFFLINE", "1")
        from pathlib import Path

        from fermion import _catalog
        from fermion._speech import backends, fetch

        src_dir = Path(model_path)
        if fetch.is_model_dir(src_dir) and (src_dir / "model.fermion").is_file():
            model_dir = src_dir  # already unpacked
        else:
            cache = os.environ.get("BOLAI_CACHE_DIR")
            if not cache:
                raise RuntimeError("no cache folder was given for the unpacked model")
            packed = None
            try:
                from fermion._speech import _fsq

                if _fsq.available()[0]:
                    packed = next(iter(sorted(src_dir.glob("*.fsq"))), None)
            except Exception:
                packed = None
            if packed is None:
                packed = next(iter(sorted(src_dir.glob("*.bps.tar.zst"))), None)
            if packed is None:
                raise FileNotFoundError("no .fsq or .bps.tar.zst file in %s" % src_dir)
            stem = packed.name.split(".")[0]
            model_dir = Path(cache) / "fermion" / stem
            if not (model_dir / "model.fermion").is_file():
                fetch.unpack_any(packed, model_dir)
        self.files = [str(src_dir), str(model_dir)]
        pin = _catalog.SPEECH_PROFILES["five-value"]
        kind = backends.resolve("BOL AI")
        self.speech = backends.load(
            kind, model_dir, profile="five-value", backend=pin["backend"], quiet=True
        )
        self.device = kind

    def transcribe(self, audio, language, task, vad_enabled=True):
        # English-only model: `language` and `task` are ignored.
        result = self.speech.transcribe_array_detailed(audio)
        return str(result.triple()[0]).strip(), None


class BarkBackend:
    """Underdog Bark 3.0 (`.bark`, a compressed Parakeet TDT).

    The model's own `bark_loader.py` is the only decoder for the format, so it
    is imported from the model folder - but only if it is byte-for-byte the
    file BOL AI's developers reviewed (SHA-256 below). Nothing is written to
    the model folder; the Parakeet config files come from its bundled `hf/hub`
    cache, offline.
    """

    name = "bark"
    # Reviewed versions of bark_loader.py: the original release and the
    # "clean" release (same format, no bundled Hugging Face cache).
    LOADER_SHA256 = (
        "e86b7f130bec1a8fa14dd315cfce95785b890dbd30000f6ceb2597fdd4312b02",
        "97ee639ccfc9359a2ea8d9e9d253a630149932e9da629ce0d1363b9b44ec21ba",
    )
    PARAKEET = "models--nvidia--parakeet-tdt-0.6b-v3"

    @classmethod
    def _find_hub(cls, d):
        """The Hugging Face cache holding the Parakeet config files, offline.

        The model's own `hf/hub` first; otherwise a read-only search next to it
        (another model's bundled cache, or a shared `.hf-cache`). Nothing is
        copied or written.
        """
        root = d.parent
        candidates = [d / "hf" / "hub", root / ".hf-cache" / "hub"]
        candidates += sorted(root.glob("*/hf/hub"))
        candidates += sorted(root.glob("*/models/*/hf/hub"))
        for hub in candidates:
            if (hub / cls.PARAKEET).is_dir():
                return hub
        return None

    def __init__(self, model_path, device):
        import hashlib
        import importlib.util
        from pathlib import Path

        sys.dont_write_bytecode = True  # never write __pycache__ into the model folder
        d = Path(model_path)
        loader_path = d / "bark_loader.py"
        weights = next(iter(sorted(d.glob("*.bark"))), None)
        if not loader_path.is_file() or weights is None:
            raise FileNotFoundError("bark_loader.py or the .bark file is missing in %s" % d)
        digest = hashlib.sha256(loader_path.read_bytes()).hexdigest()
        if digest not in self.LOADER_SHA256:
            raise RuntimeError(
                "bark_loader.py is not the version BOL AI reviewed; refusing to run it"
            )
        cache = self._find_hub(d)
        if cache is None:
            raise FileNotFoundError(
                "The Parakeet config files (nvidia/parakeet-tdt-0.6b-v3) are not "
                "available offline. Put its Hugging Face cache in this model's "
                "hf/hub folder, or next to it."
            )
        os.environ["HF_HUB_CACHE"] = str(cache)
        os.environ["HF_HUB_OFFLINE"] = "1"
        os.environ["TRANSFORMERS_OFFLINE"] = "1"
        import torch

        spec = importlib.util.spec_from_file_location("bolai_bark_loader", str(loader_path))
        self.mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(self.mod)
        self.files = [str(loader_path), str(weights), str(cache)]
        self.model = self.mod.load_model(str(weights), device="cpu", dtype=torch.float32)
        self.device = "cpu"

    def transcribe(self, audio, language, task, vad_enabled=True):
        return str(self.mod.transcribe(self.model, audio, 16000)).strip(), None


class CanaryOnnxBackend:
    """Indic Transcribe Core (Canary encoder-decoder, two ONNX files), CPU only.

    Matches Bodhan's IndicTranscribe feature extraction and silence-aware
    segmentation. The ONNX decoder receives the whole prefix on each step.

    Two encoders exist for this model. The FP32 export (`encoder_fp32.onnx`
    plus its external `encoder_fp32.onnx.data`) is the one that reproduces the
    published model: run against Urdu reference audio it scores about 3% WER.
    The quantised `encoder.onnx` that the INT8 package ships is numerically
    broken (its hidden states barely correlate with the FP32 export, so the
    decoder ignores the audio and repeats a few tokens), so FP32 is preferred
    and the INT8 graph is only a last resort for installs that predate it.
    The FP32 export also has a fixed-length graph that only accepts about five
    seconds of audio, so it is cut at quiet points; the dynamic INT8 graph
    takes longer windows.
    """

    name = "canary_onnx"
    N_FFT = 512
    WIN = 400
    HOP = 160
    MELS = 128

    def __init__(self, model_path, device):
        import numpy as np
        import onnxruntime as ort

        root = model_path
        mdir = os.path.join(root, "model")
        cdir = os.path.join(root, "config")
        if not os.path.isdir(mdir):
            mdir = root
        if not os.path.isdir(cdir):
            cdir = root

        def pick(base, *names):
            for n in names:
                p = os.path.join(base, n)
                if os.path.isfile(p):
                    return p
            raise FileNotFoundError("none of %s in %s" % (names, base))

        vocab_file = pick(mdir, "bodhan_vocab.json")
        tokenizer = pick(cdir, "tokenizer_config.json")
        encoder = pick(mdir, "encoder_fp32.onnx", "encoder.onnx")
        decoder = pick(mdir, "decoder.onnx")
        # The FP32 export has only 65 relative-position frames after 8x
        # subsampling, so it only accepts about five seconds of audio. The
        # pinned INT8 graph computes them dynamically.
        self.static_window = os.path.basename(encoder) == "encoder_fp32.onnx"
        self.chunk_limit = 5 if self.static_window else 25
        self.files = [vocab_file, tokenizer, encoder, decoder]
        with open(vocab_file, encoding="utf-8") as f:
            self.vocab = json.load(f)
        with open(tokenizer, encoding="utf-8") as f:
            tok = json.load(f)
        self.prompts = tok["prompt_ids_by_lang"]
        self.eos = {int(tok.get("eos_id", 3)), int(tok.get("pad_id", 2))}
        self.special_end = int(tok["layout"]["spl_tokens"][1])
        self.max_length = 1024
        generation = os.path.join(cdir, "generation_config.json")
        if os.path.isfile(generation):
            with open(generation, encoding="utf-8") as f:
                config = json.load(f)
            self.eos = set(config["eos_token_id"])
            self.max_length = config["max_length"]
            self.files.append(generation)
        so = ort.SessionOptions()
        so.intra_op_num_threads = min(8, os.cpu_count() or 2)
        prov = ["CPUExecutionProvider"]
        self.enc = ort.InferenceSession(encoder, so, providers=prov)
        self.dec = ort.InferenceSession(decoder, so, providers=prov)
        self.device = "cpu"
        self.np = np
        self.filters = self._mel_filters(np)
        self.window = np.hanning(self.WIN).astype("float32")

    def _mel_filters(self, np):
        # Slaney-scale mel filterbank with Slaney area normalisation (librosa default).
        sr, n_fft, n_mels = 16000, self.N_FFT, self.MELS

        def hz_to_mel(f):
            f = np.asarray(f, dtype="float64")
            lin = f / (200.0 / 3)
            logstep = np.log(6.4) / 27.0
            return np.where(f >= 1000.0, 15.0 + np.log(np.maximum(f, 1e-9) / 1000.0) / logstep, lin)

        def mel_to_hz(m):
            m = np.asarray(m, dtype="float64")
            logstep = np.log(6.4) / 27.0
            return np.where(m >= 15.0, 1000.0 * np.exp(logstep * (m - 15.0)), (200.0 / 3) * m)

        fft_f = np.linspace(0, sr / 2, n_fft // 2 + 1)
        mel_pts = np.linspace(hz_to_mel(0.0), hz_to_mel(sr / 2), n_mels + 2)
        hz = mel_to_hz(mel_pts)
        fdiff = np.diff(hz)
        ramps = hz[:, None] - fft_f[None, :]
        lower = -ramps[:-2] / fdiff[:-1, None]
        upper = ramps[2:] / fdiff[1:, None]
        w = np.maximum(0.0, np.minimum(lower, upper))
        w *= (2.0 / (hz[2 : n_mels + 2] - hz[:n_mels]))[:, None]
        return w.astype("float32")

    def _features(self, audio):
        np = self.np
        x = audio.astype("float32")
        x = np.concatenate([x[:1], x[1:] - 0.97 * x[:-1]])
        pad = self.N_FFT // 2
        xp = np.pad(x, (pad, pad), mode="reflect")
        n_frames = 1 + (len(xp) - self.N_FFT) // self.HOP
        win = np.zeros(self.N_FFT, dtype="float32")
        off = (self.N_FFT - self.WIN) // 2
        win[off : off + self.WIN] = self.window
        idx = np.arange(self.N_FFT)[None, :] + self.HOP * np.arange(n_frames)[:, None]
        spec = np.abs(np.fft.rfft(xp[idx] * win[None, :], axis=1)) ** 2
        mel = np.log(spec.astype("float32") @ self.filters.T + 2.0**-24)
        mean = mel.mean(axis=0, keepdims=True)
        std = mel.std(axis=0, ddof=1, keepdims=True)
        mel = (mel - mean) / (std + 1e-5)
        return np.ascontiguousarray(mel.T[None, :, :])

    def _text(self, ids):
        out = []
        raw = bytearray()
        for i in ids:
            if i < self.special_end or i >= len(self.vocab):
                continue
            piece = self.vocab[i]
            if len(piece) == 6 and piece.startswith("<0x") and piece.endswith(">"):
                raw.append(int(piece[3:5], 16))
                continue
            if raw:
                out.append(raw.decode("utf-8", errors="ignore"))
                raw = bytearray()
            out.append(piece.replace("▁", " "))
        if raw:
            out.append(raw.decode("utf-8", errors="ignore"))
        return "".join(out).strip()

    def transcribe(self, audio, language, task, vad_enabled=True):
        lang = (language or "en").split("-")[0].lower()
        prompt = self.prompts.get(lang)
        if prompt is None:
            raise ValueError("this model has no prompt for language %r" % lang)
        if not vad_enabled:
            pieces = _audio_chunks(audio, seconds=self.chunk_limit)
        elif self.static_window:
            pieces = self._split(audio)
        else:
            pieces = speech_chunks(audio, self.np, threshold=45, maximum=self.chunk_limit)
        texts = []
        for chunk in pieces:
            # Silence makes the decoder invent words, so say nothing instead.
            if vad_enabled and float(self.np.sqrt(self.np.mean(self.np.square(chunk)))) < 0.004:
                continue
            texts.append(self._decode(chunk, prompt))
        return " ".join(filter(None, texts)), lang

    def _split(self, samples):
        """Cut a long recording into FP32-sized windows at the quietest point.

        The graph takes about five seconds, so each cut is searched for in the
        last second before the limit and placed at the lowest energy sample.
        """
        np = self.np
        window = 80000
        pieces, start = [], 0
        while len(samples) - start > window:
            lo, hi = start + window - 16000, start + window
            energy = np.convolve(
                np.abs(samples[lo:hi]), np.ones(320, dtype=np.float32), mode="valid"
            )
            cut = lo + int(np.argmin(energy)) + 160
            pieces.append(samples[start:cut])
            start = cut
        pieces.append(samples[start:])
        return pieces

    def _decode(self, audio, prompt):
        np = self.np
        if len(audio) < 16000:
            pad = 16000 - len(audio)
            audio = np.pad(audio, (pad // 2, pad - pad // 2))
        feats = self._features(audio)
        encoder_inputs = {}
        for spec in self.enc.get_inputs():
            if spec.type == "tensor(float)" and len(spec.shape) == 3:
                if spec.shape[1] == self.MELS:
                    encoder_inputs[spec.name] = feats
                elif spec.shape[2] == self.MELS:
                    encoder_inputs[spec.name] = np.ascontiguousarray(feats.transpose(0, 2, 1))
                else:
                    raise ValueError("unexpected encoder feature shape: %r" % spec.shape)
            elif spec.type == "tensor(int64)" and len(spec.shape) == 1:
                encoder_inputs[spec.name] = np.array([feats.shape[2]], dtype="int64")
            else:
                raise ValueError("unexpected encoder input: %s" % spec.name)
        hidden = self.enc.run(None, encoder_inputs)[0]
        ids = list(prompt)
        # About twelve tokens a second is far above real speech, and the model's
        # own limit still applies.
        budget = min(self.max_length, len(prompt) + 8 + int(len(audio) / 16000 * 12))
        while len(ids) < budget:
            logits = self.dec.run(
                None,
                {
                    "input_ids": np.array([ids], dtype="int64"),
                    "encoder_hidden_states": hidden,
                },
            )[0]
            nxt = int(np.argmax(logits.reshape(-1, logits.shape[-1])[-1]))
            if nxt in self.eos:
                break
            ids.append(nxt)
            # A stuck greedy decoder can repeat one or two tokens forever. Drop
            # the repeated tail and stop; ordinary repeats are left alone.
            if len(ids) - len(prompt) >= 12 and len(set(ids[-12:])) <= 2:
                loop = set(ids[-12:])
                while len(ids) > len(prompt) and ids[-1] in loop:
                    ids.pop()
                break
        return self._text(ids[len(prompt) :])


def speech_chunks(audio, np, threshold, maximum=25):
    """Bodhan split policy: cut at the last pause in each 15–25 s window."""
    rate = 16000
    if len(audio) <= threshold * rate:
        yield audio
        return
    hop = 160
    frames = np.lib.stride_tricks.sliding_window_view(audio, 400)[::hop]
    db = 10 * np.log10(np.maximum((frames**2).mean(axis=1), 1e-12))
    quiet = db < min(np.percentile(db, 10) + 8, db.max() - 20)
    edges = np.flatnonzero(np.diff(quiet.astype("int8"), prepend=0, append=0))
    pauses = [
        ((a + b) // 2) * hop for a, b in zip(edges[::2], edges[1::2]) if b - a >= 20
    ]
    start = 0
    minimum = min(15, maximum * 0.6) * rate
    # Bodhan merges a short tail. Leave room for it only on dynamic exports.
    limit = (maximum + (2 if maximum == 25 else 0)) * rate
    while len(audio) - start > limit:
        end = start + maximum * rate
        near_end = [p for p in pauses if start + minimum <= p <= end]
        earlier = [p for p in pauses if start + rate // 2 < p <= end]
        cut = (near_end or earlier or [end])[-1]
        yield audio[start:cut]
        start = cut
    yield audio[start:]


def _audio_chunks(audio, seconds=30.0, overlap=0.0, rate=16000):
    """Split a long recording into model-sized windows."""
    step = max(1, int((seconds - overlap) * rate))
    size = int(seconds * rate)
    if len(audio) <= size:
        yield audio
        return
    start = 0
    while start < len(audio):
        yield audio[start : start + size]
        if start + size >= len(audio):
            return
        start += step


class OmiMedBackend:
    """Omi Med STT v1 (Parakeet-TDT 0.6B, medical fine-tune) through the
    publisher's pinned parakeet.cpp C API DLL. CPU only."""

    name = "omi_med"
    TDT = 2

    def __init__(self, model_path, device):
        import ctypes

        import numpy as np

        assets = os.environ.get("BOLAI_ASSETS_DIR")
        if not assets:
            raise RuntimeError("BOLAI_ASSETS_DIR is not set")
        root = os.path.join(assets, "omi-med-stt")
        names = ("parakeet.dll", "libparakeet.dll")
        dirs = [
            os.path.join(root, "build", "Release"),
            os.path.join(root, "build", "RelWithDebInfo"),
            os.path.join(root, "build"),
            os.path.join(root, "build", "bin", "Release"),
            root,
        ]
        lib_path = next(
            (os.path.join(d, n) for d in dirs for n in names if os.path.isfile(os.path.join(d, n))),
            None,
        )
        if lib_path is None:
            raise FileNotFoundError("parakeet.dll is missing under %s" % root)
        # ggml and the C runtime DLLs live next to the C API or in bin/Release.
        handles = []
        if hasattr(os, "add_dll_directory"):
            for d in dirs:
                if os.path.isdir(d):
                    try:
                        handles.append(os.add_dll_directory(d))
                    except OSError:
                        pass
        lib = ctypes.CDLL(lib_path)
        lib.parakeet_capi_load.argtypes = [ctypes.c_char_p]
        lib.parakeet_capi_load.restype = ctypes.c_void_p
        lib.parakeet_capi_free.argtypes = [ctypes.c_void_p]
        lib.parakeet_capi_transcribe_pcm.argtypes = [
            ctypes.c_void_p,
            ctypes.POINTER(ctypes.c_float),
            ctypes.c_int,
            ctypes.c_int,
            ctypes.c_int,
        ]
        lib.parakeet_capi_transcribe_pcm.restype = ctypes.c_void_p
        lib.parakeet_capi_free_string.argtypes = [ctypes.c_void_p]
        lib.parakeet_capi_last_error.argtypes = [ctypes.c_void_p]
        lib.parakeet_capi_last_error.restype = ctypes.c_char_p
        setter = getattr(lib, "parakeet_capi_set_num_threads", None)
        if setter is not None:
            setter.argtypes = [ctypes.c_int]
            setter.restype = None
            setter(max(1, min(os.cpu_count() or 4, 8)))

        weights = next(iter(sorted(glob.glob(os.path.join(model_path, "*.gguf")))), None)
        if weights is None:
            raise FileNotFoundError("no .gguf weights in %s" % model_path)
        ctx = lib.parakeet_capi_load(weights.encode("utf-8"))
        if not ctx:
            raise RuntimeError("parakeet.cpp could not load %s" % weights)
        self._ctypes = ctypes
        self._lib = lib
        self._ctx = ctx
        self._handles = handles
        self._np = np
        self.files = [lib_path, weights]
        self.device = "cpu"

    def _text(self, audio):
        arr = self._np.ascontiguousarray(audio, dtype="float32")
        ptr = self._lib.parakeet_capi_transcribe_pcm(
            self._ctx,
            arr.ctypes.data_as(self._ctypes.POINTER(self._ctypes.c_float)),
            len(arr),
            16000,
            self.TDT,
        )
        if not ptr:
            raw = self._lib.parakeet_capi_last_error(self._ctx) or b""
            message = raw.decode("utf-8", errors="replace").strip()
            if message:
                raise RuntimeError("parakeet.cpp failed: %s" % message)
            return ""
        try:
            return self._ctypes.string_at(ptr).decode("utf-8", errors="replace").strip()
        finally:
            self._lib.parakeet_capi_free_string(ptr)

    def transcribe(self, audio, language, task, vad_enabled=True):
        parts = [self._text(chunk) for chunk in _audio_chunks(audio)]
        return " ".join(p for p in parts if p).strip(), "en"


class VibeVoiceBackend:
    """Microsoft VibeVoice-ASR (Q4_K_M) through llama.cpp's multimodal CLI."""

    name = "vibevoice_asr"

    def __init__(self, model_path, device):
        assets = os.environ.get("BOLAI_ASSETS_DIR")
        if not assets:
            raise RuntimeError("BOLAI_ASSETS_DIR is not set")
        root = os.path.join(assets, "llama-b13079")
        exe_candidates = [
            os.path.join(root, "llama-mtmd-cli.exe"),
            os.path.join(root, "build", "bin", "Release", "llama-mtmd-cli.exe"),
        ]
        exe = next((p for p in exe_candidates if os.path.isfile(p)), None)
        if exe is None:
            raise FileNotFoundError("llama-mtmd-cli.exe is missing under %s" % root)
        ggufs = sorted(glob.glob(os.path.join(model_path, "*.gguf")))
        weights = next((p for p in ggufs if "mmproj" not in os.path.basename(p).lower()), None)
        projector = next((p for p in ggufs if "mmproj" in os.path.basename(p).lower()), None)
        if weights is None or projector is None:
            raise FileNotFoundError("VibeVoice weights or mmproj are missing in %s" % model_path)
        self.exe = exe
        self.weights = weights
        self.projector = projector
        self.files = [exe, weights, projector]
        self.device = "cpu"

    def _run(self, audio):
        import json
        import re
        import subprocess
        import tempfile
        import wave

        import numpy as np

        seconds = len(audio) / 16000.0
        with tempfile.TemporaryDirectory(prefix="bolai_vibevoice_") as tmp:
            path = os.path.join(tmp, "audio.wav")
            pcm = (np.clip(audio, -1.0, 1.0) * 32767.0).astype("<i2")
            with wave.open(path, "wb") as wav:
                wav.setnchannels(1)
                wav.setsampwidth(2)
                wav.setframerate(16000)
                wav.writeframes(pcm.tobytes())
            prompt = (
                "\nThis is a %.2f seconds audio, please transcribe it with these keys: "
                "Start time, End time, Speaker ID, Content\n" % seconds
            )
            cmd = [
                self.exe,
                "-m",
                self.weights,
                "--mmproj",
                self.projector,
                "--audio",
                path,
                "-p",
                prompt,
                "--jinja",
                "-n",
                "8192",
                "-c",
                "16384",
                "--temp",
                "0",
                "-t",
                str(max(1, min(os.cpu_count() or 4, 8))),
            ]
            proc = subprocess.run(
                cmd,
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
                timeout=3600,
            )
        if proc.returncode != 0:
            raise RuntimeError(
                "llama-mtmd-cli failed: %s"
                % (proc.stderr.strip().splitlines()[-1] if proc.stderr.strip() else proc.returncode)
            )
        raw = proc.stdout
        decoder = json.JSONDecoder()
        for match in re.finditer(r"[\[{]", raw):
            try:
                payload, _ = decoder.raw_decode(raw[match.start() :])
            except Exception:
                continue
            items = payload if isinstance(payload, list) else [payload]
            parts = [
                str(item.get("Content") or item.get("content")).strip()
                for item in items
                if isinstance(item, dict) and (item.get("Content") or item.get("content"))
            ]
            if parts:
                return " ".join(parts).strip()
        return raw.strip().splitlines()[-1].strip() if raw.strip() else ""

    def transcribe(self, audio, language, task, vad_enabled=True):
        # VibeVoice spends roughly 7.5 tokens per second of audio, so ten
        # minutes fits the 16k context with room for the transcript. Long
        # recordings are split rather than overrunning it.
        parts = [self._run(chunk) for chunk in _audio_chunks(audio, seconds=600.0)]
        return " ".join(p for p in parts if p).strip(), language or "en"


class WhisperTransformersBackend:
    """A Whisper model run as-is (no conversion) by Transformers."""

    name = "whisper_transformers"

    def __init__(self, model_path, device):
        import torch
        from transformers import WhisperForConditionalGeneration, WhisperProcessor

        self.torch = torch
        self.device = (
            "cuda"
            if device in ("auto", "cuda") and torch.cuda.is_available()
            else "cpu"
        )
        self.processor = WhisperProcessor.from_pretrained(
            model_path, local_files_only=True
        )
        dtype = torch.float16 if self.device == "cuda" else torch.float32
        self.model = (
            WhisperForConditionalGeneration.from_pretrained(
                model_path, local_files_only=True, torch_dtype=dtype
            )
            .to(self.device)
            .eval()
        )
        self.files = [
            os.path.join(model_path, "config.json"),
            os.path.join(model_path, "model.safetensors.index.json"),
        ]

    def transcribe(self, audio, language, task, vad_enabled=True):
        parts = []
        for chunk in _audio_chunks(audio):
            features = self.processor(
                chunk, sampling_rate=16000, return_tensors="pt"
            ).input_features.to(self.device)
            kwargs = {"task": task or "transcribe"}
            if language:
                kwargs["language"] = language
            with self.torch.no_grad():
                ids = self.model.generate(features, **kwargs)
            parts.append(
                self.processor.batch_decode(ids, skip_special_tokens=True)[0].strip()
            )
        return " ".join(p for p in parts if p).strip(), language


class ParrotletBackend:
    """EkaCare Parrotlet-a 2.5 Pro: Whisper large-v3 encoder, projector and a
    MedGemma 4B decoder, loaded from the reviewed publisher code."""

    name = "parrotlet"
    LOADER = "modelling_speech-llm.py"
    LOADER_SHA256 = "9d4b5d3fb55905b86a18294839313a20eb88cc3d8f62da1c9adf10486867acad"

    def __init__(self, model_path, device):
        import hashlib
        import importlib.util
        import json
        from pathlib import Path

        root = Path(model_path)
        loader = root / self.LOADER
        if not loader.is_file():
            raise FileNotFoundError("%s is missing in %s" % (self.LOADER, root))
        if hashlib.sha256(loader.read_bytes()).hexdigest() != self.LOADER_SHA256:
            raise RuntimeError(
                "%s is not the version BOL AI reviewed; refusing to run it"
                % self.LOADER
            )
        spec = importlib.util.spec_from_file_location("bolai_parrotlet_loader", str(loader))
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)

        import torch
        from safetensors.torch import load_file
        from transformers import (
            AutoModelForCausalLM,
            AutoProcessor,
            AutoTokenizer,
            WhisperConfig,
        )
        from transformers.models.whisper.modeling_whisper import WhisperEncoder

        self.torch = torch
        self.device = (
            "cuda"
            if device in ("auto", "cuda") and torch.cuda.is_available()
            else "cpu"
        )
        enc_dir = root / "encoder"
        dec_dir = root / "decoder"
        proj_dir = root / "projector"
        config = mod.SpeechLLMConfig.from_pretrained(str(root))

        # The encoder folder holds only encoder weights, so build the encoder
        # directly instead of the publisher's AutoModel round trip, which
        # allocates an unused decoder. This is the same module and the same
        # weights, loaded strictly, so the fine-tune is unchanged.
        encoder = WhisperEncoder(
            WhisperConfig.from_pretrained(str(enc_dir), local_files_only=True)
        )
        state = {}
        for path in sorted(enc_dir.glob("*.safetensors")):
            state.update(load_file(str(path)))
        encoder.load_state_dict(state)
        del state
        encoder.to(self.device).eval()

        decoder = (
            AutoModelForCausalLM.from_pretrained(
                str(dec_dir),
                local_files_only=True,
                torch_dtype=torch.bfloat16,
            )
            .to(self.device)
            .eval()
        )
        tokenizer = AutoTokenizer.from_pretrained(
            str(dec_dir), local_files_only=True
        )
        processor = AutoProcessor.from_pretrained(
            str(enc_dir), local_files_only=True
        )
        with open(proj_dir / "config.json", encoding="utf-8") as handle:
            proj = json.load(handle)
        projector = mod.load_projector(
            str(proj_dir),
            proj["encoder_dim"],
            proj["llm_dim"],
            proj["linear_hidden_dim"],
            proj["encoder_projector_ds_rate"],
        ).to(self.device)
        projector.eval()

        self.model = mod.SpeechLLM(
            config,
            encoder,
            projector,
            decoder,
            tokenizer,
            processor,
            16000,
        )

        # The publisher reads "device" from transcribe()'s generation kwargs but
        # also forwards those kwargs to decoder.generate(), which has no such
        # argument. Drop it there; the tensors are already on our device.
        generate = decoder.generate

        def _generate(*args, **kwargs):
            kwargs.pop("device", None)
            return generate(*args, **kwargs)

        decoder.generate = _generate

        # The publisher's preprocess imports librosa, which is not part of the
        # shared runtime; BOL AI always supplies 16 kHz audio already.
        def _already_16k(audio_data, orig_sr):
            if int(orig_sr) != 16000:
                raise RuntimeError("Parrotlet needs 16 kHz audio")
            return audio_data

        self.model.preprocess_audio = _already_16k
        # The projector stays float32: the encoder runs in float32, and the
        # projector checkpoint is cast to its parameter dtype on load.
        self.files = [
            str(loader),
            str(enc_dir / "model.safetensors"),
            str(dec_dir / "config.json"),
            str(proj_dir / "pytorch_model.bin"),
        ]

    def transcribe(self, audio, language, task, vad_enabled=True):
        # The encoder sees at most 30 seconds at a time, as in Whisper.
        parts = [
            self.model.transcribe(
                chunk, 16000, max_new_tokens=1024, device=self.device
            )
            for chunk in _audio_chunks(audio)
        ]
        return " ".join(part.strip() for part in parts if part).strip(), language or "en"


class _SentencePieceBpe:
    """The tokenizer.json BPE pipeline, without the `tokenizers` package.

    IndicTrans2 ships fast tokenizer files that use a Metaspace pre-tokenizer
    and a plain BPE model: replace spaces with the metaspace marker, split on
    it (the marker stays with the following word), then merge characters by
    the published merge ranks. Only `vocab`, `merges` and the `▁` marker are
    needed, so this runs on the shared ONNX runtime alone.
    """

    MARK = "\u2581"

    def __init__(self, path, max_id):
        with open(path, encoding="utf-8") as f:
            data = json.load(f)
        model = data["model"]
        self.vocab = model["vocab"]
        self.max_id = max_id
        unk = model.get("unk_token") or "<unk>"
        self.unk = self.vocab.get(unk, 3)
        # Only merges whose result is inside the model's embedding table.
        self.ranks = {}
        for i, pair in enumerate(model.get("merges") or []):
            if isinstance(pair, str):
                pair = tuple(pair.split(" ", 1))
            else:
                pair = tuple(pair)
            if len(pair) != 2:
                continue
            merged = pair[0] + pair[1]
            token_id = self.vocab.get(merged)
            if token_id is not None and token_id < self.max_id:
                self.ranks[(pair[0], pair[1])] = i
        self.cache = {}
        self.reverse = None
        self.special = {
            t["id"] for t in data.get("added_tokens", []) if t.get("special")
        }

    def _id(self, symbol):
        token_id = self.vocab.get(symbol)
        return token_id if token_id is not None and token_id < self.max_id else self.unk

    def _bpe(self, piece):
        cached = self.cache.get(piece)
        if cached is not None:
            return cached
        symbols = []
        for char in piece:
            tid = self._id(char)
            # Unknown characters stay as `<unk>` tokens, one per character,
            # exactly as the BPE model maps them.
            symbols.append(self.unk if tid == self.unk else char)
        while len(symbols) > 1:
            best = None
            for i in range(len(symbols) - 1):
                rank = self.ranks.get((symbols[i], symbols[i + 1]))
                if rank is not None and (best is None or rank < best[0]):
                    best = (rank, i)
            if best is None:
                break
            _, i = best
            symbols[i] = symbols[i] + symbols[i + 1]
            del symbols[i + 1]
        ids = [s if isinstance(s, int) else self._id(s) for s in symbols]
        self.cache[piece] = ids
        return ids

    def encode(self, text):
        # Strip right, and collapse runs of spaces exactly as the tokenizer's
        # normalizer does; NFKC covers the character normalisation it applies.
        text = unicodedata.normalize("NFKC", text).rstrip()
        text = re.sub(r" {2,}", " ", text)
        text = text.replace(" ", self.MARK)
        if not text.startswith(self.MARK):
            text = self.MARK + text
        ids = []
        for piece in text.split(self.MARK):
            if piece:
                ids.extend(self._bpe(self.MARK + piece))
        return ids

    def id_of(self, token):
        return self.vocab.get(token)

    def decode(self, ids):
        if self.reverse is None:
            self.reverse = {i: token for token, i in self.vocab.items()}
        text = "".join(
            self.reverse.get(i, "") for i in ids if i not in self.special
        )
        return text.replace(self.MARK, " ").strip()


class IndicTransOnnxBackend:
    """IndicTrans2 encoder-decoder translation through ONNX Runtime, CPU only.

    Mirrors the publisher's `translate.py`: the source sentence is tokenized
    with the bundle's fast BPE tokenizer, the encoder runs once, then a greedy
    decoder loop uses `decoder_model.onnx` for the first step and
    `decoder_with_past_model.onnx` with cached key/value tensors afterwards.
    No `tokenizers` or `sentencepiece` package is needed.
    """

    name = "indictrans_onnx"

    def __init__(self, model_path, device):
        import numpy as np
        import onnxruntime as ort

        root = model_path
        self.np = np

        def file(name):
            return os.path.join(root, name)

        with open(file("config.json"), encoding="utf-8") as f:
            cfg = json.load(f)
        with open(file("tokenizer_meta.json"), encoding="utf-8") as f:
            meta = json.load(f)
        gen = {}
        if os.path.isfile(file("generation_config.json")):
            with open(file("generation_config.json"), encoding="utf-8") as f:
                gen = json.load(f)

        self.unk_id = int(meta.get("unk_id", 3))
        self.src_size = int(meta.get("src_dict_size", 1 << 30))
        self.tgt_size = int(meta.get("tgt_dict_size", 1 << 30))
        self.decoder_start = int(
            gen.get("decoder_start_token_id", cfg.get("decoder_start_token_id", 2))
        )
        eos = gen.get("eos_token_id", cfg.get("eos_token_id", 2))
        self.eos_ids = {int(x) for x in (eos if isinstance(eos, list) else [eos])}
        self.max_source = int(cfg.get("max_source_positions", 256))
        self.max_target = int(cfg.get("max_target_positions", 256))

        self.src_tok = _SentencePieceBpe(file("tokenizer_src.json"), self.src_size)
        self.tgt_tok = _SentencePieceBpe(file("tokenizer_tgt.json"), self.tgt_size)

        so = ort.SessionOptions()
        so.intra_op_num_threads = min(8, os.cpu_count() or 2)
        so.graph_optimization_level = ort.GraphOptimizationLevel.ORT_ENABLE_ALL
        prov = ["CPUExecutionProvider"]
        self.enc = ort.InferenceSession(file("encoder_model.onnx"), so, providers=prov)
        self.dec = ort.InferenceSession(file("decoder_model.onnx"), so, providers=prov)
        self.dec_past = ort.InferenceSession(
            file("decoder_with_past_model.onnx"), so, providers=prov
        )
        self.num_layers = max(0, (len(self.dec.get_outputs()) - 1) // 4)
        self.files = [
            file(name)
            for name in (
                "config.json",
                "generation_config.json",
                "tokenizer_meta.json",
                "tokenizer_src.json",
                "tokenizer_tgt.json",
                "encoder_model.onnx",
                "decoder_model.onnx",
                "decoder_with_past_model.onnx",
            )
            if os.path.isfile(file(name))
        ]
        # External weight sidecars, so the path check sees them too.
        for name in os.listdir(root):
            if name.endswith(".onnx.data"):
                self.files.append(os.path.join(root, name))
        self.device = "cpu"

    def _feeds(self, session, hidden, mask, ids, offset=0):
        np = self.np
        feed = {}
        for spec in session.get_inputs():
            name = spec.name
            if name in ("input_ids", "decoder_input_ids"):
                feed[name] = ids
            elif "position_ids" in name:
                feed[name] = np.arange(
                    offset, offset + ids.shape[1], dtype=np.int64
                )[None, :]
            elif "attention_mask" in name:
                feed[name] = mask
            elif "past" in name:
                continue  # filled in by the caller
            elif hidden is not None:
                # `encoder_hidden_states`, `encoder_outputs`, `memory`, ...
                feed[name] = hidden
        return feed

    def _past_feed(self, past):
        feed = {}
        for i in range(self.num_layers):
            base = i * 4
            feed[f"past_key_values.{i}.decoder.key"] = past[base]
            feed[f"past_key_values.{i}.decoder.value"] = past[base + 1]
            feed[f"past_key_values.{i}.encoder.key"] = past[base + 2]
            feed[f"past_key_values.{i}.encoder.value"] = past[base + 3]
        return feed

    def translate(
        self, text, src_lang, tgt_lang, max_new_tokens=128, vad_enabled=True
    ):
        np = self.np
        text = (text or "").strip()
        if not text:
            return ""
        tags = []
        for tag in (src_lang, tgt_lang):
            tid = self.src_tok.id_of(tag) if tag else None
            if tid is not None and tid < self.src_size:
                tags.append(tid)
        body = self.src_tok.encode(text)
        limit = max(0, self.max_source - len(tags) - 1)
        eos = self.src_tok.id_of("</s>")
        if eos is None:
            eos = 2
        input_ids = np.array([tags + body[:limit] + [eos]], dtype=np.int64)
        mask = np.ones_like(input_ids)

        enc_out = self.enc.run(None, self._feeds(self.enc, None, mask, input_ids))
        hidden = enc_out[0]

        dec_ids = np.array([[self.decoder_start]], dtype=np.int64)
        generated = [self.decoder_start]
        past = None
        steps = max(1, min(int(max_new_tokens), self.max_target - 1))
        for step in range(steps):
            if step == 0:
                feed = self._feeds(self.dec, hidden, mask, dec_ids)
                out = self.dec.run(None, feed)
            else:
                feed = self._feeds(self.dec_past, None, mask, dec_ids, offset=len(generated))
                feed.update(self._past_feed(past))
                out = self.dec_past.run(None, feed)
            logits = out[0]
            past = list(out[1:])
            next_id = int(np.argmax(logits[0, -1]))
            if next_id in self.eos_ids:
                break
            generated.append(next_id)
            dec_ids = np.array([[next_id]], dtype=np.int64)

        return self.tgt_tok.decode(generated[1:])


BACKENDS = {
    "indictrans_onnx": IndicTransOnnxBackend,
    "canary_onnx": CanaryOnnxBackend,
    "bark": BarkBackend,
    "fermion": FermionBackend,
    "faster_whisper": FasterWhisperBackend,
    "sherpa_transducer": SherpaTransducerBackend,
    "onnx_asr": OnnxAsrBackend,
    "vosk": VoskBackend,
    "omi_med": OmiMedBackend,
    "vibevoice_asr": VibeVoiceBackend,
    "whisper_transformers": WhisperTransformersBackend,
    "parrotlet": ParrotletBackend,
}


def main():
    backend = None
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        try:
            req = json.loads(line)
        except Exception:
            continue
        rid = req.get("id")
        op = req.get("op")
        try:
            if op == "shutdown":
                send({"id": rid, "ok": True})
                return
            if op == "load":
                cls = BACKENDS.get(req.get("backend"))
                if cls is None:
                    raise ValueError("unknown backend: %r" % req.get("backend"))
                if req.get("cache_dir"):
                    os.environ["BOLAI_CACHE_DIR"] = clean_path(req["cache_dir"])
                if req.get("assets_dir"):
                    os.environ["BOLAI_ASSETS_DIR"] = clean_path(req["assets_dir"])
                backend = cls(clean_path(req["model_path"]), req.get("device", "auto"))
                send({
                    "id": rid,
                    "ok": True,
                    "backend": backend.name,
                    "device": backend.device,
                    # What was actually used, so BOL AI can check it.
                    "paths": [sys.prefix, sys.base_prefix] + getattr(backend, "files", []),
                })
            elif op == "transcribe":
                if backend is None:
                    raise RuntimeError("model not loaded")
                import numpy as np

                audio = np.fromfile(req["audio_path"], dtype="<f4")
                text, lang = backend.transcribe(
                    audio, req.get("language"), req.get("task", "transcribe"), req.get("vad_enabled", True)
                )
                send({"id": rid, "ok": True, "text": text, "language": lang})
            elif op == "translate":
                if backend is None:
                    raise RuntimeError("model not loaded")
                if not hasattr(backend, "translate"):
                    raise RuntimeError("this backend does not translate text")
                text = backend.translate(
                    req.get("text", ""),
                    req.get("src_lang"),
                    req.get("tgt_lang"),
                    int(req.get("max_new_tokens", 128)),
                )
                send({"id": rid, "ok": True, "text": text, "language": req.get("tgt_lang")})
            else:
                raise ValueError("unknown op: %r" % op)
        except Exception as e:
            send({"id": rid, "ok": False, "error": "%s: %s" % (type(e).__name__, e)})


if __name__ == "__main__":
    main()
