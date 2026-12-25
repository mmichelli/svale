#!/usr/bin/env python3
"""The server's container, locked down as in deploy/compose.yaml, with a meeting from beginning to end.

    docker build -f deploy/Dockerfile -t svale-server . && source scripts/dev-env.sh && tests/container.py
"""
import json, os, re, subprocess, sys, tempfile, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import socket, server, station
from server import Relay, begin, free, soon
class Contained(Relay):
    def __init__(self, d):
        self.name = f"svale-test-{os.getpid()}"; self.port, self.media = free(), free(socket.SOCK_DGRAM); m = self.media
        docker("volume", "create", self.name); lock = ["--read-only", "--tmpfs", "/tmp", "--tmpfs", "/home/svale", "--cap-drop", "ALL", "--security-opt", "no-new-privileges:true"]
        docker("run", "-d", "--name", self.name, *lock, "-v", f"{self.name}:/data", "-p", f"127.0.0.1:{self.port}:8080", "-p", f"127.0.0.1:{m}:{m}/udp", "svale-server", "serve", "--listen", "0.0.0.0:8080", "--media-ports", f"{m}-{m}")
        soon("the server to answer", lambda: self.get("/healthz"), 30); self.chamber, self.admin = re.findall(r"key\s+([0-9a-f]{48})", docker("exec", self.name, "svale-relay", "add", "svaledal", "Svaledal kommune"))
    def close(self): subprocess.run(["docker", "rm", "-f", "-v", self.name], capture_output=True); subprocess.run(["docker", "volume", "rm", self.name], capture_output=True)
def docker(*a): r = subprocess.run(["docker", *a], capture_output=True, text=True); assert r.returncode == 0, r.stderr; return r.stdout
def main():
    d = tempfile.mkdtemp(); r = Contained(d); s = None
    try:
        s, id = begin(d, r); c = s.c; c.go("active"); soon("a playlist", lambda: b"#EXTM3U" in r.get(f"/live/{id}/index.m3u8"), 20); time.sleep(5); c.go("ended")
        m = soon("the video", lambda: (x := r.json(f"/api/meeting/{id}"))["video"] and x, 40); open(f"{d}/v.mp4", "wb").write(r.get(m["video"])); assert station.length(f"{d}/v.mp4") > 4
        docker("restart", "-t", "5", r.name); soon("the same after a restart", lambda: r.json(f"/api/meeting/{id}")["video"] == m["video"], 30)
        assert docker("exec", r.name, "id", "-u").strip() == "1000"; docker("exec", r.name, "svale-relay", "backup", "/data/b.db")
        print("ok     container - watched live, kept, and there after a restart")
    except Exception: print(docker("logs", "--tail", "20", r.name)); raise
    finally:
        if s: s.p.terminate(); s.p.wait()
        r.close()
if __name__ == "__main__": main()
