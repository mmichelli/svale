#!/usr/bin/env python3
"""A server with believable meetings in it, to look at the pages with.

    tests/sample.py FOLDER [PORT]     prints its address and keys, and runs until stopped
"""
import json, os, re, sqlite3, subprocess, sys, time
BIN = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "target/quick")
CASES = [("Godkjenning av innkalling og saksliste", 0), ("Budsjett og økonomiplan 2027–2030", 45), ("Ny skolevei ved Elvebakken", 210), ("Regulering av Sentrumsgata 14", 330), ("Interpellasjon om svømmehallen", 430), ("Referatsaker", 540)]
SAID = [("Kari Nordmann", "Da setter jeg møtet. Er det merknader til innkalling eller saksliste?"), ("Kari Nordmann", "Det er det ikke, og de er dermed godkjent."), ("Per Šukka", "Ordfører, jeg ber om at sak 87 behandles før interpellasjonen, siden flere foreldre har møtt opp."), ("Kari Nordmann", "Det tar vi til følge. Vi går til budsjettet."),
    ("Anne Bjørk", "Kommunedirektøren legger frem et budsjett i balanse, men handlingsrommet er mindre enn i fjor."), ("Anne Bjørk", "Det foreslås å sette av 3,2 millioner til vedlikehold av skolebygg."), ("Ola Dunk", "Vi mener vedlikeholdet er for lavt. Taket på Elvebakken skole har lekket siden i vår."), ("", "Kan representanten bruke mikrofonen?"),
    ("Ola Dunk", "Unnskyld. Taket på Elvebakken skole har lekket siden i vår, og barna går langs fylkesveien uten fortau."), ("Per Šukka", "Skoleveien er det foreldrene ringer om. Fortau på strekningen Elvebakken til skolen må komme først."), ("Kari Nordmann", "Takk. Forslaget om fortau tas opp til votering etter pausen.")]
def main(folder, port="8765"):
    os.makedirs(folder, exist_ok=True); db = f"{folder}/svale.db"
    if not os.path.exists(db):
        keys = subprocess.run([f"{BIN}/svale-relay", "add", "svaledal", "Svaledal kommune", "--data", folder], capture_output=True, text=True, check=True).stdout; open(f"{folder}/keys", "w").write(keys)
        now = int(time.time() * 1000); c = sqlite3.connect(db); long = 600
        for k, (title, days) in enumerate([("Kommunestyret", 3), ("Formannskapet", 10), ("Utvalg for plan og miljø", 24), ("Kommunestyret", 31), ("Kommunestyret", 400)]):
            began = now - days * 86400000; id = f"svaledal-{began}"; d = f"{folder}/meetings/{id}"; os.makedirs(d)
            if k == 0: subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", "gradients=size=1280x720:rate=25:c0=0x24406b:c1=0x7a94a8:speed=0.01", "-f", "lavfi", "-i", "anoisesrc=color=brown:amplitude=0.05", "-t", str(long), "-c:v", "libx264", "-preset", "ultrafast", "-crf", "35", "-g", "50", "-pix_fmt", "yuv420p", "-c:a", "aac", "-movflags", "+faststart", f"{d}/master-0.mp4"], check=True)
            else: os.link(f"{first}/master-0.mp4", f"{d}/master-0.mp4")
            first = d if k == 0 else first
            c.execute("INSERT INTO meetings(id,place,local,title,began,state,agenda,files,open,spans,master,ended_at,made_no,captions_ok_at) VALUES(?,1,?,?,?,'ended',?,'[]',0,?,1,?,0,?)", (id, str(began), title, began, json.dumps([{"title": t, "at_ms": a * 1000} for t, a in CASES]), json.dumps([[0, 0, long * 1000]]), began + 600000, now if days > 5 else None))
            n = c.execute("SELECT n FROM meetings WHERE id=?", (id,)).fetchone()[0]; at = 2000
            for i in range(55):
                who, text = SAID[i % len(SAID)]; end = at + 2500 + len(text) * 60
                c.execute("INSERT INTO lines VALUES(?,?,?,?,?,?,?)", (id, i, at, end, who, text, text)); c.execute("INSERT INTO words(rowid,text,speaker) VALUES(?,?,?)", (n * 1000000 + i, text, who)); at = end + 1800
            c.execute("UPDATE meetings SET line_count=55 WHERE id=?", (id,))
        c.commit(); c.close()
    print(open(f"{folder}/keys").read(), flush=True); os.execv(f"{BIN}/svale-relay", ["svale-relay", "serve", "--data", folder, "--listen", f"127.0.0.1:{port}", "--media-ports", "19001-19003"])
main(*sys.argv[1:])
