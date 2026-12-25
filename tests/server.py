#!/usr/bin/env python3
"""A chamber, the server and the public together, with things going wrong.

    source scripts/dev-env.sh; scripts/build.sh && tests/server.py [scenario ...]
"""
import json, os, re, signal, socket, sqlite3, ssl, subprocess, sys, tempfile, threading, time, traceback, urllib.error, urllib.request
from concurrent.futures import ThreadPoolExecutor
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import station
from station import BIN, LEFT, PROFILE, Guest, Station

def free(kind=socket.SOCK_STREAM):
    with socket.socket(socket.AF_INET, kind) as s: s.bind(("127.0.0.1", 0)); return s.getsockname()[1]
class Relay:
    def __init__(self, d, slug="svaledal", more=(), name="Svaledal kommune"):
        self.more = more; self.d = f"{d}/server"; os.makedirs(self.d, exist_ok=True); self.port, self.media = free(), free(socket.SOCK_DGRAM)
        out = subprocess.run([f"{BIN}/svale-relay", "add", slug, name, "--data", self.d], capture_output=True, text=True, check=True).stdout
        self.chamber, self.admin = re.findall(r"key\s+([0-9a-f]{48})", out); self.start()
    def start(self):
        self.p = subprocess.Popen([f"{BIN}/svale-relay", "serve", "--data", self.d, "--listen", f"127.0.0.1:{self.port}", "--media-ports", f"{self.media}-{self.media + 2}", *self.more], stdout=subprocess.DEVNULL, stderr=open(f"{self.d}/err", "a")); LEFT.append(self.p)
        soon("the server to answer", lambda: self.get("/healthz"))
    def url(self): return f"http://127.0.0.1:{self.port}"
    def get(self, path):
        with urllib.request.urlopen(self.url() + path, timeout=15) as r: return r.read()
    def json(self, path): return json.loads(self.get(path))
    def post(self, path, body, key=None, method="POST"):
        r = urllib.request.Request(self.url() + path, json.dumps(body).encode(), {"Content-Type": "application/json", "Authorization": f"Bearer {key or self.admin}"}, method=method)
        try:
            with urllib.request.urlopen(r, timeout=15) as a: return a.status, json.load(a)
        except urllib.error.HTTPError as e: return e.code, json.loads(e.read() or b"{}")
    def rows(self, q): 
        c = sqlite3.connect(f"file:{self.d}/svale.db?mode=ro", uri=True)
        try: return c.execute(q).fetchall()
        finally: c.close()
def soon(what, f, seconds=15):
    end, last = time.monotonic() + seconds, None
    while True:
        try:
            if r := f(): return r
        except (OSError, KeyError, IndexError, TypeError, sqlite3.Error) as e: last = e
        assert time.monotonic() < end, f"not in time: {what} ({last!r})"; time.sleep(.05)
def begin(d, r, title="Kommunestyret", profile=PROFILE):
    s = Station(d, profile); s.c.ask("server", url=r.url(), key=r.chamber); s.c.until("connected", lambda x: x["server"]["connected"])
    s.c.ask("new", title=title, agenda=["Budsjett"]); s.c.at("idle"); return s, "svaledal-" + s.c.state["meeting"]["id"]
def ours(d): m = sorted(os.listdir(f"{d}/meetings"))[-1]; return [json.loads(l) for l in open(f"{d}/meetings/{m}/transcript.jsonl")]
def theirs(r, id): return [dict(zip(("start_ms", "end_ms", "speaker", "text"), x)) for x in r.rows(f"SELECT start_ms,end_ms,speaker,text FROM lines WHERE meeting='{id}' ORDER BY i")]
def all_there(d, r, id, s):
    s.c.until("all sent", lambda x: x["to_send"] == 0, 25)
    soon("the same lines on both sides", lambda: theirs(r, id) == ours(d))
    for f in station.files(d): assert open(f, "rb").read() == open(f"{r.d}/meetings/{id}/{os.path.basename(f)}", "rb").read(), f

def watched(d):
    """The public watches; what is said in a closed session never reaches the server."""
    r = Relay(d); s, id = begin(d, r); c = s.c
    code, a = r.post(f"/v1/meetings/{id}/state", {"state": "active"}); assert code == 200 and a["waits_for_the_clerk"], a
    c.until("offered", lambda x: x["meeting"]["offered"] and x["meeting"]["wanted"] == "idle"); c.go("active"); t0 = time.time()
    code, a = r.post(f"/v1/meetings/{id}/agenda/item", {"to": "next"}); assert code == 200 and a["item"] == 1, a; soon("the item for the public", lambda: r.json(f"/live/{id}/now.json")["item"] == 1)
    code, a = r.post(f"/v1/meetings/{id}/agenda/item", {"to": "next"}); assert code == 409 and "last item" in a["error"], a
    p = f"/live/{id}/"; lists = soon("a playlist", lambda: r.get(p + "index.m3u8").decode()); first = time.time() - t0
    soon("a line for the public", lambda: r.json(p + "now.json")["lines"]); assert r.json(p + "now.json")["state"] == "active"
    n = int(re.findall(r"/s(\d+)\.\d+\.mp4", lists)[-1]) + 1; t = time.time(); lists = r.get(p + f"index.m3u8?_HLS_msn={n}&_HLS_part=0").decode(); assert f"/s{n}.0.mp4" in lists, lists
    soon("two whole segments", lambda: len(re.findall(r"\n(\S+/s\d+\.mp4)", r.get(p + "index.m3u8").decode())) > 1); lists = r.get(p + "index.m3u8").decode()
    whole = r.get(p + re.search(r'MAP:URI="([^"]+)"', lists)[1]) + b"".join(r.get(p + x) for x in re.findall(r"\n(\S+/s\d+\.mp4)", lists))
    open(f"{d}/seen.mp4", "wb").write(whole); k = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "stream=codec_name", "-of", "csv=p=0", f"{d}/seen.mp4"], capture_output=True, text=True); assert k.stdout.split() == ["h264", "aac"] and not k.stderr, k
    c.go("closed"); shut = c.state["meeting"]["time_ms"]; soon("closed for the public", lambda: r.json(p + "now.json")["state"] == "closed"); assert r.json(p + "now.json")["saying"] is None
    time.sleep(1.5); a = r.get(p + "index.m3u8"); time.sleep(3); assert r.get(p + "index.m3u8") == a, "the stream went on in a closed session"
    assert r.post(f"/v1/meetings/{id}/state", {"state": "active"})[1].get("waits_for_the_clerk") or c.state["meeting"]["wanted"] == "closed"
    c.go("active"); back = c.state["meeting"]["time_ms"]; soon("a break", lambda: "#EXT-X-DISCONTINUITY\n" in r.get(p + "index.m3u8").decode()); time.sleep(3); c.go("ended"); all_there(d, r, id, s)
    assert not [l for l in theirs(r, id) if l["text"] and l["speaker"] and shut + 500 < l["start_ms"] < back - 500], "words from the closed session"
    soon("over", lambda: r.json(p + "now.json")["state"] == "ended")
    return f"first picture after {first:.1f}s, {len(theirs(r, id))} lines"
def practice(d):
    """A practice runs as a meeting does; the server never hears of it, and nothing is left."""
    r = Relay(d); s = Station(d); c = s.c; c.ask("server", url=r.url(), key=r.chamber); c.until("connected", lambda x: x["server"]["connected"])
    c.ask("new", title="Hemmelig prøve", practice=True, agenda=["A"]); c.at("idle"); c.go("active"); c.until("lines", lambda x: x["line_count"] > 0); assert len(station.files(d)) == 1 and not c.state["server"]["up"]
    c.go("recess"); c.ask("go", to="ended"); c.until("over", lambda x: x["meeting"] is None); time.sleep(1); assert not os.listdir(f"{d}/meetings"), "something was kept"; assert not r.rows("SELECT id FROM meetings"), "the server heard of it"
    c.ask("new", title="Kommunestyret"); c.at("idle"); soon("the real one is known", lambda: r.rows("SELECT id FROM meetings")); c.go("active"); c.until("the public has it", lambda x: x["server"]["up"], 20); return "nothing left, and the real one after it reached the public"
def coloured(d):
    """The organisation's colour is behind the speaker's name and the words of a pause, also without the server."""
    r = Relay(d); assert r.post("/v1/look", {"colour": "#00663C"}, method="PUT")[0] == 200; s = Station(d); c = s.c; c.ask("server", url=r.url(), key=r.chamber); c.until("the colour", lambda x: x["colour"] == "#00663C", 20)
    r.p.kill(); r.p.wait(); s.p.kill(); s.p.wait(); s.start(); c = s.c; c.ask("new", title="M", agenda=["A"]); c.at("idle"); c.go("active"); c.ask("speaker", mic="1"); time.sleep(4); c.go("recess"); time.sleep(3); c.go("ended"); time.sleep(1)
    def at(f, t, x, y): return tuple(subprocess.run(["ffmpeg", "-v", "error", "-sseof", str(t), "-i", f, "-frames:v", "1", "-vf", f"scale=1280:720,crop=2:2:{x}:{y},scale=1:1", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"], capture_output=True).stdout)
    near = lambda p: len(p) == 3 and all(abs(a - b) < 14 for a, b in zip(p, (0, 0x66, 0x3C))); files = station.files(d); seen = [at(f, t, x, y) for f in files for t, x, y in ((-1, 640, 100), (-4.5, 600, 600), (-1, 600, 600))]
    assert near(seen[0]) or near(seen[-3]), seen; assert near(seen[1]) or near(seen[-1]), seen; return "behind the name and in the pause"
def planned(d):
    """The timetable reaches the clerk, follows what the organisation does, is there without the server, and the meeting is the one that was chosen."""
    r = Relay(d); now = int(time.time() * 1000); add = lambda t, h, **a: r.post("/v1/plans", {"title": t, "at": now + int(h * 3_600_000), **a})[1]["id"]; hour = 3_600_000
    near, far, off = add("Kommunestyret", .5, agenda=["Budsjett"], words=["Elvebakken"], room="Salen"), add("Formannskapet", 200, agenda=["Skole", "Vei"]), add("Avlyst", 3); add("Forbi", -9)
    s = Station(d); c = s.c; ids = lambda x: [p["id"] for p in x["plans"]]; c.ask("server", url=r.url(), key=r.chamber); c.until("the timetable", lambda x: ids(x) == [near, off, far]); assert c.state["plans"][0]["room"] == "Salen"
    assert r.post(f"/v1/plans/{off}", {"title": "Avlyst", "at": now + 3 * hour, "cancelled": True}, method="PUT")[0] == 200; c.until("without the cancelled one", lambda x: ids(x) == [near, far], 20)
    # The clerk holds the later one today: that is the one people are led to.
    c.ask("new", ok=False, plan=off); c.ask("new", plan=far); c.at("idle"); m = c.state["meeting"]; assert (m["title"], [i["title"] for i in m["agenda"]], m["plan"], c.state["plans"]) == ("Formannskapet", ["Skole", "Vei"], far, []), m
    c.go("active"); of = lambda id: r.rows(f"SELECT meeting FROM plans WHERE id={id}")[0][0]; soon("the plan leads to it", lambda: of(far)); assert of(far) == "svaledal-" + m["id"] and not of(near); c.until("a file", lambda x: x["meeting"]["files"]); c.go("ended")
    # Without the server, and after a new start.
    r.p.kill(); r.p.wait(); s.p.kill(); s.p.wait(); s.start(); c = s.c; c.until("from the copy", lambda x: ids(x) == [near]); c.ask("new", plan=near, title="Kommunestyret, ekstra", agenda=["Bare dette"]); c.at("idle"); m = c.state["meeting"]
    assert (m["title"], len(m["agenda"]), m["words"]) == ("Kommunestyret, ekstra", 1, ["Elvebakken"]), m
    c.go("active"); r.start(); soon("the plan leads to it, afterwards", lambda: of(near), 40); return "chosen, followed, and there without the server"
def dropped(d):
    """A meeting that was prepared and never begun is forgotten; the public's timetable still has the one that is to be."""
    r = Relay(d); assert r.post("/v1/plans", {"title": "Kommunestyret", "at": int(time.time() * 1000) + 600_000, "agenda": ["Budsjett"]})[0] < 300
    s, id = begin(d, r); c = s.c; soon("it is known", lambda: r.rows("SELECT id FROM meetings")); c.ask("go", to="ended"); c.at("ended"); soon("forgotten", lambda: not r.rows("SELECT id FROM meetings")); c.until("nothing more to send", lambda x: x["meeting"]["delivered"])
    assert "meeting.ended" not in str(r.rows("SELECT * FROM events")) and len(r.json("/api/svaledal/plans")["plans"]) == 1
    # Dropped while the server was away.
    c.ask("new", title="Kommunestyret"); c.at("idle"); soon("it is known", lambda: r.rows("SELECT id FROM meetings")); r.p.kill(); r.p.wait(); c.ask("go", to="ended"); c.at("ended"); r.start(); soon("forgotten afterwards", lambda: not r.rows("SELECT id FROM meetings"), 30)
    # One that was held is kept, also when it was closed all the time.
    c.ask("new", title="Lukket"); c.at("idle"); soon("it is known", lambda: r.rows("SELECT id FROM meetings")); c.go("closed"); soon("closed", lambda: r.rows("SELECT state FROM meetings") == [("closed",)]); c.go("ended"); soon("ended", lambda: r.rows("SELECT state FROM meetings") == [("ended",)])
    return "twice forgotten, and one that was held is kept"
def server_dies(d):
    """The server is killed on air: the meeting doesn't notice, and nothing is missing afterwards."""
    r = Relay(d); s, id = begin(d, r); c = s.c; c.go("active"); soon("lines", lambda: theirs(r, id)); soon("a picture", lambda: r.get(f"/live/{id}/index.m3u8"))
    r.p.kill(); r.p.wait(); c.until("away", lambda x: not x["server"]["connected"]); n = c.state["line_count"]; c.until("more lines meanwhile", lambda x: x["line_count"] > n); assert c.state["meeting"]["state"] == "active"
    r.start(); t = time.monotonic(); soon("a picture again", lambda: r.get(f"/live/{id}/index.m3u8"), 30); back = time.monotonic() - t; time.sleep(2); c.go("ended"); all_there(d, r, id, s)
    return f"watched again {back:.1f}s after the server was back"
def chamber_dies(d):
    """The meeting ends without a server, the station is killed, and all is sent when both are back."""
    r = Relay(d); s, id = begin(d, r); c = s.c; c.go("active"); soon("lines", lambda: theirs(r, id)); r.p.kill(); r.p.wait()
    n = c.state["line_count"]; c.until("more", lambda x: x["line_count"] > n); c.go("ended"); s.p.kill(); s.p.wait(); r.start(); s.start(); all_there(d, r, id, s)
    m = f"{d}/meetings/{id.split('-')[1]}/meeting.json"; soon("delivered", lambda: json.load(open(m))["delivered"]); assert oct(os.stat(f"{d}/server.json").st_mode)[-3:] == "600"
    assert r.chamber not in json.dumps(s.c.state), "the key is shown"
    return "an ended meeting was sent afterwards"
def strangers(d):
    """Wrong keys, another organisation, bad names, a damaged file."""
    r = Relay(d); s = Station(d); c = s.c; c.ask("server", ok=False, url="http://moter.example", key="x"); c.ask("server", url=r.url(), key="0" * 48); c.until("told why", lambda x: "does not know this room key" in x["server"]["why"])
    Guest(d, "assistant").ask("server", ok=False, url=r.url(), key=r.chamber); c.ask("server", url=r.url(), key=r.chamber); c.until("connected", lambda x: x["server"]["connected"]); c.ask("new", title="M"); c.at("idle"); id = "svaledal-" + c.state["meeting"]["id"]; soon("known", lambda: r.json(f"/live/{id}/now.json"))
    other = subprocess.run([f"{BIN}/svale-relay", "add", "nabo", "Nabo", "--data", r.d], capture_output=True, text=True).stdout; theirs_admin = re.findall(r"[0-9a-f]{48}", other)[1]
    assert r.post(f"/v1/meetings/{id}/state", {"state": "active"}, theirs_admin)[0] == 404 and r.post(f"/v1/meetings/{id}/state", {"state": "active"}, r.chamber)[0] == 401
    def put(name, body, q, key=r.chamber):
        a = urllib.request.Request(f"{r.url()}/v1/agent/files/{id.split('-')[1]}/{name}?{q}", body, {"Authorization": f"Bearer {key}"}, method="PUT")
        try: return urllib.request.urlopen(a, timeout=5).status
        except urllib.error.HTTPError as e: return e.code
    assert put("opptak.mp4", b"abc", "from=0&size=3&sha=00") == 409 and put("opptak.mp4", b"abc", "from=0&size=3&sha=00", r.admin) == 401
    for bad in ("..%2f..%2fx.mp4", "x.sh", ".mp4", "%2e%2e.mp4"): assert put(bad, b"abc", "from=0&size=3&sha=00") == 404, bad
    assert not r.rows("SELECT * FROM files"); return "all refused"
def tls(d):
    """A server whose certificate nobody vouches for is not given the key."""
    subprocess.run(["openssl", "req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256", "-nodes", "-days", "1", "-subj", "/CN=localhost", "-keyout", f"{d}/k", "-out", f"{d}/c"], check=True, capture_output=True)
    x = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER); x.load_cert_chain(f"{d}/c", f"{d}/k"); l = socket.create_server(("127.0.0.1", 0)); got = []
    def serve():
        while True:
            a, _ = l.accept()
            try: got.append(x.wrap_socket(a, server_side=True).recv(4096))
            except OSError: got.append(b"")
    threading.Thread(target=serve, daemon=True).start(); s = Station(d); s.c.ask("server", url=f"https://localhost:{l.getsockname()[1]}", key="hemmelig")
    s.c.until("refused", lambda v: "certificate" in v["server"]["why"].lower()); assert not any(got), got; return s.c.state["server"]["why"]
def run(f):
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as d:
        try: return True, f.__name__, f(d)
        except Exception as e:
            err = lambda p: open(p).read()[-400:] if os.path.exists(p) else ""
            where = [x.lineno for x in traceback.extract_tb(e.__traceback__) if "/tests/" in x.filename]; return False, f.__name__, f"line {where[1:]}: {e!r} chamber: {err(d + '/err')} server: {err(d + '/server/err')}"
        finally:
            for p in LEFT:
                if any(str(a).startswith(d) for a in p.args) and p.poll() is None: p.kill()
if __name__ == "__main__":
    wanted = [f for f in (watched, practice, coloured, planned, dropped, server_dies, chamber_dies, strangers, tls) if len(sys.argv) < 2 or f.__name__ in sys.argv[1:]]
    with ThreadPoolExecutor() as ex: done = list(ex.map(run, wanted))
    for ok, n, w in done: print("ok    " if ok else "FAILED", n, "-", str(w)[:1500])
    sys.exit(not all(x[0] for x in done))
