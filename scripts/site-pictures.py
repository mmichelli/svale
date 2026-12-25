#!/usr/bin/env python3
"""Takes the site's pictures from the real programs, filming the drawn chamber.

    source scripts/dev-env.sh; scripts/build.sh && scripts/site-pictures.py
"""
import os, subprocess, sys, time
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); sys.path.insert(0, f"{ROOT}/tests"); OUT = f"{ROOT}/site/img"
import server, window
from window import AGENDA, PROFILE, Screen, shut
def pictures(d):
    subprocess.run(["chromium", "--headless", "--disable-gpu", "--hide-scrollbars", "--window-size=1280,720", f"--screenshot={d}/room.png", f"{OUT}/chamber.svg"], check=True, capture_output=True)
    subprocess.run(["ffmpeg", "-v", "error", "-loop", "1", "-i", f"{d}/room.png", "-t", "60", "-r", "25", "-pix_fmt", "yuv420p", "-c:v", "libx264", "-preset", "ultrafast", f"{d}/room.mp4"], check=True)
    r = server.Relay(d); s, id = server.begin(d, r, profile=PROFILE.replace('source = "test"', f'source = "file://{d}/room.mp4"')); c = s.c; c.ask("agenda", agenda=AGENDA); screen = Screen(d); w = window.window(d, screen)
    try:
        time.sleep(4); c.go("active"); c.ask("item", to=1); c.ask("speaker", mic="1"); time.sleep(9); c.ask("item", to=2); time.sleep(5); screen.shot(f"{d}/clerk.png")
        c.ask("item", to=3); time.sleep(6); c.go("ended"); server.soon("the video", lambda: r.json(f"/api/meeting/{id}")["video"], 40)
        subprocess.run(["node", "--input-type=module", "-e", f'''import {{ browser, sleep }} from "{ROOT}/tests/browser.mjs"; const b = await browser();
const seek = t => t.js(() => new Promise(r => {{ const v = document.querySelector("video"); v.pause(); v.onseeked = () => setTimeout(r, 700); v.currentTime = 11; }}));
const p = await b.tab("{r.url()}/m/{id}?lang=nb", {{ height: 900 }}); await p.until("video", () => document.querySelector("video").readyState > 2); await seek(p); await p.shot("{d}/public.png");
const c = await b.tab("{r.url()}/admin?lang=nb&m={id}", {{ height: 900 }}); await c.until("gate", () => document.activeElement.id === "key"); await c.type("{r.admin}"); await c.key("Enter"); await c.until("lines", () => document.querySelector(".fix textarea") && document.querySelector("video").readyState > 0); await seek(c); await c.shot("{d}/correct.png"); await b.close(); process.exit(0);'''], check=True, timeout=60)
        for n in ("clerk", "public", "correct"): subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", f"{d}/{n}.png", "-c:v", "libwebp", "-quality", "88", f"{OUT}/{n}.webp"], check=True)
    finally: shut(w); screen.close()
    return "three pictures"
if __name__ == "__main__": ok, _, what = server.run(pictures); print("ok    " if ok else "FAILED", what[:1500]); sys.exit(not ok)
