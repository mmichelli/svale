#!/usr/bin/env python3
"""Runs the media helper through whole meetings and looks at what came out.

    source scripts/dev-env.sh; cargo build --profile quick && tests/media.py [scenario ...]

The scenarios do not touch each other and run at the same time.
"""
import base64, json, os, queue, re, signal, socket, subprocess, sys, tempfile, threading, time
from concurrent.futures import ThreadPoolExecutor
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BIN = os.environ.get("SVALE_MEDIA", f"{ROOT}/target/quick/svale-media")

class Media:
    def __init__(self, folder, source="test", **more):
        self.p = subprocess.Popen([BIN], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=open(f"{folder}/err", "w+"), text=True)
        LEFT.append(self.p); self.log, self.new = [], queue.Queue()
        threading.Thread(target=self.read, daemon=True).start()
        self.n = 0
        self.say(do="open", cameras=[{"id": "a", "source": source}], sound="test", recordings=folder, meeting="Møte 1/26", **more)
        self.wait("ready", 20)
    def read(self):
        for line in self.p.stdout:
            e = json.loads(line); e["t"] = time.monotonic(); self.log.append(e); self.new.put(e)
    def say(self, **c): self.p.stdin.write(json.dumps(c) + "\n"); self.p.stdin.flush()
    def wait(self, ev, seconds=10, **match):
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            for e in self.log:
                if e["ev"] == ev and all(e.get(k) == v for k, v in match.items()): return e
            if self.p.poll() is not None: break
            time.sleep(.02)
        raise AssertionError(f"no {ev} {match}: {[e for e in self.log if e['ev'] not in ('preview','sound','level')]}")
    def mode(self, mode):
        self.n += 1; t = time.monotonic(); self.say(do="mode", n=self.n, mode=mode)
        e = self.wait("done", n=self.n); e["took"] = e["t"] - t; return e
    def quit(self): self.say(do="quit"); assert self.p.wait(15) == 0, 'it did not end well'
    def of(self, ev): return [e for e in self.log if e["ev"] == ev]

def probe(path):
    r = json.loads(subprocess.run(["ffprobe", "-v", "error", "-show_format", "-show_streams", "-of", "json", path], capture_output=True, text=True).stdout or "{}")
    return float(r.get("format", {}).get("duration", 0)), [s["codec_name"] for s in r.get("streams", [])]
def loud(path, start, length):
    r = subprocess.run(["ffmpeg", "-hide_banner", "-ss", str(start), "-t", str(length), "-i", path, "-vn", "-af", "volumedetect", "-f", "null", "-"], capture_output=True, text=True).stderr
    return float(re.search(r"mean_volume: (-?[\d.]+)", r).group(1))
def port():
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM); s.bind(("127.0.0.1", 0)); return s.getsockname()[1]
def near(a, b, by): assert abs(a - b) <= by, f"{a} is not near {b}"

def meeting(d):
    """On air, recess, closed session, on air again."""
    m = Media(d)
    m.wait("camera", up=True); m.wait("microphone", up=True)
    m.mode("live"); time.sleep(5); r = m.mode("slate"); time.sleep(3); c = m.mode("shut")
    time.sleep(.3); before = len(m.of("sound")); time.sleep(2.7)
    assert len(m.of("sound")) == before, "sound for the engine in a closed session"
    a = m.mode("live"); time.sleep(3); m.quit()
    begun, closed = m.of("file_begun"), m.of("file_closed")
    assert len(begun) == 2 and [f["whole"] for f in closed] == [True, True], (begun, closed)
    (one, kinds), (two, _) = probe(begun[0]["path"]), probe(begun[1]["path"])
    assert sorted(kinds) == ["aac", "h264"]; near(one, 8, .8); near(two, 3, .8)
    assert loud(begun[0]["path"], 1, 3) > -40 and loud(begun[0]["path"], 6, 1.5) < -70, "the recess is not silent"
    heard = [e["t"] for e in m.of("sound")]
    assert heard and not [t for t in heard if r["t"] + .1 < t < a["t"] - a["took"]], "sound for the engine off air"
    pcm = sum(len(base64.b64decode(e["pcm"])) for e in m.of("sound")) / 32000
    near(pcm, 8, 1.2)
    assert not m.of("trouble"), m.of("trouble")
    fps = len(m.of("preview")) / (m.log[-1]["t"] - m.log[0]["t"])
    return f"files {one:.1f}s and {two:.1f}s, {pcm:.1f}s of speech sound, closing took {c['took']*1000:.0f} ms, preview {fps:.0f}/s, {m.of('ready')[0]['encoder']}"

def killed(d):
    """The computer loses power in the middle of a recording."""
    m = Media(d); m.wait("camera", up=True); m.mode("live"); f = m.wait("file_begun"); time.sleep(8)
    m.p.send_signal(signal.SIGKILL); m.p.wait(); t = time.monotonic() - f["t"]
    length, kinds = probe(f["path"])
    assert len(kinds) == 2 and length > t - 2.5, f"only {length:.1f}s of {t:.1f}s can be played"
    n = Media(d); n.wait("camera", up=True); n.mode("live"); g = n.wait("file_begun"); time.sleep(1); n.quit()
    assert g["path"] != f["path"], "an old recording was written over"
    return f"{length:.1f}s of {t:.1f}s can be played"

SECRET = "correct horse battery"
LEFT = []
def listen(p, path, secret=SECRET):
    LEFT.append(subprocess.Popen(["gst-launch-1.0", "-q", "srtsrc", f"uri=srt://127.0.0.1:{p}?mode=listener", f"passphrase={secret}", "pbkeylen=32", "!", "filesink", f"location={path}", "buffer-mode=unbuffered"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)); return LEFT[-1]
def server(p): return {"address": f"127.0.0.1:{p}", "stream_id": "m1", "passphrase": SECRET}

def stream(d):
    """The server goes away and comes back; a closed session is not sent."""
    p = port(); l = listen(p, f"{d}/1.ts"); time.sleep(1)
    m = Media(d, server=server(p)); m.wait("camera", up=True); m.mode("live"); m.wait("server", up=True); time.sleep(4)
    l.terminate(); l.wait(); m.wait("server", up=False); time.sleep(1)
    l = listen(p, f"{d}/2.ts"); t = time.monotonic()
    while os.path.getsize(f"{d}/2.ts") if os.path.exists(f"{d}/2.ts") else 0 == 0:
        if os.path.exists(f"{d}/2.ts") and os.path.getsize(f"{d}/2.ts"): break
        assert time.monotonic() - t < 25, "the stream did not come back"; time.sleep(.1)
    back = time.monotonic() - t; time.sleep(3)
    m.mode("shut"); time.sleep(1.5); size = os.path.getsize(f"{d}/2.ts"); time.sleep(2)
    assert os.path.getsize(f"{d}/2.ts") == size, "something was sent in a closed session"
    m.quit(); l.terminate(); l.wait()
    (one, k), (two, _) = probe(f"{d}/1.ts"), probe(f"{d}/2.ts")
    rec, _ = probe(m.of("file_begun")[0]["path"])
    assert sorted(k) == ["aac", "h264"] and one > 2.5 and two > 1.5, (k, one, two)
    assert len(m.of("file_begun")) == 1 and rec > back + 7, "losing the server disturbed the recording"
    return f"sent {one:.1f}s, back after {back:.1f}s, recording whole ({rec:.1f}s)"

def stranger(d):
    """A server that does not know the passphrase gets nothing."""
    p = port(); l = listen(p, f"{d}/x.ts", "quite another secret"); time.sleep(1)
    m = Media(d, server=server(p)); m.mode("live"); time.sleep(8); m.quit(); l.terminate(); l.wait()
    size = os.path.getsize(f"{d}/x.ts") if os.path.exists(f"{d}/x.ts") else 0
    assert size == 0, f"{size} bytes were read with the wrong passphrase"
    assert not [e for e in m.of("server") if e["up"]], "the window would say the server is there"
    return "nothing sent"

def orphan(d):
    """The station is gone from one moment to the next: the recording is finished and nothing stays behind."""
    p = port(); listen(p, f"{d}/got.ts"); m = Media(d, server=server(p)); m.wait("camera", up=True); m.mode("live"); m.wait("server", up=True); time.sleep(2)
    m.p.stdin.close(); t = time.monotonic()
    m.p.wait(12); took = time.monotonic() - t; seconds, _ = probe(m.of("file_begun")[0]["path"]); assert seconds > 1.5, seconds
    # The same, with nobody left to hear it: what it says can't be written.
    k = subprocess.Popen([BIN], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True); LEFT.append(k); os.mkdir(f"{d}/two")
    for c in ({"do": "open", "cameras": [{"id": "a", "source": "test"}], "sound": "test", "recordings": f"{d}/two", "meeting": "m", "server": server(p)}, {"do": "mode", "n": 1, "mode": "live"}): k.stdin.write(json.dumps(c) + "\n"); k.stdin.flush()
    for l in k.stdout:
        if '"sound"' in l: break
    time.sleep(.1); k.stdout.close(); k.stdin.close(); t = time.monotonic(); k.wait(12); assert os.listdir(f"{d}/two"); return f"ended after {took:.1f}s and {time.monotonic() - t:.1f}s"
def camera(d):
    """What network cameras send, H.264 and H.265, is seen as it is: green, not black."""
    did = []
    for codec in ("libx264", "libx265"):
        subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", "color=green:size=1920x1080:rate=25", "-f", "lavfi", "-i", "sine", "-t", "12", "-pix_fmt", "yuv420p", "-c:v", codec, "-preset", "ultrafast", "-g", "25", "-c:a", "aac", f"{d}/{codec}.mp4"], check=True, stderr=subprocess.DEVNULL)
        os.mkdir(f"{d}/{codec}"); m = Media(f"{d}/{codec}", source=f"file://{d}/{codec}.mp4"); m.wait("camera", up=True); m.mode("live"); time.sleep(3); m.quit()
        f = m.of("file_begun")[0]["path"]; rgb = subprocess.run(["ffmpeg", "-v", "error", "-ss", "1", "-i", f, "-frames:v", "1", "-vf", "scale=1:1", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"], capture_output=True).stdout
        assert rgb[1] > 90 and rgb[0] < 40 and rgb[2] < 40, (codec, list(rgb)); did.append(codec[3:])
    return " and ".join(did)
def run(f):
    with tempfile.TemporaryDirectory() as d:
        try: return f.__name__, True, f(d)
        except Exception as e:
            import traceback; where = traceback.extract_tb(e.__traceback__)[1].lineno
            return f.__name__, False, f"line {where}: {type(e).__name__}: {e}\n" + open(f"{d}/err").read()[-700:]
if __name__ == "__main__":
    wanted = [f for f in (meeting, killed, stream, stranger, orphan, camera) if len(sys.argv) < 2 or f.__name__ in sys.argv[1:]]
    with ThreadPoolExecutor() as ex: done = list(ex.map(run, wanted))
    for x in LEFT:
        if x.poll() is None: x.kill()
    for name, ok, what in done: print("ok    " if ok else "FAILED", name, "-", what[:900])
    sys.exit(not all(ok for _, ok, _ in done))
