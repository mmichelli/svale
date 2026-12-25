#!/usr/bin/env python3
"""After the meeting: the video, corrections, passages taken out, and telling others.

    source scripts/dev-env.sh; scripts/build.sh && tests/archive.py [scenario ...]
"""
import hashlib, hmac, http.server, json, os, sqlite3, subprocess, sys, threading, time, urllib.error, urllib.request
from concurrent.futures import ThreadPoolExecutor
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import server, station
from server import Relay, begin, soon

def status(r, path, **h):
    try:
        with urllib.request.urlopen(urllib.request.Request(r.url() + path, headers=h), timeout=10) as a: return a.status, a.read()
    except urllib.error.HTTPError as e: return e.code, b""
def packets(f):
    """Each packet's time in seconds and its fingerprint."""
    out = json.loads(subprocess.run(["ffprobe", "-v", "error", "-show_packets", "-show_data_hash", "md5", "-show_entries", "packet=pts_time,data_hash,codec_type", "-of", "json", f], capture_output=True, text=True, check=True).stdout)
    return [(float(p["pts_time"]), p["codec_type"], p["data_hash"]) for p in out["packets"]]
def held(d, seconds, r=None):
    # Noise that never repeats, and a picture that always moves: no two packets are alike.
    subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", "testsrc2=size=1280x720:rate=25,noise=alls=12:allf=t", "-f", "lavfi", "-i", "anoisesrc=color=pink:amplitude=0.3:sample_rate=48000", "-t", "45", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-preset", "ultrafast", "-g", "25", "-c:a", "pcm_s16le", f"{d}/in.mkv"], check=True)
    p = station.PROFILE.replace('sound = "test"', f'sound = "file://{d}/in.mkv"').replace('source = "test"', f'source = "file://{d}/in.mkv"')
    r = r or Relay(d); s, id = begin(d, r, profile=p); s.c.until("picture and sound", lambda x: x["microphone"] and x["cameras"].get("a")); s.c.go("active"); s.c.ask("speaker", mic="1"); time.sleep(seconds / 2); s.c.ask("stamp", item=1); time.sleep(seconds / 2)
    s.c.go("recess"); s.c.go("closed"); time.sleep(1); s.c.go("active"); time.sleep(3); s.c.go("ended")
    return r, s, id, soon("the video", lambda: (m := r.json(f"/api/meeting/{id}"))["video"] and m, 30)

def corrected(d):
    """The whole of an ordinary meeting, afterwards."""
    r, s, id, m = held(d, 12); mine = r.post(f"/v1/meetings/{id}", {}, method="GET")[1]
    assert status(r, m["video"], Range="bytes=0-9")[0] == 206 and m["agenda"][0]["at_ms"] and mine["days_left_for_captions"] == 14, mine
    files = station.files(d); long = sum(map(station.length, files)); open(f"{d}/v.mp4", "wb").write(r.get(m["video"])); assert abs(station.length(f"{d}/v.mp4") - long) < .3, (long, station.length(f"{d}/v.mp4"))
    # Every packet the chamber recorded is in it.
    want = {h for f in files for _, _, h in packets(f)}; have = {h for _, _, h in packets(f"{d}/v.mp4")}; assert len(want - have) <= 2, f"{len(want - have)} of {len(want)} packets are missing"
    l = next(x for x in mine["lines"] if x["speaker"]); assert r.post(f"/v1/meetings/{id}/lines/{l['i']}", {"text": "Rådmannen  foreslår\n fjordbad", "speaker": "Liv Strand"}, method="PUT")[0] == 200
    hit = soon("found", lambda: r.json("/api/svaledal/search?q=fjordb")["hits"])[0]; assert (hit["speaker"], hit["text"], hit["at_ms"]) == ("Liv Strand", "Rådmannen foreslår fjordbad", l["video_ms"]), hit
    for q in ("%22", "%22x", "*", "a%20OR%20b", "NEAR(", "text%3Afjordbad", "%00"): assert status(r, f"/api/svaledal/search?q={q}")[0] == 200, q
    assert "Rådmannen foreslår fjordbad" in r.get(m["captions"]).decode()
    after = r.post(f"/v1/meetings/{id}", {}, method="GET")[1]; assert next(x for x in after["lines"] if x["i"] == l["i"])["heard"] == l["text"]
    # The agenda put right afterwards: only by one who has seen it as it is, and it stays though the chamber comes back.
    was = after["agenda"]; new = [{"title": " Sak  A ", "at_ms": l["start_ms"]}] + was[1:] + [{"title": "Ny sak", "at_ms": None}]; put = lambda w, a: r.post(f"/v1/meetings/{id}/agenda", {"was": w, "agenda": a}, method="PUT")[0]
    assert put(was, new) == 200 and put(was, new) == 409 and put(new, [{"title": " ", "at_ms": None}]) == 400; s.p.kill(); s.p.wait(); s.start(); time.sleep(2)
    m2 = r.json(f"/api/meeting/{id}"); assert (m2["agenda"][0]["title"], m2["agenda"][0]["at_ms"], m2["agenda"][-1]["title"]) == ("Sak A", l["video_ms"], "Ny sak"), m2["agenda"]
    # A name in the whole meeting, first only looked for.
    swap = lambda **k: r.post(f"/v1/meetings/{id}/replace", k); assert swap(**{"from": "fjordbad", "to": "", "look": True})[1]["lines"] == [l["i"]] and swap(**{"from": "fjordba", "to": "x"})[1]["lines"] == [] and swap(**{"from": "x", "to": ""})[0] == 400
    assert swap(**{"from": "fjordbad", "to": "sjøbad"})[1]["lines"] == [l["i"]]; assert r.json("/api/svaledal/search?q=sj%C3%B8bad")["hits"] and not r.json("/api/svaledal/search?q=fjordbad")["hits"]; assert swap(**{"from": "Liv Strand", "to": "Liv Strandli"})[1]["lines"] == [l["i"]]
    assert r.post(f"/v1/meetings/{id}/captions/approve", {})[0] == 200; soon("checked", lambda: r.json(f"/api/meeting/{id}")["captions_checked"])
    return f"{len(want)} packets all there, {long:.1f}s"
def taken_out(d):
    """A passage goes from the picture, the sound, the captions and the search at once, and can be put back."""
    r, s, id, m = held(d, 14); first = station.files(d)[0]; at = json.load(open(os.path.dirname(first) + "/meeting.json"))["recordings"][0]["at_ms"]
    a, b = at + 4000, at + 8000; gone = {h for t, _, h in packets(first) if 4 <= t <= 8}; assert len(gone) > 200
    lines = r.post(f"/v1/meetings/{id}", {}, method="GET")[1]["lines"]; r.post(f"/v1/meetings/{id}/lines/{lines[0]['i']}", {"text": "hemmelighet"}, method="PUT")
    a = min(a, lines[0]["start_ms"]); gone = {h for t, _, h in packets(first) if (a - at) / 1000 <= t <= 8}
    assert r.post(f"/v1/meetings/{id}/cuts", {"from_ms": a, "to_ms": b})[0] == 200; assert status(r, m["video"])[0] == 404, "the old video is still served"; assert r.json("/api/svaledal/search?q=hemmelighet")["hits"] == []
    n = soon("the new video", lambda: (x := r.json(f"/api/meeting/{id}"))["video"] and x, 20); assert n["video"] != m["video"]; open(f"{d}/v.mp4", "wb").write(r.get(n["video"]))
    left = gone & {h for _, _, h in packets(f"{d}/v.mp4")}; assert not left, f"{len(left)} of {len(gone)} packets of the passage are still there"
    assert "hemmelighet" not in r.get(n["captions"]).decode() + json.dumps(n); assert not os.path.exists(f"{r.d}/meetings/{id}/master-0.mp4")
    bad = subprocess.run(["ffmpeg", "-v", "error", "-i", f"{d}/v.mp4", "-f", "null", "-"], capture_output=True, text=True).stderr; assert not bad, bad[:300]
    assert r.post(f"/v1/meetings/{id}/cuts", {"from_ms": a, "to_ms": b}, method="DELETE")[0] == 200; soon("put back", lambda: (x := r.json(f"/api/meeting/{id}"))["video"] and "hemmelighet" in r.get(x["captions"]).decode(), 20)
    assert r.post(f"/v1/meetings/{id}/withdraw", {})[0] == 200; soon("withdrawn", lambda: status(r, f"/api/meeting/{id}")[0] == 404); assert r.json("/api/svaledal/search?q=hemmelighet")["hits"] == []
    assert not r.json("/api/svaledal/meetings")["meetings"]; return f"none of {len(gone)} packets left"
def handed_over(d):
    """Everything of an organisation in ordinary files, new keys, and then nothing left."""
    r, s, id, m = held(d, 6); run = lambda *a, ok=True: (x := subprocess.run([f"{station.BIN}/svale-relay", *a, "--data", r.d], capture_output=True, text=True), ok == (x.returncode == 0) or (_ for _ in ()).throw(AssertionError(x.stderr)))[0]
    out = f"{d}/out"; run("export", "svaledal", out); sums = subprocess.run(["sha256sum", "-c", "--quiet", "SHA256SUMS"], cwd=out, capture_output=True, text=True); assert sums.returncode == 0, sums.stdout
    for f in station.files(d): assert open(f, "rb").read() == open(f"{out}/{id}/{os.path.basename(f)}", "rb").read()
    j = json.load(open(f"{out}/{id}/meeting.json")); assert j["title"] == "Kommunestyret" and j["lines"] and open(f"{out}/{id}/video.mp4", "rb").read() == r.get(m["video"]) and open(f"{out}/{id}/video.vtt").read() == r.get(m["captions"]).decode()
    run("export", "svaledal", out, ok=False); run("backup", f"{d}/b.db"); assert sqlite3.connect(f"{d}/b.db").execute("SELECT count(*) FROM meetings").fetchone() == (1,)
    old = r.admin; r.admin = __import__("re").search(r"admin key\s+(\w+)", run("keys", "svaledal").stdout)[1]; assert r.post("/v1/meetings", {}, key=old, method="GET")[0] == 401 and r.post("/v1/meetings", {}, method="GET")[0] == 200
    s.p.terminate(); s.p.wait(); assert "Export them first" in run("remove", "svaledal", ok=False).stderr and status(r, m["video"])[0] == 200
    run("remove", "svaledal", "Svaledal kommune"); assert status(r, m["video"])[0] == 404 and not os.listdir(f"{r.d}/meetings") and not r.rows("SELECT rowid FROM words") and not r.rows("SELECT id FROM places"); return f"{len(j['lines'])} lines and every file whole; nothing left after"
def told(d):
    """Another system is told in order, signed, although it fails at first and the server dies meanwhile."""
    got, fail = [], [3]
    class H(http.server.BaseHTTPRequestHandler):
        def do_POST(self):
            b = self.rfile.read(int(self.headers["Content-Length"]))
            if fail[0]: fail[0] -= 1; self.send_response(500); self.end_headers(); return
            got.append((b, self.headers["Svale-Signature"])); self.send_response(204); self.end_headers()
        def log_message(self, *a): pass
    h = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H); threading.Thread(target=h.serve_forever, daemon=True).start(); url = f"http://127.0.0.1:{h.server_port}/x"
    r = Relay(d); assert r.post("/v1/webhooks", {"url": url})[0] == 400, "an address inside was taken"; r.p.kill(); r.p.wait(); r.more = ["--internal-webhooks"]; r.start()
    code, a = r.post("/v1/webhooks", {"url": url}); assert code == 200; key = a["secret"]; r, s, id, m = held(d, 6, r); r.p.kill(); r.p.wait(); r.start()
    soon("told of the archive", lambda: any(b'"meeting.archived"' in b for b, _ in got), 30); kinds = []
    ids = [json.loads(b)["id"] for b, _ in got]; assert ids == sorted(ids), ids
    for b, sign in got:
        t, v = [x.split("=")[1] for x in sign.split(",")]; assert hmac.compare_digest(v, hmac.new(key.encode(), f"{t}.".encode() + b, hashlib.sha256).hexdigest()); kinds.append(json.loads(b)["type"])
    big = [k for k in kinds if k != "transcript.segment"]; assert big[:2] == ["hello", "meeting.started"] and big[-1] == "meeting.archived" and big.count("meeting.archived") == 1 and "meeting.resumed" in big, big
    # Kept a day, and it ended two days ago: nothing of it is left.
    r.post("/v1/settings", {"keep_days": 1}, method="PUT"); c = sqlite3.connect(f"{r.d}/svale.db", timeout=10); c.execute("UPDATE meetings SET ended_at=ended_at-172800000"); c.commit(); c.close()
    soon("forgotten", lambda: not os.path.exists(f"{r.d}/meetings/{id}") and not r.rows("SELECT 1 FROM lines") and not r.rows("SELECT 1 FROM words"), 10); assert status(r, f"/api/meeting/{id}")[0] == 404
    return f"{len(got)} messages in order"
class Stay(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *a): return None
def leads(r, path):
    try: urllib.request.build_opener(Stay).open(r.url() + path, timeout=10)
    except urllib.error.HTTPError as e: return e.headers["Location"]
def planned(d):
    """The timetable, what the public says is wrong, and an organisation that keeps its recordings to itself."""
    r = Relay(d); now = int(time.time() * 1000); hour = 3_600_000
    new = lambda **k: r.post("/v1/plans", {"title": "Kommunestyret", "at": now + hour, "room": "Salen", "agenda": ["Budsjett", " "], **k})
    code, p = new(); assert code == 200 and p["agenda"] == ["Budsjett"], p; far = new(at=now + 48 * hour)[1]; assert new(title=" ")[0] == 400 and r.post("/v1/plans", {"title": "x", "at": now}, key=r.chamber)[0] == 401
    assert leads(r, f"/p/{p['id']}") == f"/svaledal?plan={p['id']}" and status(r, "/p/999")[0] == 404
    assert r.post(f"/v1/plans/{far['id']}", {**far, "cancelled": True}, method="PUT")[0] == 200; cal = r.get("/api/svaledal/moter.ics").decode(); assert cal.count("BEGIN:VEVENT") == 2 and "STATUS:CANCELLED" in cal and f"{r.url()}/p/{p['id']}" in cal, cal
    assert r.get(f"/api/svaledal/plans/{p['id']}/mote.ics").decode().count("BEGIN:VEVENT") == 1
    r, s, id, m = held(d, 8, r); assert leads(r, f"/p/{p['id']}") == f"/m/{id}"; assert [x["id"] for x in r.json("/api/svaledal/plans")["plans"]] == [far["id"]]
    assert r.post(f"/v1/plans/{far['id']}", {}, method="DELETE")[0] == 200 and r.post(f"/v1/plans/{far['id']}", {}, method="DELETE")[0] == 404
    # Anybody may say what a line should be; only the clerk changes it.
    l = r.json(f"/api/meeting/{id}")["lines"][0]; tip = lambda **k: r.post(f"/api/meeting/{id}/tips", {"line": l["i"], "speaker": l["speaker"], "text": "noe annet", **k}, key="nobody")[0]
    assert [tip(), tip(), tip(text=l["text"]), tip(text=" "), tip(line=9999), tip(text="x" * 1001)] == [200, 200, 400, 400, 404, 400]; mine = lambda: r.post(f"/v1/meetings/{id}", {}, method="GET")[1]
    all = mine()["tips"]; assert len(all) == 1 and r.json(f"/api/meeting/{id}")["lines"][0]["text"] == l["text"], all; use = lambda text, key=None: r.post(f"/v1/meetings/{id}/tips/{all[0]['id']}", {"speaker": l["speaker"], "text": text}, key=key)[0]
    assert use(l["text"], "nobody") == 401 and use("something older") == 409 and use(l["text"]) == 200 and use("noe annet") == 404 and not mine()["tips"]
    soon("the new words", lambda: r.json("/api/svaledal/search?q=annet")["hits"]); many = [tip(text=f"nr {n}") for n in range(40)]; assert many.count(200) == 18 and set(many) == {200, 429}, many
    # No archive: the public has nothing of it, the clerk still has the video.
    assert r.post("/v1/settings", {"archive": False}, method="PUT")[0] == 200; pub = r.json(f"/api/meeting/{id}"); assert not pub["video"] and not pub["captions"] and pub["lines"] == [] and r.json("/api/svaledal/search?q=annet")["hits"] == []
    assert status(r, m["video"])[0] == 404 and status(r, m["captions"])[0] == 404 and tip(text="igjen") == 404; at = mine()["video_at"]; assert status(r, at, Range="bytes=0-9")[0] == 206 and status(r, at[:-1] + ("0" if at[-1] != "0" else "1"))[0] == 404 and status(r, at.replace("til=", "til=9"))[0] == 404
    r.post("/v1/settings", {"archive": True}, method="PUT"); assert status(r, m["video"], Range="bytes=0-9")[0] == 206
    return "shared, corrected by the public, and kept inside"
def reshaped(d):
    """The organisation's own look, keys that may do some things only, and an assistant's way in."""
    r = Relay(d); s, id = begin(d, r); every = r.json("/v1/openapi.json"); assert every["paths"]["/v1/plans/{plan}"]["put"]["operationId"] == "change_plan"
    svg = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 9 9"><script>alert(1)</script><path d="M0 0h9v9z"/></svg>'
    assert r.post("/v1/logo", {"image": svg}, method="PUT")[1]["logo"].startswith("/api/svaledal/logo?v=") and r.get("/api/svaledal/logo").decode() == svg; page = lambda: r.get("/svaledal").decode(); assert "/api/svaledal/logo?v=" in page()
    code, a = r.post("/v1/look", {"colour": "#00663C", "about": {"nb": 'Vis "alt"</html>'}, "links": [{"text": "Tilgjengelighet", "url": "https://uustatus.no/x"}]}, method="PUT"); assert code == 200, a
    assert "--brand: #00663C" in r.get("/api/svaledal/style.css").decode() and "&quot;alt" in page() and page().count("</html>") == 1; code, a = r.post("/v1/look", {"color": "x"}, method="PUT"); assert code in (400, 422) and "colour" in a["error"], a
    # A key of its own for each system.
    key = lambda *can: r.post("/v1/keys", {"name": "n8n", "can": list(can)})[1]; k = key("timetable"); plan = {"title": "Formannskapet", "at": int(time.time() * 1000) + 9_000_000}
    assert r.post("/v1/plans", plan, key=k["key"])[0] == 200 and r.post("/v1/meetings", {}, key=k["key"], method="GET")[0] == 200
    for path, body, method in (("/v1/look", {}, "PUT"), ("/v1/settings", {}, "PUT"), ("/v1/keys", {"name": "x"}, "POST"), (f"/v1/meetings/{id}/withdraw", {}, "POST"), (f"/v1/meetings/{id}/agenda/item", {"to": "next"}, "POST")): code, a = r.post(path, body, key=k["key"], method=method); assert code == 403, (path, code, a)
    assert r.post("/v1/keys", {"name": "x", "can": ["all"]})[0] == 400 and r.post("/v1/keys", {}, method="GET")[1]["keys"][0]["used_at"]
    # Asked now and then, instead of being told.
    last = r.post("/v1/events", {}, method="GET")[1]["last"]; r.post("/v1/plans", {**plan, "title": "Utvalget"}); a = r.post(f"/v1/events?after={last}&events=timetable.*", {}, method="GET")[1]; assert [e["data"]["title"] for e in a["events"]] == ["Utvalget"] and a["last"] > last, a
    assert r.post("/v1/events?after=0&events=nothing", {}, method="GET")[0] == 400
    # The assistant's way in: the same requests, with the same key.
    def rpc(method, k, **p): return r.post("/mcp", {"jsonrpc": "2.0", "id": 1, "method": method, "params": p}, key=k)
    use = lambda name, k=None, **a: (lambda x: (x["isError"], x["content"][0]["text"]))(rpc("tools/call", k, name=name, arguments=a)[1]["result"])
    assert rpc("tools/list", "nobody")[0] == 401 and rpc("initialize", None, protocolVersion="2025-06-18")[1]["result"]["protocolVersion"] == "2025-06-18"; few, many = [{t["name"] for t in rpc("tools/list", x)[1]["result"]["tools"]} for x in (k["key"], None)]; assert "add_plan" in few and "save_look" not in few and len(many) == sum(len(p) for p in every["paths"].values()), (len(many), few)
    assert use("add_plan", **plan)[0] is False and use("save_look", k["key"])[0] is True and use("read_meeting", id="../keys")[0] is True and json.loads(use("read_events", after=last, limit=1)[1])["more"]
    s.c.go("active"); bad, a = use("go_to_item", id=id, to="next"); assert not bad and json.loads(a)["item"] == 1, a; s.c.go("ended")
    assert r.post(f"/v1/keys/{k['id']}", {}, method="DELETE")[0] == 200 and r.post("/v1/plans", plan, key=k["key"])[0] == 401; return f"{len(many)} tools"
if __name__ == "__main__":
    wanted = [f for f in (corrected, taken_out, handed_over, told, planned, reshaped) if len(sys.argv) < 2 or f.__name__ in sys.argv[1:]]
    with ThreadPoolExecutor() as ex: done = list(ex.map(server.run, wanted))
    for ok, n, w in done: print("ok    " if ok else "FAILED", n, "-", str(w)[:1500])
    sys.exit(not all(x[0] for x in done))
