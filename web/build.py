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
        "nb": {"home": "no/", "uses": "no/bruk/", "room": "no/rommet/", "watch": "no/se-motet/", "captions": "no/teksting/", "closed": "no/lukket-mote/", "look": "no/utseende/", "assistant": "no/assistent/",
               "guide": "no/veiledning/", "setup": "no/oppsett/", "private": "no/personvern/", "faq": "no/sporsmal/"}}
NAV = {"en": [("uses", "What it's for"), ("guide", "Guide"), ("assistant", "Assistant"), ("private", "Privacy"), ("faq", "Questions")],
       "nb": [("uses", "Bruk"), ("guide", "Veiledning"), ("assistant", "Assistent"), ("private", "Personvern"), ("faq", "Spørsmål")]}
JOBS = ("room", "watch", "captions", "closed", "look", "assistant")
JOB = {"en": {"room": ("Run the meeting, not the broadcast", "Three keys, the same every time, and a window that says whether the room is on air."),
              "watch": ("Find the part that is about you", "Go straight to one item, search everything that was said, and share the moment."),
              "captions": ("Captions that are right", "Written in the room while people speak. Afterwards you listen, correct, and say that they are checked."),
              "closed": ("What is closed stays closed", "One key, and no picture, sound or text leaves the room. Nothing is recorded."),
              "look": ("Pages that look like yours", "Your logo, your colour and your words, on the pages and in the video."),
              "assistant": ("Let an assistant help", "An assistant can keep the timetable, correct captions and set Svale up, with a key that allows only that.")},
       "nb": {"room": ("Led møtet, ikke sendingen", "Tre taster, de samme hver gang, og et vindu som sier om rommet er på lufta."),
              "watch": ("Finn den delen som gjelder deg", "Gå rett til ett punkt, søk i alt som ble sagt, og del øyeblikket."),
              "captions": ("Teksting som stemmer", "Skrevet i rommet mens folk snakker. Etterpå lytter du, retter og sier at den er kontrollert."),
              "closed": ("Det som er lukket, forblir lukket", "Én tast, og verken bilde, lyd eller tekst forlater rommet. Ingenting blir tatt opp."),
              "look": ("Sider som ser ut som deres", "Deres logo, deres farge og deres ord, på sidene og i videoen."),
              "assistant": ("La en assistent hjelpe til", "En assistent kan holde møteplanen, rette teksting og sette opp Svale, med en nøkkel som bare tillater det.")}}
META = {
    "en": {"home": ("Svale: the meeting, out to everyone", "Svale sends a meeting out with captions while it happens, and keeps it so that people find the part they care about. For lectures, conferences, companies and councils, on your own server."),
           "uses": ("What Svale is for", "Six things Svale does for the one who runs the meeting, the people who watch and the one who looks after the computers, and where it is the wrong tool."),
           "room": ("Run the meeting, not the broadcast – Svale", "Three keys, the same all through the meeting, and a window that says in large letters whether the room is on air."),
           "watch": ("Find the part of the meeting that is about you – Svale", "People go straight to one agenda item, search everything that was said, and share a link to the moment."),
           "captions": ("Captions that are right – Svale", "Captions are written in the room while people speak. Afterwards you listen, correct, and say that they are checked."),
           "closed": ("What is closed stays closed – Svale", "One key closes the meeting: no picture, sound or text leaves the room, and nothing is recorded."),
           "look": ("Pages that look like yours – Svale", "Your logo, colour and words, on the pages people watch and in the video."),
           "assistant": ("Let an assistant help – Svale", "Connect an assistant to Svale's server or to the room, with a key that allows only what you choose."),
           "guide": ("A meeting from start to finish – Svale", "What you do before, during and after a meeting, with every key."),
           "setup": ("Set Svale up", "What you need, the server, the computer in the room, and how an assistant can do most of it."),
           "private": ("What Svale keeps, and where", "Recordings and text are on your own computers. Those who watch need no account, and are not tracked."),
           "faq": ("Questions about Svale", "What kind of meetings, what it needs, how many can watch, and what happens when the connection drops.")},
    "nb": {"home": ("Svale: møtet, ut til alle", "Svale sender møtet ut med teksting mens det pågår, og tar vare på det slik at folk finner den delen de bryr seg om. For forelesninger, konferanser, bedrifter og kommunestyrer, på deres egen server."),
           "uses": ("Dette er Svale til", "Seks ting Svale gjør for den som holder i møtet, de som ser på, og den som passer på maskinene, og hvor det er feil verktøy."),
           "room": ("Led møtet, ikke sendingen – Svale", "Tre taster, de samme gjennom hele møtet, og et vindu som sier med store bokstaver om rommet er på lufta."),
           "watch": ("Finn den delen av møtet som gjelder deg – Svale", "Folk går rett til ett punkt på agendaen, søker i alt som ble sagt, og deler en lenke til øyeblikket."),
           "captions": ("Teksting som stemmer – Svale", "Tekstingen skrives i rommet mens folk snakker. Etterpå lytter du, retter og sier at den er kontrollert."),
           "closed": ("Det som er lukket, forblir lukket – Svale", "Én tast lukker møtet: verken bilde, lyd eller tekst forlater rommet, og ingenting blir tatt opp."),
           "look": ("Sider som ser ut som deres – Svale", "Deres logo, farge og ord, på sidene folk ser møtet på, og i videoen."),
           "assistant": ("La en assistent hjelpe til – Svale", "Koble en assistent til Svales server eller til rommet, med en nøkkel som bare tillater det du velger."),
           "guide": ("Et møte fra start til slutt – Svale", "Det du gjør før, under og etter et møte, med alle tastene."),
           "setup": ("Sett opp Svale", "Det du trenger, serveren, maskinen i rommet, og hvordan en assistent kan gjøre det meste."),
           "private": ("Hva Svale tar vare på, og hvor", "Opptak og tekst ligger på deres egne maskiner. De som ser på, trenger ingen konto og blir ikke sporet."),
           "faq": ("Spørsmål om Svale", "Hva slags møter, hva som trengs, hvor mange som kan se på, og hva som skjer når forbindelsen faller ut.")},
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
  <p class="fine">{t('Svale is free and open source, under the MIT licence, and made in Norway. This site has no cookies and no tracking.', 'Svale er gratis og åpen kildekode, med MIT-lisens, og laget i Norge. Nettstedet har ingen informasjonskapsler og ingen sporing.')}</p>
</footer>
</body>
</html>
"""


def scene(name, alt):
    src = f"/img/scene-{name}-%s.svg?v={V}"
    return f'<picture class="scene"><source srcset="{src % "evening"}" media="(prefers-color-scheme: dark)"><img src="{src % "day"}" alt="{alt}" width="1200" height="896"></picture>'


WINDOW = {"ready", "room", "shut"}  # the window in the chamber; the others are the server's pages
SIZE = {"plan": (2080, 1200), "room": (2560, 1600), "ready": (2560, 1600), "shut": (2560, 1600), "watch": (2560, 1800), "read": (2560, 2600), "correct": (2560, 1600), "look": (2080, 2080)}  # the others are 2080 by 1400, as scripts/site-pictures.py takes them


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


# ---- What the pictures show, for those who cannot see them. -----------------

def alts(lang):
    t = words(lang)
    return {
        "room": t("Svale's window in the room during a meeting: the word “Live” in large letters, who is speaking, the agenda with the item that is on, the captions as they come, and the buttons for live, recess, closed session and the next item.",
                  "Svales vindu i rommet under et møte: ordet «Direkte» med store bokstaver, hvem som snakker, agendaen med punktet som behandles, tekstingen etter hvert som den kommer, og knappene for direkte, pause, lukket møte og neste punkt."),
        "ready": t("The window before the meeting starts: the words “Not started”, the agenda, and a list with a tick for the picture, the sound, the captions and the server.",
                   "Vinduet før møtet starter: ordene «Ikke startet», agendaen, og en liste med hake for bilde, lyd, teksting og server."),
        "shut": t("The window in a closed session: a lock and the words “Closed session” in large letters, and under them that nothing is sent, recorded or written down.",
                  "Vinduet i et lukket møte: en lås og ordene «Lukket møte» med store bokstaver, og under dem at ingenting sendes, tas opp eller skrives ned."),
        "watch": t("A meeting as people see it while it is on: the video, the line being said under it, and the agenda with the item that is on now.",
                   "Et møte slik folk ser det mens det pågår: videoen, linjen som blir sagt, under den, og agendaen med punktet som behandles nå."),
        "read": t("A finished meeting: the recording with the agenda beside it as links into it, and under them the start of everything that was said, with names and times.",
                  "Et ferdig møte: opptaket med agendaen ved siden av som lenker inn i det, og under dem begynnelsen på alt som ble sagt, med navn og tider."),
        "first": t("An organisation's first page: the next meeting with its time, its room and its agenda, a button that puts it in your calendar, and the field that searches everything that was said.",
                   "Forsiden til en organisasjon: neste møte med tid, rom og agenda, en knapp som legger det i kalenderen din, og feltet som søker i alt som er sagt."),
        "search": t("A search for one word: two agenda items with the word in them, and the lines where it was said, each with who said it, in which meeting and when.",
                    "Et søk etter ett ord: to punkter med ordet i, og linjene der det ble sagt, hver med hvem som sa det, i hvilket møte og når."),
        "correct": t("The admin page for one meeting: the video and a button that approves the captions, beside the lines of the captions, each with its time, its speaker and a text that can be corrected.",
                     "Adminsiden for ett møte: videoen og en knapp som godkjenner tekstingen, ved siden av linjene i tekstingen, hver med tid, taler og en tekst som kan rettes."),
        "plan": t("The timetable in the admin pages: four meetings that are to be, each with its time, its room and how many items are on its agenda.",
                  "Møteplanen på adminsidene: fire møter som skal holdes, hvert med tid, rom og hvor mange punkter det har."),
        "look": t("The page for how it looks: a colour, a field for a logo, and under them a preview of the page people watch on with both.",
                  "Siden for utseendet: en farge, et felt for en logo, og under dem en forhåndsvisning av siden folk ser møtet på, med begge."),
        "connect": t("Connecting an assistant: a name for it and a list of what it may do, with approving captions and withdrawing meetings not ticked.",
                     "Koble til en assistent: et navn på den og en liste over hva den får gjøre, der godkjenning av teksting og tilbaketrekking av møter ikke er krysset av."),
    }


# ---- The pages. ------------------------------------------------------------

def home(lang):
    t = words(lang)
    home_alt = t("A swallow with headphones on stands on a wooden stool in a meeting room, one wing on a film camera. The camera's red lamp is lit, and it points at the chair's desk, "
                 "where a gavel, the agenda and a microphone are ready. Outside the window, a fjord under snowy mountains.",
                 "En svale med hodetelefoner står på en trekrakk i et møterom, med den ene vingen på et filmkamera. Den røde lampen på kameraet lyser, og det peker mot møtelederens bord, "
                 "der klubbe, agenda og mikrofon ligger klare. Utenfor vinduet ligger en fjord under snødekte fjell.")
    closed_alt = closed_scene_alt(lang)
    return f"""
<section class="hero">
  <div>
    <h1>{t("A meeting in one room. Everyone can follow.", "Et møte i ett rom. Alle kan følge med.")}</h1>
    <p class="lede">{t("Svale sends a meeting out with captions while it happens, and keeps it so that people find the part they care about. A lecture, a conference, an all-hands, a council. It runs on your own server.",
                       "Svale sender møtet ut med teksting mens det pågår, og tar vare på det slik at folk finner den delen de bryr seg om. En forelesning, en konferanse, et allmøte, et kommunestyre. Det kjører på deres egen server.")}</p>
    <p class="get"><a class="button" href="{url(lang, 'setup')}">{t("Set it up", "Sett det opp")}</a><a href="{url(lang, 'guide')}">{t("See how a meeting goes", "Se hvordan et møte går")}</a></p>
    <p class="fine">{t("Free. The captions are made for Norwegian speech.", "Gratis. Tekstingen er laget for norsk tale.")}</p>
  </div>
  {scene("home", home_alt)}
</section>

<section class="watch">
  <h2 class="quote">{t("“Are we on air?”", "«Er vi på lufta?»")}</h2>
  {shot(lang, "room", True)}
  <p class="fine caption">{t("The window in the room. The pictures here show a conference at a made-up university college; yours can be any kind of meeting.", "Vinduet i rommet. Bildene her viser en konferanse ved en oppdiktet høgskole; deres møte kan være av et hvilket som helst slag.")}</p>
</section>

{split(t("Three keys, the same every time", "Tre taster, de samme hver gang"), facts([
    (t("Live", "Direkte"), t(f"{keys('Ctrl', '1')} starts the broadcast, or goes on with it after a recess.", f"{keys('Ctrl', '1')} starter sendingen, eller fortsetter den etter en pause.")),
    (t("Recess", "Pause"), t(f"{keys('Ctrl', '2')} tells those who watch that there is a break.", f"{keys('Ctrl', '2')} forteller dem som ser på, at det er pause.")),
    (t("Closed", "Lukket"), t(f"{keys('Ctrl', '3')}, and nothing leaves the room. Nothing is recorded.", f"{keys('Ctrl', '3')}, og ingenting forlater rommet. Ingenting blir tatt opp.")),
    (t("The next item", "Neste punkt"), t(f"{keys('Page Down')} moves on. The clicker for the slides sends the same key.", f"{keys('Page Down')} går videre. Klikkeren til lysbildene sender samme tast.")),
]) + more(lang, "room", t("The window in the room", "Vinduet i rommet")))}

{split(t("For any meeting more people should be able to follow", "For alle møter flere bør kunne følge"), rows([
    (t("A lecture or a seminar", "En forelesning eller et seminar"), t("Students who missed it search for what was said and start the recording at that minute. Each topic on the agenda is a link.", "Studenter som gikk glipp av den, søker etter det som ble sagt, og starter opptaket på det minuttet. Hvert tema på agendaen er en lenke.")),
    (t("A conference", "En konferanse"), t("Each talk is an item with its own link, and the captions are there while the speaker is still on stage.", "Hvert foredrag er et punkt med sin egen lenke, og tekstingen er der mens foredragsholderen ennå står på scenen.")),
    (t("An all-hands at work", "Et allmøte på jobben"), t("Those who were travelling read what was said, or hear the five minutes that concern them. Everything stays on the company's own server.", "De som var på reise, leser det som ble sagt, eller hører de fem minuttene som angår dem. Alt blir liggende på bedriftens egen server.")),
    (t("A council, a board, an annual meeting", "Et kommunestyre, et styre, et årsmøte"), t("People go straight to the item they came for, and what is discussed behind closed doors is neither sent nor recorded.", "Folk går rett til saken de kom for, og det som behandles for lukkede dører, blir verken sendt eller tatt opp.")),
]) + more(lang, "uses", t("What Svale is for, and where it is the wrong tool", "Dette er Svale til, og her er det feil verktøy")))}

<section class="band night">
  <div class="inside entry">
    <div>
      <h2>{t("I only want the part that is about me.", "Jeg vil bare se den delen som gjelder meg.")}</h2>
      <p>{t("Every agenda item is a link into the recording, and every line that was said can be searched and played. A link takes others to the same moment.",
            "Hvert punkt på agendaen er en lenke inn i opptaket, og hver linje som ble sagt, kan søkes opp og spilles av. En lenke tar andre til samme øyeblikk.")}</p>
      {more(lang, "watch", t("What those who watch get", "Dette får de som ser på"))}
    </div>
    {shot(lang, "read")}
  </div>
</section>

{entry(t("The recording needs captions, and I have other work to do.", "Opptaket må tekstes, og jeg har annet å gjøre."),
       t("The captions are already there when the meeting ends. You listen where it matters, correct a name once for the whole meeting, and say that they are checked.",
         "Tekstingen er der allerede når møtet er slutt. Du lytter der det teller, retter et navn én gang for hele møtet, og sier at den er kontrollert."),
       more(lang, "captions", t("Captions and corrections", "Teksting og rettelser")), shot(lang, "correct"))}

<section class="band meadow">
  <div class="inside entry flip">
    <div>
      <h2>{t("This part is not for everyone.", "Denne delen er ikke for alle.")}</h2>
      <p>{t("One key closes the meeting. The window says so only once it is true, and from then on the computer in the room sends nothing and records nothing.",
            "Én tast lukker møtet. Vinduet sier det først når det er sant, og fra da av sender maskinen i rommet ingenting og tar ikke opp noe.")}</p>
      {more(lang, "closed", t("How a closed session works", "Slik virker et lukket møte"))}
    </div>
    {scene("closed", closed_alt)}
  </div>
</section>

{entry(t("It should look like ours.", "Det skal se ut som vårt."),
       t("Add your logo and choose one colour. Svale works out the rest so that everything can be read, on the pages and behind the speaker's name in the video.",
         "Legg inn logoen og velg én farge. Svale regner ut resten slik at alt kan leses, på sidene og bak talerens navn i videoen."),
       more(lang, "look", t("Logo, colour and words", "Logo, farge og ord")), shot(lang, "look"))}

{entry(t("Could the assistant do that?", "Kan assistenten gjøre det?"),
       t("Give an assistant a key that allows only what you choose: keeping the timetable, say, or correcting captions. It can never put the room on air.",
         "Gi en assistent en nøkkel som bare tillater det du velger: å holde møteplanen, for eksempel, eller å rette teksting. Den kan aldri sette rommet på lufta."),
       more(lang, "assistant", t("Connect an assistant", "Koble til en assistent")), shot(lang, "connect"), True)}

{split(t("Made to be left alone", "Laget for å stå i fred"), facts([
    (t("The connection can drop", "Forbindelsen kan falle ut"), t("The meeting is recorded in the room whatever happens to the server. What is missing is sent when the connection is back.",
                                                                 "Møtet tas opp i rommet uansett hva som skjer med serveren. Det som mangler, sendes når forbindelsen er tilbake.")),
    (t("Your own server", "Deres egen server"), t("Video, text and timetable are on a computer you control. No other service is involved.",
                                                 "Video, tekst og møteplan ligger på en maskin dere har hånd om. Ingen andre tjenester er med.")),
    (t("Ordinary files", "Vanlige filer"), t("One command hands over everything as video, caption and text files that any program can open.",
                                            "Én kommando leverer alt som video-, tekstings- og tekstfiler som alle programmer kan åpne.")),
    (t("No way in from outside", "Ingen vei inn utenfra"), t("It is always the room that calls the server, so the building's network needs no opening from outside.",
                                                            "Det er alltid rommet som ringer opp serveren, så nettet i bygget trenger ingen åpning utenfra.")),
]) + more(lang, "faq", t("Questions people ask first", "Det folk spør om først")))}
{closing(lang)}"""


def closed_scene_alt(lang):
    return words(lang)("The meeting room in a closed session. A cloth hangs over the camera, the ring on the microphone is dark, and the swallow has its headphones round its neck and its eyes shut.",
                       "Møterommet under et lukket møte. Et klede henger over kameraet, ringen på mikrofonen er mørk, og svalen har hodetelefonene rundt halsen og øynene lukket.")


def uses(lang):
    t = words(lang)
    cards = "".join(f'<li><a href="{url(lang, j)}"><h2>{JOB[lang][j][0]}</h2><p>{JOB[lang][j][1]}</p></a></li>' for j in JOBS)
    return f"""
{page_head(t("What Svale is for", "Dette er Svale til"), t("A meeting has someone who runs it, people who want one part of it, and somebody who has to keep the computers going. Svale is made for all three, whether the room is a lecture hall, a stage, a canteen or a council chamber.",
                                                            "Et møte har en som holder i det, folk som vil ha én del av det, og noen som må holde maskinene i gang. Svale er laget for alle tre, enten rommet er et auditorium, en scene, en kantine eller en kommunestyresal."))}
<ul class="jobs">{cards}</ul>
{split(t("Where it is the wrong tool", "Der det er feil verktøy"), rows([
    (t("People who take part from home", "Folk som deltar hjemmefra"), t("Svale sends out what the room's cameras and microphones give it. Those who watch cannot speak. It is not a video meeting.", "Svale sender ut det kameraene og mikrofonene i rommet gir. De som ser på, kan ikke ta ordet. Det er ikke et videomøte.")),
    (t("A meeting only some may see", "Et møte bare noen skal se"), t("The pages have no sign-in: whoever has the address can watch. For an internal meeting, keep the server on your own network or behind your own sign-in.", "Sidene har ingen innlogging: Den som har adressen, kan se på. For et internt møte lar dere serveren stå på eget nett eller bak deres egen innlogging.")),
    (t("Voting and the speakers' list", "Votering og talerliste"), t("Svale shows who is speaking and which item is on. It does not count votes or keep the list of speakers.", "Svale viser hvem som snakker og hvilket punkt som behandles. Det teller ikke stemmer og fører ikke talerliste.")),
    (t("Minutes", "Referat"), t("The text is written by a machine and corrected by a person. It helps the one who writes the minutes, and is not the minutes.", "Teksten er skrevet av en maskin og rettet av et menneske. Den hjelper den som skriver referatet, men er ikke referatet.")),
    (t("Speech in other languages", "Tale på andre språk"), t("The captions are made for Norwegian. The pages people watch on are in Bokmål, Nynorsk and English.", "Tekstingen er laget for norsk. Sidene folk ser møtet på, finnes på bokmål, nynorsk og engelsk.")),
    (t("A Mac or Windows computer in the room", "Mac eller Windows i rommet"), t("The program in the room runs on Linux today. Those who watch can use anything with a browser.", "Programmet i rommet går på Linux i dag. De som ser på, kan bruke hva som helst med en nettleser.")),
]))}
{closing(lang)}"""


def room(lang):
    t = words(lang)
    return f"""
{page_head(JOB[lang]["room"][0], t("You start the broadcast with one key. After that the window tells you one thing in large letters: whether the room is on air.",
                                   "Du starter sendingen med én tast. Etter det forteller vinduet deg én ting med store bokstaver: om rommet er på lufta."), shot(lang, "room", True))}
{job(t("When the meeting starts, I want the broadcast to look after itself, so that I can follow the meeting and never send out what should stay in the room.",
       "Når møtet starter, vil jeg at sendingen skal passe seg selv, så jeg kan følge møtet og aldri sende ut det som skal bli i rommet."))}
{split(t("What those who watch get", "Det de som ser på, får"), facts([
    (t("Live", "Direkte"), t(f"{keys('Ctrl', '1')} starts the broadcast and the recording, or goes on after a recess.", f"{keys('Ctrl', '1')} starter sendingen og opptaket, eller fortsetter etter en pause.")),
    (t("Recess", "Pause"), t(f"{keys('Ctrl', '2')} shows a still picture that says there is a break. The room is not heard.", f"{keys('Ctrl', '2')} viser et stillbilde som sier at det er pause. Rommet høres ikke.")),
    (t("Closed", "Lukket"), t(f"{keys('Ctrl', '3')} stops everything that leaves the room. <a href=\"{url(lang, 'closed')}\">More about closed sessions</a>", f"{keys('Ctrl', '3')} stopper alt som forlater rommet. <a href=\"{url(lang, 'closed')}\">Mer om lukkede møter</a>")),
    (t("The same keys every time", "De samme tastene hver gang"), t("They do not change with what is on the screen, so you can find them after a month away.", "De endrer seg ikke med det som står på skjermen, så du finner dem igjen etter en måned borte.")),
]))}
{split(t("The agenda keeps up", "Agendaen følger med"), facts([
    (t("The next item", "Neste punkt"), t(f"{keys('Page Down')} moves on and {keys('Page Up')} goes back. A clicker for slides sends the same keys.", f"{keys('Page Down')} går videre og {keys('Page Up')} går tilbake. En klikker for lysbilder sender de samme tastene.")),
    (t("Out of order", "I en annen rekkefølge"), t(f"{keys('Ctrl', 'G')} goes to any item. {keys('Ctrl', 'Z')} takes back a change you did not mean.", f"{keys('Ctrl', 'G')} går til et hvilket som helst punkt. {keys('Ctrl', 'Z')} angrer et bytte du ikke mente.")),
    (t("A new item in the middle", "Et nytt punkt midt i møtet"), t(f"{keys('Ctrl', 'E')} changes the agenda while the meeting goes on. Items that keep their name keep their time.", f"{keys('Ctrl', 'E')} endrer agendaen mens møtet går. Punkter som beholder navnet, beholder tiden.")),
    (t("What it is for", "Hva det er godt for"), t("Those who watch see which item is on, and the recording gets a link to the start of each one.", "De som ser på, ser hvilket punkt som behandles, og opptaket får en lenke til starten av hvert punkt.")),
]))}
{split(t("Who is speaking", "Hvem som snakker"), facts([
    (t("The seats know", "Plassene vet det"), t("Each microphone has a name and a title in the room's setup. When it opens, the name is put on the picture.", "Hver mikrofon har et navn og en tittel i oppsettet av rommet. Når den åpnes, kommer navnet på bildet.")),
    (t("By hand", "For hånd"), t(f"{keys('Ctrl', 'T')}, a few letters of the name, and Enter.", f"{keys('Ctrl', 'T')}, noen bokstaver av navnet, og Enter.")),
    (t("The camera can turn", "Kameraet kan snu seg"), t("A camera that can be steered goes to the place you have saved for that seat.", "Et kamera som kan styres, går til plassen du har lagret for den stolen.")),
]))}
{split(t("Before the meeting", "Før møtet"), facts([
    (t("Get ready", "Gjør klart"), t(f"{keys('Ctrl', 'Enter')} takes the next meeting from the timetable, with its agenda.", f"{keys('Ctrl', 'Enter')} henter neste møte fra møteplanen, med agendaen.")),
    (t("Check", "Sjekk"), t(f"{keys('F5')} goes through cameras, sound, speech model and server, and says what is wrong in plain words.", f"{keys('F5')} går gjennom kameraer, lyd, talemodell og server, og sier med vanlige ord hva som er galt.")),
    (t("Practise", "Øv"), t("A practice runs as a meeting does. Nobody outside sees it, and nothing is kept.", "En øvelse går som et møte. Ingen utenfor ser den, og ingenting blir tatt vare på.")),
]) + shot(lang, "ready"))}
{closing(lang)}"""


def watch(lang):
    t = words(lang)
    return f"""
{page_head(JOB[lang]["watch"][0], t("Few people watch a whole meeting. Most care about one part of it: one talk, one decision, the ten minutes on the exam.",
                                    "Få ser et helt møte. De fleste bryr seg om én del av det: ett foredrag, ett vedtak, de ti minuttene om eksamen."), shot(lang, "read", True))}
{job(t("When something that concerns me has been said, I want to go straight to that part and hear it, without sitting through five hours.",
       "Når noe som angår meg er blitt sagt, vil jeg gå rett til den delen og høre det, uten å sitte gjennom fem timer."))}
{split(t("While the meeting is on", "Mens møtet pågår"), facts([
    (t("Video with captions", "Video med teksting"), t("The line being said is under the picture, with the name of the speaker when the room knows it.", "Linjen som blir sagt, står under bildet, med navnet på taleren når rommet vet det.")),
    (t("Which item is on", "Hvilket punkt som behandles"), t("The agenda is beside the video, with the item that is on now marked.", "Agendaen står ved siden av videoen, med punktet som behandles nå, markert.")),
    (t("Plain words about what is happening", "Vanlige ord om hva som skjer"), t("Not started, in recess, closed, ended: the page says which, and goes on by itself when the meeting does.", "Ikke startet, pause, lukket, avsluttet: Siden sier hvilken, og fortsetter av seg selv når møtet gjør det.")),
    (t("Nothing to install", "Ingenting å installere"), t("An ordinary web page, on a phone too. No account and no app.", "En vanlig nettside, også på mobilen. Ingen konto og ingen app.")),
]) + shot(lang, "watch"))}
{split(t("Afterwards", "Etterpå"), facts([
    (t("Straight to the item", "Rett til punktet"), t("Each agenda item is a link to where it began in the recording.", "Hvert punkt på agendaen er en lenke til der det begynte i opptaket.")),
    (t("Everything that was said", "Alt som ble sagt"), t("Under the video, with names and times. Press a line and the recording plays from there.", "Under videoen, med navn og tider. Trykk på en linje, og opptaket spiller derfra.")),
    (t("A link to the moment", "En lenke til øyeblikket"), t("Copy a link that opens the meeting at the second you are at.", "Kopier en lenke som åpner møtet på sekundet du er på.")),
    (t("Take it with you", "Ta det med deg"), t("Download what was said as a text file, and the whole recording as one MP4 file.", "Last ned det som ble sagt, som en tekstfil, og hele opptaket som én MP4-fil.")),
]))}
{split(t("Search", "Søk"), f'<div class="prose"><p>{t("One search field covers every meeting that has been published. Each hit is a line somebody said, with who, in which meeting and when, and it opens the recording there.", "Ett søkefelt dekker alle møtene som er lagt ut. Hvert treff er en linje noen sa, med hvem, i hvilket møte og når, og det åpner opptaket der.")}</p></div>' + shot(lang, "search"))}
{split(t("What is coming", "Det som kommer"), facts([
    (t("The timetable", "Møteplanen"), t("The first page shows the meetings that are to be, with time, room and agenda.", "Forsiden viser møtene som skal holdes, med tid, rom og agenda.")),
    (t("In your own calendar", "I din egen kalender"), t("Subscribe to the timetable, and a new or moved meeting shows up in your calendar.", "Abonner på møteplanen, så dukker et nytt eller flyttet møte opp i kalenderen din.")),
    (t("Share one meeting", "Del ett møte"), t("Each planned meeting has a link of its own to send to someone else.", "Hvert planlagte møte har sin egen lenke som kan sendes videre.")),
]) + shot(lang, "first"))}
{split(t("When the text is wrong", "Når teksten er feil"), f'<div class="prose"><p>{t("The captions are written by a machine, and the page says so until a person has checked them. Anyone can press a line and suggest what it should say. Nothing changes until the suggestion has been accepted by the one who looks after the meeting.", "Tekstingen er skrevet av en maskin, og siden sier det helt til et menneske har kontrollert den. Alle kan trykke på en linje og foreslå hva det skal stå. Ingenting blir endret før den som har ansvar for møtet, har godtatt forslaget.")}</p><p>{t("The pages are in Bokmål, Nynorsk and English.", "Sidene finnes på bokmål, nynorsk og engelsk.")}</p></div>')}
{closing(lang)}"""


def captions(lang):
    t = words(lang)
    return f"""
{page_head(JOB[lang]["captions"][0], t("The computer in the room writes the captions while people speak. Afterwards you listen, correct, and say that they have been checked.",
                                       "Maskinen i rommet skriver tekstingen mens folk snakker. Etterpå lytter du, retter og sier at den er kontrollert."), shot(lang, "correct", True))}
{job(t("When the meeting is over, I want captions I can stand behind without giving up an evening, because a recording that stays up has to be captioned.",
       "Når møtet er over, vil jeg ha en teksting jeg kan stå inne for uten å bruke en hel kveld, for et opptak som blir liggende, må tekstes."))}
{split(t("While people speak", "Mens folk snakker"), facts([
    (t("Written in the room", "Skrevet i rommet"), t("The speech model runs on the room's own computer. The sound is not sent to any service.", "Talemodellen går på rommets egen maskin. Lyden sendes ikke til noen tjeneste.")),
    (t("Made for Norwegian", "Laget for norsk"), t("The model is NB-Whisper, from the National Library of Norway.", "Modellen er NB-Whisper, fra Nasjonalbiblioteket.")),
    (t("Your names and terms", "Deres navn og faguttrykk"), t("A word list for the organisation, and one for each meeting, tells it how the speakers' names and the words of your field are spelled.", "En ordliste for organisasjonen, og én for hvert møte, forteller den hvordan navnene på talerne og ordene i faget skrives.")),
    (t("It makes mistakes", "Den gjør feil"), t("Names most of all, and where several speak at once. That is what the word lists, and the correcting afterwards, are for.", "Mest i navn, og der flere snakker samtidig. Det er det ordlistene, og rettingen etterpå, er til for.")),
]))}
{split(t("Afterwards", "Etterpå"), facts([
    (t("Listen where it matters", "Lytt der det teller"), t("The video is beside the text. Press a line to hear it, and write what was really said.", "Videoen står ved siden av teksten. Trykk på en linje for å høre den, og skriv det som faktisk ble sagt.")),
    (t("A name once", "Et navn én gang"), t("Replace a word in the whole meeting in one go, after seeing which lines it is in.", "Bytt et ord i hele møtet på én gang, etter å ha sett hvilke linjer det står i.")),
    (t("Who said it", "Hvem som sa det"), t("Change the speaker of a line when the room got it wrong.", "Endre taleren på en linje når rommet tok feil.")),
    (t("What the machine heard is kept", "Det maskinen hørte, blir tatt vare på"), t("A correction never overwrites it, so you can see what was changed.", "En rettelse skriver aldri over det, så du kan se hva som er endret.")),
]))}
{split(t("Help from those who watch", "Hjelp fra dem som ser på"), f'<div class="prose"><p>{t("Anyone who watches can suggest a correction to a line. You see the suggestion beside what stands there now, hear the line, and accept or dismiss it. You can turn suggestions off.", "Alle som ser på, kan foreslå en rettelse til en linje. Du ser forslaget ved siden av det som står der nå, hører linjen, og godtar eller avviser det. Du kan slå av forslag.")}</p></div>')}
{split(t("Say that they are checked", "Si at den er kontrollert"), facts([
    (t("Until then", "Fram til da"), t("The page says that the text was made by a machine and has not been checked.", "Siden sier at teksten er laget av en maskin og ikke kontrollert.")),
    (t("Approved", "Godkjent"), t("One button, and the page says that the captions are approved. Only a person, or an assistant you have allowed it, can press it.", "Én knapp, og siden sier at tekstingen er godkjent. Bare et menneske, eller en assistent du har gitt lov, kan trykke på den.")),
    (t("For public bodies in Norway", "For offentlige virksomheter"), t("The rules give you 14 days to caption a recording that stays up. The list of meetings shows which ones are waiting, and how many days are left.", "Reglene gir dere 14 dager på å tekste et opptak som blir liggende. Listen over møter viser hvilke som venter, og hvor mange dager som er igjen.")),
]))}
{split(t("When something should not be there", "Når noe ikke skal ligge ute"), rows([
    (t("Take out a passage", "Ta ut en del"), t("It goes from the video, the captions and the search at once. You keep the recording, so it can be put back.", "Den tas ut av video, teksting og søk samtidig. Dere beholder opptaket, så den kan settes inn igjen.")),
    (t("Withdraw the meeting", "Trekk tilbake møtet"), t("Video, captions and search hits go for everybody at once.", "Video, teksting og søketreff fjernes for alle med en gang.")),
]))}
{closing(lang)}"""


def closed(lang):
    t = words(lang)
    return f"""
{page_head(JOB[lang]["closed"][0], t("One key closes the meeting. From then on no picture, no sound and no text leaves the computer in the room, and nothing is recorded.",
                                     "Én tast lukker møtet. Fra da av forlater verken bilde, lyd eller tekst maskinen i rommet, og ingenting blir tatt opp."), scene("closed", closed_scene_alt(lang)))}
{job(t("When the doors close, I want to be certain that the room is no longer heard, without having to trust that I pressed the right thing.",
       "Når dørene lukkes, vil jeg være sikker på at rommet ikke lenger høres, uten å måtte stole på at jeg trykket riktig."))}
{split(t("When it is used", "Når det brukes"), f'<div class="prose"><p>{t("A council that has to discuss a matter behind closed doors. A board that comes to a personnel matter. A lecturer who wants to answer questions after the lecture without the camera. The key is the same.", "Et kommunestyre som må behandle en sak for lukkede dører. Et styre som kommer til en personalsak. En foreleser som vil svare på spørsmål etter forelesningen uten kamera. Tasten er den samme.")}</p></div>')}
{split(t("In the room", "I rommet"), facts([
    (t("One key", "Én tast"), t(f"{keys('Ctrl', '3')}, at any time: before the meeting, in the middle of it, or in a recess.", f"{keys('Ctrl', '3')}, når som helst: før møtet, midt i det eller i en pause.")),
    (t("It says closed when it is", "Det sier lukket når det er det"), t("The window shows “Closed session” only once the broadcast and the recording have really stopped.", "Vinduet viser «Lukket møte» først når sendingen og opptaket faktisk har stoppet.")),
    (t("Only a person in the room opens again", "Bare et menneske i rommet åpner igjen"), t("Going back on air is done at the window in the room. No program and no assistant can do it.", "Å gå på lufta igjen gjøres ved vinduet i rommet. Ingen programmer og ingen assistent kan gjøre det.")),
]) + shot(lang, "shut"))}
{split(t("For those who watch", "For dem som ser på"), f'<div class="prose"><p>{t("The page says that the meeting is closed, and the video is gone. When the meeting opens again, the page goes on by itself. In the recording, the closed part is simply not there.", "Siden sier at møtet er lukket, og videoen er borte. Når møtet åpnes igjen, fortsetter siden av seg selv. I opptaket finnes den lukkede delen rett og slett ikke.")}</p></div>')}
{split(t("How we know", "Hvordan vi vet det"), rows([
    (t("Written down and checked", "Skrevet ned og kontrollert"), t("The rule that nothing from a closed session is sent or recorded is written as a specification, and a program has gone through every order things can happen in.", "Regelen om at ingenting fra et lukket møte sendes eller tas opp, er skrevet som en spesifikasjon, og et program har gått gjennom alle rekkefølger ting kan skje i.")),
    (t("Tried with the real programs", "Prøvd med de ekte programmene"), t("A test runs a meeting with a closed session through the room and the server, and looks for what reached the server. Nothing does.", "En test kjører et møte med en lukket del gjennom rommet og serveren, og ser etter hva som nådde serveren. Ingenting gjør det.")),
    (t("What Svale cannot know", "Det Svale ikke kan vite"), t("A loudspeaker in the corridor, or a phone on the table, is outside what a program can see.", "En høyttaler i gangen, eller en telefon på bordet, er utenfor det et program kan se.")),
]))}
{split(t("If something slipped out anyway", "Hvis noe slapp ut likevel"), f'<div class="prose"><p>{t("Somebody may say too much in an open meeting. Afterwards you can take that passage out of the video, the captions and the search, or withdraw the whole meeting.", "Noen kan si for mye i et åpent møte. Etterpå kan du ta den delen ut av video, teksting og søk, eller trekke tilbake hele møtet.")}</p>{more(lang, "captions", t("Taking out a passage", "Ta ut en del"))}</div>')}
{closing(lang)}"""


def look(lang):
    t = words(lang)
    return f"""
{page_head(JOB[lang]["look"][0], t("The pages people watch on should look like yours, with your logo, your colour and your own words.",
                                   "Sidene folk ser møtet på, skal se ut som deres, med logoen, fargen og deres egne ord."), shot(lang, "look", True))}
{job(t("When we put our meetings out, I want them to look like ours, without hiring anybody to design it.", "Når vi legger ut møtene våre, vil jeg at de skal se ut som våre, uten å leie inn noen til å tegne det."))}
{split(t("On the pages", "På sidene"), facts([
    (t("A logo", "En logo"), t("A drawing or a picture file. It stands at the top of every page.", "En tegning eller en bildefil. Den står øverst på hver side.")),
    (t("One colour", "Én farge"), t("Choose it, and Svale works out the others so that text can be read against all of them, in light and dark.", "Velg den, så regner Svale ut de andre slik at tekst kan leses mot alle, i lyst og mørkt.")),
    (t("Your own words", "Deres egne ord"), t("Change any text on the pages, in each language: “lecture” for “meeting”, if that is what you hold.", "Endre hvilken som helst tekst på sidene, på hvert språk: «forelesning» for «møte», hvis det er det dere holder.")),
    (t("See it first", "Se det først"), t("The preview shows the page with what you have chosen before you save.", "Forhåndsvisningen viser siden med det du har valgt, før du lagrer.")),
]))}
{split(t("In the video", "I videoen"), f'<div class="prose"><p>{t("The speaker’s name, and the screens for a recess and for before the meeting, take your colour.", "Talerens navn, og skjermene for pause og for før møtet, får fargen deres.")}</p></div>')}
{split(t("What people get", "Det folk får"), rows([
    (t("Recordings, or only live", "Opptak, eller bare direkte"), t("Choose whether recording and text are published when a meeting is over. Without it, people can only watch live.", "Velg om opptak og tekst legges ut når et møte er over. Uten det kan folk bare se direkte.")),
    (t("How long", "Hvor lenge"), t("Set how many days a meeting is kept. Older ones are removed for good.", "Bestem hvor mange dager et møte tas vare på. Eldre møter fjernes for godt.")),
    (t("Suggestions", "Forslag"), t("Let those who watch suggest corrections to the text, or not.", "La dem som ser på, foreslå rettelser i teksten, eller la være.")),
]))}
{split(t("Several on one server", "Flere på én server"), f'<div class="prose"><p>{t("One server can hold several organisations: the faculties of a university, the companies in a group, the municipalities in a region. Each has its own address, its own keys and its own look.", "Én server kan romme flere organisasjoner: fakultetene ved et universitet, selskapene i et konsern, kommunene i en region. Hver har sin egen adresse, sine egne nøkler og sitt eget utseende.")}</p></div>')}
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
    (t("A key for each helper", "En nøkkel til hver hjelper"), t("In the admin pages, under Connections, you give it a name and choose what it may do.", "På adminsidene, under Tilkoblinger, gir du den et navn og velger hva den får gjøre.")),
    (t("What it can be allowed", "Det den kan få lov til"), t("Keep the timetable, correct captions, change the look, follow a meeting and move the agenda.", "Holde møteplanen, rette teksting, endre utseendet, følge et møte og flytte agendaen.")),
    (t("Off until you choose it", "Av til du velger det"), t("Approving captions, taking out passages, withdrawing meetings and changing settings.", "Å godkjenne teksting, ta ut deler, trekke tilbake møter og endre innstillinger.")),
    (t("Gone at once", "Borte med en gang"), t("Disconnect, and the key is worth nothing from that moment.", "Koble fra, og nøkkelen er verdiløs fra det øyeblikket.")),
]) + f'<p class="fine after">{t("The assistant speaks the Model Context Protocol, at <code>/mcp</code> on your server. An assistant that can only sign in through a web page (OAuth) can’t be connected yet.", "Assistenten snakker Model Context Protocol, på <code>/mcp</code> på serveren deres. En assistent som bare kan logge inn gjennom en nettside (OAuth), kan ikke kobles til ennå.")}</p>')}
{split(t("In the room", "I rommet"), facts([
    (t("It can prepare", "Den kan forberede"), t("Set up the room with you, make a meeting ready, and change the agenda.", "Sette opp rommet sammen med deg, gjøre et møte klart, og endre agendaen.")),
    (t("It can follow", "Den kan følge med"), t("Move to the next item during the meeting, if you want it to.", "Gå til neste punkt under møtet, hvis du vil det.")),
    (t("It can never go on air", "Den kan aldri gå på lufta"), t("It can ask the person in the room to start. Only that person can do it.", "Den kan be den som sitter i rommet, om å starte. Bare det mennesket kan gjøre det.")),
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
                (t("Next item, or back one", "Neste punkt, eller ett tilbake"), keys("Page Down") + " " + keys("Page Up")), (t("Go to an item", "Gå til et punkt"), keys("Ctrl", "G")),
                (t("Undo the change of item", "Angre byttet av punkt"), keys("Ctrl", "Z")), (t("Who is speaking", "Hvem som snakker"), keys("Ctrl", "T")), (t("Change the agenda", "Endre agendaen"), keys("Ctrl", "E")),
                (t("Room and server", "Rom og server"), keys("Ctrl", ",")), (t("Larger or smaller text", "Større eller mindre tekst"), keys("Ctrl", "+") + " " + keys("Ctrl", "−"))]
    return f"""
{page_head(t("A meeting from start to finish", "Et møte fra start til slutt"), t("What you do before, during and after. Most of it is three keys.", "Det du gjør før, under og etter. Det meste er tre taster."))}
{step("plan", t("A week before", "En uke før"), [
    (t("Put it in the timetable", "Legg det i møteplanen"), t("In the admin pages: a title, a time, a room, and the agenda if you have it. People see it at once.", "På adminsidene: tittel, tid, rom og agendaen hvis du har den. Folk ser det med en gang.")),
    (t("Moved or cancelled", "Flyttet eller avlyst"), t("Change it, and those who subscribe see the change in their calendars. A cancelled meeting stays, and says that it is cancelled.", "Endre det, så ser de som abonnerer, endringen i kalenderen. Et avlyst møte blir stående, og sier at det er avlyst.")),
    (t("Words for this meeting", "Ord for dette møtet"), t("Add names and terms that will come up, so the captions spell them right.", "Legg til navn og uttrykk som kommer opp, så tekstingen skriver dem riktig.")),
], shot(lang, "plan"))}
{step("ready", t("Half an hour before", "En halv time før"), [
    (t("Get ready", "Gjør klart"), t(f"{keys('Ctrl', 'Enter')} in the window in the room. Choose the meeting from the timetable.", f"{keys('Ctrl', 'Enter')} i vinduet i rommet. Velg møtet fra møteplanen.")),
    (t("Look at the list", "Se på listen"), t("Cameras, sound, speech model and server each get a line. Go on when each has its tick.", "Kameraer, lyd, talemodell og server får hver sin linje. Gå videre når alle har fått hake.")),
    (t("Those who are early", "De som er tidlig ute"), t("The page says that the meeting has not started, and begins by itself when it does.", "Siden sier at møtet ikke har startet, og begynner av seg selv når det gjør det.")),
], shot(lang, "ready"))}
{step("meeting", t("During the meeting", "Under møtet"), [
    (t("Start", "Start"), t(f"{keys('Ctrl', '1')} when the meeting begins.", f"{keys('Ctrl', '1')} når møtet begynner.")),
    (t("Follow the agenda", "Følg agendaen"), t(f"{keys('Page Down')} at each new item.", f"{keys('Page Down')} ved hvert nye punkt.")),
    (t("Recess", "Pause"), t(f"{keys('Ctrl', '2')}, and {keys('Ctrl', '1')} when you go on.", f"{keys('Ctrl', '2')}, og {keys('Ctrl', '1')} når dere fortsetter.")),
    (t("Close the doors", "Lukk dørene"), t(f"{keys('Ctrl', '3')}. Wait until the window says “Closed session”.", f"{keys('Ctrl', '3')}. Vent til vinduet sier «Lukket møte».")),
    (t("End", "Avslutt"), t(f"Choose <b>End the meeting</b> from the list of commands, {keys('Ctrl', 'Shift', 'P')}.", f"Velg <b>Avslutt møtet</b> fra listen over kommandoer, {keys('Ctrl', 'Shift', 'P')}.")),
], shot(lang, "room"))}
{step("after", t("The days after", "Dagene etter"), [
    (t("The recording comes by itself", "Opptaket kommer av seg selv"), t("When the meeting has ended, the server puts the video together and publishes it with the captions, if you have chosen that.", "Når møtet er slutt, setter serveren sammen videoen og legger den ut med tekstingen, hvis dere har valgt det.")),
    (t("Correct", "Rett"), t("Open the meeting in the admin pages. Listen where it matters, and correct.", "Åpne møtet på adminsidene. Lytt der det teller, og rett.")),
    (t("Look at the suggestions", "Se på forslagene"), t("If those who watched have suggested corrections, they are at the top.", "Hvis de som så på, har foreslått rettelser, står de øverst.")),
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
{page_head(t("Set Svale up", "Sett opp Svale"), t("Two parts: a server, where people watch, and the computer in the room. A person or an assistant can follow this.",
                                                  "To deler: en server, der folk ser på, og maskinen i rommet. Et menneske eller en assistent kan følge dette."))}
{job(t("When we decide to try Svale, I want it running in an afternoon, with nothing in it that only one person understands.",
       "Når vi bestemmer oss for å prøve Svale, vil jeg ha det i gang på en ettermiddag, uten noe i det som bare én person forstår."))}
{split(t("What you need", "Det du trenger"), '<div>' + code("git clone https://github.com/mmichelli/svale.git\ncd svale") + rows([
    (t("The source", "Kildekoden"), t("Svale is built from its source, which is on <a href=\"https://github.com/mmichelli/svale\">GitHub</a>. Both parts are built from the same folder. What Svale is built on, and under which licences, is <a href=\"https://github.com/mmichelli/svale/blob/main/THIRD-PARTY.md\">listed there</a>.", "Svale bygges fra kildekoden, som ligger på <a href=\"https://github.com/mmichelli/svale\">GitHub</a>. Begge delene bygges fra samme mappe. Hva Svale er bygget på, og med hvilke lisenser, <a href=\"https://github.com/mmichelli/svale/blob/main/THIRD-PARTY.md\">står der</a>.")),
    (t("A server", "En server"), t("A Linux computer with Docker, a name that points to it, such as <code>meetings.example.org</code>, and TCP 80 and 443 and UDP 9001–9050 reachable from the room and by those who watch.", "En Linux-maskin med Docker, et navn som peker til den, for eksempel <code>moter.eksempel.no</code>, og TCP 80 og 443 og UDP 9001–9050 som kan nås fra rommet og av dem som ser på.")),
    (t("Room on the disk", "Plass på disken"), t("A meeting takes about 1.5 GB an hour, twice: the recordings and the finished video.", "Et møte tar omtrent 1,5 GB i timen, to ganger: opptakene og den ferdige videoen.")),
    (t("A computer in the room", "En maskin i rommet"), t("Linux with GTK 4.14 and libadwaita 1.5 or later, as on Ubuntu 24.04. It needs the room's cameras and sound.", "Linux med GTK 4.14 og libadwaita 1.5 eller nyere, som på Ubuntu 24.04. Den trenger kameraene og lyden fra rommet.")),
]) + '</div>')}
{split(t("The server", "Serveren"), '<div>' + code(f"""cd deploy
echo "SVALE_NAME={t("meetings.example.org", "moter.eksempel.no")}" &gt; .env
docker compose up -d --build
docker compose exec svale svale-relay add {t('acme "Acme"', 'eksempel "Eksempel AS"')}""") + rows([
    (t("A short name and a full one", "Et kort navn og et fullt"), t("The last command adds an organisation. Its pages are at <code>/acme</code>. Run it again for each further organisation on the same server.", "Den siste kommandoen legger til en organisasjon. Sidene dens ligger på <code>/eksempel</code>. Kjør den igjen for hver organisasjon til på samme server.")),
    (t("Two keys, shown once", "To nøkler, vist én gang"), t("The command shows them. Put them where you keep your passwords. A person should do this, not an assistant.", "Kommandoen viser dem. Legg dem der dere oppbevarer passordene. Dette skal et menneske gjøre, ikke en assistent.")),
    (t("The room key", "Romnøkkelen"), t("Goes into the window in the room.", "Skal inn i vinduet i rommet.")),
    (t("The admin key", "Adminnøkkelen"), t("Opens <code>/admin</code>: the meetings, the timetable, the look of the pages and every connection.", "Åpner <code>/admin</code>: møtene, møteplanen, utseendet på sidene og alle tilkoblinger.")),
    (t("See that it works", "Se at det virker"), t("<code>/healthz</code> says <code>\"ok\":true</code>, and <code>/acme</code> shows an empty archive.", "<code>/healthz</code> sier <code>\"ok\":true</code>, og <code>/eksempel</code> viser et tomt arkiv.")),
]) + '</div>')}
{split(t("The computer in the room", "Maskinen i rommet"), '<div>' + code("scripts/build.sh release\npackaging/linux/install.sh") + rows([
    (t("What it does", "Det den gjør"), t("Puts Svale among your applications and fetches the speech model, 375 MB, once. No administrator password is needed.", "Legger Svale blant programmene og henter talemodellen, 375 MB, én gang. Du trenger ikke administratorpassord.")),
    (t("Set up the room", "Sett opp rommet"), t("Write the organisation's name, add the cameras, and choose where the sound comes from.", "Skriv navnet på organisasjonen, legg til kameraene, og velg hvor lyden kommer fra.")),
    (t("The seats", "Plassene"), t("Paste microphone, name and title from a spreadsheet.", "Lim inn mikrofon, navn og tittel fra et regneark.")),
    (t("The server", "Serveren"), t("Write the server's address and the room key. A person should do this.", "Skriv adressen til serveren og romnøkkelen. Dette skal et menneske gjøre.")),
    (t("Practise first", "Øv først"), t("Run through a meeting. Nobody outside sees it, and nothing is kept.", "Kjør gjennom et møte. Ingen utenfor ser det, og ingenting blir tatt vare på.")),
    (t("To remove it", "For å fjerne det"), t("<code>~/.local/lib/svale/uninstall.sh</code> removes the program and leaves recordings and setup.", "<code>~/.local/lib/svale/uninstall.sh</code> fjerner programmet og lar opptak og oppsett stå.")),
]) + '</div>')}
{split(t("With an assistant", "Med en assistent"), f'<div class="prose"><p>{t("Give your assistant <a href=\"/llms.txt\">llms.txt</a>. It has all of this as commands, and marks the steps that only a person should do: the keys.", "Gi assistenten <a href=\"/llms.txt\">llms.txt</a>. Den har alt dette som kommandoer, og merker stegene bare et menneske skal gjøre: nøklene. Den er på engelsk.")}</p>{more(lang, "assistant", t("What an assistant can do afterwards", "Det en assistent kan gjøre etterpå"))}</div>')}
{split(t("Looking after it", "Å passe på det"), rows([
    (t("Save the database", "Ta vare på databasen"), t("<code>svale-relay backup /data/backup.db</code>, and copy the folder <code>/data/meetings</code> too.", "<code>svale-relay backup /data/backup.db</code>, og kopier mappen <code>/data/meetings</code> også.")),
    (t("Hand over everything", "Lever ut alt"), t("<code>svale-relay export acme /data/export</code> writes every meeting as ordinary files.", "<code>svale-relay export eksempel /data/export</code> skriver hvert møte som vanlige filer.")),
    (t("New keys", "Nye nøkler"), t("<code>svale-relay keys acme</code> replaces a lost key, and stops both old ones.", "<code>svale-relay keys eksempel</code> erstatter en mistet nøkkel, og stopper begge de gamle.")),
]))}
"""


def private(lang):
    t = words(lang)
    return f"""
{page_head(t("What Svale keeps, and where", "Hva Svale tar vare på, og hvor"), t("Everything is on two computers you control: the one in the room, and your server. No other service takes part.",
                                                                                "Alt ligger på to maskiner dere har hånd om: den i rommet, og serveren. Ingen andre tjenester er med."))}
{split(t("Those who watch", "De som ser på"), facts([
    (t("No account", "Ingen konto"), t("Nobody signs in to watch, search or read.", "Ingen logger inn for å se, søke eller lese.")),
    (t("No cookies, no tracking", "Ingen informasjonskapsler, ingen sporing"), t("The pages load nothing from other websites. The browser remembers which language you chose, on your own device.", "Sidene henter ingenting fra andre nettsteder. Nettleseren husker hvilket språk du valgte, på din egen enhet.")),
    (t("No list of viewers", "Ingen liste over seere"), t("Svale keeps no record of who watched what.", "Svale fører ingen oversikt over hvem som så hva.")),
    (t("A suggestion is only its text", "Et forslag er bare teksten"), t("When you suggest a correction, the line and your text are sent, and nothing about you. The form asks you not to write about yourself.", "Når du foreslår en rettelse, sendes linjen og teksten din, og ingenting om deg. Skjemaet ber deg om ikke å skrive noe om deg selv.")),
]))}
{split(t("The meeting itself", "Selve møtet"), rows([
    (t("In the room", "I rommet"), t("The recordings, the text and the room's setup are on the room's computer. Speech is turned into text there, and the sound goes to no service.", "Opptakene, teksten og oppsettet av rommet ligger på maskinen i rommet. Tale gjøres om til tekst der, og lyden går ikke til noen tjeneste.")),
    (t("On the server", "På serveren"), t("The video, the captions, the timetable and your settings.", "Videoen, tekstingen, møteplanen og innstillingene deres.")),
    (t("Closed sessions", "Lukkede møter"), t(f"Are not sent and not recorded. <a href=\"{url(lang, 'closed')}\">How that works</a>", f"Sendes ikke og tas ikke opp. <a href=\"{url(lang, 'closed')}\">Slik virker det</a>")),
    (t("A practice", "En øvelse"), t("Never reaches the server, and nothing of it is left afterwards.", "Når aldri serveren, og ingenting av den er igjen etterpå.")),
]))}
{split(t("What you decide", "Det dere bestemmer"), rows([
    (t("Who can reach the pages", "Hvem som når sidene"), t("Svale asks nobody to sign in. Whether the server is open to the internet or only to your own network is yours to choose.", "Svale ber ingen om å logge inn. Om serveren er åpen mot internett eller bare mot deres eget nett, er det dere som velger.")),
    (t("Whether recordings are published", "Om opptak legges ut"), t("Without it, people can only watch live, and you keep the recordings.", "Uten det kan folk bare se direkte, og dere beholder opptakene.")),
    (t("How long they are kept", "Hvor lenge de tas vare på"), t("Set a number of days. Older meetings are removed for good.", "Sett et antall dager. Eldre møter fjernes for godt.")),
    (t("Taking things away", "Å ta bort noe"), t("A passage can be taken out for those who watch, and a whole meeting withdrawn.", "En del kan tas ut for dem som ser på, og et helt møte trekkes tilbake.")),
    (t("Moving away", "Å flytte"), t("Everything can be handed over as ordinary files, and an organisation removed from the server for good.", "Alt kan leveres ut som vanlige filer, og en organisasjon fjernes fra serveren for godt.")),
]))}
{split(t("Keys and helpers", "Nøkler og hjelpere"), f'<div class="prose"><p>{t("The admin pages open with a key, kept by the browser until the tab is closed. A helper, a program or an assistant, gets a key of its own that allows only what you chose, and can be stopped at once.", "Adminsidene åpnes med en nøkkel, som nettleseren tar vare på til fanen lukkes. En hjelper, et program eller en assistent, får sin egen nøkkel som bare tillater det du valgte, og kan stoppes med en gang.")}</p></div>')}
{split(t("This website", "Dette nettstedet"), f'<div class="prose"><p>{t("No cookies and no tracking. The typeface is on the site itself.", "Ingen informasjonskapsler og ingen sporing. Skrifttypen ligger på nettstedet selv.")}</p></div>')}
"""


def faq(lang):
    t = words(lang)
    return f"""
{page_head(t("Questions", "Spørsmål"), t("The things people ask first.", "Det folk spør om først."))}
{split(t("Is it for us?", "Er det noe for oss?"), rows([
    (t("What kind of meetings?", "Hva slags møter?"), t("Any that happen in one room and should reach more people than fit in it: lectures, conferences, all-hands, councils, boards, annual meetings. The pictures on this site show a made-up university college.", "Alle som skjer i ett rom og bør nå flere enn dem som får plass: forelesninger, konferanser, allmøter, kommunestyrer, styrer, årsmøter. Bildene på dette nettstedet viser en oppdiktet høgskole.")),
    (t("How do we try it?", "Hvordan prøver vi det?"), t(f"<a href=\"{url(lang, 'setup')}\">Set it up</a> and run a practice meeting. It goes as a real one does, nobody outside sees it, and nothing is kept. Practise in your own room, with your own cameras and microphones, before the first real meeting.", f"<a href=\"{url(lang, 'setup')}\">Sett det opp</a> og kjør et øvingsmøte. Det går som et ekte, ingen utenfor ser det, og ingenting blir tatt vare på. Øv i deres eget rom, med deres egne kameraer og mikrofoner, før det første ekte møtet.")),
    (t("What does it cost?", "Hva koster det?"), t("Nothing. Svale is open source under the MIT licence. You need a server and a computer in the room.", "Ingenting. Svale er åpen kildekode med MIT-lisens. Dere trenger en server og en maskin i rommet.")),
    (t("Can several rooms share a server?", "Kan flere rom dele en server?"), t("Yes. One server holds several organisations, each with its own pages, keys and look, and several rooms can be on air at the same time.", "Ja. Én server rommer flere organisasjoner, hver med egne sider, nøkler og utseende, og flere rom kan være på lufta samtidig.")),
    (t("Can we limit who watches?", "Kan vi begrense hvem som ser på?"), t("Not in Svale itself: the pages have no sign-in. For an internal meeting, keep the server on your own network or behind your own sign-in.", "Ikke i Svale selv: Sidene har ingen innlogging. For et internt møte lar dere serveren stå på eget nett eller bak deres egen innlogging.")),
    (t("Does it use a cloud service?", "Bruker det en skytjeneste?"), t("No. Speech is turned into text in the room, and the video is on your own server.", "Nei. Tale gjøres om til tekst i rommet, og videoen ligger på deres egen server.")),
    (t("Who makes it?", "Hvem lager det?"), t("Svale is made in Norway, as a sister of <a href=\"https://elg.michelli.no/\">Elg</a> and <a href=\"https://ravn.michelli.no/\">Ravn</a>.", "Svale lages i Norge, som en søster av <a href=\"https://elg.michelli.no/no/\">Elg</a> og <a href=\"https://ravn.michelli.no/no/\">Ravn</a>.")),
]))}
{split(t("In the room", "I rommet"), rows([
    (t("Which cameras?", "Hvilke kameraer?"), t("Cameras the computer sees as its own, and network cameras that send RTSP. A camera that takes VISCA over the network can be turned towards the one who speaks.", "Kameraer maskinen ser som sine egne, og nettverkskameraer som sender RTSP. Et kamera som tar VISCA over nettet, kan snus mot den som snakker.")),
    (t("Which languages?", "Hvilke språk?"), t("The captions are for Norwegian. The window is in Norwegian or English, and the pages people watch on in Bokmål, Nynorsk and English.", "Tekstingen er for norsk. Vinduet er på norsk eller engelsk, og sidene folk ser møtet på, på bokmål, nynorsk og engelsk.")),
    (t("What if the connection to the server drops?", "Hva om forbindelsen til serveren faller ut?"), t("The meeting goes on and is recorded in the room. Those who watch live lose the picture until the connection is back, and the recording is complete afterwards.", "Møtet fortsetter og tas opp i rommet. De som ser direkte, mister bildet til forbindelsen er tilbake, og opptaket er helt etterpå.")),
    (t("What if the computer stops?", "Hva om maskinen stopper?"), t("What was recorded is kept. Start Svale again and it carries on where it was. After a power cut the meeting waits in recess until you go on, so that a room is never put on air by itself.", "Det som er tatt opp, blir tatt vare på. Start Svale igjen, så fortsetter det der det var. Etter et strømbrudd venter møtet i pause til du fortsetter, slik at et rom aldri settes på lufta av seg selv.")),
    (t("Do I have to remember the keys?", "Må jeg huske tastene?"), t(f"No. {keys('Ctrl', 'Shift', 'P')} shows everything Svale can do, with the key beside it, and the three that matter are written in the window.", f"Nei. {keys('Ctrl', 'Shift', 'P')} viser alt Svale kan gjøre, med tasten ved siden av, og de tre som teller, står i vinduet.")),
]))}
{split(t("For those who watch", "For dem som ser på"), rows([
    (t("Do people need an app?", "Trenger folk en app?"), t("No. It is a web page, and it works on a phone.", "Nei. Det er en nettside, og den virker på mobilen.")),
    (t("How many can watch at once?", "Hvor mange kan se samtidig?"), t("One server carried 5,000 viewers in a test with a light picture. With a full picture, at about 3 Mbit/s for each viewer, it is the connection that sets the limit: 300 viewers need 1 Gbit/s. For more, put a cache in front.", "Én server bar 5000 seere i en test med et lett bilde. Med fullt bilde, omtrent 3 Mbit/s for hver seer, er det forbindelsen som setter grensen: 300 seere trenger 1 Gbit/s. For flere setter dere en mellomlagring foran.")),
    (t("How far behind is it?", "Hvor langt etter er det?"), t("A few seconds.", "Noen sekunder.")),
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
    return ("# Svale\n\n> Svale sends a meeting out from the room with captions, and keeps it so that people find the part they care about: a lecture, a conference, an all-hands, a council. "
            "One program runs on a Linux computer in the room and one on the organisation's own server. The captions are made for Norwegian speech.\n\n"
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
