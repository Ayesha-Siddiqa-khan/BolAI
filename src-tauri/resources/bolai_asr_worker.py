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
import sys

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
    """Offline transducer models (encoder/decoder/joiner + tokens.txt), e.g. NeMo Parakeet."""

    name = "sherpa_transducer"

    def __init__(self, model_path, device):
        import sherpa_onnx  # imported lazily, inside the approved environment

        def pick(*names):
            for n in names:
                p = os.path.join(model_path, n)
                if os.path.isfile(p):
                    return p
            raise FileNotFoundError("none of %s in %s" % (names, model_path))

        self.recognizer = sherpa_onnx.OfflineRecognizer.from_transducer(
            encoder=pick("encoder.int8.onnx", "encoder.onnx"),
            decoder=pick("decoder.int8.onnx", "decoder.onnx"),
            joiner=pick("joiner.int8.onnx", "joiner.onnx"),
            tokens=pick("tokens.txt"),
            num_threads=max(1, (os.cpu_count() or 2) // 2),
            sample_rate=16000,
            decoding_method="greedy_search",
            provider="cpu",
            model_type="nemo_transducer",
        )
        self.device = "cpu"

    def transcribe(self, audio, language, task):
        # The language is fixed by the model; `language` and `task` are ignored.
        stream = self.recognizer.create_stream()
        stream.accept_waveform(16000, audio)
        self.recognizer.decode_stream(stream)
        return stream.result.text.strip(), None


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


BACKENDS = {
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
                send({"id": rid, "ok": True, "backend": backend.name, "device": backend.device})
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
