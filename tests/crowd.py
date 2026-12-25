#!/usr/bin/env python3
"""How many can watch at once.   tests/crowd.py [VIEWERS ...]"""
import os, subprocess, sys, tempfile, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import server as t
with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as d:
    try:
        r = t.Relay(d); s, id = t.begin(d, r); s.c.go("active"); t.soon("a picture", lambda: r.get(f"/live/{id}/index.m3u8")); time.sleep(2)
        used = lambda: sum(map(int, open(f"/proc/{r.p.pid}/stat").read().rsplit(") ", 1)[1].split()[11:13])) / os.sysconf("SC_CLK_TCK")
        for n in sys.argv[1:] or ["1000", "5000"]:
            a, b = used(), time.monotonic()
            print(subprocess.run([f"{t.BIN}/examples/crowd", f"127.0.0.1:{r.port}", id, n, "20"], capture_output=True, text=True, timeout=60).stdout.strip())
            rss = int(next(l for l in open(f"/proc/{r.p.pid}/status") if l.startswith("VmRSS")).split()[1]) // 1024
            print(f"   server: {(used() - a) / (time.monotonic() - b):.1f} cores, {rss} MB; it counted {r.json(f'/live/{id}/now.json')['watching']}; on air still: {s.c.state['meeting']['state']}, {s.c.state['server']['up']}")
    finally:
        for p in t.LEFT:
            if p.poll() is None: p.kill()
