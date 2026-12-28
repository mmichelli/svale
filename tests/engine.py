#!/usr/bin/env python3
"""Gives the speech engine sound and looks at its words.

    cargo build --profile quick && tests/engine.py MODELS SPEECH_FOLDER

SPEECH_FOLDER holds 1.wav, 2.wav ...: spoken Norwegian.  Scenarios run side by side.
"""
import array, base64, json, os, random, subprocess, sys, threading, time
from concurrent.futures import ThreadPoolExecutor
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MODELS, SPEECH = sys.argv[1:3]
def wav(n): return subprocess.run(["ffmpeg", "-v", "error", "-i", f"{SPEECH}/{n}.wav", "-ar", "16000", "-ac", "1", "-f", "s16le", "-"], capture_output=True, check=True).stdout
def quiet(s): return bytes(int(s * 16000) * 2)
class Engine:
    def __init__(self):
        self.p = subprocess.Popen([os.environ.get("SVALE_ENGINE", f"{ROOT}/target/quick/svale-engine"), "--models", MODELS, "--threads", os.environ.get("THREADS", "3")], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
        self.log = []; self.t = threading.Thread(target=self.read); self.t.start(); self.at = 100_000
        while not self.of("ready"): assert self.p.poll() is None, self.log; time.sleep(.05)
    def read(self):
        for l in self.p.stdout: self.log.append({**json.loads(l), "t": time.monotonic()})
    def of(self, e): return [x for x in self.log if x["ev"] == e]
    def say(self, **c): self.p.stdin.write(json.dumps(c) + "\n"); self.p.stdin.flush()
    def play(self, pcm, live=False):
        for i in range(0, len(pcm), 3200):
            c = pcm[i:i + 3200]; self.say(do="sound", at_ms=self.at, pcm=base64.b64encode(c).decode()); self.at += len(c) // 32
            if live: time.sleep(len(c) / 32000)
    def stop(self):
        self.say(do="stop"); assert self.p.wait(60) == 0; self.t.join()
        ids = [x["id"] for x in self.log if x["ev"] in ("segment", "nothing")]
        assert ids == [x["id"] for x in self.of("heard")] and self.log[-1]["ev"] == "done", "not every piece was answered in order"
def words():
    e = Engine(); starts = []
    for n in (1, 2, 3): starts.append(e.at); e.play(wav(n)); e.play(quiet(2.6))
    e.stop(); s = e.of("segment"); text = " ".join(x["text"] for x in s).lower()
    for w in ("kommunestyret", "budsjettet", "mill", "formannskapet", "votering"): assert w in text, (w, text)
    assert all(min(abs(x["start_ms"] - a) for a in starts) < 900 for x in s[:1] + s[-1:]), ([x["start_ms"] for x in s], starts)
    return text
def live():
    e = Engine(); t0 = time.monotonic(); a = e.at; e.play(wav(2) + quiet(2.5), live=True); e.stop()
    said, seg = e.of("saying"), e.of("segment")
    assert said and seg and said[0]["t"] < seg[0]["t"], "no words while speaking"
    first = said[0]["t"] - t0 - (said[0]["start_ms"] - a) / 1000
    late = max(x["t"] - t0 - (x["end_ms"] - a) / 1000 for x in said)
    return f"first words {first:.1f}s after speech began, at most {late:.1f}s behind; finished {seg[-1]['t'] - t0 - (seg[-1]['end_ms'] - a) / 1000:.1f}s after its end"
def nothing():
    e = Engine(); e.play(quiet(20)); r = random.Random(1)
    e.play(array.array("h", (int(r.gauss(0, 300)) for _ in range(16000 * 20))).tobytes()); e.stop()
    assert not e.of("segment") and not e.of("saying"), e.log
    return "no words from 20 s of silence and 20 s of noise"
def faint():
    """A long turn from far off, which the model gives no words for when it's read whole."""
    turn = quiet(1) + wav(1) + quiet(.3) + wav(2) + quiet(.3) + wav(3) + quiet(3)
    mix = "anoisesrc=c=pink:a=.004:r=16000:d=17:seed=1[n];[0]volume=.04[v];[v][n]amix=2:normalize=0:duration=first"
    raw = ["-f", "s16le", "-ar", "16000", "-ac", "1"]
    e = Engine(); e.play(subprocess.run(["ffmpeg", "-v", "error", *raw, "-i", "-", "-filter_complex", mix, *raw, "-"], input=turn, capture_output=True, check=True).stdout); e.stop()
    text = " ".join(x["text"] for x in e.of("segment")).lower()
    for w in ("kommunestyret", "budsjettet", "votering"): assert w in text, (w, text)
    return text
def cut_off():
    """Off air in the middle of a sentence, and on again later."""
    e = Engine(); w = wav(2); e.play(w[:len(w) // 2 // 2 * 2]); e.say(do="break"); e.at += 600_000; b = e.at; e.play(wav(1)); e.stop()
    s = e.of("segment"); assert len(s) >= 2 and all(x["end_ms"] < b - 500_000 or x["start_ms"] >= b for x in s), s
    return "nothing joined across the break"
def run(f):
    try: return True, f.__name__, f()
    except Exception as x: return False, f.__name__, repr(x)
with ThreadPoolExecutor() as ex: done = list(ex.map(run, [f for f in (words, live, nothing, faint, cut_off) if len(sys.argv) < 4 or f.__name__ in sys.argv[3:]]))
for ok, n, w in done: print("ok    " if ok else "FAILED", n, "-", str(w)[:700])
sys.exit(not all(d[0] for d in done))
