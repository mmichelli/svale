#!/usr/bin/env python3
"""The pages, used by a resident and a clerk in a real browser through a whole meeting.

    source scripts/dev-env.sh; scripts/build.sh && tests/pages.py [FOLDER_FOR_PICTURES]
"""
import os, subprocess, sys, tempfile, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import server, station
AXE = os.path.expanduser("~/.cache/svale-dev/axe/package/axe.min.js")
def whole(d):
    r = server.Relay(d); s, id = server.begin(d, r); server.soon("known", lambda: r.json(f"/live/{id}/now.json"))
    p = subprocess.Popen(["node", f"{os.path.dirname(os.path.abspath(__file__))}/pages.mjs", r.url(), id, r.admin, AXE, *sys.argv[1:]], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True); took, t = [], time.monotonic()
    def room(seen, to, pause=0):
        nonlocal t
        l = p.stdout.readline().strip(); assert l == seen, l + p.stdout.read()[-800:]; took.append(f"{seen} {time.monotonic() - t:.1f}s"); time.sleep(pause); s.c.go(to)
        if to == "active": s.c.ask("speaker", mic="1"); s.c.ask("item", to=1)
        t = time.monotonic(); p.stdin.write(to + "\n"); p.stdin.flush()
    try:
        room("idle", "active"); room("live", "closed", 4); room("closed", "active"); room("again", "ended", 3); l = p.stdout.readline().strip(); assert l == "done", l + p.stdout.read()[-800:]
    finally:
        p.stdin.close()
        try: p.wait(20)  # It closes its browser first.
        except subprocess.TimeoutExpired: p.terminate(); p.wait(20)
    return ", ".join(took)
if __name__ == "__main__":
    ok, _, what = server.run(whole); print("ok    " if ok else "FAILED", "pages -", what[:1800]); sys.exit(not ok)
