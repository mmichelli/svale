import { $, begin, clock, day, el, get, marked, share, t, when } from "/web/common.js";
const slug = location.pathname.slice(1), form = $(".find"), input = $("#q");
const planned = +new URLSearchParams(location.search).get("plan"); let plans = [], archive = true;
let all, hits, q = new URLSearchParams(location.search).get("q") ?? "";
input.value = q;
const state = m => m.state === "active" ? el("span", { class: "onair" }, t("live")) : m.state === "ended" ? (m.video || !m.archive ? null : t("soon")) : t(m.state);
const full = ms => day(ms, { day: "numeric", month: "long", year: "numeric" });
const toCase = (m, c, inside) => c.at_ms == null ? el("span", {}, ...inside) : el("a", { href: `/m/${m.id}?sak=${c.n}` }, ...inside);
const say = x => { const done = $("#shared"); if (!done) return; done.textContent = x; setTimeout(() => done.textContent = "", 4000); };
const ways = p => [el("button", { class: "do quiet", "aria-label": `${t("share")}: ${p.title}, ${when(p.at)}`, onclick: () => share(`/p/${p.id}`, `${p.title}, ${when(p.at)}`, say) }, t("share")), p.cancelled ? null : el("a", { href: `/api/${slug}/plans/${p.id}/mote.ics`, "aria-label": `${t("to_calendar")}: ${p.title}, ${when(p.at)}` }, t("to_calendar"))];
const items = (titles, now) => titles.length ? el("ol", { "aria-label": t("cases") }, ...titles.map((x, n) => el("li", { class: n + 1 === now && "here", "aria-current": n + 1 === now && "true" }, el("i", {}, n + 1), el("b", {}, x)))) : "";
/** The one meeting at the top: what a link asked for, or what is on, or what comes next. */
function first() {
  const on = all?.find(m => ["active", "recess", "closed"].includes(m.state)), asked = plans.find(p => p.id === planned);
  return asked ? { p: asked } : on ? { m: on } : { p: plans.find(p => !p.cancelled) };
}
function drawNow({ m, p }) {
  const box = $("#now"); box.hidden = !!q || (!m && !p); box.replaceChildren(); if (box.hidden) return;
  if (m) box.append(el("div", {}, el("p", {}, m.state === "active" ? el("span", { class: "onair" }, t("live")) : t(`stand_${m.state}`)), el("h2", {}, m.title), m.item ? el("p", {}, t("on_item", { n: m.item, title: m.agenda[m.item - 1]?.title ?? "" })) : null, el("div", { class: "share" }, el("a", { class: "do", href: `/m/${m.id}` }, t("watch")))), items(m.agenda.map(c => c.title), m.item));
  else box.append(el("div", { id: `plan-${p.id}` }, el("p", { class: p.cancelled && "cancelled" }, t(p.cancelled ? "cancelled" : p.id === planned ? "planned" : "next")), el("h2", {}, p.title), el("p", {}, el("time", { datetime: new Date(p.at).toISOString() }, when(p.at)), p.room), el("div", { class: "share" }, ...ways(p))), items(p.agenda));
}
function drawComing(top) {
  const rest = plans.filter(p => p !== top), box = $("#coming"); box.hidden = !!q || !plans.length; if (box.hidden) return;
  box.replaceChildren(...(rest.length ? [el("h2", {}, t("coming")), el("ul", { class: "meetings" }, ...rest.map(p => el("li", { class: p.cancelled && "off" }, el("time", { datetime: new Date(p.at).toISOString() }, when(p.at)),
      el("div", {}, el("h3", {}, p.title), p.cancelled ? el("p", { class: "cancelled" }, t("cancelled")) : null, p.room ? el("p", {}, p.room) : null,
        p.agenda.length ? el("details", {}, el("summary", {}, t("all_items")), el("ol", {}, ...p.agenda.map(i => el("li", {}, i)))) : null, el("div", { class: "share" }, ...ways(p))))))] : []),
    el("div", { class: "share" }, el("a", { href: `webcal://${location.host}/api/${slug}/moter.ics` }, t("subscribe")), el("button", { class: "do quiet", onclick: () => share(`/${slug}`, document.title, say) }, t("share_all")), el("span", { id: "shared", role: "status" })));
}
function draw() {
  const top = first(); drawNow(top); drawComing(top.p);
  const out = $("#out"); out.replaceChildren(); $("#clear").hidden = !q;
  if (q) {
    if (!hits || !all) return;
    // The cases first: they are what most people look for.
    const words = q.toLowerCase().split(/\s+/), cases = all.flatMap(m => m.agenda.filter(c => words.every(w => c.title.toLowerCase().includes(w))).map(c => ({ m, c })));
    if (!cases.length && !hits.length) { out.append(el("h2", { tabindex: -1 }, t("no_hits", { q }))); return; }
    if (cases.length) out.append(el("h2", { tabindex: -1 }, t("in_cases", { q })), el("ul", { class: "hits" }, ...cases.map(({ m, c }) => el("li", {}, toCase(m, c, marked(c.title, q)), el("br"), el("small", {}, `${m.title}, ${full(m.began)}`)))));
    if (hits.length) out.append(el("h2", { tabindex: -1 }, hits.length === 1 ? t("hits_one") : t("hits", { n: hits.length === 300 ? "300+" : hits.length })), el("ul", { class: "hits said-hits" }, ...hits.map(h =>
      el("li", {}, el("a", { href: `/m/${h.meeting}?t=${Math.ceil(h.at_ms / 10) / 100}&q=${encodeURIComponent(q)}` }, el("q", {}, ...marked(h.text, q)), el("br"), el("small", {}, `${h.speaker || t("unknown")}, ${h.title}, ${full(h.began)}, ${clock(h.at_ms)}`))))));
    return;
  }
  if (!all) return;
  if (!all.length) { if (!plans.length) out.append(el("p", {}, t("none"))); return; }
  if (!archive) out.append(el("p", {}, t("archive_off")));
  let year, list;
  for (const m of all) {
    if (m === top.m) continue;
    const y = day(m.began, { year: "numeric" });
    if (y !== year) { year = y; list = el("ul", { class: "meetings" }); out.append(el("h2", { class: "year" }, y), list); }
    const s = state(m), few = m.agenda.slice(0, 8), more = m.agenda.length - few.length;
    list.append(el("li", {}, el("time", { datetime: new Date(m.began).toISOString() }, day(m.began)), el("a", { href: `/m/${m.id}` }, m.title), s ? el("p", {}, s) : null, few.length ? el("ul", { class: "few" }, ...few.map(c => el("li", {}, toCase(m, c, [c.title]))), more > 0 ? el("li", {}, el("a", { href: `/m/${m.id}` }, t("more", { n: more }))) : null) : null));
  }
}
async function load() { try { const [a, p] = await Promise.all([get(`/api/${slug}/meetings`), get(`/api/${slug}/plans`)]); all = a.meetings; archive = a.archive; plans = p.plans; draw(); $("#trouble").textContent = ""; } catch { $("#trouble").textContent = t("away"); } }
async function find() { hits = null; if (q) { try { hits = (await get(`/api/${slug}/search?q=${encodeURIComponent(q)}`)).hits; $("#trouble").textContent = ""; } catch { $("#trouble").textContent = t("away"); } } draw(); }
const go = async (words, push) => { q = words.trim(); input.value = q; if (push) history.pushState(null, "", q ? `?q=${encodeURIComponent(q)}` : location.pathname); await find(); };
form.addEventListener("submit", async e => { e.preventDefault(); await go(input.value, true); $("#out h2")?.focus(); });
$("#clear").addEventListener("click", () => { go("", true); input.focus(); });
addEventListener("popstate", () => go(new URLSearchParams(location.search).get("q") ?? "", false));
begin(draw); load(); find(); setInterval(() => { if (!document.hidden && !q && !$("#out").contains(document.activeElement) && !$("#coming").contains(document.activeElement) && !$("#now").contains(document.activeElement)) load(); }, 15000);
