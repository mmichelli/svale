// A resident and a clerk, through one meeting.  Told by tests/pages.py what
// happens in the room; says a word on its own output when it has seen it.
import { createInterface } from "node:readline"; import { readFileSync } from "node:fs"; import { browser, sleep } from "./browser.mjs";
const [url, id, key, axe, shots] = process.argv.slice(2), room = createInterface({ input: process.stdin })[Symbol.asyncIterator]();
const say = w => console.log(w), next = async () => (await room.next()).value, must = (ok, what) => { if (!ok) throw new Error(what); };
const b = await browser(); const audit = async (t, where) => {
  await t.js(src => { (0, eval)(src); }, readFileSync(axe, "utf8")); const bad = await t.js(async () => (await axe.run(document, { runOnly: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa", "best-practice"] })).violations.map(v => `${v.id}: ${v.nodes.slice(0, 2).map(n => n.target + " " + (n.any[0]?.message ?? "")).join(" / ")}`));
  must(!bad.length, `not accessible, ${where}: ${bad.join("; ")}`); if (shots) await t.shot(`${shots}/${where}.png`);
};
const playing = async (t, what) => { const at = await t.until(what, () => { const v = document.querySelector("video"); return !v.hidden && v.readyState > 2 && v.currentTime; }); await t.until(what + ", going on", a => document.querySelector("video").currentTime > a + .5, at); };
const text = s => document.querySelector(s)?.textContent;
try {
  const t = await b.tab(`${url}/m/${id}?lang=nb`, { height: 1000 }); await t.until("not begun", () => document.querySelector(".stand strong").textContent === "Møtet har ikke startet" && !document.querySelector(".stand").hidden); await audit(t, "idle");
  globalThis.tab = t; say("idle"); await next(); await playing(t, "the broadcast"); await t.until("live words", () => document.querySelector(".now b") && !document.querySelector("#badge").hidden && document.querySelector("#item").textContent === "Sak 1: Budsjett"); await audit(t, "live");
  say("live"); await next(); await t.until("closed", () => document.querySelector(".stand strong").textContent === "Møtet er lukket" && document.querySelector("video").hidden); await audit(t, "closed");
  say("closed"); await next(); await playing(t, "the broadcast after the closed session");
  await t.js(() => { document.querySelector("video").playbackRate = 0; }); await sleep(1000); await playing(t, "a frozen player, begun again");
  say("again"); await next(); await t.until("the recording, without loading the page again", () => document.querySelector("video").src.includes("/video/") && document.querySelector(".cases a"));
  await t.js(() => document.querySelector(".cases a").click()); await playing(t, "the recording"); must(await t.js(() => location.search === "?sak=1"), "the case is not in the address"); must(await t.js(() => document.querySelectorAll(".wire use").length === 1), "no bird"); await audit(t, "recorded");
  await t.js(() => document.querySelector("[data-l=en]").click()); must(await t.js(text, "#w") === "What was said", "not in English");
  // The clerk.
  const c = await b.tab(`${url}/rett?lang=nb&m=${id}`, { height: 1000 }); await c.until("asked for a key", () => document.activeElement.id === "key"); await audit(c, "gate"); await c.type("feil"); await c.key("Enter"); await c.until("a wrong key", () => document.querySelector("#why").textContent === "Nøkkelen er ikke riktig."); c.wrong.length = 0;
  await c.type(key); await c.key("Enter"); await c.until("the lines", () => document.querySelector(".fix textarea")); await audit(c, "correct");
  await c.js(() => { const x = document.querySelector(".fix textarea"); x.focus(); x.select(); }); await c.type("Rådmannen foreslår fjordbad"); await c.key("Enter"); await c.until("saved", () => document.querySelector(".state[role=status]").textContent === "Lagret");
  must(await c.js(() => document.activeElement.matches("textarea") && document.activeElement !== document.querySelector(".fix textarea")), "Enter does not go to the next line"); await c.go(`${url}/rett?lang=nb&m=${id}`); await c.until("still there", () => document.querySelector(".fix textarea")?.value === "Rådmannen foreslår fjordbad" && document.querySelector(".fix small"));
  await c.js(() => [...document.querySelectorAll("button")].find(x => x.textContent === "Godkjenn tekstingen").click()); await c.until("approved", () => document.querySelector(".left")?.textContent === "Tekstingen er godkjent");
  // What the public has may be five seconds old.
  await sleep(5200);
  const s = await b.tab(`${url}/svaledal?lang=nb&q=fjordbad`); await s.until("found", () => document.querySelector(".said-hits a mark")); await audit(s, "search"); await s.js(() => document.querySelector(".said-hits a").click()); await s.until("at the right place", () => location.pathname.startsWith("/m/") && document.querySelector(".said .here mark"));
  const old = await c.js(() => document.querySelector("video").src); await c.js(() => { const f = document.querySelector("#from"), t = document.querySelector("#to"); f.value = "0:00"; t.value = "0:05"; f.form.requestSubmit(); }); await c.until("taken out", () => document.querySelector(".fix .cut")); await c.until("a new video", o => { const v = document.querySelector("video"); return v?.src && v.src !== o; }, old);
  await sleep(5200); await s.go(`${url}/svaledal?lang=nb&q=fjordbad`); await s.until("not found any more", () => document.querySelector("#out h2")?.textContent.startsWith("Ingen treff"));
  await c.js(() => { [...document.querySelectorAll("button")].find(x => x.textContent === "Trekk tilbake møtet" && !x.closest("dialog")).click(); }); await c.until("asked first", () => document.querySelector("dialog").open && document.activeElement.textContent === "Avbryt"); await audit(c, "withdraw"); await c.js(() => document.querySelector("dialog [value=yes]").click()); await c.until("withdrawn", () => document.querySelector(".left").textContent === "Trukket tilbake");
  const g = await b.tab(`${url}/m/${id}`); await g.until("gone", () => document.querySelector("h1")?.textContent === "Fant ikke siden"); await audit(g, "gone"); await sleep(5200); const a = await b.tab(`${url}/svaledal?lang=nb`, { width: 390, height: 800, dark: true }); await a.until("empty", () => document.querySelector("#out p")); await audit(a, "empty"); must(await a.js(() => document.documentElement.scrollWidth <= innerWidth), "wider than a phone");
  const wrong = [t, c, s, a].flatMap(x => x.wrong).filter(w => !/40[04]|index.m3u8/.test(w)); must(!wrong.length, wrong.join("; ")); say("done");
} catch (e) {
  const how = await globalThis.tab?.js(() => { const v = document.querySelector("video"), r = b => Array.from({ length: b.length }, (_, i) => [b.start(i).toFixed(2), b.end(i).toFixed(2)]); return JSON.stringify({ at: v.currentTime, ready: v.readyState, paused: v.paused, hidden: v.hidden, buffered: r(v.buffered), seekable: r(v.seekable), error: v.error?.message }); }).catch(String);
  console.log("FAILED " + e.message + " " + how); process.exitCode = 1; } finally { await b.close(); process.exit(); }
