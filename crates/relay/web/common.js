// What all the pages share: the languages, and a few small helpers.
// TEXT is put in front of this file: the words of texts.json.
/** What the municipality has made its own. */
export const look = JSON.parse(document.documentElement.dataset.look || "{}");
const NAMES = { nb: "Bokmål", nn: "Nynorsk", en: "English", ...look.languages };
for (const l of Object.keys(NAMES)) TEXT[l] = { ...TEXT[l], ...look.texts?.[l] };
if (new URLSearchParams(location.search).has("embed")) document.documentElement.classList.add("embed");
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
/** The day and the hour in Norway, wherever the reader is. */
export const when = ms => t("when", { d: day(ms, { weekday: "long", day: "numeric", month: "long", ...(day(ms, { year: "numeric" }) !== day(Date.now(), { year: "numeric" }) && { year: "numeric" }) }), t: day(ms, { hour: "2-digit", minute: "2-digit" }) });
/** The same, nearer: today and tomorrow by their names. */
export const near = ms => { const d = x => day(x, { year: "numeric", month: "2-digit", day: "2-digit" }), h = day(ms, { hour: "2-digit", minute: "2-digit" }); return d(ms) === d(Date.now()) ? t("today", { t: h }) : d(ms) === d(Date.now() + 864e5) ? t("tomorrow", { t: h }) : when(ms); };
/** An item by its number, unless its name has one already. */
export const item = (n, title) => /^(sak|item)\b/i.test(title) ? title : t("on_item", { n, title });
export function icon(name) { const s = document.createElementNS("http://www.w3.org/2000/svg", "svg"), u = document.createElementNS("http://www.w3.org/2000/svg", "use"); s.setAttribute("class", "i"); s.setAttribute("aria-hidden", "true"); u.setAttribute("href", `/web/icons.svg#${name}`); s.append(u); return s; }
/** Hand a link on, by the telephone's own way or the clipboard.  `say` is told how it went. */
export async function share(url, title, say) {
  const u = new URL(url, location.href).href;
  if (navigator.share && matchMedia("(pointer: coarse)").matches) { try { await navigator.share({ url: u, title }); } catch {} return; }
  try { await navigator.clipboard.writeText(u); say(t("copied")); } catch { say(u); }
}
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
  const pick = el("select", { onchange: () => { tongue = pick.value; try { keep.lang = tongue; } catch {} words(); redraw(); } }, ...Object.keys(TEXT).map(l => el("option", { value: l, lang: l }, NAMES[l])));
  pick.value = tongue; $(".tongues").append(pick);
  if (look.about || look.links) $(".page")?.append(el("footer", {}, el("p", { id: "about" }), look.links ? el("ul", {}, ...look.links.map(l => el("li", {}, el("a", { href: l.url }, l.text)))) : null));
  words(); draw();
}
function words() {
  document.documentElement.lang = tongue;
  $(".tongues select").setAttribute("aria-label", t("language"));
  for (const e of document.querySelectorAll("[data-p]")) e.placeholder = t(e.dataset.p);
  const about = $("#about"); if (about) about.textContent = look.about?.[tongue] ?? look.about?.nb ?? "";
  for (const e of document.querySelectorAll("[data-t]")) e.textContent = t(e.dataset.t);
}
