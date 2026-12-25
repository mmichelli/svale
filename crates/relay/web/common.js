// What all the pages share: the languages, and a few small helpers.
const TEXT = {
  nb: { skip: "Hopp til innholdet", language: "Språk", meetings: "Møter", search_label: "Søk i alt som er sagt", search: "Søk", clear: "Vis alle møter", live: "Direkte nå", recess: "Pause", closed: "Lukket møte", idle: "Ikke startet", soon: "Opptaket gjøres klart",
    none: "Ingen møter er lagt ut ennå.", no_hits: "Ingen treff på «{q}». Prøv færre ord, eller bare begynnelsen av et ord.", hits: "Sagt {n} ganger", cases: "Agenda", on_item: "Sak {n}: {title}", more: "og {n} til", in_cases: "På agendaen: «{q}»", what_said: "Hva som ble sagt", in_meeting: "Søk i møtet",
    machine: "Teksten er laget av en maskin og ikke kontrollert ennå. Lytt til opptaket før du siterer.", checked: "Teksten er kontrollert av kommunen.", stand_idle: "Møtet har ikke startet", stand_idle_more: "Siden begynner å vise møtet av seg selv.",
    stand_recess: "Møtet har pause", stand_recess_more: "Sendingen fortsetter av seg selv.", stand_closed: "Møtet er lukket", stand_closed_more: "Ingenting sendes eller tas opp nå. Sendingen fortsetter hvis møtet åpnes igjen.",
    stand_soon: "Møtet er over", stand_soon_more: "Opptaket gjøres klart og kommer her om litt.", away: "Får ikke kontakt. Prøver igjen.", captions_soon: "Tekstingen kommer her noen sekunder etter at det er sagt.", copy: "Kopier lenke hit", copied: "Lenken er kopiert", download: "Last ned teksten", nothing_here: "Fant ikke møtet. Det kan være trukket tilbake.", unknown: "Ukjent taler", not_timed: "Uten tid",
    fix_title: "Rett teksting", key_label: "Administratornøkkel", key_help: "Nøkkelen ble vist da kommunen ble lagt til på tjeneren. Den huskes til du lukker fanen.", open: "Åpne", out: "Lås", key_wrong: "Nøkkelen er ikke riktig.", days: "{n} dager igjen til tekstingen skal være riktig", day: "Siste dag for å rette tekstingen", late: "Fristen for tekstingen gikk ut for {n} dager siden", approved: "Tekstingen er godkjent", approve: "Godkjenn tekstingen",
    speaker: "Taler", line_text: "Tekst", play: "Spill fra {t}", saved: "Lagret", saving: "Lagrer", not_saved: "Ikke lagret: {e}", heard: "Maskinen hørte: {t}", nameless: "Bare linjer uten navn", all_lines: "Alle linjer", cut_title: "Ta ut en del", cut_help: "Delen tas ut av video, teksting og søk samtidig. Opptaket beholdes hos kommunen, så den kan settes inn igjen.", from: "Fra", to: "Til", cut: "Ta ut delen", uncut: "Sett inn igjen", was_cut: "Tatt ut",
    withdraw: "Trekk tilbake møtet", withdraw_ask: "Trekke tilbake hele møtet?", withdraw_help: "Video, teksting og søketreff fjernes for alle med en gang. Det kan ikke angres her.", cancel: "Avbryt", withdrawn: "Trukket tilbake", back: "Alle møter", see: "Se siden publikum ser", making: "Videoen lages", waiting: "Venter på opptak fra salen", log: "Det som er gjort", bad_time: "Skriv tiden som 1:23:45." },
  nn: { skip: "Hopp til innhaldet", language: "Språk", meetings: "Møte", search_label: "Søk i alt som er sagt", search: "Søk", clear: "Vis alle møta", live: "Direkte no", recess: "Pause", closed: "Lukka møte", idle: "Ikkje starta", soon: "Opptaket blir gjort klart",
    none: "Ingen møte er lagde ut enno.", no_hits: "Ingen treff på «{q}». Prøv færre ord, eller berre byrjinga av eit ord.", hits: "Sagt {n} gonger", cases: "Agenda", on_item: "Sak {n}: {title}", more: "og {n} til", in_cases: "På agendaen: «{q}»", what_said: "Kva som vart sagt", in_meeting: "Søk i møtet",
    machine: "Teksten er laga av ei maskin og ikkje kontrollert enno. Lytt til opptaket før du siterer.", checked: "Teksten er kontrollert av kommunen.", stand_idle: "Møtet har ikkje starta", stand_idle_more: "Sida byrjar å vise møtet av seg sjølv.",
    stand_recess: "Møtet har pause", stand_recess_more: "Sendinga held fram av seg sjølv.", stand_closed: "Møtet er lukka", stand_closed_more: "Ingenting blir sendt eller teke opp no. Sendinga held fram dersom møtet blir opna att.",
    stand_soon: "Møtet er over", stand_soon_more: "Opptaket blir gjort klart og kjem her om litt.", away: "Får ikkje kontakt. Prøver igjen.", captions_soon: "Tekstinga kjem her nokre sekund etter at det er sagt.", copy: "Kopier lenkje hit", copied: "Lenkja er kopiert", download: "Last ned teksten", nothing_here: "Fann ikkje møtet. Det kan vere trekt tilbake.", unknown: "Ukjend talar", not_timed: "Utan tid" },
  en: { skip: "Skip to the content", language: "Language", meetings: "Meetings", search_label: "Search everything that was said", search: "Search", clear: "Show all meetings", live: "Live now", recess: "In recess", closed: "Closed session", idle: "Not started", soon: "Recording on its way",
    none: "No meetings have been published yet.", no_hits: "Nothing found for “{q}”. Try fewer words, or only the beginning of a word.", hits: "Said {n} times", cases: "Agenda", on_item: "Item {n}: {title}", more: "and {n} more", in_cases: "On the agenda: “{q}”", what_said: "What was said", in_meeting: "Search this meeting",
    machine: "This text was made by a machine and has not been checked yet. Listen to the recording before quoting it.", checked: "The municipality has checked this text.", stand_idle: "The meeting has not started", stand_idle_more: "This page will show it by itself.",
    stand_recess: "The meeting is in recess", stand_recess_more: "The broadcast goes on by itself.", stand_closed: "The meeting is closed", stand_closed_more: "Nothing is being sent or recorded. The broadcast goes on if the meeting is opened again.",
    stand_soon: "The meeting is over", stand_soon_more: "The recording is being prepared and will be here shortly.", away: "No connection. Trying again.", captions_soon: "Captions come here a few seconds after the words are said.", copy: "Copy link to here", copied: "Link copied", download: "Download the text", nothing_here: "This meeting was not found. It may have been withdrawn.", unknown: "Unknown speaker", not_timed: "No time",
    fix_title: "Correct captions", key_label: "Admin key", key_help: "The key was shown when the municipality was added on the server. It is remembered until you close the tab.", open: "Open", out: "Lock", key_wrong: "That key is not right.", days: "{n} days left until the captions have to be right", day: "Last day to correct the captions", late: "The captions were due {n} days ago", approved: "Captions approved", approve: "Approve captions",
    speaker: "Speaker", line_text: "Text", play: "Play from {t}", saved: "Saved", saving: "Saving", not_saved: "Not saved: {e}", heard: "The machine heard: {t}", nameless: "Only lines without a name", all_lines: "All lines", cut_title: "Take out a passage", cut_help: "The passage goes from the video, the captions and the search at once. The municipality keeps the recording, so it can be put back.", from: "From", to: "To", cut: "Take out passage", uncut: "Put back", was_cut: "Taken out",
    withdraw: "Withdraw meeting", withdraw_ask: "Withdraw the whole meeting?", withdraw_help: "Video, captions and search results go for everybody at once. This can't be undone here.", cancel: "Cancel", withdrawn: "Withdrawn", back: "All meetings", see: "See the public page", making: "The video is being made", waiting: "Waiting for recordings from the chamber", log: "What has been done", bad_time: "Write the time as 1:23:45." },
};
const NAMES = { nb: "Bokmål", nn: "Nynorsk", en: "English" };
let keep = {}; try { keep = localStorage; } catch {}
const asked = new URLSearchParams(location.search).get("lang");
export let tongue = TEXT[asked] ? asked : TEXT[keep.lang] ? keep.lang : navigator.languages.some(l => /^(nb|no|nn|da|sv)/i.test(l)) ? (navigator.languages.some(l => /^nn/i.test(l)) ? "nn" : "nb") : "en";
export const t = (k, v = {}) => (TEXT[tongue][k] ?? TEXT.nb[k] ?? k).replace(/\{(\w+)\}/g, (_, n) => v[n]);
export const $ = (s, from = document) => from.querySelector(s);
/** An element with its attributes and what is in it.  Text is always put in as text. */
export function el(tag, more = {}, ...inside) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(more)) { if (k.startsWith("on")) e.addEventListener(k.slice(2), v); else if (v === true) e.setAttribute(k, ""); else if (v !== false && v != null) e.setAttribute(k, v); }
  e.append(...inside.filter(x => x != null)); return e;
}
// Not every browser has a Nynorsk calendar.  Only the days' names differ from Bokmål.
const DAYS = { mandag: "måndag", tirsdag: "tysdag", onsdag: "onsdag", torsdag: "torsdag", fredag: "fredag", lørdag: "laurdag", søndag: "sundag" };
export const day = (ms, o = { day: "numeric", month: "long" }) => { const s = new Intl.DateTimeFormat(tongue === "en" ? "en-GB" : "nb-NO", { timeZone: "Europe/Oslo", ...o }).format(ms); return tongue === "nn" ? s.replace(/^\p{L}+dag/u, d => DAYS[d] ?? d) : s; };
export const clock = ms => { const s = Math.floor(ms / 1000), p = n => String(n).padStart(2, "0"); return s >= 3600 ? `${Math.floor(s / 3600)}:${p(Math.floor(s / 60) % 60)}:${p(s % 60)}` : `${Math.floor(s / 60)}:${p(s % 60)}`; };
export async function get(url, more) { const r = await fetch(url, more); if (!r.ok) throw Object.assign(new Error((await r.json().catch(() => ({}))).error ?? r.statusText), { status: r.status }); return r.json(); }
/** The text with the words that were looked for marked. */
export function marked(text, q) {
  const words = q.split(/[^\p{L}\p{N}]+/u).filter(Boolean).map(w => w.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"));
  if (!words.length) return [text];
  return text.split(new RegExp(`(?<![\\p{L}\\p{N}])(${words.join("|")})`, "giu")).map((p, i) => i % 2 ? el("mark", {}, p) : p);
}
let redraw = () => {};
/** Put the words in, and draw again when another language is chosen. */
export function begin(draw) {
  redraw = draw;
  const box = $(".tongues"); box.setAttribute("role", "group");
  box.append(...Object.keys(TEXT).map(l => el("button", { lang: l, "data-l": l, onclick: () => { tongue = l; try { keep.lang = l; } catch {} words(); redraw(); } }, NAMES[l])));
  words(); draw();
}
function words() {
  document.documentElement.lang = tongue;
  $(".tongues").setAttribute("aria-label", t("language"));
  for (const b of document.querySelectorAll(".tongues button")) b.setAttribute("aria-pressed", b.dataset.l === tongue);
  for (const e of document.querySelectorAll("[data-t]")) e.textContent = t(e.dataset.t);
}
