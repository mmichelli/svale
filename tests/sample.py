#!/usr/bin/env python3
"""A server with believable meetings in it, to look at the pages with.

    tests/sample.py FOLDER [PORT] [PICTURE]     prints its address and keys, and runs until stopped

The meetings and the people in them are made up.  PICTURE is what the recordings show; without one it is a plain colour."""
import json, os, sqlite3, subprocess, sys, time
BIN = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "target/quick")
K, O, A, P, M = "Kari Nordmann", "Ola Dunk", "Anne Bjørk", "Per Šukka", "Marte Kirkerud"
CONFERENCE = [
    ("Velkommen", [
        (K, "Velkommen til Kystkonferansen. Vi er over to hundre i salen, og enda flere følger oss på nett."),
        (K, "Programmet står ved siden av bildet, og hvert innlegg kan dere finne igjen i opptaket etterpå."),
        (M, "En praktisk beskjed: Lunsjen står i kantina i første etasje klokka tolv.")]),
    ("Tareskogen kommer tilbake", [
        (K, "Først ut er Ola Dunk, som har fulgt tareskogen i fjorden i tolv år."),
        (O, "Takk. For tolv år siden var bunnen utenfor Elvebakken nesten bar. Kråkebollene hadde beitet ned alt."),
        (O, "I dag står tareskogen tett på sju av de ti feltene vi måler."),
        (O, "Det som snudde utviklingen, var at krabbene kom tilbake og tok kråkebollene."),
        (O, "Med taren kommer småfisken, og med småfisken kommer torsken."),
        (A, "Hvor sikre er dere på at det er krabbene, og ikke temperaturen?"),
        ("", "Kan du bruke mikrofonen?"),
        (A, "Unnskyld. Hvor sikre er dere på at det er krabbene, og ikke temperaturen i vannet?"),
        (O, "Ganske sikre. Feltene uten krabber er like varme, og der er bunnen fortsatt bar."),
        (O, "Tallene ligger åpent, så alle kan regne etter."),
        (P, "Jeg vil legge til at fiskerne i Šukkavika så endringen to år før oss."),
        (O, "Det stemmer, og det var de som ba oss begynne å måle."),
        (K, "Takk, Ola. Vi kommer tilbake til spørsmålene etter de neste innleggene.")]),
    ("Fiskerne som måler fjorden", [
        (K, "Neste innlegg er ved Per Šukka, om fiskerne som måler fjorden."),
        (P, "Vi har gitt tjue fiskere hver sin måler, som henger på garnet."),
        (P, "Hver gang garnet trekkes, får vi temperatur og saltinnhold fra dypet."),
        (P, "På ett år har vi fått flere målinger enn forskningsfartøyet klarer på ti."),
        (A, "Hvordan vet dere at målerne viser riktig?"),
        (P, "Vi sjekker dem mot forskningsfartøyet to ganger i året, og avviket er under en tidel grad."),
        (M, "Hva koster en måler?"),
        (P, "Rundt 6 800 kroner, og den varer i fem år."),
        (K, "Takk, Per. Tallene deres er allerede i bruk i undervisningen.")]),
    ("Undervisning på kaia", [
        (K, "Så til Anne Bjørk, som har flyttet undervisningen ut på kaia."),
        (A, "Studentene våre lærer mer av en dag på kaia enn av en uke i auditoriet."),
        (A, "I år har 24 studenter tatt prøver av tareskogen sammen med fiskerne."),
        (O, "Hva gjør dere når været er for dårlig?"),
        (A, "Da bruker vi opptakene fra i fjor, og drar ut dagen etter."),
        (P, "Kan elever fra videregående være med?"),
        (A, "Ja, fra høsten tar vi med to klasser fra Elvebakken videregående.")]),
    ("Spørsmål fra salen", [
        (K, "Da åpner vi for spørsmål fra salen. Vær så god, bakerst."),
        ("", "Når blir tallene fra målerne lagt ut for alle?"),
        (P, "De ligger ute nå, og oppdateres hver natt."),
        (K, "Vi har også fått et spørsmål på nett: Kan andre fjorder gjøre det samme?"),
        (O, "Ja. Oppskriften er åpen, og vi hjelper gjerne til."),
        (M, "Høgskolen setter av midler til to nye fjorder neste år."),
        (A, "Og vi tar gjerne imot studenter som vil skrive oppgave om det."),
        (K, "Takk for gode spørsmål.")]),
    ("Oppsummering", [
        (K, "Til slutt en kort oppsummering. Tareskogen er på vei tilbake, og vi vet mer om hvorfor."),
        (P, "Og takk til fiskerne som gjør målingene mulige."),
        (K, "Opptaket og teksten ligger ute i kveld. Takk for i dag, og vel hjem.")])]
LECTURE = [
    ("Innledning", [
        (K, "Velkommen til åpen forelesning. I kveld er det Anne Bjørk som tar oss med ut på fjorden."),
        (A, "Takk. Det er hyggelig å se så mange, også dere som følger med hjemmefra.")]),
    ("Fjorden før båtmotoren", [
        (A, "Vi begynner for tusen år siden."),
        (A, "Den som bodde ved Elvebakken, rodde til kirke, til marked og til fiske."),
        (A, "Fjorden var veien, og fjellet var stengselet."),
        (P, "Hvor lang tid tok det å ro til byen?"),
        (A, "Rundt seks timer i godt vær. Derfor reiste en sjelden.")]),
    ("Sildeårene", [
        (A, "Så til sildeårene på 1800-tallet."),
        (A, "På få år ble tre naust til førti, og folketallet doblet seg."),
        (O, "Tareskogen var like viktig som silda. Det var der yngelen vokste opp."),
        (A, "Det er riktig, og tangbrenningen tok hardt på den.")]),
    ("Spørsmål", [
        (K, "Vi har tid til et par spørsmål."),
        ("", "Finnes det bilder fra sildeårene?"),
        (A, "Ja, museet har over to hundre, og de ligger på nett."),
        (K, "Takk for i kveld.")])]
ALL_STAFF = [
    ("Velkommen", [
        (K, "Velkommen til allmøte. Vi har to saker i dag, og så tar vi spørsmål.")]),
    ("Biblioteket flytter", [
        (M, "Biblioteket flytter til første etasje i august."),
        (M, "Det blir stengt i tre uker mens bøkene flyttes."),
        (A, "Hva med studentene som har eksamen i august?"),
        (M, "Lesesalen holder åpent hele tiden, og bøker kan bestilles på nett.")]),
    ("Forskningsfartøyet på verksted", [
        (K, "Så til forskningsfartøyet."),
        (M, "Forskningsfartøyet skal på verksted i oktober og er borte i seks uker."),
        (O, "Da mister vi høstmålingene i tareskogen."),
        (P, "Fiskernes målere dekker det meste i mellomtiden."),
        (K, "Godt. Da legger vi toktet til november.")]),
    ("Spørsmål", [
        (K, "Er det andre spørsmål? Hvis ikke, takk for i dag.")])]
BOARD = [
    ("Godkjenning av innkalling", [
        (K, "Jeg ønsker velkommen til styremøte. Innkallingen er godkjent.")]),
    ("Budsjett 2027", [
        (K, "Første sak er budsjettet for 2027."),
        (M, "Vi legger fram et budsjett i balanse. Studenttallet øker med fire prosent."),
        (A, "Fakultetet ber om en ny stilling i marinbiologi."),
        (M, "Det er satt av 1,2 millioner kroner til stillingen."),
        (K, "Budsjettet er enstemmig vedtatt.")]),
    ("Måleprogrammet i tareskogen", [
        (K, "Så til måleprogrammet i tareskogen."),
        (O, "Vi ber om midler til å følge tareskogen i fem år til."),
        (M, "Det koster 900 000 kroner i året."),
        (P, "Studentene har stor nytte av programmet."),
        (K, "Styret bevilger midlene. Vedtaket er enstemmig.")]),
    ("Eventuelt", [
        (K, "Det er ikke meldt noe under eventuelt. Møtet er hevet.")])]
LAST_YEAR = [
    ("Velkommen", [
        (K, "Velkommen til årets Kystkonferanse.")]),
    ("Kråkeboller og bar bunn", [
        (O, "I fjor sto tareskogen på fire av ti felt. I år er det fem."),
        (A, "Det går sakte, men det går riktig vei."),
        (K, "Takk, begge to.")]),
    ("Avslutning", [
        (K, "Det var alt for i år. Vel hjem, alle sammen.")])]
NAME = "Høgskolen i Svaledal"
MEETINGS = [("Kystkonferansen", 3, CONFERENCE), ("Åpen forelesning: Fjorden gjennom tusen år", 10, LECTURE), ("Allmøte for ansatte", 24, ALL_STAFF), ("Høgskolestyret", 31, BOARD), ("Kystkonferansen", 400, LAST_YEAR)]
# Who sits where in the room that is filmed, for a room's setup.
SEATS = "".join(f'[[seat]]\nmic_id = "{i}"\nspeaker_name = "{n}"\ntitle_or_party = "{p}"\n' for i, n, p in [(2, O, "Førsteamanuensis"), (3, A, "Professor"), (4, P, "Stipendiat"), (5, M, "Direktør")])
LONG = 360  # seconds of recording, enough for the longest of them


def record(file, picture=None):
    """Ten minutes of the picture, or of a plain colour, with a murmur for sound."""
    seen = ["-loop", "1", "-framerate", "25", "-i", picture] if picture else ["-f", "lavfi", "-i", "gradients=size=1280x720:rate=25:c0=0x24406b:c1=0x7a94a8:speed=0.01"]
    subprocess.run(["ffmpeg", "-v", "error", *seen, "-f", "lavfi", "-i", "anoisesrc=color=brown:amplitude=0.05", "-t", str(LONG), "-c:v", "libx264", "-preset", "ultrafast", "-crf", "30", "-g", "50", "-pix_fmt", "yuv420p",
                    "-c:a", "aac", "-movflags", "+faststart", file], check=True)


def fill(folder, picture=None):
    """Five meetings that have been, in the database of an organisation that is already there."""
    now = int(time.time() * 1000); c = sqlite3.connect(f"{folder}/svale.db"); first = None
    for title, days, items in MEETINGS:
        began = now - days * 86400000; id = f"svaledal-{began}"; d = f"{folder}/meetings/{id}"; os.makedirs(d)
        if first: os.link(f"{first}/master-0.mp4", f"{d}/master-0.mp4")
        else: first = d; record(f"{d}/master-0.mp4", picture)
        at, agenda, lines = 2000, [], []
        for item, said in items:
            agenda.append({"title": item, "at_ms": max(0, at - 1500) if agenda else 0})
            for who, text in said: end = at + 2500 + len(text) * 60; lines.append((at, end, who, text)); at = end + 1800
        c.execute("INSERT INTO meetings(id,place,local,title,began,state,agenda,files,open,spans,master,ended_at,made_no,captions_ok_at) VALUES(?,1,?,?,?,'ended',?,'[]',0,?,1,?,0,?)",
                  (id, str(began), title, began, json.dumps(agenda), json.dumps([[0, 0, LONG * 1000]]), began + LONG * 1000, now if days > 5 else None))
        n = c.execute("SELECT n FROM meetings WHERE id=?", (id,)).fetchone()[0]
        for i, (start, end, who, text) in enumerate(lines):
            c.execute("INSERT INTO lines VALUES(?,?,?,?,?,?,?)", (id, i, start, end, who, text, text)); c.execute("INSERT INTO words(rowid,text,speaker) VALUES(?,?,?)", (n * 1000000 + i, text, who))
        c.execute("UPDATE meetings SET line_count=? WHERE id=?", (len(lines), id))
    c.commit(); c.close()


def main(folder, port="8765", picture=None):
    os.makedirs(folder, exist_ok=True)
    if not os.path.exists(f"{folder}/svale.db"):
        keys = subprocess.run([f"{BIN}/svale-relay", "add", "svaledal", NAME, "--data", folder], capture_output=True, text=True, check=True).stdout; open(f"{folder}/keys", "w").write(keys)
        fill(folder, picture)
    print(open(f"{folder}/keys").read(), flush=True); os.execv(f"{BIN}/svale-relay", ["svale-relay", "serve", "--data", folder, "--listen", f"127.0.0.1:{port}", "--media-ports", "19001-19003"])


if __name__ == "__main__": main(*sys.argv[1:])
