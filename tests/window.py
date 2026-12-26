#!/usr/bin/env python3
"""Runs the clerk's window on a screen nobody sees, and takes pictures of it.

    source scripts/dev-env.sh; scripts/build.sh && tests/window.py FOLDER_FOR_PICTURES
"""
import os, shutil, signal, subprocess, sys, tempfile, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import station
from station import BIN, Station
AGENDA = ["Sak 84/26 Godkjenning av innkalling og saksliste", "Sak 85/26 Budsjett og økonomiplan 2027–2030", "Sak 86/26 Ny skolevei ved Elvebakken", "Sak 87/26 Regulering av Sentrumsgata 14", "Sak 88/26 Interpellasjon om svømmehallen", "Sak 89/26 Referatsaker"]
PROFILE = station.PROFILE + ''.join(f'[[seat]]\nmic_id = "{i}"\nspeaker_name = "{n}"\ntitle_or_party = "{p}"\n' for i, n, p in [(2, "Ola Dunk", "Ap"), (3, "Anne Bjørk", "H"), (4, "Per Šukka", "NSR")])
class Screen:
    """A Wayland screen of its own, so that nobody's desktop is touched."""
    def __init__(self, d, size="1280x800"):
        self.d = d; self.run = f"{d}/run"; os.makedirs(self.run, mode=0o700); conf = f"{d}/sway"
        open(conf, "w").write(f"output HEADLESS-1 resolution {size}\ndefault_border none\nxwayland disable\n")
        self.env = {k: v for k, v in os.environ.items() if k not in ("WAYLAND_DISPLAY", "DISPLAY", "SWAYSOCK")} | {"XDG_RUNTIME_DIR": self.run, "WLR_BACKENDS": "headless", "WLR_LIBINPUT_NO_DEVICES": "1", "WLR_RENDERER": "pixman", "GSK_RENDERER": "cairo", "GDK_BACKEND": "wayland", "SVALE_APP_ID": f"no.swiftner.SvaleTest{os.getpid()}"}
        self.p = subprocess.Popen(["sway", "-c", conf], env=self.env, stdout=subprocess.DEVNULL, stderr=open(f"{d}/sway.err", "w")); end = time.monotonic() + 10
        while not (found := [f for f in os.listdir(self.run) if f.startswith("wayland-") and not f.endswith(".lock")]): assert time.monotonic() < end, "no screen"; time.sleep(.05)
        self.env["WAYLAND_DISPLAY"] = found[0]
        # A keyboard that stays: without one, a window misses the first keys of each that comes.
        self.keyboard = subprocess.Popen(["wtype", "-s", "3600000"], env=self.env)
    def shot(self, file): subprocess.run(["grim", file], env=self.env, check=True)
    def close(self): self.keyboard.kill(); self.keyboard.wait(); self.p.terminate(); self.p.wait()
def window(d, screen, *more): return subprocess.Popen(["dbus-run-session", "--", f"{BIN}/svale", "--data", d, *more], env=screen.env, stderr=open(f"{d}/window.err", "a"), start_new_session=True)
def press(screen, *keys):
    """Keys as somebody presses them: `ctrl+shift+p`, or text to type after `=`."""
    for k in keys:
        *held, name = k.split("+") if not k.startswith("=") else [k[1:]]
        how = [name] if k.startswith("=") else [x for h in held for x in ("-M", h)] + ["-k", name] + [x for h in held for x in ("-m", h)]
        subprocess.run(["wtype", "-s", "150", *how, "-s", "50"], env=screen.env, check=True); time.sleep(.5)
def shut(w): os.killpg(w.pid, signal.SIGTERM); w.wait()
def meeting(out, d, s, screen):
    """The window through a meeting and a practice."""
    c = s.c; w = window(d, screen); time.sleep(4); screen.shot(f"{out}/w1.png")
    c.ask("new", title="Kommunestyret", agenda=AGENDA); c.at("idle"); c.until("a picture", lambda x: x["cameras"].get("a")); time.sleep(2); screen.shot(f"{out}/w2.png")
    c.go("active"); c.ask("item", to=2); c.ask("speaker", mic="1"); time.sleep(6); screen.shot(f"{out}/w3.png"); time.sleep(4); screen.shot(f"{out}/w3b.png"); c.go("recess"); time.sleep(1); screen.shot(f"{out}/w4.png")
    c.ask("go", to="ended"); c.at("ended"); c.ask("new", title="Øvelse", practice=True, agenda=["Den første saken"]); c.at("idle"); c.go("active"); time.sleep(2); screen.shot(f"{out}/w5.png"); return [w]
def keys(out, d, s, screen):
    """Everything by the keyboard: the shortcuts, the list that is searched, and keys of the clerk's own."""
    c = s.c; w = window(d, screen); time.sleep(4)
    press(screen, "ctrl+shift+p"); screen.shot(f"{out}/k1.png"); press(screen, "Escape"); time.sleep(.5); press(screen, "ctrl+Return"); time.sleep(1); screen.shot(f"{out}/k1b.png"); c.at("idle"); c.ask("agenda", agenda=AGENDA); time.sleep(1)
    on = lambda what, item: c.until(what, lambda x: x["meeting"]["item"] == item)
    press(screen, "ctrl+1"); c.at("active"); press(screen, "Next"); on("the first item", 1); press(screen, "Next"); on("the second", 2); press(screen, "Prior"); on("the first again", 1)
    press(screen, "ctrl+g"); screen.shot(f"{out}/k2.png"); press(screen, "Return"); on("the one after", 2); press(screen, "ctrl+shift+p", "=skolevei"); screen.shot(f"{out}/k3.png"); press(screen, "Return"); on("the one typed", 3)
    press(screen, "ctrl+t", "=anne"); screen.shot(f"{out}/k4.png"); press(screen, "Return"); c.until("the speaker", lambda x: x["speaking"] == "3")
    # While something is written, Page Down moves in the text and not the meeting.
    press(screen, "ctrl+e", "Next", "ctrl+2"); time.sleep(1); screen.shot(f"{out}/k5.png"); c.at("active"); on("the same item", 3); press(screen, "Escape")
    open(f"{d}/keymap.json", "w").write('[ {"key": "f9", "command": "recess"}, {"key": "pagedown", "command": "-next"}, ] // mine'); time.sleep(3)
    press(screen, "Next", "F9"); c.at("recess"); on("the same item", 3); press(screen, "ctrl+plus", "ctrl+plus"); time.sleep(1); screen.shot(f"{out}/k6.png"); press(screen, "ctrl+shift+p", "=avslutt"); press(screen, "Return"); time.sleep(1); screen.shot(f"{out}/k7.png"); c.at("recess"); return [w]
def closed(out, d, s, screen):
    """Out of a closed session only when the clerk says yes; a meeting that is dropped is back in the form."""
    c = s.c; w = window(d, screen); time.sleep(4); c.ask("new", title="Formannskapet", agenda=AGENDA, words=["Elvebakken"]); c.at("idle"); time.sleep(3); screen.shot(f"{out}/c1.png")
    press(screen, "ctrl+3"); c.at("closed"); time.sleep(.5); screen.shot(f"{out}/c2.png"); press(screen, "ctrl+1"); time.sleep(.5); screen.shot(f"{out}/c3.png"); press(screen, "Return"); time.sleep(1); c.at("closed")
    press(screen, "ctrl+1", "Up"); screen.shot(f"{out}/c3b.png"); press(screen, "Return"); c.at("active"); time.sleep(1); screen.shot(f"{out}/c4.png"); c.go("ended"); time.sleep(2); screen.shot(f"{out}/c5.png")
    c.ask("new", title="Formannskapet", agenda=AGENDA, words=["Elvebakken"]); c.at("idle"); time.sleep(1); press(screen, "ctrl+shift+p", "=forkast", "Return"); time.sleep(1); screen.shot(f"{out}/c6.png"); press(screen, "Up", "Return"); c.at("ended"); time.sleep(1.5); screen.shot(f"{out}/c7.png")
    press(screen, "ctrl+Return"); c.at("idle"); m = c.state["meeting"]; assert (m["title"], len(m["agenda"]), m["words"]) == ("Formannskapet", len(AGENDA), ["Elvebakken"]), m; return [w]
def during(out, d, s, screen):
    """A meeting as the clerk works in it: a wrong item taken back, a guest without a seat, the last item, and a window beside the minutes."""
    c = s.c; w = window(d, screen); time.sleep(4); c.ask("new", title="Formannskapet", agenda=AGENDA[:4]); c.at("idle"); c.go("active"); on = lambda what, item: c.until(what, lambda x: x["meeting"]["item"] == item); at = lambda n: c.state["meeting"]["agenda"][n - 1]["at_ms"]
    press(screen, "Next"); on("the first", 1); press(screen, "ctrl+g", "Down", "Return"); on("the wrong one", 3); time.sleep(.5); screen.shot(f"{out}/d1.png"); assert at(3); press(screen, "ctrl+z"); on("taken back", 1); assert at(1) and not at(3); time.sleep(.5); screen.shot(f"{out}/d2.png")
    press(screen, "ctrl+z"); time.sleep(.5); on("still there", 1); press(screen, "ctrl+t", "=Berit Gjest"); screen.shot(f"{out}/d3.png"); press(screen, "Return"); c.until("the guest", lambda x: x["speaking"] == "name:Berit Gjest"); c.until("a line of the guest's", lambda x: x["lines"] and x["lines"][-1]["speaker"] == "Berit Gjest", 40); time.sleep(1); screen.shot(f"{out}/d4.png")
    press(screen, "Next", "Next", "Next"); on("the last", 4); time.sleep(.5); screen.shot(f"{out}/d5.png")
    sock = next(f for f in os.listdir(screen.run) if f.startswith("sway-ipc"))
    for n, size in ((6, "960x800"), (7, "640x800"), (8, "640x600"), (9, "1920x1080")): subprocess.run(["swaymsg", "-s", f"{screen.run}/{sock}", f"output HEADLESS-1 resolution {size}"], env=screen.env, check=True, stdout=subprocess.DEVNULL); time.sleep(1.5); screen.shot(f"{out}/d{n}.png")
    c.go("ended"); return [w]
def afterwards(out, d, s, screen):
    """After the meeting: every step as it really is, with the server away in the middle of it."""
    from server import Relay
    r = Relay(d); c = s.c; c.ask("server", url=r.url(), key=r.chamber); c.until("connected", lambda x: x["server"]["connected"]); w = window(d, screen); time.sleep(4); m = lambda: c.state["meeting"]
    c.ask("new", title="Formannskapet", agenda=AGENDA[:2]); c.at("idle"); c.go("active"); c.until("the public has it", lambda x: x["server"]["up"], 25); c.until("lines", lambda x: x["line_count"] > 1, 40); r.p.kill(); r.p.wait(); c.until("away", lambda x: not x["server"]["connected"]); c.go("ended"); time.sleep(2)
    screen.shot(f"{out}/a1.png"); assert not m()["delivered"] and m()["to_send"] and not m()["after"]
    r.start(); c.until("sent", lambda x: x["meeting"]["delivered"], 60); c.until("the video is out", lambda x: x["meeting"]["after"]["out"], 60); a = m()["after"]; assert a["made"] and not a["checked"] and a["days"] == 14, a; time.sleep(1); screen.shot(f"{out}/a2.png")
    assert r.post(f"/v1/meetings/{a['id']}/captions/approve", {})[0] == 200; c.until("checked", lambda x: x["meeting"]["after"]["checked"], 20); assert r.post(f"/v1/meetings/{a['id']}/withdraw", {})[0] == 200; time.sleep(1); screen.shot(f"{out}/a3.png")
    c.until("withdrawn", lambda x: x["meeting"]["after"]["withdrawn"] and not x["meeting"]["after"]["out"], 20); time.sleep(1); screen.shot(f"{out}/a4.png"); return [w]
def plans(out, d, s, screen):
    """Today's meeting is in the form by itself; what the clerk has written is not written over."""
    import server; from server import Relay
    r = Relay(d); c = s.c; now = int(time.time() * 1000); add = lambda t, at, **a: r.post("/v1/plans", {"title": t, "at": at, **a})[1]["id"]
    one = add("Formannskapet", now - 60_000, agenda=AGENDA[:3], words=["Elvebakken"], room="Kommunestyresalen"); two = add("Kommunestyret", now + 7 * 86_400_000, agenda=AGENDA[3:])
    c.ask("server", url=r.url(), key=r.chamber); c.until("told", lambda x: len(x["plans"]) == 2); w = window(d, screen); time.sleep(4); screen.shot(f"{out}/p1.png")
    add("Kontrollutvalget", now + 2 * 86_400_000); c.until("three", lambda x: len(x["plans"]) == 3, 20); time.sleep(1); press(screen, "ctrl+Return"); c.at("idle"); m = c.state["meeting"]; assert (m["plan"], m["title"], len(m["agenda"]), m["words"]) == (one, "Formannskapet", 3, ["Elvebakken"]), m
    time.sleep(3); screen.shot(f"{out}/p2.png"); c.ask("go", to="ended"); c.at("ended"); time.sleep(1)
    # The clerk writes, and then the plan is changed on the server.
    press(screen, "ctrl+a", "=Ekstra"); r.post(f"/v1/plans/{one}", {"title": "Noe annet", "at": now, "agenda": ["X"]}, method="PUT"); c.until("changed", lambda x: x["plans"][0]["title"] == "Noe annet", 20); time.sleep(1); screen.shot(f"{out}/p3.png")
    press(screen, "ctrl+Return"); c.at("idle"); m = c.state["meeting"]; assert (m["title"], len(m["agenda"]), m["plan"]) == ("Ekstra", 3, one), m; c.ask("go", to="ended"); c.at("ended"); time.sleep(1)
    # Another meeting is not taken for the planned one.
    press(screen, "shift+Tab", "Down", "Return"); time.sleep(.5); screen.shot(f"{out}/p5.png"); press(screen, "Return"); assert c.state["plans"]; press(screen, "shift+Tab", "Down", "Down", "Down", "Return"); time.sleep(.5); screen.shot(f"{out}/p4.png"); press(screen, "ctrl+Return"); c.at("idle"); m = c.state["meeting"]; assert (m["plan"], m["title"]) == (None, "Ekstra"), m; return [w]
def setup(out, d, s, screen):
    """Every page of the setup."""
    all = []
    for at in ("room", "seats", "words", "server"): w = window(d, screen, "--setup", at); time.sleep(3); screen.shot(f"{out}/s-{at}.png"); assert w.poll() is None, at; shut(w); time.sleep(.5)
    return all
def first(out, d, s, screen):
    """Before anything is set up."""
    w = window(d, screen); time.sleep(4); screen.shot(f"{out}/first.png"); return [w]
def stop(p):
    p.terminate()
    try: p.wait(10)
    except subprocess.TimeoutExpired: p.kill(); p.wait()
def run(out, f, profile):
    d = tempfile.mkdtemp(); s = Station(d, profile); screen = Screen(d); all = []
    try:
        all = f(out, d, s, screen); assert all or f is setup
        for w in all: assert w.poll() is None, "the window died"
        said = [l for l in open(f"{d}/window.err") if "CRITICAL" in l or "Gtk-WARNING" in l or "panicked" in l]; assert not said, said[:5]
        print("ok    ", f.__name__)
    except Exception: print("        what it left is in", d); raise
    finally:
        for w in all: shut(w)
        screen.close()
        # The station, and the server if the test started one.
        for p in station.LEFT:
            if any(str(a).startswith(d) for a in p.args) and p.poll() is None: stop(p)
    shutil.rmtree(d, ignore_errors=True)
if __name__ == "__main__":
    os.makedirs(sys.argv[1], exist_ok=True); bad = 0
    for f, p in ((first, None), (setup, PROFILE), (meeting, PROFILE), (keys, PROFILE), (closed, PROFILE), (plans, PROFILE), (during, PROFILE), (afterwards, PROFILE)):
        if len(sys.argv) < 3 or f.__name__ in sys.argv[2:]:
            try: run(sys.argv[1], f, p)
            except Exception as e: bad = 1; print("FAILED", f.__name__, "-", repr(e)[:900])
    sys.exit(bad)
