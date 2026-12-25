#!/usr/bin/env python3
"""Writes Svale's website into site/:  python3 web/build.py

Every page in English and Norwegian, from one description each.  The drawings come from web/draw.py and
the pictures of Svale itself from scripts/site-pictures.py.  Only what has been tried is said to work."""
import os

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.join(HERE, "..", "site")
SITE = "https://svale.michelli.no"
V = "1"  # bump when style.css or a picture changes, so browsers fetch them again

SLUG = {"en": {"home": "", "uses": "uses/", "room": "room/", "watch": "watch/", "captions": "captions/", "closed": "closed-sessions/", "look": "look/", "assistant": "assistant/",
               "guide": "guide/", "setup": "setup/", "private": "privacy/", "faq": "questions/"},
        "nb": {"home": "no/", "uses": "no/bruk/", "room": "no/salen/", "watch": "no/se-motet/", "captions": "no/teksting/", "closed": "no/lukket-mote/", "look": "no/utseende/", "assistant": "no/assistent/",
               "guide": "no/veiledning/", "setup": "no/oppsett/", "private": "no/personvern/", "faq": "no/sporsmal/"}}
NAV = {"en": [("uses", "What it's for"), ("guide", "Guide"), ("assistant", "Assistant"), ("private", "Privacy"), ("faq", "Questions")],
       "nb": [("uses", "Bruk"), ("guide", "Veiledning"), ("assistant", "Assistent"), ("private", "Personvern"), ("faq", "Spørsmål")]}
JOBS = ("room", "watch", "captions", "closed", "look", "assistant")
JOB = {"en": {"room": ("Run the meeting, not the broadcast", "Three keys, the same all evening, and a window that says whether the room is on air."),
              "watch": ("Find the part that is about you", "Go straight to one item, search everything that was said, and share the moment."),
              "captions": ("Captions that are right", "Written in the chamber while people speak. Afterwards you listen, correct, and say that it is checked."),
              "closed": ("Closed sessions stay closed", "One key, and no picture, sound or text leaves the room. Nothing is recorded."),
              "look": ("The municipality's own pages", "Your logo, your colour and your words, on the pages and in the video."),
              "assistant": ("Let an assistant help", "An assistant can keep the timetable, correct captions and set Svale up, with a key that allows only that.")},
       "nb": {"room": ("Led møtet, ikke sendingen", "Tre taster, de samme hele kvelden, og et vindu som sier om salen er på lufta."),
              "watch": ("Finn den delen som gjelder deg", "Gå rett til én sak, søk i alt som ble sagt, og del øyeblikket."),
              "captions": ("Teksting som stemmer", "Skrevet i salen mens folk snakker. Etterpå lytter du, retter og sier at den er kontrollert."),
              "closed": ("Lukkede møter forblir lukket", "Én tast, og verken bilde, lyd eller tekst forlater salen. Ingenting blir tatt opp."),
              "look": ("Kommunens egne sider", "Deres logo, deres farge og deres ord, på sidene og i videoen."),
              "assistant": ("La en assistent hjelpe til", "En assistent kan holde møteplanen, rette teksting og sette opp Svale, med en nøkkel som bare tillater det.")}}
META = {
    "en": {"home": ("Svale: the council meeting, out to everyone", "Svale sends a council meeting out from the chamber with captions, and keeps it so that people find the item they care about. On the municipality's own server."),
           "uses": ("What Svale is for", "Six things Svale does for the clerk, the residents and the one who looks after the computers, and where it is the wrong tool."),
           "room": ("Run the meeting, not the broadcast – Svale", "Three keys, the same all through the meeting, and a window that says in large letters whether the room is on air."),
           "watch": ("Find the part of the meeting that is about you – Svale", "Residents go straight to one agenda item, search everything that was said, and share a link to the moment."),
           "captions": ("Captions that are right – Svale", "Captions are written in the chamber while people speak. Afterwards the clerk listens, corrects, and says that they are checked."),
           "closed": ("Closed sessions stay closed – Svale", "One key closes the meeting: no picture, sound or text leaves the room, and nothing is recorded."),
           "look": ("The municipality's own pages – Svale", "The municipality's logo, colour and words, on the public pages and in the video."),
           "assistant": ("Let an assistant help – Svale", "Connect an assistant to Svale's server or to the chamber, with a key that allows only what you choose."),
           "guide": ("A meeting from start to finish – Svale", "What the clerk does before, during and after a meeting, with every key."),
           "setup": ("Set Svale up", "What you need, the server, the computer in the chamber, and how an assistant can do most of it."),
           "private": ("What Svale keeps, and where", "Recordings and text are on the municipality's own computers. Those who watch need no account, and are not tracked."),
           "faq": ("Questions about Svale", "Is it ready, what does it need, how many can watch, and what happens when the line goes down.")},
    "nb": {"home": ("Svale: kommunestyremøtet, ut til alle", "Svale sender møtet ut fra salen med teksting, og tar vare på det slik at folk finner saken de bryr seg om. På kommunens egen server."),
           "uses": ("Dette er Svale til", "Seks ting Svale gjør for møtesekretæren, innbyggerne og den som passer på maskinene, og hvor det er feil verktøy."),
           "room": ("Led møtet, ikke sendingen – Svale", "Tre taster, de samme gjennom hele møtet, og et vindu som sier med store bokstaver om salen er på lufta."),
           "watch": ("Finn den delen av møtet som gjelder deg – Svale", "Innbyggerne går rett til én sak, søker i alt som ble sagt, og deler en lenke til øyeblikket."),
           "captions": ("Teksting som stemmer – Svale", "Tekstingen skrives i salen mens folk snakker. Etterpå lytter møtesekretæren, retter og sier at den er kontrollert."),
           "closed": ("Lukkede møter forblir lukket – Svale", "Én tast lukker møtet: verken bilde, lyd eller tekst forlater salen, og ingenting blir tatt opp."),
           "look": ("Kommunens egne sider – Svale", "Kommunens logo, farge og ord, på de åpne sidene og i videoen."),
           "assistant": ("La en assistent hjelpe til – Svale", "Koble en assistent til Svales server eller til salen, med en nøkkel som bare tillater det du velger."),
           "guide": ("Et møte fra start til slutt – Svale", "Det møtesekretæren gjør før, under og etter et møte, med alle tastene."),
           "setup": ("Sett opp Svale", "Det du trenger, serveren, maskinen i salen, og hvordan en assistent kan gjøre det meste."),
           "private": ("Hva Svale tar vare på, og hvor", "Opptak og tekst ligger på kommunens egne maskiner. De som ser på, trenger ingen konto og blir ikke sporet."),
           "faq": ("Spørsmål om Svale", "Er det klart, hva trengs, hvor mange kan se på, og hva skjer når linja faller ut.")},
}


def words(lang):
    return lambda en, nb: en if lang == "en" else nb


def url(lang, page):
    return "/" + SLUG[lang][page]


def keys(*names):
    return "+".join(f"<kbd>{k}</kbd>" for k in names)


# ---- The pieces. -----------------------------------------------------------

def head(lang, title, about, extra=""):
    return f"""<!doctype html>
<html lang="{lang}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
<meta name="description" content="{about}">
{extra}<meta name="theme-color" content="#E1EBF4" media="(prefers-color-scheme: light)">
<meta name="theme-color" content="#111827" media="(prefers-color-scheme: dark)">
<link rel="icon" href="/img/svale-mark.svg?v={V}" type="image/svg+xml">
<link rel="preload" href="/fonts/schibsted-grotesk.woff2" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="/style.css?v={V}">
</head>
"""


def shell(lang, page, body):
    t, other = words(lang), "nb" if lang == "en" else "en"
    title, about = META[lang][page]
    here = SITE + url(lang, page)

    def current(p):
        return ' aria-current="page"' if p == page else ""

    extra = f"""<link rel="canonical" href="{here}">
<link rel="alternate" hreflang="en" href="{SITE + url('en', page)}">
<link rel="alternate" hreflang="nb" href="{SITE + url('nb', page)}">
<link rel="alternate" hreflang="x-default" href="{SITE + url('en', page)}">
<meta property="og:type" content="website">
<meta property="og:site_name" content="Svale">
<meta property="og:locale" content="{t('en_GB', 'nb_NO')}">
<meta property="og:title" content="{title}">
<meta property="og:description" content="{about}">
<meta property="og:url" content="{here}">
"""
    pages = "".join(f'<a href="{url(lang, p)}"{current(p)}>{name}</a>' for p, name in NAV[lang])
    jobs = "".join(f'<li><a href="{url(lang, j)}">{JOB[lang][j][0]}</a></li>' for j in JOBS)
    more = "".join(f'<li><a href="{url(lang, p)}">{name}</a></li>' for p, name in NAV[lang][1:] + [("setup", t("Set it up", "Oppsett"))])
    return head(lang, title, about, extra) + f"""<body>
<a class="skip" href="#main">{t('To the text', 'Til innholdet')}</a>
<header class="bar">
  <a class="brand" href="{url(lang, 'home')}"{current('home')}><img src="/img/svale-mark.svg?v={V}" alt="" width="42" height="42"><span>Svale</span></a>
  <nav aria-label="{t('Pages', 'Sider')}">
    {pages}
    <a class="lang-switch" href="{url(other, page)}" hreflang="{other}" lang="{other}"><img class="flag" src="/img/flag-{'no' if lang == 'en' else 'gb'}.svg" alt="" width="22" height="16">{t('Norsk', 'English')}</a>
    <a class="nav-get" href="{url(lang, 'setup')}"{current('setup')}>{t('Set it up', 'Sett opp')}</a>
  </nav>
</header>

<main id="main">
{body.strip()}
</main>

<footer>
  <p class="motto">{t('The meeting, out to everyone.', 'Møtet, ut til alle.')}</p>
  <div class="footer-lists">
    <div><h2>{t('What Svale is for', 'Dette er Svale til')}</h2><ul>{jobs}</ul></div>
    <div><h2>Svale</h2><ul>{more}</ul></div>
    <div><h2>{t('Its sisters', 'Søstrene')}</h2><ul><li><a href="https://elg.michelli.no/{t('', 'no/')}">{t('Elg, for meeting notes', 'Elg, for møtenotater')}</a></li><li><a href="https://ravn.michelli.no/{t('', 'no/')}">{t('Ravn, for long transcripts', 'Ravn, for lange utskrifter')}</a></li></ul></div>
  </div>
  <p class="fine">{t('Svale is a hobby project from Norway. This site has no cookies and no tracking.', 'Svale er et hobbyprosjekt fra Norge. Nettstedet har ingen informasjonskapsler og ingen sporing.')}</p>
</footer>
</body>
</html>
"""


def scene(name, alt):
    src = f"/img/scene-{name}-%s.svg?v={V}"
    return f'<picture class="scene"><source srcset="{src % "evening"}" media="(prefers-color-scheme: dark)"><img src="{src % "day"}" alt="{alt}" width="1200" height="896"></picture>'


WINDOW = {"ready", "room", "shut"}  # the window in the chamber; the others are the server's pages
SIZE = {"plan": (2080, 1200), "room": (2560, 1600), "ready": (2560, 1600), "shut": (2560, 1600), "watch": (2560, 1800), "read": (2560, 2000), "correct": (2560, 1600), "look": (2080, 2080)}  # the others are 2080 by 1400, as scripts/site-pictures.py takes them


def shot(lang, name, eager=False):
    """A real picture of Svale, light or dark as the page is, and on a phone the narrow one."""
    ending = "no" if lang == "nb" else lang
    dark, phone = "(prefers-color-scheme: dark)", "(max-width: 40rem)"

    def src(window, look):
        return f"/img/app/{window}-{ending}-{look}.webp?v={V}"

    wide, high = SIZE.get(name, (2080, 1400))
    narrow = 'width="1280" height="1800"' if name in WINDOW else 'width="840" height="1500"'
    small = f'<source srcset="{src(name + "-narrow", "dark")}" media="{phone} and {dark}" {narrow}><source srcset="{src(name + "-narrow", "light")}" media="{phone}" {narrow}>'
    return (f'<figure class="shot"><picture>{small}<source srcset="{src(name, "dark")}" media="{dark}">'
            f'<img src="{src(name, "light")}" alt="{alts(lang)[name]}" width="{wide}" height="{high}"{"" if eager else " loading=lazy"}></picture></figure>')


def facts(items):
    return '<dl class="facts">' + "".join(f"<div><dt>{a}</dt><dd>{b}</dd></div>" for a, b in items) + "</dl>"


def rows(items):
    return '<ul class="rows">' + "".join(f"<li><h3>{a}</h3><p>{b}</p></li>" for a, b in items) + "</ul>"


def split(title, body):
    return f'<section class="split"><h2>{title}</h2>{body}</section>'


def step(part, title, items, picture=""):
    return f'<section class="step" id="{part}"><h2>{title}</h2><div class="does">' + "".join(f"<div><h3>{a}</h3><p>{b}</p></div>" for a, b in items) + f"</div>{picture}</section>"


def page_head(h1, lede, picture=""):
    return f'<section class="page-head{"" if picture else " plain"}"><div><h1>{h1}</h1><p class="lede">{lede}</p></div>{picture}</section>'


def job(text):
    return f'<p class="job">{text}</p>'


def more(lang, page, label, part=""):
    return f'<p class="more-link"><a href="{url(lang, page)}{part}">{label}</a></p>'


def entry(title, text, link, picture, flip=False):
    return f'<section class="entry{" flip" if flip else ""}"><div><h2>{title}</h2><p>{text}</p>{link}</div>{picture}</section>'


def closing(lang):
    t = words(lang)
    return f"""
<section class="get-it">
  <h2>{t("Try it with a practice meeting", "Prøv det med et øvingsmøte")}</h2>
  <p><a class="button" href="{url(lang, 'setup')}">{t("Set Svale up", "Sett opp Svale")}</a></p>
</section>"""


def not_yet(lang):
    return words(lang)("Svale has not yet been run in a real council chamber.", "Svale er ikke kjørt i en ekte kommunestyresal ennå.")


# ---- What the pictures show, for those who cannot see them. -----------------

def alts(lang):
    t = words(lang)
    return {
        "room": t("Svale's window in the chamber during a meeting: the word “Live” in large letters, who is speaking, the agenda with the item that is on, the captions as they come, and the buttons for live, recess, closed session and the next item.",
                  "Svales vindu i salen under et møte: ordet «Direkte» med store bokstaver, hvem som snakker, sakslisten med saken som behandles, tekstingen etter hvert som den kommer, og knappene for direkte, pause, lukket møte og neste sak."),
        "ready": t("The window before the meeting starts: the words “Not started”, the agenda, and a list with a tick for the picture, the sound, the captions and the server.",
                  "Vinduet før møtet starter: ordene «Ikke startet», sakslisten, og en liste med hake for bilde, lyd, teksting og tjener."),
        "shut": t("The window in a closed session: a lock and the words “Closed session” in large letters, and under them that nothing is sent, recorded or written down.",
                  "Vinduet i et lukket møte: en lås og ordene «Lukket møte» med store bokstaver, og under dem at ingenting sendes, tas opp eller skrives ned."),
        "watch": t("A meeting as the public sees it while it is on: the video, the line being said under it, and the agenda with the item that is on now.",
                   "Et møte slik publikum ser det mens det pågår: videoen, linjen som blir sagt, under den, og sakslisten med saken som behandles nå."),
        "read": t("A finished meeting: the recording with the agenda beside it as links into it, and under them the start of everything that was said, with names and times.",
                  "Et ferdig møte: opptaket med sakslisten ved siden av som lenker inn i det, og under dem begynnelsen på alt som ble sagt, med navn og tider."),
        "first": t("A municipality's first page: the next meeting with its time, its room and its agenda, a button that puts it in your calendar, and the field that searches everything that was said.",
                   "Kommunens forside: neste møte med tid, rom og saksliste, en knapp som legger det i kalenderen din, og feltet som søker i alt som er sagt."),
        "search": t("A search for “svømmehallen”: two agenda items with the word in them, and the lines where it was said, each with who said it, in which meeting and when.",
                    "Et søk etter «svømmehallen»: to saker med ordet i, og linjene der det ble sagt, hver med hvem som sa det, i hvilket møte og når."),
        "correct": t("The clerk's page for one meeting: the video and a button that approves the captions, beside the lines of the captions, each with its time, its speaker and a text that can be corrected.",
                  "Møtesekretærens side for ett møte: videoen og en knapp som godkjenner tekstingen, ved siden av linjene i tekstingen, hver med tid, taler og en tekst som kan rettes."),
        "plan": t("The timetable in the clerk's pages: four meetings that are to be, each with its time, its room and how many items are on its agenda.",
                  "Møteplanen i møtesekretærens sider: fire møter som skal holdes, hvert med tid, rom og hvor mange saker det har."),
        "look": t("The page for what the public sees: the municipality's colour, a field for its logo, and under them a preview of the public page with both.",
                  "Siden for det publikum ser: kommunens farge, et felt for logoen, og under dem en forhåndsvisning av den åpne siden med begge."),
        "connect": t("Connecting an assistant: a name for it and a list of what it may do, with approving captions and withdrawing meetings not ticked.",
                     "Koble til en assistent: et navn på den og en liste over hva den får gjøre, der godkjenning av teksting og tilbaketrekking av møter ikke er krysset av."),
    }


# ---- The pages. ------------------------------------------------------------

def home(lang):
    t = words(lang)
    home_alt = t("A swallow with headphones on stands on a wooden stool in a council chamber, one wing on a film camera. The camera's red lamp is lit, and it points at the chair's desk, "
                 "where a gavel, the agenda and a microphone are ready. Outside the window, a fjord under snowy mountains.",
                 "En svale med hodetelefoner står på en trekrakk i en kommunestyresal, med den ene vingen på et filmkamera. Den røde lampen på kameraet lyser, og det peker mot ordførerens bord, "
                 "der klubbe, saksliste og mikrofon ligger klare. Utenfor vinduet ligger en fjord under snødekte fjell.")
    closed_alt = closed_scene_alt(lang)
    return f"""
<section class="hero">
  <div>
    <h1>{t("The council meets. Everyone can follow.", "Kommunestyret møtes. Alle kan følge med.")}</h1>
    <p class="lede">{t("Svale sends the meeting out from the chamber with captions, and keeps it so that people find the item they care about. It runs on the municipality's own server.",
                       "Svale sender møtet ut fra salen med teksting, og tar vare på det slik at folk finner saken de bryr seg om. Det kjører på kommunens egen server.")}</p>
    <p class="get"><a class="button" href="{url(lang, 'setup')}">{t("Set it up", "Sett det opp")}</a><a href="{url(lang, 'guide')}">{t("See how a meeting goes", "Se hvordan et møte går")}</a></p>
    <p class="fine">{t("A hobby project.", "Et hobbyprosjekt.")} {not_yet(lang)}</p>
  </div>
  {scene("home", home_alt)}
</section>

<section class="watch">
  <h2 class="quote">{t("“Are we on air?”", "«Er vi på lufta?»")}</h2>
  {shot(lang, "room", True)}
  <p class="fine caption">{t("This is the window in the chamber. The meeting and the people in it are made up.", "Dette er vinduet i salen. Møtet og menneskene i det er funnet på.")}</p>
</section>

{split(t("Three keys, the same all evening", "Tre taster, de samme hele kvelden"), facts([
    (t("Live", "Direkte"), t(f"{keys('Ctrl', '1')} starts the broadcast, or goes on with it after a recess.", f"{keys('Ctrl', '1')} starter sendingen, eller fortsetter den etter en pause.")),
    (t("Recess", "Pause"), t(f"{keys('Ctrl', '2')} tells those who watch that the meeting is in recess.", f"{keys('Ctrl', '2')} forteller dem som ser på, at møtet har pause.")),
    (t("A closed session", "Lukket møte"), t(f"{keys('Ctrl', '3')}, and nothing leaves the room. Nothing is recorded.", f"{keys('Ctrl', '3')}, og ingenting forlater salen. Ingenting blir tatt opp.")),
    (t("The next item", "Neste sak"), t(f"{keys('Page Down')} moves on. The clicker for the slides sends the same key.", f"{keys('Page Down')} går videre. Klikkeren til lysbildene sender samme tast.")),
]) + more(lang, "room", t("The window in the chamber", "Vinduet i salen")))}

<section class="band night">
  <div class="inside entry">
    <div>
      <h2>{t("I only want the part about the school road.", "Jeg vil bare se det som handler om skoleveien.")}</h2>
      <p>{t("Every agenda item is a link into the recording, and every line that was said can be searched and played. A link takes others to the same moment.",
            "Hver sak er en lenke inn i opptaket, og hver linje som ble sagt, kan søkes opp og spilles av. En lenke tar andre til samme øyeblikk.")}</p>
      {more(lang, "watch", t("What residents get", "Dette får innbyggerne"))}
    </div>
    {shot(lang, "read")}
  </div>
</section>

{entry(t("The recording needs captions, and I have a day job.", "Opptaket må tekstes, og jeg har en jobb ved siden av."),
       t("The captions are already there when the meeting ends. You listen where it matters, correct a name once for the whole meeting, and say that it is checked.",
         "Tekstingen er der allerede når møtet er slutt. Du lytter der det teller, retter et navn én gang for hele møtet, og sier at den er kontrollert."),
       more(lang, "captions", t("Captions and corrections", "Teksting og rettelser")), shot(lang, "correct"))}

<section class="band meadow">
  <div class="inside entry flip">
    <div>
      <h2>{t("This item is not for the public.", "Denne saken er ikke for offentligheten.")}</h2>
      <p>{t("One key closes the meeting. The window says so only once it is true, and from then on the chamber's computer sends nothing and records nothing.",
            "Én tast lukker møtet. Vinduet sier det først når det er sant, og fra da av sender maskinen i salen ingenting og tar ikke opp noe.")}</p>
      {more(lang, "closed", t("How a closed session works", "Slik virker et lukket møte"))}
    </div>
    {scene("closed", closed_alt)}
  </div>
</section>

{entry(t("It should look like ours.", "Det skal se ut som vårt."),
       t("Add the municipality's logo and choose one colour. Svale works out the rest so that everything can be read, on the pages and behind the speaker's name in the video.",
         "Legg inn kommunens logo og velg én farge. Svale regner ut resten slik at alt kan leses, på sidene og bak talerens navn i videoen."),
       more(lang, "look", t("Logo, colour and words", "Logo, farge og ord")), shot(lang, "look"))}

{entry(t("Could the assistant do that?", "Kan assistenten gjøre det?"),
       t("Give an assistant a key that allows only what you choose: keeping the timetable, say, or correcting captions. It can never put the room on air.",
         "Gi en assistent en nøkkel som bare tillater det du velger: å holde møteplanen, for eksempel, eller å rette teksting. Den kan aldri sette salen på lufta."),
       more(lang, "assistant", t("Connect an assistant", "Koble til en assistent")), shot(lang, "connect"), True)}

{split(t("Made to be left alone", "Laget for å stå i fred"), facts([
    (t("The line can go down", "Linja kan falle ut"), t("The meeting is recorded in the chamber whatever happens to the server. What is missing is sent when the line is back.",
                                                     "Møtet tas opp i salen uansett hva som skjer med serveren. Det som mangler, sendes når linja er tilbake.")),
    (t("Your own server", "Deres egen server"), t("Video, text and timetable are on a computer the municipality controls. No other service is involved.",
                                                 "Video, tekst og møteplan ligger på en maskin kommunen har hånd om. Ingen andre tjenester er med.")),
    (t("Ordinary files", "Vanlige filer"), t("One command hands over everything as video, caption and text files that any program can open.",
                                            "Én kommando leverer alt som video-, tekstings- og tekstfiler som alle programmer kan åpne.")),
    (t("Nothing to open in the building", "Ingenting å åpne i huset"), t("It is always the chamber that calls the server, so the town hall's network needs no opening from outside.",
                                                                        "Det er alltid salen som ringer opp serveren, så rådhusets nett trenger ingen åpning utenfra.")),
]) + more(lang, "faq", t("Questions people ask first", "Det folk spør om først")))}
{closing(lang)}"""


def closed_scene_alt(lang):
    return words(lang)("The council chamber in a closed session. A cloth hangs over the camera, the ring on the microphone is dark, and the swallow has its headphones round its neck and its eyes shut.",
                       "Kommunestyresalen under et lukket møte. Et klede henger over kameraet, ringen på mikrofonen er mørk, og svalen har hodetelefonene rundt halsen og øynene lukket.")


def uses(lang):
    t = words(lang)
    cards = "".join(f'<li><a href="{url(lang, j)}"><h2>{JOB[lang][j][0]}</h2><p>{JOB[lang][j][1]}</p></a></li>' for j in JOBS)
    return f"""
{page_head(t("What Svale is for", "Dette er Svale til"), t("A council meeting has a clerk who runs it, residents who want one part of it, and somebody who has to keep the computers going. Svale is made for all three.",
                                                            "Et kommunestyremøte har en møtesekretær som holder i det, innbyggere som vil ha én del av det, og noen som må holde maskinene i gang. Svale er laget for alle tre."))}
<ul class="jobs">{cards}</ul>
{split(t("Where it is the wrong tool", "Der det er feil verktøy"), rows([
    (t("Members who take part from home", "Medlemmer som deltar hjemmefra"), t("Svale sends out what the room's cameras and microphones give it. It is not a video meeting.", "Svale sender ut det kameraene og mikrofonene i salen gir. Det er ikke et videomøte.")),
    (t("Voting and the speakers' list", "Votering og talerliste"), t("Svale shows who is speaking and which item is on. It does not count votes or keep the list of speakers.", "Svale viser hvem som snakker og hvilken sak som behandles. Det teller ikke stemmer og fører ikke talerliste.")),
    (t("Minutes with legal weight", "Protokoll med rettslig vekt"), t("The text is written by a machine and corrected by a person. It helps the one who writes the minutes, and is not the minutes.", "Teksten er skrevet av en maskin og rettet av et menneske. Den hjelper den som skriver protokollen, men er ikke protokollen.")),
    (t("A Mac or Windows computer in the chamber", "Mac eller Windows i salen"), t("The program in the chamber runs on Linux today. Those who watch can use anything with a browser.", "Programmet i salen går på Linux i dag. De som ser på, kan bruke hva som helst med en nettleser.")),
]))}
{closing(lang)}"""


def room(lang):
    t = words(lang)
    return f"""
{page_head(JOB[lang]["room"][0], t("You start the broadcast with one key. After that the window tells you one thing in large letters: whether the room is on air.",
                                   "Du starter sendingen med én tast. Etter det forteller vinduet deg én ting med store bokstaver: om salen er på lufta."), shot(lang, "room", True))}
{job(t("When the meeting starts, I want the broadcast to look after itself, so that I can follow the meeting and never send out what should be closed.",
       "Når møtet starter, vil jeg at sendingen skal passe seg selv, så jeg kan følge møtet og aldri sende ut det som skal være lukket."))}
{split(t("What the public gets", "Det publikum får"), facts([
    (t("Live", "Direkte"), t(f"{keys('Ctrl', '1')} starts the broadcast and the recording, or goes on after a recess.", f"{keys('Ctrl', '1')} starter sendingen og opptaket, eller fortsetter etter en pause.")),
    (t("Recess", "Pause"), t(f"{keys('Ctrl', '2')} shows a still picture that says the meeting is in recess. The room is not heard.", f"{keys('Ctrl', '2')} viser et stillbilde som sier at møtet har pause. Salen høres ikke.")),
    (t("A closed session", "Lukket møte"), t(f"{keys('Ctrl', '3')} stops everything that leaves the room. <a href=\"{url(lang, 'closed')}\">More about closed sessions</a>", f"{keys('Ctrl', '3')} stopper alt som forlater salen. <a href=\"{url(lang, 'closed')}\">Mer om lukkede møter</a>")),
    (t("The same keys every time", "De samme tastene hver gang"), t("They do not change with what is on the screen, so you can find them after a month away.", "De endrer seg ikke med det som står på skjermen, så du finner dem igjen etter en måned borte.")),
]))}
{split(t("The agenda keeps up", "Sakslisten følger med"), facts([
    (t("The next item", "Neste sak"), t(f"{keys('Page Down')} moves on and {keys('Page Up')} goes back. A clicker for slides sends the same keys.", f"{keys('Page Down')} går videre og {keys('Page Up')} går tilbake. En klikker for lysbilder sender de samme tastene.")),
    (t("Out of order", "I en annen rekkefølge"), t(f"{keys('Ctrl', 'G')} goes to any item. {keys('Ctrl', 'Z')} takes back a change you did not mean.", f"{keys('Ctrl', 'G')} går til en hvilken som helst sak. {keys('Ctrl', 'Z')} angrer et bytte du ikke mente.")),
    (t("A new item in the middle", "En ny sak midt i møtet"), t(f"{keys('Ctrl', 'E')} changes the agenda while the meeting goes on. Items that keep their name keep their time.", f"{keys('Ctrl', 'E')} endrer sakslisten mens møtet går. Saker som beholder navnet, beholder tiden.")),
    (t("What it is for", "Hva det er godt for"), t("Those who watch see which item is on, and the recording gets a link to the start of each one.", "De som ser på, ser hvilken sak som behandles, og opptaket får en lenke til starten av hver sak.")),
]))}
{split(t("Who is speaking", "Hvem som snakker"), facts([
    (t("The seats know", "Plassene vet det"), t("Each microphone has a name and a party in the room's setup. When it opens, the name is put on the picture.", "Hver mikrofon har et navn og et parti i oppsettet av salen. Når den åpnes, kommer navnet på bildet.")),
    (t("By hand", "For hånd"), t(f"{keys('Ctrl', 'T')}, a few letters of the name, and Enter.", f"{keys('Ctrl', 'T')}, noen bokstaver av navnet, og Enter.")),
    (t("The camera can turn", "Kameraet kan snu seg"), t("A camera that can be steered goes to the place you have saved for that seat.", "Et kamera som kan styres, går til plassen du har lagret for den stolen.")),
    (t("Not tried in a real room", "Ikke prøvd i en ekte sal"), t("Microphone systems and cameras that turn have only been tried with made-up signals so far.", "Mikrofonanlegg og kameraer som snur seg, er bare prøvd med oppdiktede signaler så langt.")),
]))}
{split(t("Before the meeting", "Før møtet"), facts([
    (t("Get ready", "Gjør klart"), t(f"{keys('Ctrl', 'Enter')} takes the next meeting from the timetable, with its agenda.", f"{keys('Ctrl', 'Enter')} henter neste møte fra møteplanen, med sakslisten.")),
    (t("Check", "Sjekk"), t(f"{keys('F5')} goes through cameras, sound, speech model and server, and says what is wrong in plain words.", f"{keys('F5')} går gjennom kameraer, lyd, talemodell og server, og sier med vanlige ord hva som er galt.")),
    (t("Practise", "Øv"), t("A practice runs as a meeting does. Nobody outside sees it, and nothing is kept.", "En øvelse går som et møte. Ingen utenfor ser den, og ingenting blir tatt vare på.")),
]) + shot(lang, "ready"))}
{closing(lang)}"""


def watch(lang):
    t = words(lang)
    return f"""
{page_head(JOB[lang]["watch"][0], t("Few people watch a whole council meeting. Most care about one item: a school, a road, a building plan.",
                                    "Få ser et helt kommunestyremøte. De fleste bryr seg om én sak: en skole, en vei, en reguleringsplan."), shot(lang, "read", True))}
{job(t("When something that affects me is decided, I want to go straight to that part and hear what was said, without sitting through five hours.",
       "Når noe som angår meg blir bestemt, vil jeg gå rett til den delen og høre hva som ble sagt, uten å sitte gjennom fem timer."))}
{split(t("While the meeting is on", "Mens møtet pågår"), facts([
    (t("Video with captions", "Video med teksting"), t("The line being said is under the picture, with the name of the speaker when the room knows it.", "Linjen som blir sagt, står under bildet, med navnet på taleren når salen vet det.")),
    (t("Which item is on", "Hvilken sak som behandles"), t("The agenda is beside the video, with the item that is on now marked.", "Sakslisten står ved siden av videoen, med saken som behandles nå, markert.")),
    (t("Plain words about what is happening", "Vanlige ord om hva som skjer"), t("Not started, in recess, closed, ended: the page says which, and goes on by itself when the meeting does.", "Ikke startet, pause, lukket, avsluttet: siden sier hvilken, og fortsetter av seg selv når møtet gjør det.")),
    (t("Nothing to install", "Ingenting å installere"), t("An ordinary web page, on a phone too. No account and no app.", "En vanlig nettside, også på mobilen. Ingen konto og ingen app.")),
]) + shot(lang, "watch"))}
{split(t("Afterwards", "Etterpå"), facts([
    (t("Straight to the item", "Rett til saken"), t("Each agenda item is a link to where it began in the recording.", "Hver sak er en lenke til der den begynte i opptaket.")),
    (t("Everything that was said", "Alt som ble sagt"), t("Under the video, with names and times. Press a line and the recording plays from there.", "Under videoen, med navn og tider. Trykk på en linje, og opptaket spiller derfra.")),
    (t("A link to the moment", "En lenke til øyeblikket"), t("Copy a link that opens the meeting at the second you are at.", "Kopier en lenke som åpner møtet på sekundet du er på.")),
    (t("Take it with you", "Ta det med deg"), t("Download what was said as a text file, and the whole recording as one MP4 file.", "Last ned det som ble sagt, som en tekstfil, og hele opptaket som én MP4-fil.")),
]))}
{split(t("Search", "Søk"), f'<div class="prose"><p>{t("One search field covers every meeting the municipality has published. Each hit is a line somebody said, with who, in which meeting and when, and it opens the recording there.", "Ett søkefelt dekker alle møtene kommunen har lagt ut. Hvert treff er en linje noen sa, med hvem, i hvilket møte og når, og det åpner opptaket der.")}</p></div>' + shot(lang, "search"))}
{split(t("What is coming", "Det som kommer"), facts([
    (t("The timetable", "Møteplanen"), t("The first page shows the meetings that are to be, with time, room and agenda.", "Forsiden viser møtene som skal holdes, med tid, rom og saksliste.")),
    (t("In your own calendar", "I din egen kalender"), t("Subscribe to the timetable, and a new or moved meeting shows up in your calendar.", "Abonner på møteplanen, så dukker et nytt eller flyttet møte opp i kalenderen din.")),
    (t("Share one meeting", "Del ett møte"), t("Each planned meeting has a link of its own to send to a neighbour.", "Hvert planlagte møte har sin egen lenke som kan sendes til en nabo.")),
]) + shot(lang, "first"))}
{split(t("When the text is wrong", "Når teksten er feil"), f'<div class="prose"><p>{t("The captions are written by a machine, and the page says so until a person has checked them. Anyone can press a line and suggest what it should say. Nothing changes until the municipality has accepted the suggestion.", "Tekstingen er skrevet av en maskin, og siden sier det helt til et menneske har kontrollert den. Alle kan trykke på en linje og foreslå hva det skal stå. Ingenting blir endret før kommunen har godtatt forslaget.")}</p><p>{t("The pages are in Bokmål, Nynorsk and English.", "Sidene finnes på bokmål, nynorsk og engelsk.")}</p></div>')}
{closing(lang)}"""


def captions(lang):
    t = words(lang)
    return f"""
{page_head(JOB[lang]["captions"][0], t("The computer in the chamber writes the captions while people speak. Afterwards you listen, correct, and say that they have been checked.",
                                       "Maskinen i salen skriver tekstingen mens folk snakker. Etterpå lytter du, retter og sier at den er kontrollert."), shot(lang, "correct", True))}
{job(t("When the meeting is over, I want captions I can stand behind without giving up an evening, because a recording that stays up has to be captioned.",
       "Når møtet er over, vil jeg ha en teksting jeg kan stå inne for uten å bruke en hel kveld, for et opptak som blir liggende, må tekstes."))}
{split(t("While people speak", "Mens folk snakker"), facts([
    (t("Written in the chamber", "Skrevet i salen"), t("The speech model runs on the chamber's own computer. The sound is not sent to any service.", "Talemodellen går på salens egen maskin. Lyden sendes ikke til noen tjeneste.")),
    (t("Made for Norwegian", "Laget for norsk"), t("The model is NB-Whisper, from the National Library of Norway.", "Modellen er NB-Whisper, fra Nasjonalbiblioteket.")),
    (t("Your names and places", "Deres navn og steder"), t("A word list for the municipality, and one for each meeting, tells it how Elvebakken and the members' names are spelled.", "En ordliste for kommunen, og én for hvert møte, forteller den hvordan Elvebakken og medlemmenes navn skrives.")),
    (t("It makes mistakes", "Den gjør feil"), t("Names most of all, and where several speak at once. We have not measured how often in a real chamber.", "Mest i navn, og der flere snakker samtidig. Vi har ikke målt hvor ofte i en ekte sal.")),
]))}
{split(t("Afterwards", "Etterpå"), facts([
    (t("Listen where it matters", "Lytt der det teller"), t("The video is beside the text. Press a line to hear it, and write what was really said.", "Videoen står ved siden av teksten. Trykk på en linje for å høre den, og skriv det som faktisk ble sagt.")),
    (t("A name once", "Et navn én gang"), t("Replace a word in the whole meeting in one go, after seeing which lines it is in.", "Bytt et ord i hele møtet på én gang, etter å ha sett hvilke linjer det står i.")),
    (t("Who said it", "Hvem som sa det"), t("Change the speaker of a line when the room got it wrong.", "Endre taleren på en linje når salen tok feil.")),
    (t("What the machine heard is kept", "Det maskinen hørte, blir tatt vare på"), t("A correction never overwrites it, so you can see what was changed.", "En rettelse skriver aldri over det, så du kan se hva som er endret.")),
]))}
{split(t("Help from those who watch", "Hjelp fra dem som ser på"), f'<div class="prose"><p>{t("Residents can suggest a correction to a line. You see the suggestion beside what stands there now, hear the line, and accept or dismiss it. You can turn suggestions off.", "Innbyggerne kan foreslå en rettelse til en linje. Du ser forslaget ved siden av det som står der nå, hører linjen, og godtar eller avviser det. Du kan slå av forslag.")}</p></div>')}
{split(t("Say that it is checked", "Si at den er kontrollert"), facts([
    (t("Until then", "Fram til da"), t("The public page says that the text was made by a machine and has not been checked.", "Den åpne siden sier at teksten er laget av en maskin og ikke kontrollert.")),
    (t("Approved", "Godkjent"), t("One button, and the page says that the captions are approved. Only a person, or an assistant you have allowed it, can press it.", "Én knapp, og siden sier at tekstingen er godkjent. Bare et menneske, eller en assistent du har gitt lov, kan trykke på den.")),
    (t("Fourteen days", "Fjorten dager"), t("Norwegian rules give a public body 14 days to caption a recording that stays up. The list of meetings shows which ones are waiting.", "Norske regler gir offentlige virksomheter 14 dager på å tekste et opptak som blir liggende. Listen over møter viser hvilke som venter.")),
]))}
{split(t("When something should not be there", "Når noe ikke skal ligge ute"), rows([
    (t("Take out a passage", "Ta ut en del"), t("It goes from the video, the captions and the search at once. The municipality keeps the recording, so it can be put back.", "Den tas ut av video, teksting og søk samtidig. Kommunen beholder opptaket, så den kan settes inn igjen.")),
    (t("Withdraw the meeting", "Trekk tilbake møtet"), t("Video, captions and search hits go for everybody at once.", "Video, teksting og søketreff fjernes for alle med en gang.")),
]))}
{closing(lang)}"""


def closed(lang):
    t = words(lang)
    return f"""
{page_head(JOB[lang]["closed"][0], t("One key closes the meeting. From then on no picture, no sound and no text leaves the chamber's computer, and nothing is recorded.",
                                     "Én tast lukker møtet. Fra da av forlater verken bilde, lyd eller tekst maskinen i salen, og ingenting blir tatt opp."), scene("closed", closed_scene_alt(lang)))}
{job(t("When the council closes the doors, I want to be certain that the room is no longer heard, without having to trust that I pressed the right thing.",
       "Når kommunestyret lukker dørene, vil jeg være sikker på at salen ikke lenger høres, uten å måtte stole på at jeg trykket riktig."))}
{split(t("In the chamber", "I salen"), facts([
    (t("One key", "Én tast"), t(f"{keys('Ctrl', '3')}, at any time: before the meeting, in the middle of it, or in a recess.", f"{keys('Ctrl', '3')}, når som helst: før møtet, midt i det eller i en pause.")),
    (t("It says closed when it is", "Det sier lukket når det er det"), t("The window shows “Closed session” only once the broadcast and the recording have really stopped.", "Vinduet viser «Lukket møte» først når sendingen og opptaket faktisk har stoppet.")),
    (t("Only the clerk opens again", "Bare møtesekretæren åpner igjen"), t("Going back on air is done at the window in the room. No program and no assistant can do it.", "Å gå på lufta igjen gjøres ved vinduet i salen. Ingen programmer og ingen assistent kan gjøre det.")),
]) + shot(lang, "shut"))}
{split(t("For those who watch", "For dem som ser på"), f'<div class="prose"><p>{t("The page says that the meeting is closed, and the video is gone. When the meeting opens again, the page goes on by itself. In the recording, the closed part is simply not there.", "Siden sier at møtet er lukket, og videoen er borte. Når møtet åpnes igjen, fortsetter siden av seg selv. I opptaket finnes den lukkede delen rett og slett ikke.")}</p></div>')}
{split(t("How we know", "Hvordan vi vet det"), rows([
    (t("Written down and checked", "Skrevet ned og kontrollert"), t("The rule that nothing from a closed session is sent or recorded is written as a specification, and a program has gone through every order things can happen in.", "Regelen om at ingenting fra et lukket møte sendes eller tas opp, er skrevet som en spesifikasjon, og et program har gått gjennom alle rekkefølger ting kan skje i.")),
    (t("Tried with the real programs", "Prøvd med de ekte programmene"), t("A test runs a meeting with a closed session through the chamber and the server, and looks for what reached the server. Nothing does.", "En test kjører et møte med en lukket del gjennom salen og serveren, og ser etter hva som nådde serveren. Ingenting gjør det.")),
    (t("Not in a real room", "Ikke i en ekte sal"), not_yet(lang) + " " + t("A loudspeaker in the corridor, or a phone on the table, is outside what Svale can know about.", "En høyttaler i gangen, eller en telefon på bordet, er utenfor det Svale kan vite noe om.")),
]))}
{split(t("If something slipped out anyway", "Hvis noe slapp ut likevel"), f'<div class="prose"><p>{t("Somebody may say too much in an open meeting. Afterwards you can take that passage out of the video, the captions and the search, or withdraw the whole meeting.", "Noen kan si for mye i et åpent møte. Etterpå kan du ta den delen ut av video, teksting og søk, eller trekke tilbake hele møtet.")}</p>{more(lang, "captions", t("Taking out a passage", "Ta ut en del"))}</div>')}
{closing(lang)}"""


def look(lang):
    t = words(lang)
    return f"""
{page_head(JOB[lang]["look"][0], t("The pages people watch on should look like the municipality's, with its logo, its colour and its own words.",
                                   "Sidene folk ser møtet på, skal se ut som kommunens, med logoen, fargen og kommunens egne ord."), shot(lang, "look", True))}
{job(t("When we put our meetings out, I want them to look like ours, without hiring anybody to design it.", "Når vi legger ut møtene våre, vil jeg at de skal se ut som våre, uten å leie inn noen til å tegne det."))}
{split(t("On the pages", "På sidene"), facts([
    (t("A logo", "En logo"), t("A drawing or a picture file. It stands at the top of every page.", "En tegning eller en bildefil. Den står øverst på hver side.")),
    (t("One colour", "Én farge"), t("Choose it, and Svale works out the others so that text can be read against all of them, in light and dark.", "Velg den, så regner Svale ut de andre slik at tekst kan leses mot alle, i lyst og mørkt.")),
    (t("Your own words", "Deres egne ord"), t("Change any text on the public pages, in each language.", "Endre hvilken som helst tekst på de åpne sidene, på hvert språk.")),
    (t("See it first", "Se det først"), t("The preview shows the page with what you have chosen before you save.", "Forhåndsvisningen viser siden med det du har valgt, før du lagrer.")),
]))}
{split(t("In the video", "I videoen"), f'<div class="prose"><p>{t("The speaker’s name, and the screens for a recess and for before the meeting, take the municipality’s colour.", "Talerens navn, og skjermene for pause og for før møtet, får kommunens farge.")}</p></div>')}
{split(t("What the public gets", "Det publikum får"), rows([
    (t("Recordings, or only live", "Opptak, eller bare direkte"), t("Choose whether recording and text are published when a meeting is over. Without it, people can only watch live.", "Velg om opptak og tekst legges ut når et møte er over. Uten det kan folk bare se direkte.")),
    (t("How long", "Hvor lenge"), t("Set how many days a meeting is kept. Older ones are removed for good.", "Bestem hvor mange dager et møte tas vare på. Eldre møter fjernes for godt.")),
    (t("Suggestions", "Forslag"), t("Let the public suggest corrections to the text, or not.", "La publikum foreslå rettelser i teksten, eller la være.")),
]))}
{closing(lang)}"""


def assistant(lang):
    t = words(lang)
    events = "<code>meeting.started</code>, <code>meeting.ended</code>, <code>agenda.item</code>, <code>transcript.segment</code>, <code>captions.approved</code>, <code>suggestion.received</code>, <code>timetable.changed</code>"
    return f"""
{page_head(JOB[lang]["assistant"][0], t("Svale can be run by a person, or by an assistant such as Claude with a key that allows only what you choose.",
                                        "Svale kan styres av et menneske, eller av en assistent som Claude med en nøkkel som bare tillater det du velger."), shot(lang, "connect", True))}
{job(t("When the timetable changes or a name is wrong in forty places, I want to ask for it in a sentence and know that the assistant can do that and nothing else.",
       "Når møteplanen endres eller et navn er feil førti steder, vil jeg be om det i en setning og vite at assistenten kan det og ingenting annet."))}
{split(t("On the server", "På serveren"), facts([
    (t("A key for each helper", "En nøkkel til hver hjelper"), t("In the clerk's pages, under Connections, you give it a name and choose what it may do.", "På møtesekretærens sider, under Tilkoblinger, gir du den et navn og velger hva den får gjøre.")),
    (t("What it can be allowed", "Det den kan få lov til"), t("Keep the timetable, correct captions, change the look, follow a meeting and move the agenda.", "Holde møteplanen, rette teksting, endre utseendet, følge et møte og flytte sakslisten.")),
    (t("Off until you choose it", "Av til du velger det"), t("Approving captions, taking out passages, withdrawing meetings and changing settings.", "Å godkjenne teksting, ta ut deler, trekke tilbake møter og endre innstillinger.")),
    (t("Gone at once", "Borte med en gang"), t("Disconnect, and the key is worth nothing from that moment.", "Koble fra, og nøkkelen er verdiløs fra det øyeblikket.")),
]) + f'<p class="fine after">{t("The assistant speaks the Model Context Protocol, at <code>/mcp</code> on your server. An assistant that can only sign in through a web page (OAuth) can’t be connected yet.", "Assistenten snakker Model Context Protocol, på <code>/mcp</code> på serveren deres. En assistent som bare kan logge inn gjennom en nettside (OAuth), kan ikke kobles til ennå.")}</p>')}
{split(t("In the chamber", "I salen"), facts([
    (t("It can prepare", "Den kan forberede"), t("Set up the room with you, make a meeting ready, and change the agenda.", "Sette opp salen sammen med deg, gjøre et møte klart, og endre sakslisten.")),
    (t("It can follow", "Den kan følge med"), t("Move to the next item during the meeting, if you want it to.", "Gå til neste sak under møtet, hvis du vil det.")),
    (t("It can never go on air", "Den kan aldri gå på lufta"), t("It can ask the clerk to start. Only the clerk can do it.", "Den kan be møtesekretæren om å starte. Bare møtesekretæren kan gjøre det.")),
    (t("Nothing in a closed session", "Ingenting i et lukket møte"), t("While the meeting is closed, it is told nothing and can do nothing.", "Mens møtet er lukket, får den ikke vite noe og kan ikke gjøre noe.")),
]))}
{split(t("Other systems", "Andre systemer"), rows([
    (t("Tell another system", "Si fra til et annet system"), t(f"Svale can send a signed message to an address of yours, such as an n8n workflow, when something happens: {events}.", f"Svale kan sende en signert melding til en adresse hos dere, for eksempel en n8n-flyt, når noe skjer: {events}.")),
    (t("An ordinary web API", "Et vanlig web-API"), t("Everything the pages do, a program can do. It is described at <code>/v1/openapi.json</code> on your server.", "Alt sidene gjør, kan et program gjøre. Det er beskrevet på <code>/v1/openapi.json</code> på serveren deres.")),
    (t("Setting it up", "Oppsettet"), t(f"<a href=\"/llms.txt\">llms.txt</a> has the setup written for an assistant to follow, with the steps only a person should do marked.", f"<a href=\"/llms.txt\">llms.txt</a> har oppsettet skrevet slik at en assistent kan følge det, med stegene bare et menneske skal gjøre, merket. Den er på engelsk.")),
]))}
{closing(lang)}"""


def guide(lang):
    t = words(lang)
    key_rows = [(t("Show all commands", "Vis alle kommandoer"), keys("Ctrl", "Shift", "P")), (t("Get ready", "Gjør klart"), keys("Ctrl", "Enter")), (t("Check that everything is ready", "Sjekk at alt er klart"), keys("F5")),
                (t("Start the broadcast", "Start sendingen"), keys("Ctrl", "1")), (t("Take a recess", "Ta pause"), keys("Ctrl", "2")), (t("Closed session", "Lukket møte"), keys("Ctrl", "3")),
                (t("Next item, or back one", "Neste sak, eller én tilbake"), keys("Page Down") + " " + keys("Page Up")), (t("Go to an item", "Gå til en sak"), keys("Ctrl", "G")),
                (t("Undo the change of item", "Angre saksbyttet"), keys("Ctrl", "Z")), (t("Who is speaking", "Hvem som snakker"), keys("Ctrl", "T")), (t("Change the agenda", "Endre sakslisten"), keys("Ctrl", "E")),
                (t("Room and server", "Sal og server"), keys("Ctrl", ",")), (t("Larger or smaller text", "Større eller mindre tekst"), keys("Ctrl", "+") + " " + keys("Ctrl", "−"))]
    return f"""
{page_head(t("A meeting from start to finish", "Et møte fra start til slutt"), t("What the clerk does before, during and after. Most of it is three keys.", "Det møtesekretæren gjør før, under og etter. Det meste er tre taster."))}
{step("plan", t("A week before", "En uke før"), [
    (t("Put it in the timetable", "Legg det i møteplanen"), t("In the clerk's pages: a title, a time, a room, and the agenda if you have it. The public sees it at once.", "På møtesekretærens sider: tittel, tid, rom og sakslisten hvis du har den. Publikum ser det med en gang.")),
    (t("Moved or cancelled", "Flyttet eller avlyst"), t("Change it, and those who subscribe see the change in their calendars. A cancelled meeting stays, and says that it is cancelled.", "Endre det, så ser de som abonnerer, endringen i kalenderen. Et avlyst møte blir stående, og sier at det er avlyst.")),
    (t("Words for this meeting", "Ord for dette møtet"), t("Add names and places that will come up, so the captions spell them right.", "Legg til navn og steder som kommer opp, så tekstingen skriver dem riktig.")),
], shot(lang, "plan"))}
{step("ready", t("Half an hour before", "En halv time før"), [
    (t("Get ready", "Gjør klart"), t(f"{keys('Ctrl', 'Enter')} in the window in the chamber. Choose the meeting from the timetable.", f"{keys('Ctrl', 'Enter')} i vinduet i salen. Velg møtet fra møteplanen.")),
    (t("Look at the list", "Se på listen"), t("Cameras, sound, speech model and server each get a line. Go on when each has its tick.", "Kameraer, lyd, talemodell og server får hver sin linje. Gå videre når alle har fått hake.")),
    (t("Those who are early", "De som er tidlig ute"), t("The public page says that the meeting has not started, and begins by itself when it does.", "Den åpne siden sier at møtet ikke har startet, og begynner av seg selv når det gjør det.")),
], shot(lang, "ready"))}
{step("meeting", t("During the meeting", "Under møtet"), [
    (t("Start", "Start"), t(f"{keys('Ctrl', '1')} when the chair opens the meeting.", f"{keys('Ctrl', '1')} når ordføreren setter møtet.")),
    (t("Follow the agenda", "Følg sakslisten"), t(f"{keys('Page Down')} at each new item.", f"{keys('Page Down')} ved hver nye sak.")),
    (t("Recess", "Pause"), t(f"{keys('Ctrl', '2')}, and {keys('Ctrl', '1')} when you go on.", f"{keys('Ctrl', '2')}, og {keys('Ctrl', '1')} når dere fortsetter.")),
    (t("Close the doors", "Lukk dørene"), t(f"{keys('Ctrl', '3')}. Wait until the window says “Closed session”.", f"{keys('Ctrl', '3')}. Vent til vinduet sier «Lukket møte».")),
    (t("End", "Avslutt"), t(f"Choose <b>End the meeting</b> from the list of commands, {keys('Ctrl', 'Shift', 'P')}.", f"Velg <b>Avslutt møtet</b> fra listen over kommandoer, {keys('Ctrl', 'Shift', 'P')}.")),
], shot(lang, "room"))}
{step("after", t("The days after", "Dagene etter"), [
    (t("The recording comes by itself", "Opptaket kommer av seg selv"), t("When the meeting has ended, the server puts the video together and publishes it with the captions, if you have chosen that.", "Når møtet er slutt, setter serveren sammen videoen og legger den ut med tekstingen, hvis dere har valgt det.")),
    (t("Correct", "Rett"), t("Open the meeting in the clerk's pages. Listen where it matters, and correct.", "Åpne møtet på møtesekretærens sider. Lytt der det teller, og rett.")),
    (t("Look at the suggestions", "Se på forslagene"), t("If residents have suggested corrections, they are at the top.", "Hvis innbyggere har foreslått rettelser, står de øverst.")),
    (t("Approve", "Godkjenn"), t("When you have been through it, say that the captions are checked.", "Når du har gått gjennom den, sier du at tekstingen er kontrollert.")),
], shot(lang, "correct"))}
<section class="step" id="keys">
  <h2>{t("The keys", "Tastene")}</h2>
  <div><dl class="keys">{"".join(f"<div><dt>{a}</dt><dd>{b}</dd></div>" for a, b in key_rows)}</dl>
  <p class="fine">{t("These are Svale's own. <b>Change the shortcuts</b> in the list of commands opens the file with yours.", "Dette er Svales egne. <b>Endre hurtigtastene</b> i listen over kommandoer åpner filen med dine.")}</p></div>
</section>
{closing(lang)}"""


def setup(lang):
    t = words(lang)
    code = lambda text: f'<pre tabindex="0"><code>{text}</code></pre>'
    return f"""
{page_head(t("Set Svale up", "Sett opp Svale"), t("Two parts: a server, where the public watches, and the computer in the chamber. A person or an assistant can follow this.",
                                                  "To deler: en server, der publikum ser på, og maskinen i salen. Et menneske eller en assistent kan følge dette."))}
{job(t("Svale is not released yet, so there is nothing to download here. This is how setting it up goes from the source. " + not_yet(lang),
       "Svale er ikke utgitt ennå, så her er det ingenting å laste ned. Slik går oppsettet fra kildekoden. " + not_yet(lang)))}
{split(t("What you need", "Det du trenger"), rows([
    (t("A server", "En server"), t("A Linux computer with Docker, a name that points to it, such as <code>moter.kommune.no</code>, and TCP 80 and 443 and UDP 9001–9050 open to the internet.", "En Linux-maskin med Docker, et navn som peker til den, for eksempel <code>moter.kommune.no</code>, og TCP 80 og 443 og UDP 9001–9050 åpne mot internett.")),
    (t("Room on the disk", "Plass på disken"), t("A meeting takes about 1.5 GB an hour, twice: the recordings and the finished video.", "Et møte tar omtrent 1,5 GB i timen, to ganger: opptakene og den ferdige videoen.")),
    (t("A computer in the chamber", "En maskin i salen"), t("Linux with GTK 4.14 and libadwaita 1.5 or later, as on Ubuntu 24.04. It needs the room's cameras and sound.", "Linux med GTK 4.14 og libadwaita 1.5 eller nyere, som på Ubuntu 24.04. Den trenger kameraene og lyden fra salen.")),
]))}
{split(t("The server", "Serveren"), '<div>' + code(f"""cd deploy
echo "SVALE_NAME=moter.kommune.no" &gt; .env
docker compose up -d --build
docker compose exec svale svale-relay add svaledal "Svaledal kommune\"""") + rows([
    (t("Two keys, shown once", "To nøkler, vist én gang"), t("The last command shows them. Put them where the municipality keeps its passwords. A person should do this, not an assistant.", "Den siste kommandoen viser dem. Legg dem der kommunen oppbevarer passordene sine. Dette skal et menneske gjøre, ikke en assistent.")),
    (t("The chamber key", "Salnøkkelen"), t("Goes into the window in the chamber.", "Skal inn i vinduet i salen.")),
    (t("The admin key", "Adminnøkkelen"), t("Opens <code>/admin</code>: the meetings, the timetable, the look of the pages and every connection.", "Åpner <code>/admin</code>: møtene, møteplanen, utseendet på sidene og alle tilkoblinger.")),
    (t("See that it works", "Se at det virker"), t("<code>/healthz</code> says <code>\"ok\":true</code>, and <code>/svaledal</code> shows an empty archive.", "<code>/healthz</code> sier <code>\"ok\":true</code>, og <code>/svaledal</code> viser et tomt arkiv.")),
]) + '</div>')}
{split(t("The computer in the chamber", "Maskinen i salen"), '<div>' + code("scripts/build.sh release\npackaging/linux/install.sh") + rows([
    (t("What it does", "Det den gjør"), t("Puts Svale among your applications and fetches the speech model, 375 MB, once. No administrator password is needed.", "Legger Svale blant programmene og henter talemodellen, 375 MB, én gang. Du trenger ikke administratorpassord.")),
    (t("Set up the room", "Sett opp salen"), t("Write the municipality's name, add the cameras, and choose where the sound comes from.", "Skriv kommunens navn, legg til kameraene, og velg hvor lyden kommer fra.")),
    (t("The seats", "Plassene"), t("Paste microphone, name and party from a spreadsheet.", "Lim inn mikrofon, navn og parti fra et regneark.")),
    (t("The server", "Serveren"), t("Write the server's address and the chamber key. A person should do this.", "Skriv adressen til serveren og salnøkkelen. Dette skal et menneske gjøre.")),
    (t("Practise first", "Øv først"), t("Run through a meeting. Nobody outside sees it, and nothing is kept.", "Kjør gjennom et møte. Ingen utenfor ser det, og ingenting blir tatt vare på.")),
    (t("To remove it", "For å fjerne det"), t("<code>~/.local/lib/svale/uninstall.sh</code> removes the program and leaves recordings and setup.", "<code>~/.local/lib/svale/uninstall.sh</code> fjerner programmet og lar opptak og oppsett stå.")),
]) + '</div>')}
{split(t("With an assistant", "Med en assistent"), f'<div class="prose"><p>{t("Give your assistant <a href=\"/llms.txt\">llms.txt</a>. It has all of this as commands, and marks the steps that only a person should do: the keys.", "Gi assistenten <a href=\"/llms.txt\">llms.txt</a>. Den har alt dette som kommandoer, og merker stegene bare et menneske skal gjøre: nøklene. Den er på engelsk.")}</p>{more(lang, "assistant", t("What an assistant can do afterwards", "Det en assistent kan gjøre etterpå"))}</div>')}
{split(t("Looking after it", "Å passe på det"), rows([
    (t("Save the database", "Ta vare på databasen"), t("<code>svale-relay backup /data/backup.db</code>, and copy the folder <code>/data/meetings</code> too.", "<code>svale-relay backup /data/backup.db</code>, og kopier mappen <code>/data/meetings</code> også.")),
    (t("Hand over everything", "Lever ut alt"), t("<code>svale-relay export svaledal /data/export</code> writes every meeting as ordinary files.", "<code>svale-relay export svaledal /data/export</code> skriver hvert møte som vanlige filer.")),
    (t("New keys", "Nye nøkler"), t("<code>svale-relay keys svaledal</code> replaces a lost key, and stops both old ones.", "<code>svale-relay keys svaledal</code> erstatter en mistet nøkkel, og stopper begge de gamle.")),
]))}
"""


def private(lang):
    t = words(lang)
    return f"""
{page_head(t("What Svale keeps, and where", "Hva Svale tar vare på, og hvor"), t("Everything is on two computers the municipality controls: the one in the chamber, and its server. No other service takes part.",
                                                                                "Alt ligger på to maskiner kommunen har hånd om: den i salen, og serveren. Ingen andre tjenester er med."))}
{split(t("Those who watch", "De som ser på"), facts([
    (t("No account", "Ingen konto"), t("Nobody signs in to watch, search or read.", "Ingen logger inn for å se, søke eller lese.")),
    (t("No cookies, no tracking", "Ingen informasjonskapsler, ingen sporing"), t("The pages load nothing from other websites. The browser remembers which language you chose, on your own device.", "Sidene henter ingenting fra andre nettsteder. Nettleseren husker hvilket språk du valgte, på din egen enhet.")),
    (t("No list of viewers", "Ingen liste over seere"), t("Svale keeps no record of who watched what.", "Svale fører ingen oversikt over hvem som så hva.")),
    (t("A suggestion is only its text", "Et forslag er bare teksten"), t("When you suggest a correction, the line and your text are sent, and nothing about you. The form asks you not to write about yourself.", "Når du foreslår en rettelse, sendes linjen og teksten din, og ingenting om deg. Skjemaet ber deg om ikke å skrive noe om deg selv.")),
]))}
{split(t("The meeting itself", "Selve møtet"), rows([
    (t("In the chamber", "I salen"), t("The recordings, the text and the room's setup are on the chamber's computer. Speech is turned into text there, and the sound goes to no service.", "Opptakene, teksten og oppsettet av salen ligger på maskinen i salen. Tale gjøres om til tekst der, og lyden går ikke til noen tjeneste.")),
    (t("On the server", "På serveren"), t("The video, the captions, the timetable and the municipality's settings.", "Videoen, tekstingen, møteplanen og kommunens innstillinger.")),
    (t("Closed sessions", "Lukkede møter"), t(f"Are not sent and not recorded. <a href=\"{url(lang, 'closed')}\">How that works</a>", f"Sendes ikke og tas ikke opp. <a href=\"{url(lang, 'closed')}\">Slik virker det</a>")),
    (t("A practice", "En øvelse"), t("Never reaches the server, and nothing of it is left afterwards.", "Når aldri serveren, og ingenting av den er igjen etterpå.")),
]))}
{split(t("What the municipality decides", "Det kommunen bestemmer"), rows([
    (t("Whether recordings are published", "Om opptak legges ut"), t("Without it, people can only watch live, and the municipality keeps the recordings.", "Uten det kan folk bare se direkte, og kommunen beholder opptakene.")),
    (t("How long they are kept", "Hvor lenge de tas vare på"), t("Set a number of days. Older meetings are removed for good.", "Sett et antall dager. Eldre møter fjernes for godt.")),
    (t("Taking things away", "Å ta bort noe"), t("A passage can be taken out for the public, and a whole meeting withdrawn.", "En del kan tas ut for publikum, og et helt møte trekkes tilbake.")),
    (t("Moving away", "Å flytte"), t("Everything can be handed over as ordinary files, and a municipality removed from the server for good.", "Alt kan leveres ut som vanlige filer, og en kommune fjernes fra serveren for godt.")),
]))}
{split(t("Keys and helpers", "Nøkler og hjelpere"), f'<div class="prose"><p>{t("The clerk’s pages open with a key, kept by the browser until the tab is closed. A helper, a program or an assistant, gets a key of its own that allows only what you chose, and can be stopped at once.", "Møtesekretærens sider åpnes med en nøkkel, som nettleseren tar vare på til fanen lukkes. En hjelper, et program eller en assistent, får sin egen nøkkel som bare tillater det du valgte, og kan stoppes med en gang.")}</p></div>')}
{split(t("This website", "Dette nettstedet"), f'<div class="prose"><p>{t("No cookies and no tracking. The typeface is on the site itself.", "Ingen informasjonskapsler og ingen sporing. Skrifttypen ligger på nettstedet selv.")}</p></div>')}
"""


def faq(lang):
    t = words(lang)
    return f"""
{page_head(t("Questions", "Spørsmål"), t("The things people ask first.", "Det folk spør om først."))}
{split(t("Is it for us?", "Er det noe for oss?"), rows([
    (t("Is it ready to use?", "Er det klart til bruk?"), t("Not for a real meeting yet. The programs are built and tested against each other, but " + not_yet("en")[0].lower() + not_yet("en")[1:], "Ikke for et ekte møte ennå. Programmene er bygd og testet mot hverandre, men " + not_yet("nb")[0].lower() + not_yet("nb")[1:])),
    (t("What does it cost?", "Hva koster det?"), t("Nothing. You need a server and a computer in the chamber.", "Ingenting. Dere trenger en server og en maskin i salen.")),
    (t("Who makes it?", "Hvem lager det?"), t("It is a hobby project from Norway, a sister of <a href=\"https://elg.michelli.no/\">Elg</a> and <a href=\"https://ravn.michelli.no/\">Ravn</a>.", "Det er et hobbyprosjekt fra Norge, en søster av <a href=\"https://elg.michelli.no/no/\">Elg</a> og <a href=\"https://ravn.michelli.no/no/\">Ravn</a>.")),
    (t("Does it use a cloud service?", "Bruker det en skytjeneste?"), t("No. Speech is turned into text in the chamber, and the video is on your own server.", "Nei. Tale gjøres om til tekst i salen, og videoen ligger på deres egen server.")),
]))}
{split(t("In the chamber", "I salen"), rows([
    (t("Which cameras?", "Hvilke kameraer?"), t("Cameras the computer sees as its own, and network cameras that send RTSP. A camera that takes VISCA over the network can be turned. None has been tried on real equipment yet.", "Kameraer maskinen ser som sine egne, og nettverkskameraer som sender RTSP. Et kamera som tar VISCA over nettet, kan snus. Ingen er prøvd på ekte utstyr ennå.")),
    (t("Which languages?", "Hvilke språk?"), t("The captions are for Norwegian. The window is in Norwegian or English, and the public pages in Bokmål, Nynorsk and English.", "Tekstingen er for norsk. Vinduet er på norsk eller engelsk, og de åpne sidene på bokmål, nynorsk og engelsk.")),
    (t("What if the line to the server goes down?", "Hva om linja til serveren faller ut?"), t("The meeting goes on and is recorded in the chamber. Those who watch live lose the picture until the line is back, and the recording is complete afterwards. A test kills the server in the middle of a meeting to see this.", "Møtet fortsetter og tas opp i salen. De som ser direkte, mister bildet til linja er tilbake, og opptaket er helt etterpå. En test dreper serveren midt i et møte for å se dette.")),
    (t("What if the power goes?", "Hva om strømmen går?"), t("We have not tried it.", "Det har vi ikke prøvd.")),
    (t("Do I have to remember the keys?", "Må jeg huske tastene?"), t(f"No. {keys('Ctrl', 'Shift', 'P')} shows everything Svale can do, with the key beside it, and the three that matter are written in the window.", f"Nei. {keys('Ctrl', 'Shift', 'P')} viser alt Svale kan gjøre, med tasten ved siden av, og de tre som teller, står i vinduet.")),
]))}
{split(t("For those who watch", "For dem som ser på"), rows([
    (t("Do people need an app?", "Trenger folk en app?"), t("No. It is a web page, and it works on a phone.", "Nei. Det er en nettside, og den virker på mobilen.")),
    (t("How many can watch at once?", "Hvor mange kan se samtidig?"), t("In our test one computer served 5,000 viewers of a small, light picture. A real picture is about 3 Mbit/s, so it is the line that limits: 300 viewers need 1 Gbit/s. For more, put a cache in front.", "I vår test betjente én maskin 5000 seere av et lite, lett bilde. Et ekte bilde er omtrent 3 Mbit/s, så det er linja som begrenser: 300 seere trenger 1 Gbit/s. For flere setter dere en mellomlagring foran.")),
    (t("How far behind is it?", "Hvor langt etter er det?"), t("A few seconds. We have not measured it outside our own network.", "Noen sekunder. Vi har ikke målt det utenfor vårt eget nett.")),
    (t("Can we leave out the recordings?", "Kan vi la være å legge ut opptak?"), t("Yes. Then people can only watch live.", "Ja. Da kan folk bare se direkte.")),
]))}
{split(t("Later", "Senere"), rows([
    (t("Can we move away from it?", "Kan vi flytte fra det?"), t("Yes. One command writes every meeting as video, captions and text in ordinary files.", "Ja. Én kommando skriver hvert møte som video, teksting og tekst i vanlige filer.")),
    (t("Who can change things?", "Hvem kan endre noe?"), t("Whoever has the admin key, and helpers with keys that allow only what you chose.", "Den som har adminnøkkelen, og hjelpere med nøkler som bare tillater det du valgte.")),
]))}
{closing(lang)}"""


PAGES = {"home": home, "uses": uses, "room": room, "watch": watch, "captions": captions, "closed": closed, "look": look, "assistant": assistant, "guide": guide, "setup": setup, "private": private, "faq": faq}


def missing():
    """One page for what is not there, so it speaks both languages."""
    return head("en", "Not here – Svale", "This page does not exist.", '<meta name="robots" content="noindex">\n') + f"""<body>
<header class="bar"><a class="brand" href="/"><img src="/img/svale-mark.svg?v={V}" alt="" width="42" height="42"><span>Svale</span></a></header>
<main id="main"><section class="page-head">
  <div><h1>There is nothing here.</h1><p class="lede">The page has moved, or the address is wrong. <a href="/">To the front page</a></p>
  <p class="lede" lang="nb">Her er det ingenting. Siden er flyttet, eller adressen er feil. <a href="/no/">Til forsiden</a></p></div>
  {scene("closed", closed_scene_alt("en"))}
</section></main>
</body>
</html>
"""


def for_assistants():
    """The setup guide, as it is in docs/setup.md, for an assistant to follow."""
    guide_ = open(os.path.join(HERE, "..", "docs", "setup.md"), encoding="utf-8").read().split("\n", 1)[1]
    return ("# Svale\n\n> Svale sends a municipal council meeting out from the chamber with captions, and keeps it so that people find the item they care about. "
            "One program runs on a Linux computer in the chamber and one on the municipality's own server. It is a hobby project and has not yet been run in a real chamber.\n\n"
            "These are instructions for an assistant that is helping someone set Svale up. Steps marked **Person** are for the person, not for you: they handle keys.\n" + guide_)


def write(path, text):
    path = os.path.join(ROOT, path)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as f:
        f.write(text)


if __name__ == "__main__":
    for lang in SLUG:
        for page, make in PAGES.items():
            write(SLUG[lang][page] + "index.html", shell(lang, page, make(lang)))
    write("404.html", missing())
    write("llms.txt", for_assistants())
    write("robots.txt", f"User-agent: *\nAllow: /\nSitemap: {SITE}/sitemap.xml\n")
    links = lambda page: "".join(f'<xhtml:link rel="alternate" hreflang="{l}" href="{SITE + url(l, page)}"/>' for l in SLUG)
    write("sitemap.xml", '<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">\n'
          + "".join(f"<url><loc>{SITE + url(lang, page)}</loc>{links(page)}</url>\n" for lang in SLUG for page in PAGES) + "</urlset>\n")
    print(f"{len(SLUG) * len(PAGES)} pages")
