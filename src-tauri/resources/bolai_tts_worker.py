"""BOL AI external text-to-speech worker (OmniVoice).

Started by BOL AI as:   python -I -u bolai_tts_worker.py
JSON lines on stdin/stdout, like the speech-recognition worker. It runs
offline, loads weights only from the model path it is given and is never
pointed at scripts stored inside a model folder.

Requests (all carry "id"):
  {"id":1,"op":"load","model_path":"...","device":"auto"}
  {"id":2,"op":"synthesize","text":"...","language":"ur"|null,"out_path":"...wav"}
  {"id":3,"op":"shutdown"}
Responses: {"id":N,"ok":true,...} or {"id":N,"ok":false,"error":"..."}.
"""
import json
import os
import sys

_PROTO = sys.stdout
sys.stdout = sys.stderr
# BOL AI sends UTF-8; -I ignores PYTHONUTF8, so set it here.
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


class OmniVoiceBackend:
    name = "omnivoice"

    def __init__(self, model_path, device):
        import torch
        from omnivoice import OmniVoice

        if device == "auto":
            device = "cuda" if torch.cuda.is_available() else "cpu"
        # float16 is only reliable on a GPU; use float32 on the CPU.
        dtype = torch.float16 if device.startswith("cuda") else torch.float32
        self.model = OmniVoice.from_pretrained(model_path, device_map=device, dtype=dtype)
        self.device = device

    def synthesize(self, text, language, out_path):
        import soundfile as sf

        audios = self.model.generate(text=text, language=language)
        sf.write(out_path, audios[0], self.model.sampling_rate)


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
                backend = OmniVoiceBackend(
                    clean_path(req["model_path"]), req.get("device", "auto")
                )
                send({"id": rid, "ok": True, "backend": backend.name, "device": backend.device})
            elif op == "synthesize":
                if backend is None:
                    raise RuntimeError("model not loaded")
                backend.synthesize(req["text"], req.get("language"), req["out_path"])
                send({"id": rid, "ok": True})
            else:
                raise ValueError("unknown op: %r" % op)
        except Exception as e:
            send({"id": rid, "ok": False, "error": "%s: %s" % (type(e).__name__, e)})


if __name__ == "__main__":
    main()
