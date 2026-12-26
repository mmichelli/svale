// A small hand on a real browser, by its own protocol: nothing to install.
import { spawn } from "node:child_process"; import { mkdtempSync, rmSync, writeFileSync } from "node:fs"; import { tmpdir } from "node:os"; import { join } from "node:path";
export const sleep = ms => new Promise(r => setTimeout(r, ms));
export async function browser(more = []) {
  const dir = mkdtempSync(join(tmpdir(), "svale-chrome-")), p = spawn(process.env.CHROME ?? "chromium", ["--headless=new", "--no-sandbox", "--disable-gpu", "--mute-audio", "--autoplay-policy=no-user-gesture-required", "--remote-debugging-port=0", `--user-data-dir=${dir}`, ...more, "about:blank"], { stdio: ["ignore", "ignore", "pipe"], detached: true });
  // However this program ends, the browser and its folder go with it: it has a group of its own to be told by.
  let closed = false; process.on("exit", () => { if (closed) return; try { process.kill(-p.pid, "SIGKILL"); } catch {} try { rmSync(dir, { recursive: true, force: true }); } catch {} });
  const url = await new Promise((ok, no) => { let s = ""; p.stderr.on("data", d => { s += d; const m = s.match(/ws:\/\/\S+/); if (m) ok(m[0]); }); p.on("exit", () => no(new Error("no browser: " + s))); });
  const ws = new WebSocket(url); await new Promise(r => ws.onopen = r); let n = 0; const wait = new Map(), hear = new Map();
  ws.onmessage = e => { const m = JSON.parse(e.data); if (m.id) { const w = wait.get(m.id); if (!w) return; wait.delete(m.id); m.error ? w[1](new Error(m.error.message)) : w[0](m.result); } else hear.get(m.sessionId)?.(m); };
  const send = (method, params = {}, sessionId) => new Promise((ok, no) => { wait.set(++n, [ok, no]); ws.send(JSON.stringify({ id: n, method, params, sessionId })); });
  const b = {
    async tab(to, { width = 1280, height = 900, dark = false, scale = 1 } = {}) {
      const { targetId } = await send("Target.createTarget", { url: "about:blank", newWindow: true }), { sessionId } = await send("Target.attachToTarget", { targetId, flatten: true }); const s = (m, a) => send(m, a, sessionId), wrong = [];
      hear.set(sessionId, m => { if (m.method === "Runtime.exceptionThrown") wrong.push(m.params.exceptionDetails.exception?.description ?? m.params.exceptionDetails.text); if (m.method === "Log.entryAdded" && m.params.entry.level === "error") wrong.push(`${m.params.entry.text} ${m.params.entry.url ?? ""}`); });
      for (const d of ["Page", "Runtime", "Log"]) await s(`${d}.enable`);
      await s("Emulation.setFocusEmulationEnabled", { enabled: true }); await s("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: scale, mobile: width < 600 }); await s("Emulation.setEmulatedMedia", { features: [{ name: "prefers-color-scheme", value: dark ? "dark" : "light" }] });
      const t = {
        wrong, go: url => s("Page.navigate", { url }), close: () => send("Target.closeTarget", { targetId }),
        async js(f, ...a) { const r = await s("Runtime.evaluate", { expression: `(${f})(...${JSON.stringify(a)})`, awaitPromise: true, returnByValue: true, userGesture: true }); if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? "wrong"); return r.result.value; },
        async until(what, f, ...a) { const end = Date.now() + 15000; for (;;) { const r = await t.js(f, ...a).catch(() => null); if (r) return r; if (Date.now() > end) throw new Error(`not in time: ${what}. ${wrong.join("; ")}`); await sleep(60); } },
        type: text => s("Input.insertText", { text }),
        async key(key, code = key, windowsVirtualKeyCode = { Enter: 13, Tab: 9 }[key]) { await s("Input.dispatchKeyEvent", { type: "keyDown", key, code, windowsVirtualKeyCode, text: key === "Enter" ? "\r" : undefined }); await s("Input.dispatchKeyEvent", { type: "keyUp", key, code, windowsVirtualKeyCode }); },
        async shot(file, whole = false) { const { data } = await s("Page.captureScreenshot", { captureBeyondViewport: whole }); writeFileSync(file, Buffer.from(data, "base64")); },
      };
      await t.go(to); return t;
    },
    async close() {
      // The program that was started may only be what starts the browser: the browser itself is told to go.
      const gone = new Promise(r => { ws.onclose = r; setTimeout(r, 5000); }); ws.send(JSON.stringify({ id: ++n, method: "Browser.close" })); await gone;
      p.kill(); await new Promise(r => p.exitCode !== null || p.signalCode !== null ? r() : p.on("exit", r)); closed = true; for (let i = 0; i < 20; i++) { try { rmSync(dir, { recursive: true, force: true }); return; } catch { await sleep(100); } } },
  };
  for (const sign of ["SIGTERM", "SIGINT", "SIGHUP"]) process.once(sign, () => b.close().finally(() => process.exit(1))); return b;
}
