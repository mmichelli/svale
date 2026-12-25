#!/usr/bin/env python3
"""Runs the clerk's window on a screen nobody sees, and takes pictures of it.

    source scripts/dev-env.sh; scripts/build.sh && tests/window.py FOLDER_FOR_PICTURES
"""
import os, subprocess, sys, tempfile, time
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
    def shot(self, file): subprocess.run(["grim", file], env=self.env, check=True)
    def close(self): self.p.terminate(); self.p.wait()
def main(out):
    d = tempfile.mkdtemp(); s = Station(d, PROFILE); c = s.c; screen = Screen(d); w = None
    try:
        w = subprocess.Popen(["dbus-run-session", "--", f"{BIN}/svale", "--data", d], env=screen.env, stderr=open(f"{d}/window.err", "w")); time.sleep(4); screen.shot(f"{out}/w1.png")
        c.ask("new", title="Kommunestyret", agenda=AGENDA); c.at("idle"); c.until("a picture", lambda x: x["cameras"].get("a")); time.sleep(2); screen.shot(f"{out}/w2.png")
        c.go("active"); c.ask("item", to=2); c.ask("speaker", mic="1"); time.sleep(6); screen.shot(f"{out}/w3.png")
        time.sleep(4); screen.shot(f"{out}/w3b.png"); c.go("recess"); time.sleep(1); screen.shot(f"{out}/w4.png");
        c.ask("go", to="ended"); c.at("ended"); c.ask("new", title="Øvelse", practice=True, agenda=["Den første saken"]); c.at("idle"); c.go("active"); time.sleep(2); screen.shot(f"{out}/w5.png"); assert w.poll() is None, "the window died"
    finally:
        if w: w.terminate(); w.wait()
        screen.close(); s.p.terminate(); s.p.wait(); print(open(f"{d}/window.err").read()[-1500:])
if __name__ == "__main__": main(sys.argv[1])
