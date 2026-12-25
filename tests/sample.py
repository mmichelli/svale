#!/usr/bin/env python3
"""A server with believable meetings in it, to look at the pages with.

    tests/sample.py FOLDER [PORT] [PICTURE]     prints its address and keys, and runs until stopped

The meetings and the people in them are made up.  PICTURE is what the recordings show; without one it is a plain colour."""
import json, os, sqlite3, subprocess, sys, time
BIN = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "target/quick")
K, O, A, P, M = "Kari Nordmann", "Ola Dunk", "Anne Bjørk", "Per Šukka", "Marte Kirkerud"
COUNCIL = [
    ("Godkjenning av innkalling og saksliste", [
        (K, "Da setter jeg møtet. Er det merknader til innkalling eller saksliste?"),
        (P, "Ordfører, jeg ber om at saken om skoleveien behandles før reguleringssaken, siden flere foreldre har møtt opp."),
        (K, "Det tar vi til følge. Innkalling og saksliste er dermed godkjent.")]),
    ("Budsjett og økonomiplan 2027–2030", [
        (K, "Vi går til budsjett og økonomiplan. Kommunedirektøren har ordet først."),
        (M, "Takk, ordfører. Vi legger frem et budsjett i balanse, men handlingsrommet er mindre enn i fjor."),
        (M, "Lønns- og prisveksten spiser opp det meste av inntektsøkningen."),
        (M, "Vi foreslår å sette av 3,2 millioner kroner til vedlikehold av skolebygg."),
        (A, "Høyre støtter hovedlinjene, men vi vil ikke øke eiendomsskatten."),
        (A, "Vi foreslår i stedet å utsette rehabiliteringen av rådhuset med ett år."),
        (O, "Arbeiderpartiet mener vedlikeholdet er for lavt. Taket på Elvebakken skole har lekket siden i vår."),
        ("", "Kan representanten bruke mikrofonen?"),
        (O, "Unnskyld. Taket på Elvebakken skole har lekket siden i vår, og det blir dyrere for hvert år vi venter."),
        (O, "Vi foreslår å øke posten til 4,5 millioner kroner."),
        (P, "Jeg vil minne om at tilskuddet til samisk språkopplæring må videreføres på samme nivå."),
        (M, "Det ligger inne i forslaget, uendret fra i år."),
        (K, "Da voterer vi. Forslaget fra Arbeiderpartiet settes opp mot kommunedirektørens innstilling."),
        (K, "Innstillingen er vedtatt med 14 mot 9 stemmer.")]),
    ("Ny skolevei ved Elvebakken", [
        (K, "Neste sak er ny skolevei ved Elvebakken."),
        (P, "Skoleveien er det foreldrene ringer om. Barna går langs fylkesveien uten fortau."),
        (P, "Fortau på strekningen fra Elvebakken til skolen må komme først."),
        (A, "Vi er enige i behovet, men fylkeskommunen eier veien og må ta sin del av regningen."),
        (O, "Vi kan ikke vente på fylket. Kommunen bør forskuttere fortauet og kreve pengene tilbake."),
        (M, "En forskuttering er mulig, men den må inn i investeringsbudsjettet for 2027."),
        (P, "Kan vi få belysning på hele strekningen i samme omgang?"),
        (M, "Belysningen er med i kostnadsoverslaget, som er på 6,8 millioner kroner."),
        (K, "Forslaget om å forskuttere fortauet er enstemmig vedtatt.")]),
    ("Regulering av Sentrumsgata 14", [
        (K, "Så går vi til regulering av Sentrumsgata 14."),
        (A, "Planen gir 24 nye leiligheter midt i sentrum, og det trenger vi."),
        (O, "Fem etasjer er for høyt mot den gamle trehusbebyggelsen. Vi foreslår fire."),
        (P, "Naboene har også bedt om at gangveien til elva holdes åpen."),
        (M, "Gangveien er sikret i bestemmelsene, punkt 4.2."),
        (A, "Vi kan gå med på fire etasjer mot gata dersom femte etasje trekkes inn."),
        (K, "Planen er vedtatt med den endringen, mot 3 stemmer.")]),
    ("Interpellasjon om svømmehallen", [
        (K, "Da er vi kommet til interpellasjonen om svømmehallen. Ola Dunk, vær så god."),
        (O, "Svømmehallen har vært stengt siden februar. Når kan elevene få svømmeundervisning igjen?"),
        (K, "Renseanlegget i svømmehallen må skiftes, og delene er bestilt."),
        (K, "Etter planen åpner svømmehallen igjen til skolestart i august."),
        (O, "Hva gjør kommunen for elevene i mellomtiden?"),
        (M, "Fra april kjører vi femteklassingene til bassenget i nabokommunen én dag i uka."),
        (A, "Vi ber om at kostnaden ved stengingen legges frem for formannskapet."),
        (K, "Det er notert. Interpellasjonen er dermed besvart.")]),
    ("Referatsaker", [
        (K, "Til slutt referatsakene. Er det merknader?"),
        (P, "Bare en takk til de frivillige som ryddet stranda ved Elvebakken i helga."),
        (K, "Det slutter vi oss til. Da er møtet hevet. Takk for i kveld.")])]
BOARD = [
    ("Godkjenning av protokoll", [
        (K, "Velkommen til formannskapet. Protokollen fra forrige møte er sendt ut. Er den godkjent?"),
        (A, "Ingen merknader fra oss.")]),
    ("Tertialrapport 2", [
        (K, "Da går vi til tertialrapporten."),
        (M, "Rapporten viser et merforbruk på 1,9 millioner kroner, i hovedsak innen helse og omsorg."),
        (O, "Hvor mye av dette skyldes vikarbruk i sommer?"),
        (M, "Om lag halvparten. Resten er økte strømutgifter."),
        (K, "Rapporten tas til orientering.")]),
    ("Nytt renseanlegg i svømmehallen", [
        (K, "Neste sak gjelder svømmehallen."),
        (M, "Renseanlegget i svømmehallen er fra 1987 og kan ikke repareres. Et nytt koster 2,4 millioner kroner."),
        (P, "Kan vi søke spillemidler til svømmehallen?"),
        (M, "Ja, men svaret kommer først til våren. Vi anbefaler å bestille nå."),
        (K, "Formannskapet bevilger 2,4 millioner kroner til nytt renseanlegg. Det er enstemmig.")]),
    ("Eventuelt", [
        (K, "Er det noe under eventuelt? Hvis ikke, er møtet hevet.")])]
PLANNING = [
    ("Godkjenning av innkalling", [
        (A, "Jeg ønsker velkommen til utvalg for plan og miljø. Innkallingen er godkjent.")]),
    ("Regulering av Sentrumsgata 14, første gangs behandling", [
        (A, "Vi starter med reguleringsplanen for Sentrumsgata 14."),
        (O, "Høyden må vurderes mot trehusene i gata. Fem etasjer blir ruvende."),
        (P, "Vi må også sikre gangveien ned til elva."),
        (A, "Planen legges ut til offentlig ettersyn med de merknadene.")]),
    ("Dispensasjon for naust ved Elvebakken", [
        (A, "Så til søknaden om dispensasjon for naust ved Elvebakken."),
        (P, "Naustet ligger i strandsonen, men erstatter et som sto der fra før."),
        (O, "Da kan vi gi dispensasjon på vilkår av at størrelsen ikke økes."),
        (A, "Dispensasjonen er gitt.")]),
    ("Orienteringer", [
        (A, "Til orientering: parkeringen ved svømmehallen blir stengt mens renseanlegget skiftes.")])]
EARLIER = [
    ("Godkjenning av innkalling og saksliste", [
        (K, "Da setter jeg møtet. Innkalling og saksliste er godkjent.")]),
    ("Kommunedelplan for oppvekst", [
        (K, "Første sak er kommunedelplan for oppvekst."),
        (O, "Planen må si tydelig at alle barn skal lære å svømme før sjuende trinn."),
        (A, "Det er vi enige i, og da må svømmehallen være åpen hele skoleåret."),
        (M, "Vi tar det inn i planens kapittel 3."),
        (K, "Planen er enstemmig vedtatt med det tillegget.")]),
    ("Gatelys i boligfeltene", [
        (K, "Så til gatelys i boligfeltene."),
        (P, "Lysene i Bakkeveien har vært mørke siden oktober."),
        (M, "De skiftes til LED i løpet av neste måned."),
        (K, "Saken tas til orientering.")]),
    ("Referatsaker", [
        (K, "Det er ingen referatsaker, så møtet er hevet.")])]
LAST_YEAR = [
    ("Godkjenning av innkalling og saksliste", [
        (K, "Velkommen til årets siste kommunestyremøte. Innkalling og saksliste er godkjent.")]),
    ("Budsjett 2026", [
        (K, "Vi går rett til budsjettet for 2026."),
        (A, "Høyre foreslår å holde eiendomsskatten uendret."),
        (O, "Arbeiderpartiet foreslår to nye lærerstillinger ved Elvebakken skole."),
        (K, "Budsjettet er vedtatt med 13 mot 10 stemmer.")]),
    ("Referatsaker", [
        (K, "Det er ingen merknader til referatsakene. God jul, alle sammen.")])]
MEETINGS = [("Kommunestyret", 3, COUNCIL), ("Formannskapet", 10, BOARD), ("Utvalg for plan og miljø", 24, PLANNING), ("Kommunestyret", 31, EARLIER), ("Kommunestyret", 400, LAST_YEAR)]
LONG = 600  # seconds of recording, enough for the longest of them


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
        keys = subprocess.run([f"{BIN}/svale-relay", "add", "svaledal", "Svaledal kommune", "--data", folder], capture_output=True, text=True, check=True).stdout; open(f"{folder}/keys", "w").write(keys)
        fill(folder, picture)
    print(open(f"{folder}/keys").read(), flush=True); os.execv(f"{BIN}/svale-relay", ["svale-relay", "serve", "--data", folder, "--listen", f"127.0.0.1:{port}", "--media-ports", "19001-19003"])


if __name__ == "__main__": main(*sys.argv[1:])
