const $ = (s) => document.querySelector(s);
const still = matchMedia("(prefers-reduced-motion: reduce)").matches;

// Links to the repository, once there is one.
const repo = $('meta[name="quibble-repo"]').content.replace(/\/$/, "");
if (repo) {
  const file = (f) => `${repo}/releases/latest/download/${f}`;
  document.querySelectorAll(".dl-setup").forEach((a) => (a.href = file("Quibble-Setup.exe")));
  document.querySelectorAll(".dl-zip").forEach((a) => (a.href = file("Quibble-portable.zip")));
  document.querySelectorAll(".src").forEach((a) => (a.href = repo));
} else $("#soon").hidden = false;

// The name is written, a line slides in under it and turns the O into a Q, and it settles into the corner.
const root = document.documentElement, curtain = $("#curtain");
if (root.classList.contains("intro")) {
  let left = false;
  const leave = () => {
    if (left) return;
    left = true;
    const big = curtain.querySelector("svg"), a = big.getBoundingClientRect(), b = $(".brand svg").getBoundingClientRect();
    curtain.classList.add("leave");
    big.style.transform = `translate(${b.left - a.left}px, ${b.top - a.top}px) scale(${b.width / a.width})`;
    setTimeout(() => root.classList.remove("intro"), 760);
  };
  // Counted from when the letters are there to be underlined.
  document.fonts.ready.then(() => setTimeout(leave, 2450));
  ["pointerdown", "wheel", "keydown", "touchmove"].forEach((e) => addEventListener(e, leave, { once: true, passive: true }));
}

// The shapes of dots.
const big = quibbleOrb($("#big")), balls = [quibbleOrb($("#ball")), quibbleOrb($("#ball2"))];
let loud = false, mic = null, barTalks = false;
// The small one's liquid outline flows with what it hears.
const flow = quibbleRing($("#flow"), 46), lit = (bands) => { balls[1].hear(bands); flow.hear(bands); };
{
  const a = quibbleSpeech(), b = quibbleSpeech();
  // The small ones act out the words being said next to them. The big one waits for a real voice.
  setInterval(() => { if (document.hidden || still) return; balls[0].hear(a(loud)); if (!mic) lit(b(barTalks)); }, 33);
}
const micSay = (t) => ($("#mic-say").textContent = t);
$("#mic").onclick = async () => {
  const on = (x) => { $("#mic").setAttribute("aria-pressed", x); $("#mic").textContent = x ? "Stop listening" : "Let it hear you"; };
  if (mic) { mic(); mic = null; big.hear([]); lit([]); on(false); micSay("Your voice stays in this page."); return; }
  try {
    const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
    const ctx = new AudioContext(), ear = ctx.createAnalyser();
    ear.fftSize = 1024; ear.smoothingTimeConstant = 0.3;
    ctx.createMediaStreamSource(stream).connect(ear);
    const db = new Float32Array(ear.frequencyBinCount), step = ctx.sampleRate / ear.fftSize;
    let top = -62;
    const t = setInterval(() => {
      ear.getFloatFrequencyData(db);
      const bands = Array(16).fill(-120);
      for (let i = 2; i < db.length && i * step < 7000; i++) { const b = Math.min(15, Math.max(0, Math.floor(Math.log(i * step / 110) / Math.log(63) * 16))); bands[b] = Math.max(bands[b], db[i]); }
      top = Math.max(-62, top - 0.12, ...bands);
      const heard = bands.map((d) => Math.min(1, Math.max(0, (d - top + 30) / 30)) * Math.min(1, Math.max(0, (top + 62) / 12)));
      big.hear(heard); lit(heard);
    }, 33);
    mic = () => { clearInterval(t); stream.getTracks().forEach((x) => x.stop()); ctx.close(); };
    on(true); micSay("Say something. Nothing is recorded or sent.");
  } catch { micSay("The browser didn't let this page use a microphone."); }
};

// The capture. Without scripts or with reduced motion the page shows how it ends.
const stage = $("#stage"), words = $("#words"), ring = $("#ring"), cta = $("#cta"), hand = $("#hand");
const parts = ["#l1", "#thumb", "#l2", "#sent"].map($);
let run = 0;
const place = () => {
  const s = ring.parentElement.getBoundingClientRect(), b = cta.getBoundingClientRect();
  Object.assign(ring.style, { left: b.left - s.left - 14 + "px", top: b.top - s.top - 13 + "px", width: b.width + 28 + "px", height: b.height + 26 + "px" });
};
const point = (x, y) => (hand.style.translate = `${x}px ${y}px`);
const atButton = () => { const s = stage.getBoundingClientRect(), b = cta.getBoundingClientRect(); point(b.left - s.left + b.width * 0.72, b.top - s.top + b.height * 0.6); };
const show = (text, cue) => { const e = document.createElement("span"); e.textContent = text; if (cue) { e.className = "cue"; balls[0].beat(); } words.replaceChildren(e); };
async function play() {
  const me = ++run;
  const wait = (ms) => new Promise((ok, no) => setTimeout(() => (me === run ? ok() : no()), ms));
  // Words arrive the way they do in the app: once, and they stay.
  const talk = async (before, line) => { loud = true; let said = before; for (const w of line.split(" ")) { said += (said && " ") + w; show(said); await wait(150 + w.length * 22); } loud = false; return said; };
  try {
    parts.forEach((p) => p.classList.add("off")); ring.classList.add("off"); cta.classList.remove("fixed");
    $("#title").textContent = "New note"; show("Listening"); point(stage.clientWidth * 0.5, stage.clientHeight * 0.62);
    await wait(700); atButton(); await wait(900);
    let s = await talk("", "Okay so, this button");
    place(); ring.classList.remove("off"); show("Screenshot added", true); await wait(1000);
    s = await talk(s, "is basically invisible.");
    parts[0].classList.remove("off"); parts[1].classList.remove("off"); $("#title").textContent = "This button is basically invisible"; await wait(700);
    await talk(s, "Make it blue. Scratch that."); show("Scratched", true); await wait(1100);
    await talk(s, "Make it green."); parts[2].classList.remove("off"); await wait(1000);
    parts[3].classList.remove("off"); show("Saved to Trailhead"); point(stage.clientWidth * 0.6, stage.clientHeight * 0.74); await wait(1300);
    ring.classList.add("off"); cta.classList.add("fixed");
  } catch { /* started over */ }
}
$("#title").textContent = "This button is basically invisible";
if (still) { place(); atButton(); $("#again").hidden = true; addEventListener("resize", () => { place(); atButton(); }); }
else {
  parts.forEach((p) => p.classList.add("off")); ring.classList.add("off"); show("Listening"); $("#title").textContent = "New note"; point(stage.clientWidth * 0.5, stage.clientHeight * 0.62);
  new IntersectionObserver(([e], o) => { if (e.isIntersecting) { o.disconnect(); play(); } }, { threshold: 0.45 }).observe(stage);
  $("#again").onclick = play;
  addEventListener("resize", () => { place(); atButton(); });
}

const once = (el, f, at = 0.5) => new IntersectionObserver(([e], o) => { if (e.isIntersecting) { o.disconnect(); f(); } }, { threshold: at }).observe(el);

// The marked-up page goes from said to marked up by itself once; the buttons do the rest.
const paper = $("#paper"), segs = [...document.querySelectorAll(".mind .seg button")];
const show3 = (v) => { segs.forEach((x) => x.setAttribute("aria-pressed", x.dataset.v === v)); return quibbleWords(paper, v); };
segs.forEach((b) => (b.onclick = () => show3(b.dataset.v)));
if (!still) { paper.dataset.v = "raw"; segs.forEach((x) => x.setAttribute("aria-pressed", x.dataset.v === "raw")); once(paper, () => setTimeout(() => paper.dataset.v === "raw" && show3("marked"), 700)); }

// Things that play when they come into view.
document.querySelectorAll(".pl, .ways dl > div, .private tr").forEach((e) => e.style.setProperty("--i", [...e.parentElement.children].indexOf(e)));
if (!still) {
  for (const [el, at] of [[$("#plan"), 0.4], [$(".ways"), 0.4], [$(".private table"), 0.4]]) { el.classList.add("wait"); once(el, () => el.classList.remove("wait"), at); }
  once($("#scene"), () => $("#scene").classList.add("go"));
  document.querySelectorAll(".tile").forEach((t) => {
    const act = () => { t.classList.remove("go"); void t.offsetWidth; t.classList.add("go"); };
    once(t, act, 0.6);
    t.addEventListener("pointerenter", act);
  });
}

// Another shape, another colour.
{
  const look = { shape: "sphere", color: "" }, minis = [], shapes = $("#pick"), inks = $("#pick-ink"), ways = $("#pick-ring"), wells = $("#wells");
  const set = (v) => {
    Object.assign(look, v);
    balls[1].style({ ...look }); minis.forEach(([shape, o]) => o.style({ shape, color: look.color }));
    for (const b of [...shapes.children, ...inks.children]) b.setAttribute("aria-pressed", b.dataset.k === look.shape || b.dataset.k === look.color);
  };
  const add = (to, k, name, make) => { const b = document.createElement("button"); b.type = "button"; b.dataset.k = k; b.title = name; b.setAttribute("aria-label", name); make(b); to.append(b); };
  for (const [shape, name] of quibbleShapes) add(shapes, shape, name, (b) => { const c = document.createElement("canvas"); b.append(c); minis.push([shape, quibbleOrb(c, { shape })]); b.onclick = () => set({ shape }); });
  for (const [color, name] of [["", "Steel"], ...quibbleBlends]) add(inks, color, name, (b) => { b.style.background = color ? `linear-gradient(160deg, ${color})` : "linear-gradient(135deg, #f4f6f7, #59616a)"; b.onclick = () => set({ color }); });
  set({});
  // The outline: one colour, or up to four that flow into each other.
  const line = { way: "flow", solid: ["#ffffff"], flow: ["#2fd673", "#3b7cff", "#ff4a4a"] };
  const outline = (rebuild = true) => {
    const now = line[line.way] ?? [];
    $("#flow").style.opacity = now.length ? 1 : 0;
    if (now.length) flow.style(now.join());
    for (const b of ways.children) b.setAttribute("aria-pressed", b.dataset.k === line.way);
    if (!rebuild) return;
    wells.replaceChildren(...now.map((c, i) => {
      const w = document.createElement("label"), input = document.createElement("input");
      input.type = "color"; input.value = c; input.setAttribute("aria-label", now.length > 1 ? `Outline colour ${i + 1}` : "Outline colour"); w.style.background = c; w.append(input);
      input.oninput = () => { now[i] = w.style.background = input.value; outline(false); };
      return w;
    }));
    const button = (text, name, act) => { const b = document.createElement("button"); b.type = "button"; b.textContent = text; b.title = name; b.setAttribute("aria-label", name); b.onclick = () => { act(); outline(); }; wells.append(b); };
    if (line.way === "flow" && now.length < 4) button("+", "Add a colour", () => now.push(["#ffd23f", "#ff54b2", "#ffffff"].find((c) => !now.includes(c)) ?? "#3bd6ff"));
    if (line.way === "flow" && now.length > 2) button("\u2212", "Remove the last colour", () => now.pop());
  };
  ways.onclick = (e) => { const k = e.target.dataset.k; if (k) { line.way = k; outline(); } };
  outline();
}

// The capture bar, working like the real one.
{
  const bar = $("#bar"), dock = $("#dock"), after = $("#after"), tip = $("#tip"), ink = $("#dock-ink rect"), say = $("#bar-words"), shots = $("#bar-shots");
  const lines = [["The title is too close to the edge.", "Give it some air."], ["This chart needs a legend.", "Put it on the right."], ["The menu closes too early.", "Wait until I click outside."]];
  let turn = 0, ms = 0, on = true, pen = false, from = null, run = 0, taken = 0, cueUntil = 0;
  const put = (t, cue) => { const e = document.createElement("span"); e.textContent = t; if (cue) e.className = "cue"; say.replaceChildren(e); };
  const cue = (t) => { cueUntil = performance.now() + 1300; put(t, true); balls[1].beat(); };
  const press = (name, v) => { const b = bar.querySelector(`[data-do="${name}"]`); b.classList.toggle("on", v); b.setAttribute("aria-pressed", v); };
  const setPen = (v) => { pen = v; press("pen", v); dock.classList.toggle("drawing", v); tip.textContent = v ? "Drag a box anywhere here" : "Point at it"; };
  const wipe = () => ["x", "y", "width", "height"].forEach((k) => ink.setAttribute(k, 0));
  const start = async () => {
    const me = ++run, wait = (t) => new Promise((ok) => setTimeout(ok, t)), line = lines[turn++ % lines.length];
    ms = 0; taken = 0; on = true; shots.hidden = true; wipe(); setPen(false); press("mic", true); balls[1].hush(false); flow.hush(false);
    after.hidden = true; tip.hidden = false; bar.classList.remove("shut"); put("Point at it and say what's off.");
    if (still) return put(line.join(" "));
    await wait(1500);
    for (let said = ""; me === run; said = "") {
      for (const part of line) {
        for (const w of part.split(" ")) {
          while (me === run && (!on || document.hidden)) await wait(150);
          if (me !== run) return;
          barTalks = true; said += (said && " ") + w;
          if (performance.now() > cueUntil && !pen) put(said);
          await wait(170 + w.length * 24);
        }
        barTalks = false; await wait(1300);
      }
      await wait(5000);
    }
  };
  const shut = () => { run++; barTalks = false; setPen(false); wipe(); bar.classList.remove("open"); document.activeElement?.blur(); bar.classList.add("shut"); tip.hidden = true; setTimeout(() => (after.hidden = false), still ? 0 : 300); };
  const acts = {
    close: shut, new: start,
    next: () => { start(); cue("Saved. New note."); },
    mic: () => { on = !on; barTalks = false; press("mic", on); balls[1].hush(!on); flow.hush(!on); put(on ? "Listening" : "Mic is off."); },
    shot: () => { shots.textContent = ++taken; shots.hidden = false; wipe(); setPen(false); cue("Screenshot added"); },
    pen: () => { setPen(!pen); put(pen ? "Drag a box, then take a screenshot." : "Listening"); },
  };
  dock.addEventListener("click", (e) => { const b = e.target.closest("[data-do]"); if (b) acts[b.dataset.do](); });
  const at = (e) => { const r = dock.getBoundingClientRect(); return [e.clientX - r.left, e.clientY - r.top]; };
  dock.addEventListener("pointerdown", (e) => { if (pen && !e.target.closest(".bar")) { from = at(e); dock.setPointerCapture(e.pointerId); } });
  dock.addEventListener("pointermove", (e) => { if (!from) return; const p = at(e); ink.setAttribute("x", Math.min(p[0], from[0])); ink.setAttribute("y", Math.min(p[1], from[1])); ink.setAttribute("width", Math.abs(p[0] - from[0])); ink.setAttribute("height", Math.abs(p[1] - from[1])); });
  dock.addEventListener("pointerup", () => { if (from) { from = null; tip.textContent = "Now take a screenshot"; bar.classList.add("open"); setTimeout(() => bar.classList.remove("open"), 5000); } });
  setInterval(() => { if (on && !bar.classList.contains("shut")) { ms += 1000; $("#bar-time").textContent = `${Math.floor(ms / 60000)}:${String(Math.floor(ms / 1000) % 60).padStart(2, "0")}`; } }, 1000);
  // It opens by itself once, to show what pointing at it does.
  once(bar, () => { start(); if (!still) { setTimeout(() => bar.classList.add("open"), 900); setTimeout(() => bar.classList.remove("open"), 6500); } }, 1);
}
