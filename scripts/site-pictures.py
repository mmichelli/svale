#!/usr/bin/env python3
"""Takes the website's pictures of Svale from the real programs: the window in the room and the server's pages,
each in English and Norwegian, in light and dark, and wide and narrow.  They film a drawn room,
and the college, its meetings and the people in them are made up.

    source scripts/dev-env.sh; scripts/build.sh && scripts/site-pictures.py [NAME ...]
"""
import datetime, json, os, subprocess, sys, time
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); sys.path.insert(0, f"{ROOT}/tests"); OUT = f"{ROOT}/site/img/app"
import sample, server, window
from station import Station

WINDOW, KEPT, LIVE = ("ready", "room", "shut"), ("first", "search", "read", "correct", "plan", "look", "connect"), ("watch",)
SHIELD = ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="572 54 136 178"><path fill="#1B2F5B" stroke="#F5EBDD" stroke-width="5" d="M580 62h120v74q0 58-60 88-60-30-60-88z"/>'
          '<path fill="#F5EBDD" d="M592 104c22 0 38 8 48 22 10-14 26-22 48-22-18 8-30 20-34 38l10 48-20-26-20 26 8-48c-6-18-20-30-40-38z"/></svg>')
COMING = [("Åpen forelesning: Livet i fjæra", 4, 18, "Auditorium 1", ["Innledning", "Fjæra gjennom året", "Det vi finner under steinene", "Tareskogen sett fra land", "Spørsmål"], ["Elvebakken", "Šukka"]),
          ("Allmøte for ansatte", 11, 9, "Kantina", ["Velkommen", "Nytt studieår", "Spørsmål"], []),
          ("Høgskolestyret", 18, 12, "Møterom 2", [], []), ("Åpen dag", 25, 10, "Auditorium 1", [], [])]
# The room that is filmed: the college's own setup, with who sits at which microphone.
PROFILE = window.station.PROFILE.replace("Svaledal kommune", sample.NAME).replace("Ordfører", "Rektor") + sample.SEATS


def pictures(d):
    wanted = [n for n in sys.argv[1:]] or [*WINDOW, *KEPT, *LIVE]; raw = f"{d}/raw"; os.makedirs(raw); os.makedirs(OUT, exist_ok=True)
    of = lambda names: [n for n in names if n in wanted]
    # The room that is filmed, as a still picture and as a camera that shows it for a quarter of an hour.
    open(f"{d}/room.svg", "w").write(subprocess.run([sys.executable, f"{ROOT}/design/room.py"], capture_output=True, text=True, check=True).stdout)
    subprocess.run(["rsvg-convert", "-w", "1280", f"{d}/room.svg", "-o", f"{d}/room.png"], check=True)
    subprocess.run(["ffmpeg", "-v", "error", "-loop", "1", "-framerate", "25", "-i", f"{d}/room.png", "-t", "900", "-pix_fmt", "yuv420p", "-c:v", "libx264", "-preset", "ultrafast", f"{d}/room.mp4"], check=True)
    # A server with meetings that have been, meetings that are to be, and the organisation's shield.
    r = server.Relay(d, name=sample.NAME); r.p.terminate(); r.p.wait(); sample.fill(r.d, f"{d}/room.png"); r.start()
    day = datetime.datetime.now().replace(minute=0, second=0, microsecond=0)
    for title, days, hour, room, agenda, words in COMING:
        code, a = r.post("/v1/plans", {"title": title, "at": int((day + datetime.timedelta(days=days)).replace(hour=hour).timestamp() * 1000), "room": room, "agenda": agenda, "words": words}); assert code == 200, a
    code, a = r.post("/v1/logo", {"image": SHIELD}, method="PUT"); assert code == 200, a
    newest = r.rows("SELECT id FROM meetings ORDER BY began DESC LIMIT 1")[0][0]
    pages = lambda id, names: names and subprocess.run(["node", f"{ROOT}/scripts/site-pictures.mjs", r.url(), r.admin, raw, id, *names], check=True, timeout=600)
    pages(newest, of(KEPT))
    if of(WINDOW) or of(LIVE):
        s = Station(d, PROFILE.replace('source = "test"', f'source = "file://{d}/room.mp4"')); c = s.c; c.ask("server", url=r.url(), key=r.chamber); c.until("connected", lambda x: x["server"]["connected"])
        c.ask("new", title=sample.MEETINGS[0][0], agenda=[title for title, _ in sample.CONFERENCE]); c.at("idle"); c.until("a picture", lambda x: x["cameras"].get("a"))
        # Two screens: one as on a desk, and one as narrow as the window goes, for the pages on a phone.
        screens = [(window.Screen(d, "2560x1600 scale 2"), ""), (window.Screen(f"{d}/narrow", "1280x1800 scale 2"), "-narrow")]

        def windows(name):
            """The window as it is now, begun anew for each language and each look."""
            for screen, shape in screens:
                for english in (True, False):
                    for look in ("light", "dark"):
                        json.dump({"english": english}, open(f"{d}/window.json", "w")); screen.env["ADW_DEBUG_COLOR_SCHEME"] = f"prefer-{look}"
                        w = window.window(d, screen); time.sleep(7); screen.shot(f"{raw}/{name}{shape}-{'en' if english else 'no'}-{look}.png"); assert w.poll() is None, "the window died"; window.shut(w)
        try:
            if of(("ready",)): windows("ready")
            c.go("active"); c.ask("item", to=1); c.ask("speaker", mic="1"); c.until("the public has it", lambda x: x["server"]["up"], 25); time.sleep(8); c.ask("item", to=2); c.until("lines", lambda x: x["line_count"] > 3, 40)
            if of(("room",)): windows("room")
            pages("svaledal-" + c.state["meeting"]["id"], of(LIVE))
            c.go("closed"); time.sleep(1)
            if of(("shut",)): windows("shut")
        finally:
            for screen, _ in screens: screen.close()
    made = sorted(os.listdir(raw))
    for f in made: subprocess.run(["magick", f"{raw}/{f}", "-quality", "84", "-define", "webp:method=6", f"{OUT}/{f[:-4]}.webp"], check=True)
    return f"{len(made)} pictures"


if __name__ == "__main__":
    ok, _, what = server.run(pictures); print("ok    " if ok else "FAILED", what[:1500]); sys.exit(not ok)
