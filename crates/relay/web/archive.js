import { $, begin, clock, day, el, get, item, marked, near, share, t, when } from "/web/common.js";
const slug = location.pathname.slice(1), form = $(".find"), input = $("#q");
const planned = +new URLSearchParams(location.search).get("plan"); let plans = [], archive = true;
let all, hits, q = new URLSearchParams(location.search).get("q") ?? "";
input.value = q;
const state = m => m.state === "active" ? el("span", { class: "onair" }, t("live")) : m.state === "ended" ? (m.video || !m.archive ? null : t("soon")) : t(m.state);
const full = ms => day(ms, { day: "numeric", month: "long", year: "numeric" });
const toCase = (m, c, inside) => c.at_ms == null ? el("span", {}, ...inside) : el("a", { href: `/m/${m.id}?sak=${c.n}` }, ...inside);
const say = x => { const done = $("#shared"); if (!done) return; done.textContent = x; setTimeout(() => done.textContent = "", 4000); };
const calendar = (p, more) => el("a", { ...more, href: `/api/${slug}/plans/${p.id}/mote.ics`, "aria-label": `${t("to_calendar")}: ${p.title}, ${when(p.at)}` }, t("to_calendar"));
const pass = (p, more) => el("button", { ...more, "aria-label": `${t("share")}: ${p.title}, ${when(p.at)}`, onclick: () => share(`/p/${p.id}`, `${p.title}, ${when(p.at)}`, say) }, t("share"));
const items = (titles, now) => titles.length ? el("ol", { class: "cases plain", "aria-label": t("cases") }, ...titles.map((x, n) => el("li", { class: n + 1 === now && "here", "aria-current": n + 1 === now && "true" }, el("span", {}, item(n + 1, x))))) : null;
/** The one meeting at the top: what a link asked for, or what is on, or what comes next. */
function first() {
  const on = all?.find(m => ["active", "recess", "closed"].includes(m.state)), asked = plans.find(p => p.id === planned);
  return asked ? { p: asked } : on ? { m: on } : { p: plans.find(p => !p.cancelled) };
}
/** The picture from the room, without its sound, for as long as the meeting is on. */
let peek = null;
function look_in(id) {
  if (peek?.id === id) return peek.at;
  peek?.stop(); const video = el("video", { muted: true, playsinline: true, tabindex: -1, "aria-hidden": "true" }), at = el("a", { class: "peek", href: `/m/${id}`, "aria-label": t("watch"), hidden: true }, video); video.muted = true;
  let hls; peek = { id, at, stop: () => { hls?.destroy(); hls = null; at.remove(); } };
  const mine = peek; video.addEventListener("playing", () => at.hidden = false);
  import("/web/hls.js").then(() => {
    const Hls = globalThis.Hls, src = `/live/${id}/index.m3u8`; if (peek !== mine) return;
    // It is only to be seen, so a fault is met by leaving it out until the next time around.
    if (Hls?.isSupported()) { hls = new Hls({ backBufferLength: 5, maxBufferLength: 8 }); hls.on(Hls.Events.ERROR, (_, d) => { if (d.fatal) { mine.stop(); if (peek === mine) peek = null; } }); hls.loadSource(src); hls.attachMedia(video); } else video.src = src;
    video.play().catch(() => {});
  }).catch(() => {});
  return at;
}
function drawNow({ m, p }) {
  const box = $("#now"), shown = !q && (m || p), live = shown && m?.state === "active" && !navigator.connection?.saveData && !document.documentElement.classList.contains("embed"); box.hidden = !shown;
  if (!live && peek) { peek.stop(); peek = null; }
  if (!shown) { box.replaceChildren(); return; }
  box.classList.toggle("on", !!live);
  const about = m ? el("div", {}, el("h2", {}, el("a", { href: `/m/${m.id}` }, m.title)), m.state === "active" ? el("p", { class: "onair" }, t("live")) : el("p", {}, t(`stand_${m.state}`)), m.item ? el("p", {}, item(m.item, m.agenda[m.item - 1]?.title ?? "")) : null, el("div", { class: "share" }, el("a", { class: "do", href: `/m/${m.id}` }, t("watch"))))
    : el("div", { id: `plan-${p.id}` }, el("h2", {}, p.title), p.cancelled ? el("p", { class: "cancelled" }, t("cancelled")) : null, el("p", {}, el("time", { datetime: new Date(p.at).toISOString() }, near(p.at)), p.room ? el("span", {}, `, ${p.room}`) : null), el("div", { class: "share" }, p.cancelled ? null : calendar(p, { class: "do" }), pass(p, { class: "do quiet" }), el("span", { role: "status" })));
  const list = items(m ? m.agenda.map(c => c.title) : p.agenda, m?.item), picture = live ? look_in(m.id) : null;
  // The picture stays where it is while the words around it change: one that is moved stops.
  for (const x of [...box.children]) if (x !== picture) x.remove();
  if (picture) { picture.classList.add("wide"); box.prepend(about); if (picture.parentNode !== box) box.append(picture); if (list) { list.classList.add("side"); box.append(list); } }
  else { box.append(about); if (list) { list.classList.add("mid"); box.append(el("h3", { class: "edge" }, t("cases")), list); } }
}
function drawComing(top) {
  const rest = plans.filter(p => p !== top), box = $("#coming"); box.hidden = !!q || !plans.length; if (box.hidden) return;
  box.replaceChildren(...(rest.length ? [el("h2", {}, t("coming")), el("ul", { class: "next" }, ...rest.map(p => el("li", { class: p.cancelled && "off" }, el("h3", {}, p.title), p.cancelled ? el("p", { class: "cancelled" }, t("cancelled")) : null, el("p", {}, el("time", { datetime: new Date(p.at).toISOString() }, near(p.at))), p.room ? el("p", {}, p.room) : null,
      p.agenda.length ? el("details", {}, el("summary", {}, t("all_items")), el("ol", {}, ...p.agenda.map(i => el("li", {}, i)))) : null, el("div", { class: "share" }, p.cancelled ? null : calendar(p, { class: "plainly" }), pass(p, { class: "plainly" })))))] : []),
    el("div", { class: "share" }, el("a", { href: `webcal://${location.host}/api/${slug}/moter.ics` }, t("subscribe")), el("button", { class: "plainly", onclick: () => share(`/${slug}`, document.title, say) }, t("share_all")), el("span", { id: "shared", role: "status" })));
}
function draw() {
  const top = first(); drawNow(top); drawComing(top.p);
  const out = $("#out"); out.replaceChildren(); $("#clear").hidden = !q;
  if (q) {
    if (!hits || !all) return;
    // The cases first: they are what most people look for.
    const words = q.toLowerCase().split(/\s+/), cases = all.flatMap(m => m.agenda.filter(c => words.every(w => c.title.toLowerCase().includes(w))).map(c => ({ m, c })));
    if (!cases.length && !hits.length) { out.append(el("h2", { tabindex: -1 }, t("no_hits", { q }))); return; }
    if (cases.length) out.append(el("h2", { tabindex: -1 }, t("in_cases", { q })), el("ul", { class: "hits" }, ...cases.map(({ m, c }) => el("li", {}, toCase(m, c, [el("b", {}, ...marked(c.title, q))]), el("small", {}, `${m.title}, ${full(m.began)}`)))));
    if (hits.length) out.append(el("h2", { tabindex: -1 }, hits.length === 1 ? t("hits_one") : t("hits", { n: hits.length === 300 ? "300+" : hits.length })), el("ul", { class: "hits said-hits" }, ...hits.map(h =>
      el("li", {}, el("a", { href: `/m/${h.meeting}?t=${Math.ceil(h.at_ms / 10) / 100}&q=${encodeURIComponent(q)}` }, el("q", {}, ...marked(h.text, q)), el("small", {}, `${h.speaker || t("unknown")}, ${h.title}, ${full(h.began)}, ${clock(h.at_ms)}`))))));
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
    const s = state(m), few = m.agenda.slice(0, 6), more = m.agenda.length - few.length;
    list.append(el("li", {}, el("time", { datetime: new Date(m.began).toISOString() }, day(m.began)), el("div", {}, el("h3", {}, el("a", { href: `/m/${m.id}` }, m.title)), s ? el("p", {}, s) : null, few.length ? el("ul", { class: "few" }, ...few.map(c => el("li", {}, toCase(m, c, [c.title]))), more > 0 ? el("li", {}, el("a", { href: `/m/${m.id}` }, t("more", { n: more }))) : null) : null)));
  }
}
async function load() { try { const [a, p] = await Promise.all([get(`/api/${slug}/meetings`), get(`/api/${slug}/plans`)]); all = a.meetings; archive = a.archive; plans = p.plans; draw(); $("#trouble").textContent = ""; } catch { $("#trouble").textContent = t("away"); } }
async function find() { hits = null; if (q) { try { hits = (await get(`/api/${slug}/search?q=${encodeURIComponent(q)}`)).hits; $("#trouble").textContent = ""; } catch { $("#trouble").textContent = t("away"); } } draw(); }
const go = async (words, push) => { q = words.trim(); input.value = q; if (push) history.pushState(null, "", q ? `?q=${encodeURIComponent(q)}` : location.pathname); await find(); };
form.addEventListener("submit", async e => { e.preventDefault(); await go(input.value, true); $("#out h2")?.focus(); });
$("#clear").addEventListener("click", () => { go("", true); input.focus(); });
addEventListener("popstate", () => go(new URLSearchParams(location.search).get("q") ?? "", false));
begin(draw); load(); find(); setInterval(() => { if (!document.hidden && !q && !$("#out").contains(document.activeElement) && !$("#coming").contains(document.activeElement) && !$("#now").contains(document.activeElement)) load(); }, 15000);
