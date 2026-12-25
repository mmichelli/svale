// The server's pages for scripts/site-pictures.py: each in English and Norwegian, light and dark, wide and as a phone shows it.
//   node scripts/site-pictures.mjs URL ADMIN_KEY FOLDER MEETING NAME...
import { browser, sleep } from "../tests/browser.mjs";
const [url, key, out, id, ...names] = process.argv.slice(2), b = await browser(["--hide-scrollbars"]);
// Wider where two things stand side by side, and taller where the picture would end before the point.
const WIDE = { plan: [1040, 600], watch: [1280, 900], read: [1280, 1000], correct: [1280, 800], look: [1040, 1040] }, PHONE = [420, 750];
const settled = t => t.js(() => document.fonts.ready.then(() => new Promise(r => setTimeout(r, 400))));
const still = (t, at) => t.js(at => new Promise(r => { const v = document.querySelector("video"); v.pause(); v.onseeked = () => setTimeout(r, 900); v.currentTime = at; }), at);
// The clerk's pages open with the key; `part` is the place in their menu.
const clerk = async (t, part) => {
  await t.until("asked for the key", () => document.activeElement.id === "key"); await t.type(key); await t.key("Enter");
  const said = await t.until("the clerk's pages", () => document.querySelector("#desk h1, .fix textarea") ? "in" : document.querySelector("#why").textContent); if (said !== "in") throw new Error(`the key was not taken: ${said}`);
  if (part) await t.js(n => [...document.querySelectorAll(".parts a")][n].click(), part);
};
const PAGES = {
  first: { to: l => `/svaledal?lang=${l}`, ready: t => t.until("the meetings", () => document.querySelector("#coming h3") && document.querySelector("#out li")) },
  search: { to: l => `/svaledal?lang=${l}&q=${encodeURIComponent("svømmehallen")}`, ready: t => t.until("what was found", () => document.querySelector(".said-hits a mark")) },
  read: { to: l => `/m/${id}?lang=${l}`, ready: async t => { await t.until("the recording", () => document.querySelector("video").readyState > 2 && document.querySelector(".said a") && document.querySelector(".cases a")); await still(t, 141); } },
  watch: { to: l => `/m/${id}?lang=${l}`, ready: t => t.until("the broadcast", () => { const v = document.querySelector("video"); return !v.hidden && v.readyState > 2 && v.currentTime > 1 && document.querySelector(".now")?.textContent.length > 5 && document.querySelector(".cases .here"); }) },
  correct: { to: l => `/admin?lang=${l}&m=${id}`, ready: async t => { await clerk(t); await t.until("the lines", () => document.querySelector(".fix textarea") && document.querySelector("video").readyState > 0); await still(t, 141); } },
  plan: { to: l => `/admin?lang=${l}`, ready: async t => { await clerk(t, 1); await t.until("the timetable", () => document.querySelector("#p-new") && document.querySelector("#desk h3")); } },
  look: { to: l => `/admin?lang=${l}`, ready: async t => { await clerk(t, 2); await t.until("the preview", () => document.querySelector("iframe")?.contentDocument?.querySelector(".bar img, .bar svg")); await sleep(800); } },
  connect: { to: l => `/admin?lang=${l}`, ready: async (t, l) => { await clerk(t, 3); await t.until("connections", () => document.querySelector("#k-new")); await t.js(() => document.querySelector("#k-new").click()); await t.until("asked who", () => document.activeElement.id === "k-name"); await t.js(() => document.activeElement.select()); await t.type(l === "en" ? "The timetable assistant" : "Møteplan-assistenten"); } },
};
let bad = 0;
// One at a time: a key can only be typed into the window that is in front.
for (const name of names) for (const lang of ["en", "nb"]) for (const [dark, narrow] of [[false, false], [true, false], [false, true], [true, true]]) {
  const file = `${out}/${name}${narrow ? "-narrow" : ""}-${lang === "nb" ? "no" : "en"}-${dark ? "dark" : "light"}.png`;
  const t = await b.tab(url + PAGES[name].to(lang), (([width, height]) => ({ width, height, dark, scale: 2 }))(narrow ? PHONE : WIDE[name] ?? [1040, 700]));
  try { await PAGES[name].ready(t, lang); await settled(t); await t.shot(file); const wrong = t.wrong.filter(w => !/40[04]|index.m3u8/.test(w)); if (wrong.length) throw new Error(wrong.join("; ")); }
  catch (e) { bad = 1; console.log(`FAILED ${file}: ${e.message}`); }
  await t.close();
}
await b.close(); process.exit(bad);
