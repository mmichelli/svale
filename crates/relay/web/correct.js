import { $, begin, clock, day, el, get, t } from "/web/common.js";
const desk = $("#desk"), gate = $("#gate"); let key = sessionStorage.getItem("key") ?? "", all, one, nameless = false, playing;
const id = () => new URLSearchParams(location.search).get("m");
const api = (path, method = "GET", body) => get(`/v1${path}`, { cache: "no-store", method, headers: { Authorization: `Bearer ${key}`, ...(body ? { "Content-Type": "application/json" } : {}) }, body: body && JSON.stringify(body) });
const due = m => m.withdrawn ? t("withdrawn") : m.captions_approved_at ? t("approved") : m.days_left_for_captions == null ? t({ active: "live" }[m.state] ?? m.state) : m.days_left_for_captions > 1 ? t("days", { n: m.days_left_for_captions }) : m.days_left_for_captions === 1 ? t("day") : t("late", { n: 1 - m.days_left_for_captions });
async function load() {
  gate.hidden = true; if (!key) { gate.hidden = false; $("#key").focus(); return; }
  try { all = await api("/meetings"); one = id() ? await api(`/meetings/${id()}`) : null; $("#why").textContent = ""; sessionStorage.setItem("key", key); $("#lock").hidden = false; draw(); }
  catch (e) { if (e.status === 401) { key = ""; sessionStorage.removeItem("key"); $("#why").textContent = t("key_wrong"); } else $("#why").textContent = e.message; gate.hidden = false; desk.replaceChildren(); $("#key").focus(); }
}
const link = (href, text) => el("a", { href, onclick: e => { if (e.ctrlKey || e.metaKey || e.shiftKey) return; e.preventDefault(); history.pushState(null, "", href); load(); } }, text);
function draw() {
  if (!all || !gate.hidden) return;
  $("#place").textContent = all.municipality;
  one ? drawOne() : desk.replaceChildren(el("h1", {}, t("fix_title")), all.meetings.length ? el("ul", { class: "meetings" }, ...all.meetings.map(m => el("li", {}, el("time", {}, day(m.began)), link(`/rett?m=${m.id}`, m.title), el("p", {}, due(m))))) : el("p", {}, t("none")));
}
const parse = s => { const p = s.trim().split(":").map(Number); return p.length > 1 && p.length < 4 && p.every(n => Number.isInteger(n) && n >= 0) ? p.reduce((a, n) => a * 60 + n, 0) * 1000 : null; };
function drawOne() {
  const state = el("p", { class: "state", role: "status" }), say = (x, bad) => { state.textContent = x; state.classList.toggle("bad", !!bad); };
  const act = async (f, done) => { say(t("saving")); try { await f(); say(t("saved")); if (done) await done(); } catch (e) { say(t("not_saved", { e: e.message }), true); } };
  const video = el("video", { controls: true, preload: "metadata", playsinline: true }); const ready = one.video;
  if (ready) get(`/api/meeting/${one.id}`, { cache: "no-store" }).then(m => { if (m.video) video.src = m.video; }).catch(() => {});
  video.addEventListener("timeupdate", () => { if (playing && video.currentTime > playing) { video.pause(); playing = 0; } });
  // A line's time in the video; a passage is asked for in the video's times and sent in the meeting's.
  const names = [...new Set(one.lines.map(l => l.speaker).filter(Boolean))].sort();
  const lines = one.lines.filter(l => l.speaker || !l.text.startsWith("[")).filter(l => !nameless || !l.speaker);
  const row = l => {
    const i = one.lines.indexOf(l), send = body => act(() => api(`/meetings/${one.id}/lines/${l.i}`, "PUT", body).then(() => Object.assign(l, body)));
    const who = el("input", { class: "who", value: l.speaker, list: "names", "aria-label": t("speaker"), placeholder: t("unknown"), onchange: e => send({ speaker: e.target.value }) });
    const text = el("textarea", { rows: 2, "aria-label": t("line_text"), onchange: e => send({ text: e.target.value }) }); text.value = l.text;
    text.addEventListener("keydown", e => { if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); const all = [...desk.querySelectorAll(".fix textarea")]; const n = all[all.indexOf(text) + 1]; n ? (n.focus(), n.closest("li").querySelector(".play").click()) : text.blur(); } });
    return el("li", { class: l.cut ? "cut" : false }, el("button", { class: "play", disabled: !ready || l.video_ms == null || l.cut, "aria-label": t("play", { t: clock(l.video_ms ?? l.start_ms) }), onclick: () => { video.currentTime = l.video_ms / 1000; playing = (l.video_ms + l.end_ms - l.start_ms) / 1000 + .4; video.play(); } }, clock(l.video_ms ?? l.start_ms)), who, text, l.cut ? el("small", {}, t("was_cut")) : l.heard ? el("small", {}, t("heard", { t: l.heard })) : null);
  };
  const from = el("input", { id: "from", size: 8, inputmode: "numeric", placeholder: "0:12:30" }), to = el("input", { id: "to", size: 8, inputmode: "numeric", placeholder: "0:14:00" });
  const meeting = ms => { const l = one.lines.findLast(l => l.video_ms != null && !l.cut && l.video_ms <= ms) ?? one.lines.find(l => l.video_ms != null && !l.cut); return l ? l.start_ms + ms - l.video_ms : ms; };
  const cut = el("form", { class: "gate", style: null, onsubmit: e => { e.preventDefault(); const a = parse(from.value), b = parse(to.value); if (a == null || b == null) { say(t("bad_time"), true); return; } act(() => api(`/meetings/${one.id}/cuts`, "POST", { from_ms: Math.max(0, Math.round(meeting(a))), to_ms: Math.round(meeting(b)) }), load); } },
    el("h2", {}, t("cut_title")), el("p", {}, t("cut_help")), el("div", { class: "pair" }, el("label", { for: "from" }, t("from")), from, el("label", { for: "to" }, t("to")), to, el("button", { class: "do quiet" }, t("cut"))),
    ...one.cuts.map(c => el("div", { class: "pair" }, `${clock(c[0])}–${clock(c[1])}`, el("button", { class: "do quiet", type: "button", onclick: () => act(() => api(`/meetings/${one.id}/cuts`, "DELETE", { from_ms: c[0], to_ms: c[1] }), load) }, t("uncut")))));
  // The agenda: a time that was missed, a title put right.
  const items = el("ol", { class: "items" });
  const keepItems = (next, after) => act(async () => { one.agenda = (await api(`/meetings/${one.id}/agenda`, "PUT", { was: one.agenda, agenda: next })).agenda; drawItems(); after?.(); });
  const changed = (n, more) => one.agenda.map((i, k) => k === n ? { ...i, ...more } : i);
  const there = ms => { const l = one.lines.findLast(l => l.video_ms != null && !l.cut && l.start_ms <= ms) ?? one.lines.find(l => l.video_ms != null && !l.cut); return l ? Math.max(0, l.video_ms + ms - l.start_ms) : null; };
  const drawItems = () => items.replaceChildren(...one.agenda.map((i, n) => {
    const at = i.at_ms == null ? null : there(i.at_ms);
    return el("li", {}, el("input", { value: i.title, "aria-label": t("item_name", { n: n + 1 }), onchange: e => e.target.value.trim() ? keepItems(changed(n, { title: e.target.value })) : (e.target.value = i.title) }),
      el("div", { class: "pair" }, at == null ? el("span", { class: "untimed" }, t("not_timed")) : el("button", { class: "play", type: "button", disabled: !ready, "aria-label": t("play", { t: clock(at) }), onclick: () => { playing = 0; video.currentTime = at / 1000; video.play(); } }, clock(at)),
        el("button", { class: "do quiet", type: "button", disabled: !ready, "aria-label": t("starts_here_n", { n: n + 1 }), onclick: () => keepItems(changed(n, { at_ms: Math.max(0, Math.round(meeting(video.currentTime * 1000))) }), () => items.children[n]?.querySelector(".do")?.focus()) }, t("starts_here")),
        i.at_ms == null ? null : el("button", { class: "do quiet", type: "button", "aria-label": t("no_time_n", { n: n + 1 }), onclick: () => keepItems(changed(n, { at_ms: null })) }, t("no_time"))));
  }));
  drawItems();
  const agenda = one.withdrawn || one.state !== "ended" ? null : el("section", { class: "agenda-fix" }, el("h2", {}, t("cases")), one.agenda.length ? el("p", {}, t("cases_help")) : null, items,
    el("button", { class: "do quiet", type: "button", onclick: () => keepItems([...one.agenda, { title: t("new_item"), at_ms: null }], () => { const i = items.lastElementChild.querySelector("input"); i.focus(); i.select(); }) }, t("add_item")));
  // One name for another, everywhere.  How many is said before anything is changed.
  const wrong = el("input", { id: "wrong", autocomplete: "off" }), right = el("input", { id: "right", autocomplete: "off", list: "names" }), count = el("p", { role: "status" }), swap = el("button", { class: "do", disabled: true }, t("replace"));
  let asked = 0;
  wrong.addEventListener("input", () => { clearTimeout(asked); swap.disabled = true; count.textContent = ""; if (wrong.value.trim()) asked = setTimeout(async () => { const q = wrong.value; try { const n = (await api(`/meetings/${one.id}/replace`, "POST", { from: q, to: "", look: true })).lines.length; if (q === wrong.value) { count.textContent = n ? t("found_in", { n }) : t("found_none"); swap.disabled = !n; } } catch (e) { count.textContent = e.message; } }, 300); });
  const change = el("form", { class: "swap", onsubmit: e => { e.preventDefault(); if (swap.disabled) return; if (!right.value.trim()) { right.focus(); return; } act(() => api(`/meetings/${one.id}/replace`, "POST", { from: wrong.value, to: right.value }), load); } },
    el("h2", {}, t("replace_title")), el("label", { for: "wrong" }, t("replace_from")), wrong, el("label", { for: "right" }, t("replace_to")), right, count, el("div", {}, swap));
  const unnamed = one.lines.filter(l => !l.speaker && !l.text.startsWith("[") && !l.cut).length;
  desk.replaceChildren(el("div", { class: "top" }, link("/rett", t("back")), el("h1", {}, one.title), el("p", { class: "left" }, due(one))), el("datalist", { id: "names" }, ...names.map(n => el("option", { value: n }))),
    el("div", { class: "desk" },
      el("div", {}, el("div", { class: "pair" }, el("button", { class: "do quiet", "aria-pressed": nameless, onclick: () => { nameless = !nameless; drawOne(); } }, t(nameless ? "all_lines" : "nameless"))), el("ul", { class: "fix" }, ...lines.map(row)),
        one.withdrawn || one.state !== "ended" ? null : cut, one.withdrawn || one.state !== "ended" ? null : el("div", { class: "gate" }, el("div", {}, el("button", { class: "do quiet", onclick: () => { const d = $("dialog"); d.returnValue = ""; d.showModal(); d.onclose = () => { if (d.returnValue === "yes") act(() => api(`/meetings/${one.id}/withdraw`, "POST", {}), load); }; } }, t("withdraw")))),
        one.log.length ? el("div", { class: "gate" }, el("h2", {}, t("log")), el("ul", {}, ...one.log.map(l => el("li", {}, `${day(l.at, { day: "numeric", month: "long", hour: "2-digit", minute: "2-digit" })}: ${l.what}`)))) : null),
      el("aside", {}, ready ? video : el("p", {}, one.withdrawn ? t("withdrawn") : one.waiting_for_recordings || one.state !== "ended" ? t("waiting") : t("making")), one.state === "ended" && !one.withdrawn ? el("button", { class: "do", disabled: !!one.captions_approved_at, onclick: () => act(() => api(`/meetings/${one.id}/captions/approve`, "POST", {}), load) }, t(one.captions_approved_at ? "approved" : "approve")) : null, one.state === "ended" && !one.withdrawn && !one.captions_approved_at && unnamed ? el("p", {}, t(unnamed === 1 ? "unnamed_one" : "unnamed", { n: unnamed })) : null, state, el("a", { href: `/m/${one.id}` }, t("see")), agenda, one.withdrawn ? null : change)));
  if (!ready && one.state === "ended" && !one.withdrawn) setTimeout(() => { if (one && id() === one.id && !desk.contains(document.activeElement)) load(); }, 3000);
}
gate.addEventListener("submit", e => { e.preventDefault(); key = $("#key").value.trim(); $("#key").value = ""; load(); });
$("#lock").addEventListener("click", () => { key = ""; sessionStorage.removeItem("key"); location.href = "/rett"; });
addEventListener("popstate", load);
begin(draw); load();
