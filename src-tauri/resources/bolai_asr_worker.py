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
import json
import os
import re
import sys
import tempfile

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

    def transcribe(self, audio, language, task):
        segments, info = self.model.transcribe(
            audio,
            language=language,
            task=task,
            beam_size=5,
            vad_filter=True,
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

    def transcribe(self, audio, language, task):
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


class LekhanBackend(SherpaTransducerBackend):
    """The publisher's 640 ms streaming INT8 export with its Urdu joiner."""

    def __init__(self, model_path, device):
        super().__init__(os.path.join(model_path, "640ms"), device)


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

    def transcribe(self, audio, language, task):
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

    def transcribe(self, audio, language, task):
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

    def transcribe(self, audio, language, task):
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

    def transcribe(self, audio, language, task):
        return str(self.mod.transcribe(self.model, audio, 16000)).strip(), None


class CanaryOnnxBackend:
    """Indic Transcribe Core (Canary encoder-decoder, two ONNX files), CPU only.

    Matches Bodhan's IndicTranscribe feature extraction and silence-aware
    segmentation. The ONNX decoder receives the whole prefix on each step.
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
        encoder = pick(mdir, "encoder.onnx", "encoder_fp32.onnx")
        decoder = pick(mdir, "decoder.onnx")
        # The older local FP32 export has only 65 relative-position frames
        # after 8x subsampling. The pinned INT8 graph computes them dynamically.
        self.chunk_limit = 5 if os.path.basename(encoder) == "encoder_fp32.onnx" else 25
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

    def transcribe(self, audio, language, task):
        lang = (language or "en").split("-")[0].lower()
        prompt = self.prompts.get(lang)
        if prompt is None:
            raise ValueError("this model has no prompt for language %r" % lang)
        text = (
            self._decode(chunk, prompt)
            for chunk in speech_chunks(
                audio, self.np,
                threshold=5 if self.chunk_limit == 5 else 45,
                maximum=self.chunk_limit,
            )
            if len(chunk)
        )
        return " ".join(filter(None, text)), lang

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
        limit = min(self.max_length, hidden.shape[1] + 50) + 1
        while len(ids) < limit:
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


class EspnetBackend:
    """Native ESPnet2 joint CTC/attention inference with the publisher's BPE."""

    name = "espnet"

    def __init__(self, model_path, device):
        import yaml

        os.environ["TORCH_FORCE_WEIGHTS_ONLY_LOAD"] = "1"
        import torch
        from espnet2.bin.asr_inference import Speech2Text

        torch.set_num_threads(min(8, os.cpu_count() or 2))
        experiment = os.path.join(model_path, "exp", "asr_cs_bpe2000_RTX4000_aug0.3")
        config_path = os.path.join(experiment, "config.yaml")
        checkpoint = os.path.join(experiment, "valid.acc.ave_5best.pth")
        with open(config_path, encoding="utf-8") as f:
            config = yaml.safe_load(f)
        bpe = os.path.join(model_path, config["bpemodel"])
        stats = config["normalize_conf"]
        stats["stats_file"] = os.path.join(model_path, stats["stats_file"])
        config["bpemodel"] = bpe
        self.files = [config_path, checkpoint, bpe, stats["stats_file"]]
        with tempfile.TemporaryDirectory(prefix="bolai-espnet-") as temp:
            local_config = os.path.join(temp, "config.yaml")
            with open(local_config, "w", encoding="utf-8") as f:
                yaml.safe_dump(config, f, allow_unicode=True)
            self.model = Speech2Text(
                asr_train_config=local_config, asr_model_file=checkpoint,
                bpemodel=bpe, device="cpu", nbest=1,
            )
        self.device = "cpu"

    def transcribe(self, audio, language, task):
        import numpy as np

        texts = []
        for chunk in speech_chunks(audio, np, threshold=25):
            if len(chunk) < 16000:
                chunk = np.pad(chunk, (0, 16000 - len(chunk)))
            results = self.model(chunk)
            if results and results[0][0]:
                texts.append(results[0][0].strip())
        return " ".join(filter(None, texts)), "ur"


BACKENDS = {
    "lekhan": LekhanBackend,
    "espnet": EspnetBackend,
    "canary_onnx": CanaryOnnxBackend,
    "bark": BarkBackend,
    "fermion": FermionBackend,
    "faster_whisper": FasterWhisperBackend,
    "sherpa_transducer": SherpaTransducerBackend,
    "onnx_asr": OnnxAsrBackend,
    "vosk": VoskBackend,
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
                    audio, req.get("language"), req.get("task", "transcribe")
                )
                send({"id": rid, "ok": True, "text": text, "language": lang})
            else:
                raise ValueError("unknown op: %r" % op)
        except Exception as e:
            send({"id": rid, "ok": False, "error": "%s: %s" % (type(e).__name__, e)})


if __name__ == "__main__":
    main()
