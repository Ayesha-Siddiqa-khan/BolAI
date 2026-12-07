"""Score speech models on your own recordings through the BOL AI worker, offline.

    python -I evaluate.py --models <library folder> --recordings <folder> --set ur

Run it with an interpreter that has the models' packages (for example the
shared runtime). It installs nothing, copies no weights and blocks the network
in the worker. Recordings are WAV files, matched to the sentences of the chosen
set in `sentences.json` in the order they were recorded (oldest first of the
newest N files), so BOL AI's recordings folder can be used directly.
"""
import argparse
import json
import os
import runpy
import subprocess
import sys
import tempfile
import threading
import time
import unicodedata
from pathlib import Path

HERE = Path(__file__).resolve().parent
WORKER = HERE.parent.parent / "src-tauri" / "resources" / "bolai_asr_worker.py"

# name: (worker backend, folder inside --models, sets it supports)
MODELS = {
    "phonon": ("fermion", "phonon-2.5-english", ("en",)),
    "bark": ("bark", "underdog-bark-3.0-clean", ("en",)),
    "indicconformer": ("onnx_asr", "indicconformer-urdu-onnx", ("ur", "mixed")),
    "shruti": ("shruti", ".hf-cache/hub/models--udgamlabs--Shruti-ONNX/snapshots/*", ("en", "ur", "mixed")),
    "indic-core": ("canary_onnx", "indic-transcribe-core-onnx", ("en", "ur", "mixed")),
}


# ---- inside the worker process ------------------------------------------------

def child(worker):
    """Run the worker with sockets blocked, adding CPU and memory to each reply."""
    import ctypes
    import socket
    from ctypes import wintypes

    def blocked(*a, **k):
        raise OSError("network blocked by the offline test")

    socket.socket.connect = socket.socket.connect_ex = blocked
    socket.getaddrinfo = blocked

    class Counters(ctypes.Structure):
        _fields_ = [("cb", wintypes.DWORD), ("faults", wintypes.DWORD)] + [
            (n, ctypes.c_size_t)
            for n in ("peak_ws", "ws", "q1", "q2", "q3", "q4", "page", "peak_page")
        ]

    def peak_mb():
        if os.name != "nt":
            return None
        counters = Counters()
        counters.cb = ctypes.sizeof(counters)
        current = ctypes.windll.kernel32.GetCurrentProcess
        current.restype = wintypes.HANDLE
        info = ctypes.windll.psapi.GetProcessMemoryInfo
        info.argtypes = [wintypes.HANDLE, ctypes.c_void_p, wintypes.DWORD]
        info(current(), ctypes.byref(counters), counters.cb)
        return counters.peak_ws // 2**20

    real = sys.stdout

    class Stats:
        def write(self, line):
            if line.startswith("{"):
                reply = json.loads(line)
                reply.update(cpu_s=time.process_time(), peak_mb=peak_mb())
                line = json.dumps(reply) + "\n"
            return real.write(line)

        def flush(self):
            real.flush()

    sys.stdout = Stats()
    sys.dont_write_bytecode = True
    runpy.run_path(worker, run_name="__main__")


# ---- scoring ------------------------------------------------------------------

# Arabic letter forms that Urdu text uses interchangeably with these.
_SAME = str.maketrans({"ي": "ی", "ى": "ی", "ك": "ک", "ه": "ہ"})


def words(text):
    text = unicodedata.normalize("NFKC", text).translate(_SAME).lower()
    kept = []
    for c in text:
        kind = unicodedata.category(c)[0]
        if kind in "LN" or c == "'":
            kept.append(c)
        elif kind != "M":  # drop vowel marks, split on everything else
            kept.append(" ")
    return "".join(kept).split()


def distance(a, b):
    row = list(range(len(b) + 1))
    for i, x in enumerate(a, 1):
        prev, row[0] = row[0], i
        for j, y in enumerate(b, 1):
            prev, row[j] = row[j], min(row[j] + 1, row[j - 1] + 1, prev + (x != y))
    return row[-1]


def is_latin(word):
    return any("a" <= c <= "z" for c in word)


def score(pairs):
    """WER, CER and, for mixed speech, how many English words came out in English."""
    word_errors = word_total = char_errors = char_total = found = english = 0
    for reference, hypothesis in pairs:
        ref, hyp = words(reference), words(hypothesis)
        word_errors += distance(ref, hyp)
        word_total += len(ref)
        char_errors += distance("".join(ref), "".join(hyp))
        char_total += len("".join(ref))
        left = list(hyp)
        for word in filter(is_latin, ref):
            english += 1
            if word in left:
                left.remove(word)
                found += 1
    result = {
        "wer_pct": round(100 * word_errors / max(1, word_total), 1),
        "cer_pct": round(100 * char_errors / max(1, char_total), 1),
    }
    mixed = any(not is_latin(w) and w.isalpha() for r, _ in pairs for w in words(r))
    if english and mixed:
        result["english_words_in_latin_script"] = "%d of %d" % (found, english)
    return result


# ---- running one model --------------------------------------------------------

def evaluate(name, models, clips, language, work, timeout):
    backend, folder, _ = MODELS[name]
    matches = sorted(models.glob(folder))
    if not matches:
        return {"error": "model folder not found: %s" % folder}
    env = {k: v for k, v in os.environ.items()
           if not k.upper().startswith(("HF_", "HUGGINGFACE_", "PYTHON"))}
    env.update(HF_HUB_OFFLINE="1", TRANSFORMERS_OFFLINE="1", HF_HOME=str(work / "hf"))
    log = work / ("%s.log" % name)
    with open(log, "w", encoding="utf-8", errors="replace") as errors:
        proc = subprocess.Popen(
            [sys.executable, "-I", "-B", "-u", str(Path(__file__).resolve()), "--child", str(WORKER)],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=errors,
            text=True, encoding="utf-8", env=env, cwd=str(work))
        timer = threading.Timer(timeout, proc.kill)
        timer.start()

        def call(op, **fields):
            proc.stdin.write(json.dumps({"id": op, "op": op, **fields}) + "\n")
            proc.stdin.flush()
            line = proc.stdout.readline()
            if not line:
                raise RuntimeError("worker exited; see %s" % log)
            reply = json.loads(line)
            if not reply.get("ok"):
                raise RuntimeError(reply.get("error"))
            return reply

        try:
            start = time.perf_counter()
            loaded = call("load", backend=backend, model_path=str(matches[0]),
                          device="cpu", cache_dir=str(work / "cache"))
            load_s = time.perf_counter() - start
            cpu_before = loaded["cpu_s"]
            outputs, latencies, audio_s = [], [], 0.0
            for reference, path, seconds in clips:
                start = time.perf_counter()
                reply = call("transcribe", audio_path=str(path), language=language,
                             task="transcribe")
                latencies.append(time.perf_counter() - start)
                audio_s += seconds
                outputs.append((reference, reply.get("text", "")))
            spent = sum(latencies)
            return {
                **score(outputs),
                "load_s": round(load_s, 1),
                "mean_latency_s": round(spent / len(latencies), 2),
                "max_latency_s": round(max(latencies), 2),
                "times_real_time": round(audio_s / spent, 1),
                "cpu_pct_of_machine": round(
                    100 * (reply["cpu_s"] - cpu_before) / spent / (os.cpu_count() or 1)),
                "peak_ram_mb": reply["peak_mb"],
                "outputs": [{"expected": r, "heard": h} for r, h in outputs],
            }
        except RuntimeError as e:
            return {"error": str(e)}
        finally:
            timer.cancel()
            proc.kill()
            proc.wait()


def load_clips(folder, sentences, work):
    import numpy as np
    import soundfile as sf
    import soxr

    files = sorted(folder.glob("*.wav"), key=lambda p: p.stat().st_mtime)[-len(sentences):]
    if len(files) < len(sentences):
        sys.exit("need %d WAV files in %s, found %d" % (len(sentences), folder, len(files)))
    clips = []
    for i, (text, source) in enumerate(zip(sentences, files)):
        audio, rate = sf.read(source, dtype="float32", always_2d=True)
        audio = soxr.resample(audio.mean(axis=1), rate, 16000).astype(np.float32)
        target = work / ("clip%d.f32" % i)
        audio.astype("<f4").tofile(target)
        print("%d. %s (%.1f s)" % (i + 1, source.name, len(audio) / 16000))
        clips.append((text, target, len(audio) / 16000))
    return clips


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--models", type=Path, required=True, help="model library folder")
    parser.add_argument("--recordings", type=Path, required=True, help="folder of WAV files")
    parser.add_argument("--set", choices=("en", "ur", "mixed"), required=True)
    parser.add_argument("--only", choices=sorted(MODELS), action="append")
    parser.add_argument("--output", type=Path, help="JSON report to write")
    parser.add_argument("--timeout", type=int, default=900, help="seconds per model")
    args = parser.parse_args()

    sentences = json.loads((HERE / "sentences.json").read_text(encoding="utf-8"))[args.set]
    report = {}
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as temp:
        work = Path(temp)
        clips = load_clips(args.recordings, sentences, work)
        language = "en" if args.set == "en" else "ur"
        for name, (_, _, sets) in MODELS.items():
            if args.set not in sets or (args.only and name not in args.only):
                continue
            report[name] = evaluate(name, args.models, clips, language, work, args.timeout)
            summary = {k: v for k, v in report[name].items() if k != "outputs"}
            print(name, json.dumps(summary), flush=True)
    output = args.output or Path.cwd() / ("asr-report-%s.json" % args.set)
    output.write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
    print("report:", output)


if __name__ == "__main__":
    if len(sys.argv) > 2 and sys.argv[1] == "--child":
        child(sys.argv[2])
    else:
        main()
