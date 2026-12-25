import { $, begin, clock, day, el, get, near, t, when } from "/web/common.js";
const desk = $("#desk"), gate = $("#gate"); let key = sessionStorage.getItem("key") ?? "", all, one, only = "", playing, plans = [], editing = null, links, made = null, came = 0;
const asked = n => new URLSearchParams(location.search).get(n), id = () => asked("m");
/** The parts of the page, and what each is called in the address. */
const PARTS = { "": "meetings", plan: "plan", public: "public", links: "links" };
const part = () => PARTS[asked("part")] ?? "meetings";
const api = (path, method = "GET", body) => get(`/v1${path}`, { cache: "no-store", method, headers: { Authorization: `Bearer ${key}`, ...(body ? { "Content-Type": "application/json" } : {}) }, body: body && JSON.stringify(body) });
const due = m => m.withdrawn ? t("withdrawn") : m.captions_approved_at ? t("approved") : m.days_left_for_captions == null ? t({ active: "live" }[m.state] ?? m.state) : m.days_left_for_captions > 1 ? t("days", { n: m.days_left_for_captions }) : m.days_left_for_captions === 1 ? t("day") : t("late", { n: 1 - m.days_left_for_captions });
async function load() {
  gate.hidden = true; if (!key) { gate.hidden = false; $("#key").focus(); return; }
  const turn = ++came;
  try {
    const now = part(), got = await api("/meetings"), m = id() ? await api(`/meetings/${id()}`) : null, p = !m && now === "plan" ? (await api("/plans")).plans : [];
    // Only the admin key itself may see the keys.
    const l = m || now !== "links" ? null : { ...await api("/settings"), keys: await api("/keys").then(k => k.keys, () => null) };
    if (turn !== came) return;
    if (!all) { document.head.append(el("link", { rel: "stylesheet", href: `/api/${got.slug}/style.css?bare=true` })); if (got.logo) for (const i of [$(".home img")]) { i.src = got.logo; i.className = "own"; } }
    all = got; one = m; plans = p; links = l; $("#why").textContent = ""; sessionStorage.setItem("key", key); $("#lock").hidden = false; draw();
  }
  catch (e) { if (e.status === 401) { key = ""; sessionStorage.removeItem("key"); $("#why").textContent = t("key_wrong"); all = null; } else $("#why").textContent = e.message; gate.hidden = false; $(".parts").hidden = true; desk.replaceChildren(); $("#key").focus(); }
}
const link = (href, text, more = {}) => el("a", { href, ...more, onclick: async e => { if (e.ctrlKey || e.metaKey || e.shiftKey) return; e.preventDefault(); history.pushState(null, "", href); editing = made = null; await load(); $("#desk h1")?.focus(); } }, text);
function draw() {
  if (!all || !gate.hidden) return;
  $("#place").textContent = all.municipality;
  const now = part(); $(".parts").hidden = false; $(".parts").setAttribute("aria-label", t("parts"));
  $(".parts").replaceChildren(...Object.entries(PARTS).map(([at, name]) => link(at ? `/admin?part=${at}` : "/admin", t(`part_${name}`), { "aria-current": name === now && (one ? "true" : "page") })));
  $(".parts [aria-current]")?.scrollIntoView({ block: "nearest", inline: "center" });
  if (one) { drawOne(); return; }
  desk.replaceChildren({ meetings: drawMeetings, plan: drawPlans, public: drawPublic, links: drawLinks }[now]());
}
const title = k => el("h1", { tabindex: -1 }, t(k));
/** What says how it went, and does something while saying so. */
function teller() {
  const state = el("p", { class: "state", role: "status" }), say = (x, bad) => { state.textContent = x; state.classList.toggle("bad", !!bad); };
  return { state, say, act: async (f, done) => { say(t("saving")); try { await f(); say(t("saved")); await done?.(); } catch (e) { say(t("not_saved", { e: e.message }), true); } } };
}
// ---- the meetings, and first those that wait for somebody ----
const waits = m => m.state === "ended" && !m.withdrawn && (!m.captions_approved_at || m.tips);
/** How a meeting stands, in a word or two. */
const tag = (text, kind) => el("span", { class: kind }, text);
function stands(m) {
  if (m.withdrawn) return [tag(t("withdrawn"))];
  const left = m.days_left_for_captions, tips = m.tips ? [tag(t(m.tips === 1 ? "tips_one" : "tips", { n: m.tips }))] : [];
  if (m.captions_approved_at) return [...tips, tag(t("approved_short"))];
  if (left == null) return [m.state === "active" ? el("span", { class: "onair" }, t("live")) : tag(t(m.state))];
  return [...tips, tag(left > 1 ? t("left", { n: left }) : left === 1 ? t("left_last") : t("left_late", { n: 1 - left }), left < 3 && "late")];
}
const date = m => day(m.began, { weekday: "long", day: "numeric", month: "long", ...(day(m.began, { year: "numeric" }) !== day(Date.now(), { year: "numeric" }) && { year: "numeric" }) });
function drawMeetings() {
  const todo = all.meetings.filter(waits).sort((a, b) => (a.days_left_for_captions ?? 99) - (b.days_left_for_captions ?? 99)), rest = all.meetings.filter(m => !waits(m));
  const row = (m, ...more) => el("li", {}, el("div", {}, el("h3", {}, link(`/admin?m=${m.id}`, m.title)), el("p", { class: "small" }, el("time", {}, date(m)))), el("div", { class: "is" }, ...stands(m)), ...more);
  return el("section", {}, title("part_meetings"), el("p", {}, t(all.chamber_connected ? "room_on" : "room_off")),
    el("h2", {}, t("todo")), todo.length ? el("ul", { class: "rows todo" }, ...todo.map(m => row(m, link(`/admin?m=${m.id}`, t("fix_title"), { class: "do", "aria-label": `${t("fix_title")}: ${m.title}, ${day(m.began)}` })))) : el("p", {}, t(all.meetings.length ? "todo_none" : "none")),
    ...(rest.length ? [el("h2", {}, t("rest")), el("ul", { class: "rows" }, ...rest.map(m => row(m)))] : []));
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
    const title = el("input", { id: "p-title", required: true, maxlength: 200, value: p.title, autocomplete: "off" }), at = el("input", { id: "p-at", type: "datetime-local", required: true, value: p.at ? oslo(p.at) : "" }), room = el("input", { id: "p-room", maxlength: 200, value: p.room, autocomplete: "off" }), items = el("textarea", { id: "p-items", rows: 8 }), words = el("p", { id: "p-when", class: "small", role: "status" }); items.value = p.agenda.join("\n");
    // The browser may write the date in another country's way.  Here it is in words.
    const read = () => { const ms = at.value && fromOslo(at.value); words.textContent = ms ? when(ms) : ""; }; at.addEventListener("input", read); read();
    return el("form", { class: "sheet plan", onsubmit: e => { e.preventDefault(); act(() => send(p, { title: title.value, at: fromOslo(at.value), room: room.value, agenda: items.value.split("\n") })); } },
      el("div", { class: "field" }, el("label", { for: "p-title" }, t("plan_name")), title), el("div", { class: "field" }, el("label", { for: "p-room" }, t("plan_room")), room), el("div", { class: "field" }, el("label", { for: "p-at" }, t("plan_date")), at, words), el("div", { class: "field all" }, el("label", { for: "p-items" }, t("plan_items")), items),
      el("div", { class: "pair all" }, el("button", { class: "do" }, t("save")), el("button", { class: "do quiet", type: "button", onclick: () => { editing = null; draw(); } }, t("cancel")), p.id ? el("button", { class: "do quiet", type: "button", onclick: () => act(() => send(p, { cancelled: !p.cancelled })) }, t(p.cancelled ? "uncancel" : "cancel_plan")) : null, p.id ? el("button", { class: "do quiet", type: "button", onclick: () => act(() => api(`/plans/${p.id}`, "DELETE")) }, t("remove_plan")) : null));
  };
  const edit = p => { editing = p; draw(); $("#p-title").focus(); };
  const last = plans.at(-1);
  const fresh = () => edit({ id: 0, title: last?.title ?? "", at: 0, room: last?.room ?? "", agenda: [], words: [], cancelled: false });
  return el("section", {}, title("plan"), state,
    editing && !editing.id ? form(editing) : el("div", { class: "share" }, el("button", { class: "do", id: "p-new", onclick: fresh }, t("plan_new"))),
    plans.length ? el("ul", { class: "rows plans" }, ...plans.map(p => editing?.id === p.id ? el("li", {}, form(p)) : el("li", {}, el("div", {}, el("h3", {}, p.title), el("p", { class: "small" }, el("time", {}, near(p.at)), p.room ? `, ${p.room}` : null)), el("div", { class: "is" }, p.cancelled ? tag(t("cancelled"), "cancelled") : null, p.agenda.length ? tag(t(p.agenda.length === 1 ? "items_one" : "items", { n: p.agenda.length })) : null),
      el("div", { class: "pair" }, p.meeting ? link(`/admin?m=${p.meeting}`, t("fix_title"), { class: "do quiet" }) : null, el("button", { class: "do quiet", "aria-label": `${t("change")}: ${p.title}, ${when(p.at)}`, onclick: () => edit(p) }, t("change")))))) : editing ? null : el("p", {}, t("no_plans")));
}
// ---- what the public gets, and how it looks ----
const OURS = "#1f4da1";
/** The municipality's own mark before its name, or the name alone. */
const logoIn = (home, src) => { home.querySelector("img")?.remove(); if (src) home.prepend(Object.assign(home.ownerDocument.createElement("img"), { className: "own", src, alt: "" })); };
function drawPublic() {
  const look = teller(), give = teller(), want = { colour: all.look.colour ?? null, logo: undefined };
  const frame = el("iframe", { src: `/${all.slug}?lang=${document.documentElement.lang}`, title: t("preview"), tabindex: -1, inert: true });
  // The page itself, with what is chosen put in.  Nobody else sees it before it is saved.
  const show = () => {
    const doc = frame.contentDocument, style = doc?.querySelector('link[href*="style.css"]'); if (!style) return;
    const href = `/api/${all.slug}/style.css?colour=${want.colour?.slice(1) ?? "none"}`; if (style.getAttribute("href") !== href) style.setAttribute("href", href);
    if (want.logo !== undefined) for (const home of doc.querySelectorAll(".home")) logoIn(home, want.logo);
  };
  frame.addEventListener("load", show);
  const save = el("button", { class: "do", type: "button", disabled: true, onclick: () => look.act(async () => {
    if (want.colour !== (all.look.colour ?? null)) all.look = (await api("/look", "PUT", { ...all.look, colour: want.colour })).look;
    if (want.logo !== undefined) all.logo = (await (want.logo ? api("/logo", "PUT", { image: want.logo }) : api("/logo", "DELETE"))).logo;
    want.logo = undefined; save.disabled = drop.disabled = true; document.querySelector('link[href*="style.css"]').href = `/api/${all.slug}/style.css?bare=true&colour=${want.colour?.slice(1) ?? "none"}`; logoIn($(".home"), all.logo);
  }) }, t("look_use")), drop = el("button", { class: "do quiet", type: "button", disabled: true, onclick: () => draw() }, t("look_drop"));
  const chosen = () => { save.disabled = drop.disabled = false; look.say(t("look_only_you")); show(); };
  const colour = el("input", { type: "color", id: "l-colour", value: want.colour ?? OURS, oninput: () => { want.colour = colour.value; chosen(); } });
  const file = el("input", { type: "file", id: "l-logo", accept: "image/svg+xml,image/png,image/jpeg,image/webp", onchange: () => { if (!file.files[0]) return; const r = new FileReader(); r.onload = () => { want.logo = r.result; chosen(); }; r.readAsDataURL(file.files[0]); } });
  const check = (name, text, help, on, set) => { const box = el("input", { type: "checkbox", id: name, "aria-describedby": `${name}-help`, checked: on, onchange: () => give.act(async () => { try { await set(box.checked); } catch (e) { box.checked = !box.checked; throw e; } }) }); return [el("label", { class: "check", for: name }, box, text), el("p", { id: `${name}-help`, class: "small" }, help)]; };
  return el("section", {}, title("part_public"), el("div", { class: "looking" }, el("div", {}, el("h2", {}, t("look")),
      el("div", { class: "field" }, el("label", { for: "l-colour" }, t("look_colour")), el("div", { class: "pair" }, colour, el("button", { class: "do quiet", type: "button", onclick: () => { want.colour = null; colour.value = OURS; chosen(); } }, t("look_reset"))), el("p", { class: "small" }, t("look_colour_help"))),
      el("div", { class: "field" }, el("label", { for: "l-logo" }, t("look_logo")), file, all.logo ? el("div", {}, el("button", { class: "do quiet", type: "button", onclick: () => { want.logo = null; file.value = ""; chosen(); } }, t("look_no_logo"))) : null),
      el("div", { class: "pair" }, save, drop), look.state), el("div", {}, el("h2", {}, t("preview")), el("div", { class: "frame" }, frame), el("p", {}, el("a", { href: `/${all.slug}` }, t("look_see"))))),
    el("h2", {}, t("given")), give.state,
    ...check("s-archive", t("archive_on"), t("archive_help"), all.archive, async on => { await api("/settings", "PUT", { archive: on }); all.archive = on; }),
    ...check("s-tips", t("tips_on"), t("tips_help"), all.look.suggestions !== false, async on => { all.look = (await api("/look", "PUT", { ...all.look, suggestions: on })).look; }));
}
// ---- assistants and other systems ----
/** What a key can be given leave to do.  What only a person should decide has to be chosen. */
const LEAVE = { timetable: true, captions: true, room: true, look: true, publish: false, settings: false };
const copied = (text, button) => async () => { try { await navigator.clipboard.writeText(text); button().textContent = t("copied_it"); } catch { getSelection().selectAllChildren(button().closest(".once").querySelector("pre")); } };
function once(heading, help, text) { const b = el("button", { class: "do", type: "button", onclick: copied(text, () => b) }, t("copy_it")); return el("div", { class: "once", role: "status" }, el("h3", {}, heading), el("p", {}, help), el("pre", { tabindex: 0, "aria-label": heading }, text), el("div", { class: "pair" }, b, el("button", { class: "do quiet", type: "button", onclick: () => { made = null; draw(); } }, t("done")))); }
function drawLinks() {
  const how = teller(), here = location.origin;
  const gone = (name, path) => el("button", { class: "do quiet", type: "button", "aria-label": `${t("disconnect")}: ${name}`, onclick: () => how.act(() => api(path, "DELETE"), load) }, t("disconnect"));
  const make = () => {
    const name = el("input", { id: "k-name", required: true, maxlength: 100, value: t("assistant"), autocomplete: "off" }), boxes = Object.entries(LEAVE).map(([k, on]) => el("input", { type: "checkbox", id: `k-${k}`, value: k, checked: on }));
    return el("form", { class: "sheet", onsubmit: e => { e.preventDefault(); how.act(async () => { made = { key: (await api("/keys", "POST", { name: name.value, can: boxes.filter(b => b.checked).map(b => b.value) })).key }; editing = null; }, load); } },
      el("div", { class: "field" }, el("label", { for: "k-name" }, t("key_for")), name, el("p", { class: "small" }, t("key_reads"))), el("fieldset", {}, el("legend", {}, t("key_may")), ...boxes.map(b => el("label", { class: "check", for: b.id }, b, t(`may_${b.value}`)))),
      el("div", { class: "pair all" }, el("button", { class: "do" }, t("key_make")), el("button", { class: "do quiet", type: "button", onclick: () => { editing = null; draw(); } }, t("cancel"))));
  };
  const hook = () => { const url = el("input", { id: "h-url", type: "url", required: true, placeholder: "https://", autocomplete: "off" }); return el("form", { class: "sheet", onsubmit: e => { e.preventDefault(); how.act(async () => { made = { secret: (await api("/webhooks", "POST", { url: url.value })).secret }; editing = null; }, load); } }, el("div", { class: "field all" }, el("label", { for: "h-url" }, t("hook_url")), url), el("div", { class: "pair all" }, el("button", { class: "do" }, t("hook_add")), el("button", { class: "do quiet", type: "button", onclick: () => { editing = null; draw(); } }, t("cancel")))); };
  const edit = what => () => { editing = what; made = null; draw(); $("#desk form input").focus(); };
  const setup = made?.key && JSON.stringify({ mcpServers: { svale: { type: "http", url: `${here}/mcp`, headers: { Authorization: `Bearer ${made.key}` } } } }, null, 2);
  return el("section", {}, title("part_links"), el("p", {}, t("links_help")), how.state,
    el("h2", {}, t("keys")), made?.key ? once(t("key_made"), t("key_made_help"), setup) : null,
    !links.keys ? el("p", {}, t("keys_admin")) : links.keys.length ? el("ul", { class: "rows" }, ...links.keys.map(k => el("li", {}, el("div", {}, el("h3", {}, k.name), el("p", { class: "small" }, k.can.length ? k.can.map(c => t(`may_${c}`)).join(", ") : t("may_read"))), el("div", { class: "is" }, tag(k.used_at ? t("key_used", { when: when(k.used_at) }) : t("key_unused"))), gone(k.name, `/keys/${k.id}`)))) : made?.key ? null : el("p", {}, t("keys_none")),
    !links.keys ? null : editing === "key" ? make() : el("div", { class: "share" }, el("button", { class: "do", id: "k-new", type: "button", onclick: edit("key") }, t("key_new"))),
    el("h2", {}, t("hooks")), el("p", {}, t("hooks_help")), made?.secret ? once(t("hook_made"), t("hook_made_help"), made.secret) : null,
    links.webhooks.length ? el("ul", { class: "rows" }, ...links.webhooks.map(h => el("li", {}, el("div", {}, el("h3", {}, new URL(h.url).host), h.wrong ? el("p", { class: "cancelled" }, t("hook_wrong", { e: h.wrong })) : null), el("div", { class: "is" }, tag(h.waiting ? t("hook_waits", { n: h.waiting }) : t("hook_fine"))), gone(new URL(h.url).host, `/webhooks/${h.id}`)))) : null,
    editing === "hook" ? hook() : el("div", { class: "share" }, el("button", { class: "do quiet", id: "h-new", type: "button", onclick: edit("hook") }, t("hook_new"))),
    el("h2", {}, t("api")), el("p", {}, el("a", { href: "/v1/openapi.json" }, t("api_all"))));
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
    const who = el("input", { class: "who written", value: l.speaker, list: "names", "aria-label": t("speaker"), placeholder: t("unknown"), onchange: e => send({ speaker: e.target.value }) });
    const text = el("textarea", { class: "written", rows: 1, "aria-label": t("line_text"), onchange: e => send({ text: e.target.value }) }); text.value = l.text;
    text.addEventListener("keydown", e => { if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); const all = [...desk.querySelectorAll(".fix textarea")]; const n = all[all.indexOf(text) + 1]; n ? (n.focus(), n.closest("li").querySelector(".play").click()) : text.blur(); } });
    return el("li", { class: l.cut ? "cut" : false }, el("button", { class: "play", disabled: !ready || l.video_ms == null || l.cut, "aria-label": t("play", { t: clock(l.video_ms ?? l.start_ms) }), onclick: () => { video.currentTime = l.video_ms / 1000; playing = (l.video_ms + l.end_ms - l.start_ms) / 1000 + .4; video.play(); } }, clock(l.video_ms ?? l.start_ms)), who, text, l.cut ? el("small", {}, t("was_cut")) : l.heard ? el("small", {}, t("heard", { t: l.heard })) : null, ...one.tips.filter(x => x.line === l.i).map(x => el("div", { class: "tip" }, el("p", {}, el("strong", {}, t("proposed")), " ", x.speaker !== l.speaker ? el("b", {}, `${x.speaker || t("unknown")}: `) : null, x.text), el("div", { class: "pair" },
      el("button", { class: "do less", type: "button", onclick: () => act(() => api(`/meetings/${one.id}/tips/${x.id}`, "POST", { speaker: l.speaker, text: l.text }), load) }, t("use_tip")), el("button", { class: "do quiet less", type: "button", onclick: () => act(() => api(`/meetings/${one.id}/tips/${x.id}`, "DELETE"), load) }, t("drop_tip"))))));
  };
  const from = el("input", { id: "from", size: 8, inputmode: "numeric", placeholder: "0:12:30" }), to = el("input", { id: "to", size: 8, inputmode: "numeric", placeholder: "0:14:00" });
  const meeting = ms => { const l = one.lines.findLast(l => l.video_ms != null && !l.cut && l.video_ms <= ms) ?? one.lines.find(l => l.video_ms != null && !l.cut); return l ? l.start_ms + ms - l.video_ms : ms; };
  const cut = el("details", { class: "fold" }, el("summary", {}, t("cut_title")), el("form", { onsubmit: e => { e.preventDefault(); const a = parse(from.value), b = parse(to.value); if (a == null || b == null) { say(t("bad_time"), true); return; } act(() => api(`/meetings/${one.id}/cuts`, "POST", { from_ms: Math.max(0, Math.round(meeting(a))), to_ms: Math.round(meeting(b)) }), load); } },
    el("p", { class: "small" }, t("cut_help")), el("div", { class: "pair" }, el("label", { for: "from" }, t("from")), from, el("label", { for: "to" }, t("to")), to), el("div", {}, el("button", { class: "do quiet" }, t("cut")))),
    ...one.cuts.map(c => el("div", { class: "pair" }, `${clock(c[0])}–${clock(c[1])}`, el("button", { class: "do quiet", type: "button", onclick: () => act(() => api(`/meetings/${one.id}/cuts`, "DELETE", { from_ms: c[0], to_ms: c[1] }), load) }, t("uncut")))));
  // The agenda: a time that was missed, a title put right.
  const items = el("ol", { class: "items" });
  const keepItems = (next, after) => act(async () => { one.agenda = (await api(`/meetings/${one.id}/agenda`, "PUT", { was: one.agenda, agenda: next })).agenda; drawItems(); after?.(); });
  const changed = (n, more) => one.agenda.map((i, k) => k === n ? { ...i, ...more } : i);
  const there = ms => { const l = one.lines.findLast(l => l.video_ms != null && !l.cut && l.start_ms <= ms) ?? one.lines.find(l => l.video_ms != null && !l.cut); return l ? Math.max(0, l.video_ms + ms - l.start_ms) : null; };
  const drawItems = () => items.replaceChildren(...one.agenda.map((i, n) => {
    const at = i.at_ms == null ? null : there(i.at_ms);
    const name = el("textarea", { class: "written", rows: 1, "aria-label": t("item_name", { n: n + 1 }), onkeydown: e => { if (e.key === "Enter") { e.preventDefault(); name.blur(); } }, onchange: () => name.value.trim() ? keepItems(changed(n, { title: name.value })) : (name.value = i.title) }); name.value = i.title;
    return el("li", {}, name,
      el("div", { class: "pair" }, at == null ? el("span", { class: "small" }, t("not_timed")) : el("button", { class: "play", type: "button", disabled: !ready, "aria-label": t("play", { t: clock(at) }), onclick: () => { playing = 0; video.currentTime = at / 1000; video.play(); } }, clock(at)),
        el("button", { class: "do quiet less", type: "button", disabled: !ready, "aria-label": t("starts_here_n", { n: n + 1 }), onclick: () => keepItems(changed(n, { at_ms: Math.max(0, Math.round(meeting(video.currentTime * 1000))) }), () => items.children[n]?.querySelector(".do")?.focus()) }, t("starts_here")),
        i.at_ms == null ? null : el("button", { class: "do quiet less", type: "button", "aria-label": t("no_time_n", { n: n + 1 }), onclick: () => keepItems(changed(n, { at_ms: null })) }, t("no_time"))));
  }));
  drawItems();
  const agenda = one.withdrawn || one.state !== "ended" ? null : el("details", { class: "fold agenda-fix", open: true }, el("summary", {}, t("cases")), one.agenda.length ? el("p", { class: "small" }, t("cases_help")) : null, items,
    el("button", { class: "do quiet", type: "button", onclick: () => keepItems([...one.agenda, { title: t("new_item"), at_ms: null }], () => { const i = items.lastElementChild.querySelector("textarea"); i.focus(); i.select(); }) }, t("add_item")));
  // One name for another, everywhere.  How many is said before anything is changed.
  const wrong = el("input", { id: "wrong", autocomplete: "off" }), right = el("input", { id: "right", autocomplete: "off", list: "names" }), count = el("p", { role: "status" }), swap = el("button", { class: "do", disabled: true }, t("replace"));
  let asked = 0;
  wrong.addEventListener("input", () => { clearTimeout(asked); swap.disabled = true; count.textContent = ""; if (wrong.value.trim()) asked = setTimeout(async () => { const q = wrong.value; try { const n = (await api(`/meetings/${one.id}/replace`, "POST", { from: q, to: "", look: true })).lines.length; if (q === wrong.value) { count.textContent = n ? t("found_in", { n }) : t("found_none"); swap.disabled = !n; } } catch (e) { count.textContent = e.message; } }, 300); });
  const change = el("details", { class: "fold", open: true }, el("summary", {}, t("replace_title")), el("form", { class: "swap", onsubmit: e => { e.preventDefault(); if (swap.disabled) return; if (!right.value.trim()) { right.focus(); return; } act(() => api(`/meetings/${one.id}/replace`, "POST", { from: wrong.value, to: right.value }), load); } },
    el("div", { class: "field" }, el("label", { for: "wrong" }, t("replace_from")), wrong), el("div", { class: "field" }, el("label", { for: "right" }, t("replace_to")), right), count, el("div", {}, swap)));
  const unnamed = one.lines.filter(l => !l.speaker && !l.text.startsWith("[") && !l.cut).length;
  const over = one.state === "ended" && !one.withdrawn, only_ = (what, text) => el("button", { class: "do quiet", type: "button", "aria-pressed": String(only === what), onclick: () => { only = only === what ? "" : what; drawOne(); } }, text);
  const away = over ? el("details", { class: "fold" }, el("summary", {}, t("withdraw")), el("p", { class: "small" }, t("withdraw_help")), el("button", { class: "do quiet", type: "button", onclick: () => { const d = $("dialog"); d.returnValue = ""; d.showModal(); d.onclose = () => { if (d.returnValue === "yes") act(() => api(`/meetings/${one.id}/withdraw`, "POST", {}), load); }; } }, t("withdraw"))) : null;
  const log = one.log.length ? el("details", { class: "fold" }, el("summary", {}, t("log")), el("ul", {}, ...one.log.map(l => el("li", {}, `${day(l.at, { day: "numeric", month: "long", hour: "2-digit", minute: "2-digit" })}: ${l.what}`)))) : null;
  desk.replaceChildren(el("p", {}, link("/admin", t("back"))), el("h1", { tabindex: -1 }, one.title), el("p", {}, el("time", {}, date(one))), el("p", { class: "left" }, due(one)), el("datalist", { id: "names" }, ...names.map(n => el("option", { value: n }))),
    el("div", { class: "desk" },
      el("div", {}, el("div", { class: "pair" }, only_("names", t("nameless")), one.tips.length || only === "tips" ? only_("tips", `${t("only_tips")} (${one.tips.length})`) : null), el("p", { class: "small", id: "how" }, t("fix_how")), el("ul", { class: "fix" }, ...lines.map(row))),
      el("aside", {}, ready ? video : el("p", {}, one.withdrawn ? t("withdrawn") : one.waiting_for_recordings || one.state !== "ended" ? t("waiting") : t("making")), over ? el("button", { class: "do", disabled: !!one.captions_approved_at, onclick: () => act(() => api(`/meetings/${one.id}/captions/approve`, "POST", {}), load) }, t(one.captions_approved_at ? "approved" : "approve")) : null, over && !one.captions_approved_at && unnamed ? el("p", { class: "small" }, t(unnamed === 1 ? "unnamed_one" : "unnamed", { n: unnamed })) : null, state, el("a", { href: `/m/${one.id}` }, t("see")), agenda, one.withdrawn ? null : change, over ? cut : null, log, away)));
  if (!ready && one.state === "ended" && !one.withdrawn) setTimeout(() => { if (one && id() === one.id && !desk.contains(document.activeElement)) load(); }, 3000);
}
gate.addEventListener("submit", e => { e.preventDefault(); key = $("#key").value.trim(); $("#key").value = ""; load(); });
$("#lock").addEventListener("click", () => { key = ""; sessionStorage.removeItem("key"); location.href = "/admin"; });
addEventListener("popstate", load);
begin(draw); load();
