"""What scripts/try.sh starts.  Ctrl-C, or closing the room's window, stops all of it."""
import json, os, re, shutil, signal, socket, subprocess, sys, time, urllib.request
D, BIN = sys.argv[1], os.environ["SVALE_BIN"]
SERVER, ROOM = f"{D}/server", f"{D}/room"
PROFILE = '''name = "Høgskolen i Svaledal"
sound = "test"
words = ["Elvebakken", "Svaledal"]

[[camera]]
id = "Oversikt"
source = "test"

[[seat]]
mic_id = "1"
speaker_name = "Kari Nordmann"
title_or_party = "Rektor"

[[seat]]
mic_id = "2"
speaker_name = "Ola Dunk"
title_or_party = "Førsteamanuensis"
'''
running = []
def start(*what, **more): p = subprocess.Popen(what, **more); running.append(p); return p
def wait(what, f):
    for _ in range(200):
        try:
            if r := f(): return r
        except OSError: pass
        time.sleep(.05)
    sys.exit(f"{what} did not start. See {D}/*.log")
def lacks():
    """What this computer's GStreamer lacks, said before anything starts and not as a picture that never comes."""
    said = []
    for program, then in (("svale-media", "the room can't film"), ("svale-packager", "the server can't take a meeting in")):
        gone = [l for l in subprocess.run([f"{BIN}/{program}", "--check"], capture_output=True, text=True).stdout.splitlines() if not l.endswith("for network cameras")]
        if gone: said.append(f"Without these {then}:\n  " + "\n  ".join(gone))
    if said and shutil.which("pacman"): said.append("Get them with: sudo pacman -S --needed gst-plugins-good gst-plugins-bad gst-plugins-ugly gst-libav gst-plugin-isobmff")
    return "\n".join(said)
def main():
    if gone := lacks(): sys.exit(gone)
    os.makedirs(SERVER, exist_ok=True); os.makedirs(f"{ROOM}/profile", exist_ok=True)
    keys = f"{D}/keys.txt"; new = not os.path.exists(keys)
    if new:
        out = subprocess.run([f"{BIN}/svale-relay", "add", "svaledal", "Høgskolen i Svaledal", "--data", SERVER], check=True, capture_output=True, text=True).stdout
        with open(os.open(keys, os.O_WRONLY | os.O_CREAT, 0o600), "w") as f: f.write(out)
        open(f"{ROOM}/profile/profile.toml", "w").write(PROFILE)
    chamber, admin = re.findall(r"key\s+([0-9a-f]{48})", open(keys).read())
    with socket.socket() as s: s.bind(("127.0.0.1", 0)); port = s.getsockname()[1]
    url = f"http://127.0.0.1:{port}"
    start(f"{BIN}/svale-relay", "serve", "--data", SERVER, "--listen", f"127.0.0.1:{port}", stdout=subprocess.DEVNULL, stderr=open(f"{D}/server.log", "a"))
    wait("The server", lambda: urllib.request.urlopen(url + "/healthz", timeout=2))
    if new:
        plan = {"title": "Kystkonferansen", "at": int(time.time() // 3600 + 2) * 3_600_000, "room": "Auditorium 1", "agenda": ["Velkommen", "Tareskogen kommer tilbake", "Fiskerne som måler fjorden", "Spørsmål fra salen"]}
        urllib.request.urlopen(urllib.request.Request(url + "/v1/plans", json.dumps(plan).encode(), {"Content-Type": "application/json", "Authorization": f"Bearer {admin}"}))
    # With the test's speech engine, so that no speech model is needed.
    start(f"{BIN}/svale-service", "--data", ROOM, "--engine", f"{BIN}/svale-engine-demo", stderr=open(f"{D}/room.log", "a"))
    def connect():
        with socket.socket(socket.AF_UNIX) as s:
            s.settimeout(5); s.connect(f"{ROOM}/station.sock"); s.sendall(json.dumps({"id": 1, "cmd": "server", "url": url, "key": chamber}).encode() + b"\n")
            for l in s.makefile():
                if (a := json.loads(l)).get("id") == 1: return a["ok"] or sys.exit(a["error"])
    wait("The room", connect)
    print(f"""
The public's page     {url}/svaledal
The office            {url}/admin
  its admin key       {admin}

The room's window opens now. Press "Gjør klar", then "Start sendingen", and watch the public's page.
The picture and the captions are made up. Ctrl-C here stops everything; {D} keeps it for next time.
""", flush=True)
    if "--no-window" in sys.argv: signal.pause()
    start(f"{BIN}/svale", "--data", ROOM).wait()
try: main()
except KeyboardInterrupt: pass
finally:
    for p in reversed(running):
        if p.poll() is None: p.terminate()
    for p in running: p.wait()
