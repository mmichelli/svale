// The meeting as a wire with a swallow on it for every case, where it was
// dealt with.  The list of cases beneath says the same in words, so this is
// hidden from those who listen to the page.
const NS = "http://www.w3.org/2000/svg", H = 88, TOP = 40, SAG = 16;
const make = (n, a) => { const e = document.createElementNS(NS, n); for (const k in a) e.setAttribute(k, a[k]); return e; };
export function wire(svg, seek) {
  let long = 1, width = 1, birds = [], seen, whole;
  const y = f => TOP + 4 * SAG * f * (1 - f);
  const path = to => { let d = `M0 ${y(0)}`; for (let i = 1; i <= 60; i++) { const f = to * i / 60; d += `L${f * width} ${y(f)}`; } return d; };
  svg.addEventListener("click", e => { const b = svg.getBoundingClientRect(); const f = (e.clientX - b.left) / b.width; const near = birds.find(x => Math.abs(x.f - f) * b.width < 14); seek(near ? near.at_ms : f * long); });
  return {
    draw(ms, cases, hits) {
      long = ms; width = svg.clientWidth || 1; svg.setAttribute("viewBox", `0 0 ${width} ${H}`);
      whole = make("path", { d: path(1) }); seen = make("path", { d: "M0 0", class: "seen" });
      const marks = hits.map(h => { const f = h / long; return make("line", { x1: f * width, x2: f * width, y1: y(f) + 7, y2: y(f) + 20, "stroke-linecap": "round" }); });
      let last = -99;
      birds = cases.map(c => { const f = Math.min(1, c.at_ms / long), x = f * width; const e = make("use", { href: "/web/bird.svg#perched", x: Math.min(width - 24, Math.max(0, x - 12)), y: y(f) - 27, width: 24, height: 38 }); const title = make("title", {}); title.textContent = c.title; e.append(title); if (x - last < 20) e.setAttribute("opacity", ".45"); last = x; return { ...c, f, e }; });
      svg.replaceChildren(whole, ...marks, seen, ...birds.map(b => b.e));
    },
    at(ms, n) { if (!seen) return; seen.setAttribute("d", path(Math.min(1, ms / long))); for (const b of birds) b.e.classList.toggle("here", b.n === n); },
  };
}
