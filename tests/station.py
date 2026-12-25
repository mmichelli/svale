#!/usr/bin/env python3
"""Runs whole meetings through the station, with things going wrong.

    source scripts/dev-env.sh; scripts/build.sh && tests/station.py [scenario ...]
"""
import json, os, signal, socket, subprocess, sys, tempfile, threading, time, traceback
from concurrent.futures import ThreadPoolExecutor
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); BIN = os.environ.get("SVALE_BIN", f"{ROOT}/target/quick")
PROFILE = '''name = "Svaledal kommune"
sound = "test"
[[camera]]
id = "a"
source = "test"
[[seat]]
mic_id = "1"
speaker_name = "Kari Nordmann"
title_or_party = "Ordfører"
ptz_camera_id = "a"
'''
LEFT = []
class Station:
    def __init__(self, d, profile=PROFILE):
        self.d = d; os.makedirs(f"{d}/profile", exist_ok=True)
        if profile: open(f"{d}/profile/profile.toml", "w").write(profile)
        self.start()
    def start(self):
        self.p = subprocess.Popen([f"{BIN}/svale-service", "--data", self.d, "--engine", f"{ROOT}/target/quick/svale-engine-demo"], stderr=open(f"{self.d}/err", "a")); LEFT.append(self.p)
        self.c = Guest(self.d)
    def child(self, name):
        return next(int(p) for p in subprocess.run(["pgrep", "-P", str(self.p.pid), "-f", name], capture_output=True, text=True).stdout.split())
class Guest:
    def __init__(self, d, who=None):
        end = time.monotonic() + 10
        while True:
            try: self.s = socket.socket(socket.AF_UNIX); self.s.connect(f"{d}/station.sock"); break
            except OSError:
                assert time.monotonic() < end, "no station"; time.sleep(.05)
        self.n, self.state, self.replies, self.more = 0, {}, {}, []
        threading.Thread(target=self.read, daemon=True).start()
        if who: self.ask("hello", who=who)
    def read(self):
        for l in self.s.makefile():
            v = json.loads(l)
            if "state" in v: self.state = v["state"]
            elif "id" in v: self.replies[v["id"]] = v
            else: self.more.append(v)
    def ask(self, cmd, ok=True, **a):
        self.n += 1; self.s.sendall((json.dumps({"id": self.n, "cmd": cmd, **a}) + "\n").encode())
        end = time.monotonic() + 15
        while self.n not in self.replies: assert time.monotonic() < end, f"no answer to {cmd}"; time.sleep(.01)
        r = self.replies[self.n]; assert r["ok"] == ok, r; return r
    def until(self, what, f, seconds=15):
        end = time.monotonic() + seconds
        while True:
            try:
                if f(self.state): return
            except (KeyError, TypeError, IndexError): pass
            assert time.monotonic() < end, f"not {what}: { {k: v for k, v in self.state.items() if k not in ('seats',)} }"[:900]; time.sleep(.02)
    def at(self, s): self.until(s, lambda x: x["meeting"]["state"] == s)
    def go(self, s): self.ask("go", to=s); self.at(s)
def length(f): return float(subprocess.run(["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", f], capture_output=True, text=True).stdout or 0)
def files(d):
    m = sorted(os.listdir(f"{d}/meetings"))[-1]; return [f"{d}/meetings/{m}/{r['file']}" for r in json.load(open(f"{d}/meetings/{m}/meeting.json"))["recordings"]]

def whole(d):
    """A meeting from beginning to end, with an assistant that asks for too much."""
    s = Station(d); c = s.c; c.ask("watch"); c.ask("new", title="Kommunestyret", agenda=["Budsjett", "Skolevei"]); c.at("idle")
    # Before the start the clerk sees the camera and how loud it is; nothing is recorded.
    c.until("picture and sound", lambda x: x["cameras"].get("a") and x["microphone"]); c.more.clear(); time.sleep(1); seen = [m["level"]["input"] for m in c.more if "level" in m]; assert seen and max(seen) > -40 and any("preview" in m for m in c.more), seen; assert not files(d)
    ai = Guest(d, "assistant"); assert ai.ask("go", to="active")["result"] == {"offered": True}
    c.until("offered", lambda x: x["meeting"]["offered"] and x["meeting"]["wanted"] == "idle")
    c.go("active"); c.ask("speaker", mic="1"); assert ai.ask("item", to="next")["result"] == {"item": 1}; ai.ask("item", ok=False, to="next", **{"from": 2}); ai.ask("item", to=1, **{"from": 1})
    c.until("a line by Kari", lambda x: any(l["speaker"] == "Kari Nordmann" for l in x["lines"]), 12)
    ai.ask("still_here", ok=False); ai.ask("decline", ok=False); c.go("closed"); n = c.state["line_count"]; time.sleep(1); c.more.clear(); time.sleep(3); assert c.state["line_count"] <= n + 1, "words from a closed session"; assert max(m["level"]["input"] for m in c.more if "level" in m) <= -89, "sound from a closed session"
    ai.ask("go", ok=False, to="recess"); ai.ask("item", ok=False, to="next"); ai.ask("agenda", ok=False, agenda=["X"]); c.go("active"); time.sleep(1); ai.ask("go", to="recess"); c.at("recess"); c.go("ended")
    assert [x["at_ms"] is not None for x in c.state["meeting"]["agenda"]] == [True, False]
    f = files(d); assert len(f) == 2 and all(length(x) > 1 for x in f), f
    assert any("preview" in m for m in c.more) and any("level" in m for m in c.more)
    c.ask("new", title="Neste"); c.at("idle"); assert c.state["lines"] == []
    return f"{n} lines, {len(f)} files"
def media_dies(d):
    """The recorder is killed on air, and again just before the clerk closes the meeting."""
    s = Station(d); c = s.c; c.ask("new", title="M"); c.go("active"); time.sleep(3); t = c.state["meeting"]["time_ms"]
    os.kill(s.child("svale-media"), signal.SIGKILL); c.until("changing", lambda x: x["meeting"]["state"] is None); a = time.monotonic(); c.at("active"); back = time.monotonic() - a
    c.until("a second file", lambda x: x["meeting"]["files"] == 2); r = json.load(open(f"{d}/meetings/{os.listdir(f'{d}/meetings')[0]}/meeting.json"))["recordings"]
    assert r[1]["at_ms"] >= t, "the meeting's time went back"
    time.sleep(1); os.kill(s.child("svale-media"), signal.SIGKILL); c.ask("go", to="closed"); c.at("closed"); time.sleep(1.5)
    assert c.state["meeting"]["files"] == 2, "something was recorded after the clerk closed the meeting"
    return f"on air again after {back:.1f}s"
def station_dies(d):
    """The station itself is killed: its helpers end, and it carries on where it was."""
    s = Station(d); c = s.c; c.ask("new", title="M"); c.go("active"); c.until("a line", lambda x: x["line_count"], 12); kid = s.child("svale-media"); n = c.state["line_count"]
    s.p.kill(); s.p.wait(); end = time.monotonic() + 8
    while os.path.exists(f"/proc/{kid}"): assert time.monotonic() < end, "a helper was left behind"; time.sleep(.1)
    s.start(); s.c.at("active"); assert s.c.state["line_count"] >= n, "the transcript was lost"
    s.c.go("closed"); s.p.kill(); s.p.wait(); s.start(); s.c.at("closed")
    # Another start of the computer: a room on air waits for the clerk.
    s.c.go("active"); s.p.kill(); s.p.wait(); m = f"{d}/meetings/{os.listdir(f'{d}/meetings')[0]}/meeting.json"
    j = json.load(open(m)); j["kept"]["boot"] = "another"; json.dump(j, open(m, "w")); s.start(); s.c.at("recess")
    return "carried on after a crash, waited after a power cut"
def setup(d):
    """The room set up from nothing, by an assistant and by the clerk."""
    s = Station(d, None); c = s.c; ai = Guest(d, "assistant"); got = c.ask("profile")["result"]; assert got["profile"] is None
    p = {"name": "Svaledal kommune", "sound": "test", "camera": [{"id": "a", "source": "test"}], "seat": [{"mic_id": "1", "speaker_name": "Kari", "ptz_camera_id": "b"}]}
    r = ai.ask("save_profile", profile=p)["result"]; assert not r["saved"] and r["problems"][0]["at"] == "seat 1"; assert not os.path.exists(f"{d}/profile/profile.toml")
    p["seat"][0]["ptz_camera_id"] = "a"; assert ai.ask("save_profile", profile=p, version=got["version"])["result"]["saved"]; assert c.ask("check")["result"]["ready"]
    c.ask("save_profile", ok=False, profile=p, version=got["version"]); c.ask("save_profile", ok=False, profile=p | {"colour": 1})
    got = c.ask("profile")["result"]; c.ask("new", title="M"); c.at("idle"); c.go("active"); ai.ask("save_profile", ok=False, profile=p)
    got["profile"]["seat"][0]["speaker_name"] = "Karin"; assert c.ask("save_profile", profile=got["profile"], version=got["version"])["result"]["saved"]; assert c.state["meeting"]["state"] == "active" ; c.until("the new name", lambda x: x["seats"][0]["name"] == "Karin")
    assert "Kari" in open(f"{d}/profile/profile.before.toml").read(); return "nothing written until it was right; a name put right on air"
def assistant(d):
    """An assistant sets the room up from nothing and helps in a meeting, but the clerk starts it."""
    env = {**os.environ}; p = subprocess.Popen([f"{BIN}/svale-mcp", "--data", d], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, env=env); LEFT.append(p); n = 0
    def rpc(method, **params):
        nonlocal n; n += 1; p.stdin.write(json.dumps({"jsonrpc": "2.0", "id": n, "method": method, "params": params}) + "\n"); p.stdin.flush(); r = json.loads(p.stdout.readline()); assert r["id"] == n, r; return r.get("result", r)
    def use(tool, ok=True, **a): r = rpc("tools/call", name=tool, arguments=a); t = r["content"][0]["text"]; assert r["isError"] != ok, t; return json.loads(t) if t[0] in "{[" else t
    assert rpc("initialize", protocolVersion="2025-06-18")["protocolVersion"] == "2025-06-18"; p.stdin.write('{"jsonrpc":"2.0","method":"notifications/initialized"}\n'); names = {t["name"] for t in rpc("tools/list")["tools"]}; assert "error" in rpc("nothing/here")
    s = Station(d, None); assert not use("check")["ready"]; got = use("read_setup"); setup = {"name": "Svaledal kommune", "sound": "test", "camera": [{"id": "a", "source": "test"}], "seat": [{"mic_id": "1", "speaker_name": "Kari"}]}
    assert use("save_setup", version=got["version"], profile=setup)["saved"] and use("check")["ready"]; assert isinstance(use("devices"), list)
    use("prepare_meeting", title="Kommunestyret", agenda=["A", "B"]); s.c.at("idle"); assert use("ask_to_start")["offered"]; time.sleep(1); assert use("status")["meeting"]["state"] == "idle"; s.c.go("active")
    assert use("go_to_item", to="next")["item"] == 1; assert "on item 1" in use("go_to_item", ok=False, to=2, **{"from": 2}); use("save_setup", ok=False, version="x", profile=setup); s.c.until("words", lambda x: x["line_count"] > 0); assert use("captions", last=1)["lines"][0]["text"]
    s.c.go("closed"); use("go_to_item", ok=False, to="next"); use("take_recess", ok=False); use("change_agenda", ok=False, agenda=["X"])
    # The station is started again: the assistant finds it.
    s.c.go("ended"); s.c.ask("agenda", ok=False, agenda=["X"]); s.p.terminate(); s.p.wait(); s.start(); s.c.until("up", lambda x: x["municipality"])
    try: use("status")
    except AssertionError: use("status")
    return f"{len(names)} tools"
def words(d):
    """Names the captions should get right: the room's, the meeting's, and those that come during it."""
    s = Station(d, 'words = ["møtet satt = møtet lovlig satt", "budsjettet = feil"]\n' + PROFILE); c = s.c; c.until("read", lambda x: x["municipality"])
    c.ask("new", ok=False, title="M", words=["a ="]); c.ask("new", title="M", agenda=["A"], words=["budsjettet = årsbudsjettet"]); c.at("idle"); c.until("a picture", lambda x: x["cameras"].get("a")); c.go("active")
    c.ask("words", words=["budsjettet = årsbudsjettet", "Formannskabet"]); c.until("three lines", lambda x: x["line_count"] >= 3); said = [l["text"] for l in c.state["lines"][:3]]
    assert said == ["Da er møtet lovlig satt, og jeg ønsker velkommen til kommunestyret.", "Første sak er årsbudsjettet for neste år.", "Jeg viser til innstillingen fra formannskapet."], said
    s.p.kill(); s.p.wait(); s.start(); c = s.c; c.until("kept", lambda x: x["meeting"]["words"] == ["budsjettet = årsbudsjettet", "Formannskabet"]); return "three lines right"
def profile(d):
    """A profile that is broken while in use, and put right."""
    s = Station(d, None); c = s.c; assert not c.ask("check")["result"]["ready"]; c.ask("new", ok=False, title="M")
    p = f"{d}/profile/profile.toml"; open(p, "w").write(PROFILE); c.until("read", lambda x: x["municipality"]); assert c.ask("check")["result"]["ready"], c.ask("check")
    open(p, "w").write(PROFILE.replace("Kari Nordmann", "")); c.until("a problem", lambda x: x["problems"]); assert c.state["seats"][0]["name"] == "Kari Nordmann"
    open(p, "w").write(PROFILE.replace("Kari", "Karin")); c.until("put right", lambda x: not x["problems"] and x["seats"][0]["name"].startswith("Karin"))
    two = subprocess.run([f"{BIN}/svale-service", "--data", d], capture_output=True, text=True, timeout=5); assert two.returncode == 1 and "already" in two.stderr
    assert oct(os.stat(f"{d}/station.sock").st_mode)[-3:] == "600"
    return "refused whole, the old one kept"
def ready(d):
    """Before a meeting: what works is said to work, and nothing else is.  One that is not wanted is dropped."""
    rows = lambda x: {r["what"]: r for r in x["meeting"]["ready"]}; works = lambda x: {n: r["ok"] for n, r in rows(x).items()}
    s = Station(d); c = s.c; c.until("read", lambda x: x["municipality"]); c.ask("new", title="M", agenda=["A"]); c.until("all of it", lambda x: works(x) == {"Picture from a": True, "Sound from the room": True, "Captions": True, "Server": True})
    assert "No server is chosen" in rows(c.state)["Server"]["note"]; ai = Guest(d, "assistant"); ai.ask("go", ok=False, to="ended"); c.ask("server", url="http://127.0.0.1:9", key="k" * 48); c.until("no answer", lambda x: not works(x)["Server"]); assert not c.ask("check")["result"]["ready"]
    c.ask("go", to="ended"); c.at("ended"); assert c.state["meeting"]["files"] == 0 and c.state["meeting"]["ready"] == [] and not files(d); c.ask("new", title="Ø", practice=True); c.at("idle"); c.ask("go", to="ended"); c.until("gone", lambda x: x["meeting"] is None)
    # A camera that is off and a microphone that is not there.
    open(f"{d}/profile/profile.toml", "w").write(PROFILE.replace('source = "test"', 'source = "rtsp://127.0.0.1:9/x"').replace('sound = "test"', 'sound = "finnes-ikke"')); time.sleep(2.5); c.ask("new", title="M"); time.sleep(4); w = works(c.state); assert not w["Picture from a"] and not w["Sound from the room"], w
    c.ask("go", to="ended"); c.until("over", lambda x: x["meeting"]["wanted"] == "ended")
    # A room with only sound.
    open(f"{d}/profile/profile.toml", "w").write('name = "Svaledal kommune"\nsound = "test"\n'); time.sleep(2.5); c.ask("new", title="M"); c.until("only sound", lambda x: works(x)["Sound from the room"] and "Picture from a" not in works(x)); c.go("active"); c.until("lines", lambda x: x["line_count"] > 0); assert files(d); c.go("ended")
    return "five rooms, each told as it was"
def run(f):
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as d:
        try: return True, f.__name__, f(d)
        except Exception as e: return False, f.__name__, f"line {traceback.extract_tb(e.__traceback__)[1].lineno}: {e!r} {open(f'{d}/err').read()[-300:]}"
        finally:
            for p in LEFT:
                if p.args[2] == d and p.poll() is None: p.kill()
if __name__ == "__main__":
    wanted = [f for f in (whole, media_dies, station_dies, setup, assistant, words, profile, ready) if len(sys.argv) < 2 or f.__name__ in sys.argv[1:]]
    with ThreadPoolExecutor() as ex: done = list(ex.map(run, wanted))
    for ok, n, w in done: print("ok    " if ok else "FAILED", n, "-", str(w)[:1100])
    sys.exit(not all(d[0] for d in done))
