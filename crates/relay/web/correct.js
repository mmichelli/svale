import { $, begin, clock, day, el, get, t, when } from "/web/common.js";
const desk = $("#desk"), gate = $("#gate"); let key = sessionStorage.getItem("key") ?? "", all, one, only = "", playing, plans = [], editing = null;
const id = () => new URLSearchParams(location.search).get("m");
const api = (path, method = "GET", body) => get(`/v1${path}`, { cache: "no-store", method, headers: { Authorization: `Bearer ${key}`, ...(body ? { "Content-Type": "application/json" } : {}) }, body: body && JSON.stringify(body) });
const due = m => m.withdrawn ? t("withdrawn") : m.captions_approved_at ? t("approved") : m.days_left_for_captions == null ? t({ active: "live" }[m.state] ?? m.state) : m.days_left_for_captions > 1 ? t("days", { n: m.days_left_for_captions }) : m.days_left_for_captions === 1 ? t("day") : t("late", { n: 1 - m.days_left_for_captions });
async function load() {
  gate.hidden = true; if (!key) { gate.hidden = false; $("#key").focus(); return; }
  try { all = await api("/meetings"); one = id() ? await api(`/meetings/${id()}`) : null; plans = one ? [] : (await api("/plans")).plans; $("#why").textContent = ""; sessionStorage.setItem("key", key); $("#lock").hidden = false; draw(); }
  catch (e) { if (e.status === 401) { key = ""; sessionStorage.removeItem("key"); $("#why").textContent = t("key_wrong"); } else $("#why").textContent = e.message; gate.hidden = false; desk.replaceChildren(); $("#key").focus(); }
}
const link = (href, text) => el("a", { href, onclick: e => { if (e.ctrlKey || e.metaKey || e.shiftKey) return; e.preventDefault(); history.pushState(null, "", href); load(); } }, text);
function draw() {
  if (!all || !gate.hidden) return;
  $("#place").textContent = all.municipality;
  if (one) { drawOne(); return; }
  desk.replaceChildren(drawPlans(), el("h2", { class: "year" }, t("fix_title")), all.meetings.length ? el("ul", { class: "meetings" }, ...all.meetings.map(m => el("li", {}, el("time", {}, day(m.began)), link(`/rett?m=${m.id}`, m.title), el("p", {}, due(m)), m.tips ? el("p", { class: "tips" }, t(m.tips === 1 ? "tips_one" : "tips", { n: m.tips })) : null))) : el("p", {}, t("none")), drawSettings());
}
// ---- the timetable ----
// What is written is the hour in Norway, whatever this computer's clock says.
const oslo = ms => { const p = Object.fromEntries(new Intl.DateTimeFormat("en-GB", { timeZone: "Europe/Oslo", year: "numeric", month: "2-digit", day: "2-digit", hour: "2-digit", minute: "2-digit", hourCycle: "h23" }).formatToParts(ms).map(x => [x.type, x.value])); return `${p.year}-${p.month}-${p.day}T${p.hour}:${p.minute}`; };
const fromOslo = s => { const want = Date.parse(s + "Z"); let ms = want; for (let i = 0; i < 2; i++) ms += want - Date.parse(oslo(ms) + "Z"); return ms; };
function drawPlans() {
  const state = el("p", { class: "state", role: "status" });
  const act = async f => { state.textContent = t("saving"); state.classList.remove("bad"); try { await f(); editing = null; await load(); } catch (e) { state.textContent = t("not_saved", { e: e.message }); state.classList.add("bad"); } };
  const send = (p, more) => api(p.id ? `/plans/${p.id}` : "/plans", p.id ? "PUT" : "POST", { title: p.title, at: p.at, room: p.room, agenda: p.agenda, words: p.words, cancelled: p.cancelled, ...more });
  const form = p => {
    const title = el("input", { id: "p-title", required: true, maxlength: 200, value: p.title, autocomplete: "off" }), at = el("input", { id: "p-at", type: "datetime-local", required: true, value: p.at ? oslo(p.at) : "" }), room = el("input", { id: "p-room", maxlength: 200, value: p.room, autocomplete: "off" }), items = el("textarea", { id: "p-items", rows: 5 }); items.value = p.agenda.join("\n");
    return el("form", { class: "gate plan", onsubmit: e => { e.preventDefault(); act(() => send(p, { title: title.value, at: fromOslo(at.value), room: room.value, agenda: items.value.split("\n") })); } },
      el("label", { for: "p-title" }, t("plan_name")), title, el("label", { for: "p-at" }, t("plan_date")), at, el("label", { for: "p-room" }, t("plan_room")), room, el("label", { for: "p-items" }, t("plan_items")), items,
      el("div", { class: "pair" }, el("button", { class: "do" }, t("save")), el("button", { class: "do quiet", type: "button", onclick: () => { editing = null; draw(); } }, t("cancel")), p.id ? el("button", { class: "do quiet", type: "button", onclick: () => act(() => send(p, { cancelled: !p.cancelled })) }, t(p.cancelled ? "uncancel" : "cancel_plan")) : null, p.id ? el("button", { class: "do quiet", type: "button", onclick: () => act(() => api(`/plans/${p.id}`, "DELETE")) }, t("remove_plan")) : null));
  };
  const edit = p => { editing = p; draw(); $("#p-title").focus(); };
  const last = plans.at(-1);
  return el("section", {}, el("h1", {}, t("plan")), el("p", {}, t("plan_help")), state,
    plans.length ? el("ul", { class: "meetings" }, ...plans.map(p => el("li", {}, el("time", {}, when(p.at)), el("div", {}, el("h3", {}, p.title), p.cancelled ? el("p", { class: "cancelled" }, t("cancelled")) : null, p.room ? el("p", {}, p.room) : null, editing?.id === p.id ? form(p) : el("div", { class: "share" }, el("button", { class: "do quiet", "aria-label": `${t("change")}: ${p.title}, ${when(p.at)}`, onclick: () => edit(p) }, t("change")), p.meeting ? link(`/rett?m=${p.meeting}`, t("fix_title")) : null))))) : el("p", {}, t("no_plans")),
    editing && !editing.id ? form(editing) : el("div", { class: "share" }, el("button", { class: "do", id: "p-new", onclick: () => edit({ id: 0, title: last?.title ?? "", at: 0, room: last?.room ?? "", agenda: [], words: [], cancelled: false }) }, t("plan_new"))));
}
function drawSettings() {
  const state = el("p", { class: "state", role: "status" });
  const box = el("input", { type: "checkbox", id: "s-archive", "aria-describedby": "s-help", checked: all.archive, onchange: async () => { state.textContent = t("saving"); try { await api("/settings", "PUT", { archive: box.checked }); all.archive = box.checked; state.textContent = t("saved"); } catch (e) { box.checked = all.archive; state.textContent = t("not_saved", { e: e.message }); } } });
  return el("section", {}, el("h2", { class: "year" }, t("settings")), el("label", { class: "check", for: "s-archive" }, box, t("archive_on")), el("p", { id: "s-help" }, t("archive_help")), state, ...drawLook());
}
function drawLook() {
  const state = el("p", { class: "state", role: "status" }), say = (x, bad) => { state.textContent = x; state.classList.toggle("bad", !!bad); };
  const act = async f => { say(t("saving")); try { await f(); say(t("saved")); } catch (e) { say(t("not_saved", { e: e.message }), true); } };
  const set = c => act(async () => { all.look = (await api("/look", "PUT", { ...all.look, colour: c })).look; colour.value = c ?? "#1b2f5b"; });
  const colour = el("input", { type: "color", id: "l-colour", value: all.look.colour ?? "#1b2f5b", onchange: () => set(colour.value) });
  const file = el("input", { type: "file", id: "l-logo", accept: "image/svg+xml,image/png,image/jpeg,image/webp", onchange: () => file.files[0] && act(async () => { const s = await new Promise((ok, no) => { const r = new FileReader(); r.onload = () => ok(r.result); r.onerror = no; r.readAsDataURL(file.files[0]); }); await api("/logo", "PUT", { image: s }); }) });
  return [el("h3", {}, t("look")), el("div", { class: "pair looks" }, el("label", { for: "l-colour" }, t("look_colour")), colour, el("button", { class: "do quiet", type: "button", onclick: () => set(null) }, t("look_reset"))),
    el("div", { class: "pair looks" }, el("label", { for: "l-logo" }, t("look_logo")), file, el("button", { class: "do quiet", type: "button", onclick: () => act(async () => { await api("/logo", "DELETE"); file.value = ""; }) }, t("look_no_logo"))), state, el("a", { href: `/${all.slug}` }, t("look_see"))];
}
const parse = s => { const p = s.trim().split(":").map(Number); return p.length > 1 && p.length < 4 && p.every(n => Number.isInteger(n) && n >= 0) ? p.reduce((a, n) => a * 60 + n, 0) * 1000 : null; };
function drawOne() {
  const state = el("p", { class: "state", role: "status" }), say = (x, bad) => { state.textContent = x; state.classList.toggle("bad", !!bad); };
  const act = async (f, done) => { say(t("saving")); try { await f(); say(t("saved")); if (done) await done(); } catch (e) { say(t("not_saved", { e: e.message }), true); } };
  const video = el("video", { controls: true, preload: "metadata", playsinline: true }); const ready = one.video;
  if (one.video_at) video.src = one.video_at;
  video.addEventListener("timeupdate", () => { if (playing && video.currentTime > playing) { video.pause(); playing = 0; } });
  // A line's time in the video; a passage is asked for in the video's times and sent in the meeting's.
  const names = [...new Set(one.lines.map(l => l.speaker).filter(Boolean))].sort();
  const lines = one.lines.filter(l => l.speaker || !l.text.startsWith("[")).filter(l => only === "names" ? !l.speaker : only === "tips" ? one.tips.some(x => x.line === l.i) : true);
  const row = l => {
    const i = one.lines.indexOf(l), send = body => act(() => api(`/meetings/${one.id}/lines/${l.i}`, "PUT", body).then(() => Object.assign(l, body)));
    const who = el("input", { class: "who", value: l.speaker, list: "names", "aria-label": t("speaker"), placeholder: t("unknown"), onchange: e => send({ speaker: e.target.value }) });
    const text = el("textarea", { rows: 2, "aria-label": t("line_text"), onchange: e => send({ text: e.target.value }) }); text.value = l.text;
    text.addEventListener("keydown", e => { if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); const all = [...desk.querySelectorAll(".fix textarea")]; const n = all[all.indexOf(text) + 1]; n ? (n.focus(), n.closest("li").querySelector(".play").click()) : text.blur(); } });
    return el("li", { class: l.cut ? "cut" : false }, el("button", { class: "play", disabled: !ready || l.video_ms == null || l.cut, "aria-label": t("play", { t: clock(l.video_ms ?? l.start_ms) }), onclick: () => { video.currentTime = l.video_ms / 1000; playing = (l.video_ms + l.end_ms - l.start_ms) / 1000 + .4; video.play(); } }, clock(l.video_ms ?? l.start_ms)), who, text, l.cut ? el("small", {}, t("was_cut")) : l.heard ? el("small", {}, t("heard", { t: l.heard })) : null, ...one.tips.filter(x => x.line === l.i).map(x => el("div", { class: "tip" }, el("p", {}, el("strong", {}, t("proposed")), " ", x.speaker !== l.speaker ? el("b", {}, `${x.speaker || t("unknown")}: `) : null, x.text), el("div", { class: "pair" },
      el("button", { class: "do", type: "button", onclick: () => act(() => api(`/meetings/${one.id}/tips/${x.id}`, "POST", { speaker: l.speaker, text: l.text }), load) }, t("use_tip")), el("button", { class: "do quiet", type: "button", onclick: () => act(() => api(`/meetings/${one.id}/tips/${x.id}`, "DELETE"), load) }, t("drop_tip"))))));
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
      el("div", {}, el("div", { class: "pair" }, el("button", { class: "do quiet", "aria-pressed": String(only === "names"), onclick: () => { only = only === "names" ? "" : "names"; drawOne(); } }, t("nameless")), one.tips.length || only === "tips" ? el("button", { class: "do quiet", "aria-pressed": String(only === "tips"), onclick: () => { only = only === "tips" ? "" : "tips"; drawOne(); } }, `${t("only_tips")} (${one.tips.length})`) : null), el("ul", { class: "fix" }, ...lines.map(row)),
        one.withdrawn || one.state !== "ended" ? null : cut, one.withdrawn || one.state !== "ended" ? null : el("div", { class: "gate" }, el("div", {}, el("button", { class: "do quiet", onclick: () => { const d = $("dialog"); d.returnValue = ""; d.showModal(); d.onclose = () => { if (d.returnValue === "yes") act(() => api(`/meetings/${one.id}/withdraw`, "POST", {}), load); }; } }, t("withdraw")))),
        one.log.length ? el("div", { class: "gate" }, el("h2", {}, t("log")), el("ul", {}, ...one.log.map(l => el("li", {}, `${day(l.at, { day: "numeric", month: "long", hour: "2-digit", minute: "2-digit" })}: ${l.what}`)))) : null),
      el("aside", {}, ready ? video : el("p", {}, one.withdrawn ? t("withdrawn") : one.waiting_for_recordings || one.state !== "ended" ? t("waiting") : t("making")), one.state === "ended" && !one.withdrawn ? el("button", { class: "do", disabled: !!one.captions_approved_at, onclick: () => act(() => api(`/meetings/${one.id}/captions/approve`, "POST", {}), load) }, t(one.captions_approved_at ? "approved" : "approve")) : null, one.state === "ended" && !one.withdrawn && !one.captions_approved_at && unnamed ? el("p", {}, t(unnamed === 1 ? "unnamed_one" : "unnamed", { n: unnamed })) : null, state, el("a", { href: `/m/${one.id}` }, t("see")), agenda, one.withdrawn ? null : change)));
  if (!ready && one.state === "ended" && !one.withdrawn) setTimeout(() => { if (one && id() === one.id && !desk.contains(document.activeElement)) load(); }, 3000);
}
gate.addEventListener("submit", e => { e.preventDefault(); key = $("#key").value.trim(); $("#key").value = ""; load(); });
$("#lock").addEventListener("click", () => { key = ""; sessionStorage.removeItem("key"); location.href = "/rett"; });
addEventListener("popstate", load);
begin(draw); load();
