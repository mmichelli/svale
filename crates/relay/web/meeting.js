import { $, begin, clock, day, el, get, look, marked, share, t, when } from "/web/common.js";
import { wire } from "/web/wire.js";
const id = location.pathname.split("/")[2], ask = new URLSearchParams(location.search), video = $("video"), find = $("#in");
let over = false;
let m, live, hls, said = "", follow = true, moved = 0, away = false;
find.value = ask.get("q") ?? "";

// ---- the recording ----
const caseAt = ms => m.agenda.findLast(c => c.at_ms != null && c.at_ms <= ms);
const line = wire($(".wire"), ms => { video.currentTime = ms / 1000; video.play().catch(() => {}); });
const hitsNow = () => { const q = find.value.trim().toLowerCase(); return q ? m.lines.filter(l => l.text.toLowerCase().includes(q) || l.speaker.toLowerCase().includes(q)) : []; };
function drawRecorded() {
  const list = $(".said"); let who = null; list.replaceChildren();
  const q = find.value.trim(), only = q ? new Set(hitsNow()) : null;
  for (const l of m.lines) {
    if (only && !only.has(l)) continue;
    if (l.speaker !== who || only) { who = l.speaker; list.append(el("h3", {}, who || t("unknown"))); }
    list.append(el("button", { "data-at": l.start_ms, onclick: () => { if (tipping) { openTip(l); return; } follow = true; go(l.start_ms); } }, el("span", {}, ...marked(l.text, q))));
  }
  if (only && !only.size) list.append(el("p", {}, t("no_hits", { q })));
  const note = $(".note"); note.textContent = m.captions_checked ? t("checked") : t("machine");
  $(".cases").replaceChildren(...m.agenda.map(c => { const at = c.at_ms; return el("li", { "data-n": c.n }, at == null ? el("span", {}, el("i", {}, t("not_timed")), el("b", {}, c.title)) : el("a", { href: `?sak=${c.n}`, onclick: e => { if (e.ctrlKey || e.metaKey || e.shiftKey) return; e.preventDefault(); history.replaceState(null, "", `?sak=${c.n}`); go(at); } }, el("time", {}, clock(at)), el("b", {}, c.title))); }));
  $("#text").href = m.captions; drawWire();
}
const drawWire = () => { if (m?.video) line.draw(m.length_ms, m.agenda.filter(c => c.at_ms != null), hitsNow().map(l => l.start_ms)); };
function go(ms) { video.currentTime = ms / 1000 + .01; video.play().catch(() => {}); }
function here() {
  if (!m?.video) return;
  const ms = video.currentTime * 1000, c = caseAt(ms); line.at(ms, c?.n);
  for (const li of document.querySelectorAll(".cases li")) { li.classList.toggle("here", +li.dataset.n === c?.n); +li.dataset.n === c?.n ? li.setAttribute("aria-current", "true") : li.removeAttribute("aria-current"); }
  let now; for (const b of document.querySelectorAll(".said button")) { if (+b.dataset.at <= ms) now = b; else break; }
  const old = $(".said .here"); if (now === old) return;
  old?.classList.remove("here"); now?.classList.add("here");
  // The list follows, unless the reader has scrolled it a moment ago.
  if (now && follow && Date.now() - moved > 6000) { const box = $(".said"); box.scrollTop = now.offsetTop - box.offsetTop - box.clientHeight / 3; }
}
video.addEventListener("timeupdate", here); video.addEventListener("seeked", here); addEventListener("resize", drawWire);
for (const e of ["wheel", "touchmove", "keydown"]) $(".said").addEventListener(e, () => moved = Date.now(), { passive: true });
find.addEventListener("input", () => { if (m?.video) { drawRecorded(); here(); } });
$(".words .find").addEventListener("submit", e => { e.preventDefault(); $(".said button")?.click(); });
$("#copy").addEventListener("click", async () => { const u = new URL(location.href); u.search = `?t=${Math.floor(video.currentTime)}`; try { await navigator.clipboard.writeText(u); $("#done").textContent = t("copied"); } catch { history.replaceState(null, "", u); $("#done").textContent = u; } setTimeout(() => $("#done").textContent = "", 4000); });
// ---- saying that a line is wrong ----
let tipping = false, line_of, until = 0;
const tips = $("dialog");
function pick(on) { tipping = on; $("#tip").setAttribute("aria-pressed", on); $(".said").classList.toggle("picking", on); $("#tipped").textContent = on ? t("tip_pick") : ""; }
function openTip(l) {
  line_of = l; video.pause(); $("#tip-who").value = l.speaker; $("#tip-text").value = l.text; $("#tip-why").textContent = "";
  $("#tip-names").replaceChildren(...[...new Set(m.lines.map(l => l.speaker).filter(Boolean))].map(n => el("option", { value: n }))); tips.showModal(); $("#tip-text").focus();
}
$("#tip").addEventListener("click", () => pick(!tipping));
$("#tip").hidden = look.suggestions === false;
$("#tip-no").addEventListener("click", () => tips.close());
$("#tip-hear").addEventListener("click", () => { until = line_of.end_ms / 1000 + .4; go(line_of.start_ms); });
video.addEventListener("timeupdate", () => { if (until && video.currentTime > until) { video.pause(); until = 0; } });
tips.addEventListener("close", () => { if (until) { video.pause(); until = 0; } });
$("form", tips).addEventListener("submit", async e => {
  e.preventDefault(); const speaker = $("#tip-who").value.trim(), text = $("#tip-text").value.trim(), l = line_of;
  if (!text || (text === l.text && speaker === l.speaker)) { $("#tip-why").textContent = t("tip_same"); return; }
  try { await get(`/api/meeting/${id}/tips`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ line: l.i, speaker, text }) }); tips.close(); pick(false); $("#tipped").textContent = t("tip_thanks"); }
  catch (e) { $("#tip-why").textContent = t(e.status === 429 ? "tip_many" : "tip_failed"); }
});
$("#share").addEventListener("click", () => share(`/m/${id}`, document.title, x => { $("#shared").textContent = x; setTimeout(() => $("#shared").textContent = "", 4000); }));

function showRecorded() {
  stop(); $("#live").hidden = true; $("#rec").hidden = $(".words").hidden = $("#line").hidden = false; stand(null);
  if (video.dataset.src !== m.video) {
    const at = video.dataset.src ? video.currentTime : null; video.dataset.src = m.video; video.src = m.video; video.replaceChildren(el("track", { kind: "captions", srclang: "no", label: t("line_text"), src: m.captions }));
    const c = m.agenda.find(c => c.n === +ask.get("sak")), to = at ?? (c?.at_ms != null ? c.at_ms / 1000 : +ask.get("t") || 0);
    if (to) video.addEventListener("loadedmetadata", () => { video.currentTime = to; }, { once: true });
  }
  $("#rec").append($("#agenda")); $("#agenda").hidden = !m.agenda.length; drawRecorded(); here();
}

// ---- the broadcast ----
function stand(what) {
  $(".stand").hidden = !what; video.hidden = !!what;
  if (!what) return;
  const p = what === "idle" && m.now?.planned;
  $(".stand strong").textContent = t(`stand_${what}`); $(".stand p").textContent = (p ? `${t("planned_at", { when: when(p.at) })}${p.room ? `, ${p.room}` : ""}. ` : "") + t(`stand_${what}_more`);
}
function stop() { if (hls) { hls.destroy(); hls = null; } else if (live && video.src) video.removeAttribute("src"); live = false; }
// A player that mends itself after a fault stands still until it is asked to go on.  One that the watcher stopped is left alone.
let held = false;
video.addEventListener("pause", () => { if (live && !video.error) held = true; });
video.addEventListener("play", () => { held = false; });
video.addEventListener("canplay", () => { if (live && !held && video.paused) video.play().catch(() => {}); });
async function play() {
  if (live) return; live = true; const src = `/live/${id}/index.m3u8`;
  await import("/web/hls.js").catch(() => {}); const Hls = globalThis.Hls;
  if (!live) return;
  if (Hls?.isSupported()) {
    hls = new Hls({ lowLatencyMode: true, backBufferLength: 30, maxLiveSyncPlaybackRate: 1.05 });
    hls.on(Hls.Events.ERROR, (_, d) => { if (d.fatal) { stop(); setTimeout(step, 2000); } });
    hls.loadSource(src); hls.attachMedia(video);
  } else video.src = src;
  if (!held) video.play().catch(() => {});
}
// A player that has given up, or has stood still while the broadcast goes on is begun again.
let stood = { at: -1, since: 0 };
function unstick() {
  if (!live || (video.paused && !video.error) || video.currentTime !== stood.at) { stood = { at: video.currentTime, since: Date.now() }; return; }
  if (Date.now() - stood.since > 6000) { stop(); stood = { at: -1, since: Date.now() }; }
}
/** What the meeting deals with, beside the video for as long as nothing is recorded. */
let listed = "";
function drawAgenda() {
  const { agenda, item, began } = m.now, key = JSON.stringify([agenda, item, document.documentElement.lang]); if (key === listed) return; listed = key;
  $("#agenda").hidden = !agenda.length;
  $(".cases").replaceChildren(...agenda.map((c, n) => el("li", { class: n + 1 === item && "here", "aria-current": n + 1 === item && "true" }, el("span", {}, c.at_ms == null ? el("i", {}, n + 1) : el("time", {}, day(began + c.at_ms, { hour: "2-digit", minute: "2-digit" })), el("b", {}, c.title)))));
}
function drawLive() {
  const c = m.now.agenda[m.now.item - 1], on = c ? t("on_item", { n: m.now.item, title: c.title }) : "";
  if ($("#item").textContent !== on) $("#item").textContent = on;
  const box = $(".now"); const s = live && m.now.saying?.text ? m.now.saying : m.now.lines.at(-1);
  const text = s ? `${s.speaker}|${s.text}` : ""; if (text && text === said) return; said = text;
  const old = m.now.lines.filter(l => l !== s).slice(-2); $(".before").replaceChildren(...old.map(l => el("p", {}, l.text)));
  box.replaceChildren(...(s ? [el("b", {}, s.speaker || t("unknown")), s.text] : [t("captions_soon")]));
}
async function step() {
  try {
    m ??= {}; const n = await get(`/live/${id}/now.json`); away = false; Object.assign(m, { now: n }); drawAgenda();
    if (n.state === "ended") {
      const r = await get(`/api/meeting/${id}`); Object.assign(m, r); $("#live").hidden = $("#badge").hidden = true; if (r.video) { showRecorded(); return; }
      stop(); stand(r.archive ? "soon" : "over"); over = !r.archive; return;
    }
    if (n.state === "active" && n.sent) unstick(); else stood = { at: -1, since: Date.now() };
    $("#live").hidden = n.state !== "active"; $("#badge").hidden = n.state !== "active";
    if (n.state === "active" && n.sent) { stand(null); play(); } else if (n.state === "closed" || n.state === "idle" || (n.state === "recess" && !n.sent)) { stop(); stand(n.state); } else if (n.state === "recess") { stand(null); play(); }
    drawLive();
  } catch (e) { if (e.status === 404) { $("#trouble").textContent = t("nothing_here"); return; } away = true; }
  $("#trouble").textContent = away ? t("away") : "";
}
function draw() {
  const at = +$("main").dataset.began; $(".when").textContent = day(at, { weekday: "long", day: "numeric", month: "long", year: "numeric" });
  if (m?.video) drawRecorded(); else if (m?.now) { said = ""; step(); }
  here();
}
begin(draw); step();
// Not all at the same moment, however many are watching.
(function again() { setTimeout(async () => { if (!document.hidden || live) { if (!m?.video) await step(); } again(); }, 1500 + Math.random() * 700 + (m?.video || over ? 60000 : 0)); })();
