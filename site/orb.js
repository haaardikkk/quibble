// The shape of dots, shared by the app, the installer and the website: a sphere, a cube, a football, a cat or a dog.
// It never turns and never moves by itself: silence is a still shape. The cat and the dog only move their ears. For the rest, deep sounds push its top and bottom outwards,
// the rest of a voice runs over it as a wave, with real dips and crests, and hisses roughen the surface.

globalThis.quibbleShapes = [["sphere", "Sphere"], ["cube", "Cube"], ["football", "Football"], ["cat", "Cat"], ["dog", "Dog"]];

/** The dots of a shape, about n of them, as seen from the front. y points down, z towards the viewer. */
const quibbleBuild = (() => {
  const { abs, sqrt, cos, sin, max, min, round, floor, hypot } = Math;
  const unit = (v) => { const l = hypot(...v) || 1; return v.map((c) => c / l); };
  const dot3 = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
  /** n directions, evenly spread. */
  const even = (n) => Array.from({ length: n }, (_, i) => { const y = 1 - (2 * i + 1) / n, r = sqrt(1 - y * y), a = i * 2.399963; return [cos(a) * r, y, sin(a) * r]; });
  const put = (p, n, glow = 1) => ({ p, n, glow });
  const step = (a, b, v) => { const t = max(0, min(1, (v - a) / (b - a))); return t * t * (3 - 2 * t); };

  // Solid shapes are formulas for "how far is this point from the surface", so parts can melt into each other like clay.
  const egg = (c, r, lean = 0) => { const cl = cos(lean), sl = sin(lean); return (p) => { const a = p[0] - c[0], b = p[1] - c[1], x = a * cl + b * sl, y = b * cl - a * sl, z = p[2] - c[2], k = hypot(x / r[0], y / r[1], z / r[2]); return (k * (k - 1)) / (hypot(x / r[0] ** 2, y / r[1] ** 2, z / r[2] ** 2) || 1); }; };
  /** Thick at a, thin at b, and `flat` times as deep as it is wide. */
  const horn = (a, b, ra, rb, flat) => { const d = b.map((c, k) => c - a[k]), l = dot3(d, d); return (p) => { const q = p.map((c, k) => c - a[k]), t = max(0, min(1, dot3(q, d) / l)); return (hypot(q[0] - d[0] * t, q[1] - d[1] * t, (q[2] - d[2] * t) / flat) - (ra + (rb - ra) * t)) * 0.8; }; };
  const melt = (a, b, k) => { const h = max(0, k - abs(a - b)) / k; return min(a, b) - (h * h * k) / 4; };
  const slope = (f, p) => { const e = 0.004, o = f(p); return [f([p[0] + e, p[1], p[2]]) - o, f([p[0], p[1] + e, p[2]]) - o, f([p[0], p[1], p[2] + e]) - o].map((c) => c / e); };
  const land = (f, p, times) => { for (let i = 0; i < times; i++) { const g = slope(f, p), l = dot3(g, g) || 1, d = f(p); p = p.map((c, k) => c - (g[k] * d) / l); } return p; };
  /** About n dots lying evenly on such a surface: thrown at random, then pushed apart. Always the same ones.
   *  Only the side that `eye` can see, and a little beyond. */
  function cover(f, n, eye) {
    let seed = 7;
    const dice = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
    const found = Array.from({ length: n * 6 }, () => land(f, [0, 0, 0].map(() => dice() * 2.2 - 1.1), 4)).filter((p) => abs(f(p)) < 0.02 && dot3(slope(f, p), eye) > -0.3);
    let gap = sqrt(5 / n), dots;
    const key = (a, b, c) => ((a + 500) * 1000 + b + 500) * 1000 + c + 500, add = (m, p, i, size) => { const k = key(floor(p[0] / size), floor(p[1] / size), floor(p[2] / size)), l = m.get(k); if (l) l.push(i); else m.set(k, [i]); };
    const cells = (list, size) => { const m = new Map(); list.forEach((p, i) => add(m, p, i, size)); return m; };
    const around = (m, p, size, see) => { const [a, b, c] = p.map((v) => floor(v / size)); for (let x = -1; x < 2; x++) for (let y = -1; y < 2; y++) for (let z = -1; z < 2; z++) { const l = m.get(key(a + x, b + y, c + z)); if (l) for (const i of l) see(i); } };
    for (let go = 0; go < 14; go++, gap *= 0.9) {
      const m = new Map(); dots = [];
      for (const p of found) { let free = true; around(m, p, gap, (i) => { if (hypot(p[0] - dots[i][0], p[1] - dots[i][1], p[2] - dots[i][2]) < gap) free = false; }); if (free) add(m, p, dots.push(p) - 1, gap); }
      if (dots.length >= n) break;
    }
    const reach = gap * 1.7;
    for (let go = 0; go < 9; go++) {
      const m = cells(dots, reach);
      dots = dots.map((p, i) => { const q = [...p]; around(m, p, reach, (j) => { if (j === i) return; const d = p.map((c, k) => c - dots[j][k]), l = hypot(...d) || 1, push = max(0, 1 - l / reach) * gap * 0.3; d.forEach((c, k) => (q[k] += (c / l) * push)); }); return land(f, q, 1); });
    }
    return dots.map((p) => { const m = unit(slope(f, p)); return put(p, m, max(0.25, min(1, f(p.map((c, k) => c + m[k] * 0.2)) / 0.2))); });
  }

  const G = (1 + sqrt(5)) / 2;
  const ico = [];
  for (const a of [-1, 1]) for (const b of [-G, G]) ico.push(unit([0, a, b]), unit([a, b, 0]), unit([b, 0, a]));
  const near = (a, b) => dot3(a, b) > 0.44 && dot3(a, b) < 0.46;
  const hexes = [];
  ico.forEach((a, i) => ico.forEach((b, j) => ico.forEach((c, k) => { if (i < j && j < k && near(a, b) && near(b, c) && near(a, c)) hexes.push(unit([a[0] + b[0] + c[0], a[1] + b[1] + c[1], a[2] + b[2] + c[2]])); })));
  const faces = [...ico.map((f) => [f, 0.9393]), ...hexes.map((f) => [f, 0.9149])];

  const make = {
    sphere: (n) => ({ dots: even(n).map((d) => put(d, d)) }),
    // Soft all over, like a marshmallow: round edges, sides that swell a little, and no lines along the edges.
    cube(n) {
      const k = max(5, round(sqrt(n / 3.6))), P = 4.4, dots = [], wide = (t) => t * (0.8 + 0.2 * t * t);
      for (let f = 0; f < 6; f++) for (let i = 0; i < k; i++) for (let j = 0; j < k; j++) {
        const u = wide(((i + 0.5) / k) * 2 - 1), v = wide(((j + 0.5) / k) * 2 - 1), s = f % 2 ? 1 : -1, q = f < 2 ? [s, u, v] : f < 4 ? [u, s, v] : [u, v, s];
        const r = 0.82 * (abs(q[0]) ** P + abs(q[1]) ** P + abs(q[2]) ** P) ** (-1 / P);
        dots.push(put(q.map((c) => c * r), unit(q.map((c) => (c < 0 ? -1 : 1) * abs(c) ** (P - 1.4)))));
      }
      return { dots, solid: () => 1 };
    },
    // A white ball with dark patches: the five-sided ones are nearly empty, and the seams are gaps.
    football(n) {
      const dots = [], gap = 0.03 + 0.55 / sqrt(n * 2.6);
      for (const d of even(round(n * 2.6))) {
        let a = 9, b = 9, k = 0;
        faces.forEach(([f, h], i) => { const c = dot3(d, f), r = c > 0.1 ? h / c : 9; if (r < a) { b = a; a = r; k = i; } else if (r < b) b = r; });
        if (k < 12) dots.push({ ...put(d, d, 0.36), fine: 0.55 }); else if (b - a > gap * 0.55) dots.push({ ...put(d, d, 1.15), fine: 0.8 });
      }
      return { dots, solid: (p) => hypot(...p) - 1 };
    },
    // No faces. Each is one piece: the ears grow out of the head, and bend from where they grow. `ear` says which one a dot
    // belongs to, `bend` how far it goes along, from 0 at the root to 1.
    cat(n, eye) {
      const head = egg([0, 0.24, 0], [0.86, 0.7, 0.72]);
      const ears = [-1, 1].map((s) => { const out = horn([s * 0.45, -0.2, -0.02], [s * 0.68, -0.96, 0], 0.36, 0.095, 0.62), dent = horn([s * 0.47, -0.3, 0.3], [s * 0.65, -0.8, 0.17], 0.2, 0.03, 0.8); return (p) => -melt(-out(p), dent(p), 0.1); });
      const f = (p) => melt(head(p), min(ears[0](p), ears[1](p)), 0.26);
      return { dots: cover(f, round(n * 0.95), eye).map((d) => ({ ...d, ear: d.p[0] < 0 ? -1 : 1, bend: step(-0.3, -0.75, d.p[1]) })), solid: f, hinges: { [-1]: [-0.48, -0.36, 0], 1: [0.48, -0.36, 0] } };
    },
    dog(n, eye) {
      const skull = egg([0, -0.16, 0], [0.66, 0.8, 0.66]), snout = egg([0, 0.47, 0.46], [0.43, 0.38, 0.46]), head = (p) => melt(skull(p), snout(p), 0.1);
      const ears = [-1, 1].map((s) => horn([s * 0.6, -0.56, 0.08], [s * 0.84, 0.36, 0.14], 0.13, 0.25, 0.8)), both = (p) => min(ears[0](p), ears[1](p));
      const f = (p) => melt(head(p), both(p), 0.26 - 0.21 * step(-0.55, -0.15, p[1]));
      return { dots: cover(f, round(n * 0.95), eye).map((d) => { const on = step(-0.08, 0.08, head(d.p) - both(d.p)); return { ...d, glow: d.glow * (1 - 0.12 * on + 0.3 * step(0.05, -0.05, snout(d.p) - skull(d.p))), ear: d.p[0] < 0 ? -1 : 1, bend: on * step(-0.55, 0.25, d.p[1]) }; }), solid: f, hinges: { [-1]: [-0.58, -0.58, 0.08], 1: [0.58, -0.58, 0.08] } };
    },
  };
  // How each is turned: down, and to the side.
  const VIEW = { sphere: [0.38, 0], cube: [-0.56, 0.62], football: [0.36, 0.24], cat: [-0.04, 0.2], dog: [0.08, 0.2] };
  // Where the light comes from, and how tight the waves are: something soft wobbles in one big wave.
  const LAMP = { cube: [-0.34, -0.84, 0.42], football: [-0.24, -0.34, 0.91] }, RIPPLE = { cube: 3.4, football: 4.5 };
  const kept = new Map();
  return (shape, n) => {
    const key = shape + n;
    if (!kept.has(key)) {
      if (kept.size > 40) kept.clear();
      const kind = make[shape] ? shape : "sphere", [cp, cy] = VIEW[kind].map(cos), [sp, sy] = VIEW[kind].map(sin);
      // Towards the viewer, in the shape's own space.
      const eye = [-sy * cp, sp, cy * cp], { dots, solid, hinges } = make[kind](n, eye);
      const [lx, ly, lz] = LAMP[kind] ?? [-0.4, -0.6, 0.69], ripple = RIPPLE[kind] ?? 8.5;
      const see = ([x, y, z]) => { const a = x * cy + z * sy, b = z * cy - x * sy; return [a, y * cp - b * sp, y * sp + b * cp]; };
      // Nothing shines through a solid: not its back, nor what lies behind another part of it.
      const shown = ({ p, n }) => { if (!solid) return true; if (dot3(n, eye) < 0.02) return false; for (let t = 0.07; t < 1.6; ) { const d = solid(p.map((c, k) => c + eye[k] * t)); if (d < 0.004) return false; t += max(0.03, d * 0.7); } return true; };
      kept.set(key, dots.filter(shown).map(({ p, n, glow, ear = 0, bend = 0, fine = 1 }) => {
        const v = see(p), m = see(n), [hx, hy] = ear ? see(hinges[ear]) : [0, 0], l = hypot(...p) || 1, lat = p[1] / l;
        // Light from above on the left shows the form.
        const light = solid ? 0.48 + 0.8 * max(0, m[0] * lx + m[1] * ly + m[2] * lz) : 1;
        return { ripple, give: kind === "football" ? 0.5 : 1, ear, hx, hy, bend, fine, fixed: !!hinges, x: v[0], y: v[1], near: solid ? 0.62 + 0.38 * m[2] : (min(1, m[2]) + 1) / 2, lat, side: p[0] / l, pole: abs(lat) ** 3, glow: glow * light, tint: max(0, min(31, round((v[0] * 0.42 + v[1] * 0.8 + 1) * 15.5))) };
      }));
    }
    return kept.get(key);
  };
})();

/** "#a,#b,#c" as 32 steps from the first colour to the last. */
globalThis.quibbleInk = (color) => {
  const stops = color.split(",").map((c) => [1, 3, 5].map((i) => parseInt(c.trim().slice(i, i + 2), 16) || 0));
  return Array.from({ length: 32 }, (_, i) => { const t = (i / 31) * (stops.length - 1), k = Math.min(stops.length - 2, t | 0), a = stops[Math.max(0, k)], b = stops[k + 1] ?? a; return `rgb(${a.map((c, j) => Math.round(c + (b[j] - c) * (t - Math.max(0, k)))).join()})`; });
};

/** Colours that go well together, light at the top. */
globalThis.quibbleBlends = [["#ffffff,#7be3b0,#159a68", "Mint"], ["#ffffff,#8fd3ff,#2f7fe0", "Glacier"], ["#b5fff1,#2bbccb,#2458b0", "Lagoon"], ["#ffffff,#c9b3ff,#7a52e0", "Iris"], ["#e4f8cd,#79cc72,#23784f", "Forest"], ["#ffe8d6,#ff9a6b,#cc4630", "Clay"], ["#fffaf0,#e9cc92,#a07a3e", "Champagne"]];

/** A thin tube around a circle. One colour fills it evenly; up to four (with commas) flow and mix inside it. `radius` is in pixels. */
globalThis.quibbleRing = function (canvas, radius, colors = "#2fd673,#3b7cff,#ff4a4a") {
  const g = canvas.getContext("2d"), still = matchMedia("(prefers-reduced-motion: reduce)").matches, STEPS = 72, TURN = 6.28319;
  // Each colour goes its own way round: how fast, how it sways, how much there is of it.
  const WAYS = [[0.55, 0.5, 1], [0.49, -0.6, 1.1], [0.61, 0.45, 0.95], [0.52, -0.5, 0.95]];
  let LIQUIDS = [];
  const pour = (list) => { const all = list.split(",").slice(0, 4); LIQUIDS = all.map((c, i) => [[1, 3, 5].map((k) => parseInt(c.trim().slice(k, k + 2), 16) || 0), (i / all.length) * TURN, ...WAYS[i]]); };
  pour(colors);
  let want = 0, loud = 0, t = 3, before = 0, raf = 0, quiet = false, dead = false, seen = true, calm = 1;
  /** The colour at an angle. Mixed as light, so that a blend stays bright. */
  function mix(a) {
    let sum = 0; const c = [0, 0, 0];
    LIQUIDS.forEach(([rgb, start, speed, sway, much], i) => {
      const at = start + t * speed + Math.sin(t * 0.43 + i * 2.1) * sway, w = much * Math.exp(3.4 * Math.cos(a - at) + 0.9 * Math.sin(a * 3 + t * 1.1 + i * 1.7));
      sum += w; rgb.forEach((v, k) => (c[k] += w * v * v));
    });
    return c.map((v) => Math.sqrt(v / sum));
  }
  function draw(now) {
    raf = 0;
    if (dead) return;
    const dt = Math.min(50, before ? now - before : 16); before = now;
    loud += (want - loud) * (1 - Math.exp(-dt / (want > loud ? 70 : 320)));
    calm += ((quiet ? 0 : 1) - calm) * (1 - Math.exp(-dt / 200));
    t += dt * 0.001 * (0.75 + loud * 1.9) * calm;
    const px = Math.min(3, devicePixelRatio || 1), w = canvas.clientWidth, h = canvas.clientHeight;
    if (!w) return;
    if (canvas.width !== Math.round(w * px)) { canvas.width = Math.round(w * px); canvas.height = Math.round(h * px); }
    g.setTransform(px, 0, 0, px, 0, 0); g.clearRect(0, 0, w, h);
    const x = w / 2, y = h / 2, tube = 2.5 * (radius / 42) ** 0.38;
    const flat = LIQUIDS.length === 1, liquid = flat ? `rgb(${LIQUIDS[0][0].join()})` : g.createConicGradient(0, x, y);
    if (!flat) for (let i = 0; i <= STEPS; i++) liquid.addColorStop(i / STEPS, `rgb(${mix((i / STEPS) * TURN).map(Math.round).join()})`);
    // It swells a little with the voice.
    g.strokeStyle = liquid; g.lineWidth = tube * (1 + loud * 0.3); g.globalAlpha = 0.35 + 0.65 * calm; g.beginPath(); g.arc(x, y, radius, 0, TURN); g.stroke();
    g.globalAlpha = 1;
    if (!still && seen && (calm > 0.01 || !quiet)) wake(); else before = 0;
  }
  const wake = () => { if (!raf && !dead) raf = requestAnimationFrame(draw); };
  const look = new IntersectionObserver(([e]) => { seen = e.isIntersecting; if (seen) wake(); });
  look.observe(canvas);
  return { style(colors) { pour(colors); wake(); }, hear(bands) { want = Math.max(0, ...bands); }, hush(on) { quiet = on; want = 0; wake(); }, stop() { dead = true; cancelAnimationFrame(raf); look.disconnect(); } };
};

/** `look`: shape; color, one or several with commas, or none for the canvas's CSS colour; dots, size and move in percent. */
globalThis.quibbleOrb = function (canvas, look = {}) {
  const g = canvas.getContext("2d");
  const BANDS = 16, still = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const want = new Float32Array(BANDS);
  let low = 0, mid = 0, high = 0, phase = 0, pulse = 0, quiet = false, before = 0, raf = 0, points = [], made = "", dead = false;
  const ears = [{ a: 0, v: 0 }, { a: 0, v: 0 }]; let heard = 0, rested = 0, side = 0;
  let from = null, begun = 0, takes = 1, inks = look.color ? quibbleInk(look.color) : null;

  const loud = (from, to) => { let m = 0, s = 0; for (let b = from; b < to; b++) { m = Math.max(m, want[b]); s += want[b]; } const v = m * 0.6 + (s / (to - from)) * 0.4; return Math.max(0, (v - 0.1) / 0.9); };
  const ease = (v, to, dt) => { const k = 1 - Math.exp(-dt / (to > v ? 38 : 150)); const n = v + (to - v) * k; return n < 0.002 && !to ? 0 : n; };
  /** Every dot travels from where it was to its new place. */
  const travel = (old, ms) => { if (still || !old.length) return; from = old; takes = ms; begun = 0; };

  /** Springs. The dog's ears swing out and drop with every word, the cat's flick one at a time. */
  function moveEars(shape, now, dt, much) {
    const level = Math.max(low, mid, high), dog = shape === "dog";
    const starts = level > heard + 0.05 && now - rested > (dog ? 190 : 240);
    heard += (level - heard) * (1 - Math.exp(-dt / 130));
    if (starts) {
      rested = now;
      if (dog) ears.forEach((e) => (e.v += (3.2 + level * 3.2) * much));
      else { side = Math.random() < 0.75 ? 1 - side : side; ears[side].v -= (4.5 + level * 4) * much; if (Math.random() < 0.3) ears[1 - side].v -= 3 * much; }
    }
    const [pull, drag] = dog ? [95, 7] : [420, 17], aim = dog ? level * 0.22 * much : 0, step = dt / 4000;
    for (const e of ears) {
      for (let i = 0; i < 4; i++) { e.v += ((aim - e.a) * pull - e.v * drag) * step; e.a += e.v * step; }
      e.a = Math.max(-0.4, Math.min(dog ? 0.42 : 0.5, e.a));
      if (!level && Math.abs(e.a) < 0.002 && Math.abs(e.v) < 0.02) e.a = e.v = 0;
    }
  }

  function draw(t) {
    raf = 0;
    if (dead) return;
    const dt = Math.min(50, before ? t - before : 16);
    before = t;
    const px = Math.min(2, devicePixelRatio || 1), w = canvas.clientWidth, h = canvas.clientHeight, size = Math.min(w, h);
    if (!size) return;
    if (canvas.width !== Math.round(w * px) || canvas.height !== Math.round(h * px)) { canvas.width = Math.round(w * px); canvas.height = Math.round(h * px); }
    const n = Math.max(40, Math.round(Math.min(1900, 90 + size * 3) * (look.dots ?? 100) / 100)), shape = look.shape || "sphere";
    if (made !== shape + n) { const old = points, other = made && !made.startsWith(shape); points = quibbleBuild(shape, n); made = shape + n; if (other) travel(old, 800); }
    let go = 1;
    if (from) { begun ||= t; const k = Math.min(1, (t - begun) / takes); go = k < 0.5 ? 4 * k ** 3 : 1 - (2 - 2 * k) ** 3 / 2; if (k === 1) from = null; }
    const aim = [loud(0, 5), loud(4, 11), loud(11, 16)];
    low = ease(low, aim[0], dt); mid = ease(mid, aim[1], dt); high = ease(high, aim[2], dt);
    pulse = pulse < 0.01 ? 0 : pulse * Math.exp(-dt / 200);
    const all = Math.min(1, low + mid + high), much = (look.move ?? 100) / 100;
    phase += dt * 0.009 * all;
    const pet = !!points[0]?.fixed;
    if (pet) moveEars(shape, t, dt, much); else ears.forEach((e) => (e.a = e.v = 0));
    g.setTransform(px, 0, 0, px, 0, 0);
    g.clearRect(0, 0, w, h);
    if (!inks) g.fillStyle = getComputedStyle(canvas).color;
    const R = size * 0.335, dot = (0.55 + size * 0.0036) * (look.size ?? 100) / 100, edge = size * 0.49;
    for (let i = 0; i < points.length; i++) {
      const p = points[i];
      // The wave runs from the middle to the top and the bottom.
      const wave = Math.sin(Math.abs(p.lat) * p.ripple - phase + p.side * 1.1), grain = Math.sin(p.lat * 23 + p.side * 17 - phase * 2.3);
      const push = pet ? 0 : p.give * (low * (0.42 * p.pole - 0.09 * (1 - p.pole)) + mid * 0.15 * wave + high * 0.06 * grain);
      const out = R * (1 + push * much + (pet ? 0 : pulse * 0.07)), lift = Math.max(0, push) * 2.6 * much;
      let x = p.x * out, y = p.y * out;
      if (p.bend) { const a = (p.ear > 0 ? -ears[1].a : ears[0].a) * p.bend, c = Math.cos(a), s = Math.sin(a), dx = p.x - p.hx, dy = p.y - p.hy; x = (p.hx + dx * c - dy * s) * R; y = (p.hy + dx * s + dy * c) * R; }
      let near = p.near, seen = 1;
      if (from && go < 1) { const o = from[(i * from.length / points.length) | 0]; x = o.x * R + (x - o.x * R) * go; y = o.y * R + (y - o.y * R) * go; near = o.near + (near - o.near) * go; seen = (o.seen ?? 1) + (1 - (o.seen ?? 1)) * go; }
      const far = Math.hypot(x, y);
      if (far > edge && !(from && go < 1)) { x *= edge / far; y *= edge / far; }
      if (inks) g.fillStyle = inks[p.tint];
      g.globalAlpha = Math.max(0, Math.min(1, ((quiet ? 0.12 : 0.17) + near * near * (quiet ? 0.32 : 0.6) + lift * near + pulse * 0.3) * p.glow * seen));
      g.beginPath();
      g.arc(w / 2 + x, h / 2 + y, dot * p.fine * (0.5 + near * 0.65 + lift * 0.6) * (0.75 + p.glow * 0.25), 0, 6.2832);
      g.fill();
    }
    g.globalAlpha = 1;
    // Nothing left to move: stop drawing altogether.
    if (from || low || mid || high || pulse || aim.some(Boolean) || ears.some((e) => e.a || e.v)) wake(); else before = 0;
  }
  const wake = () => { if (!raf && !dead) raf = requestAnimationFrame(draw); };
  const fit = new ResizeObserver(wake), theme = new MutationObserver(wake);
  fit.observe(canvas);
  theme.observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme"] });
  wake();
  return {
    /** How loud each part of the voice is, 0 to 1, low to high. */
    hear(bands) { let any = 0; for (let b = 0; b < BANDS; b++) any = Math.max(any, want[b] = quiet ? 0 : bands[b] ?? 0); if (any > 0.1) wake(); },
    /** Muted: the dots dim. */
    hush(on) { quiet = on; if (on) want.fill(0); wake(); },
    /** One beat, when a picture was taken or words were scratched. */
    beat() { pulse = 1; wake(); },
    style(next) { look = next; inks = look.color ? quibbleInk(look.color) : null; wake(); },
    /** The dots come together from all over the canvas. */
    gather(ms = 1500) { travel(Array.from({ length: 700 }, () => { const a = Math.random() * 6.283, r = 0.5 + Math.random() * 0.96; return { x: Math.cos(a) * r, y: Math.sin(a) * r, near: Math.random(), seen: 0 }; }), ms); wake(); },
    stop() { dead = true; cancelAnimationFrame(raf); fit.disconnect(); theme.disconnect(); },
  };
};

/** Made-up speech for demonstrations: call it about 30 times a second. */
globalThis.quibbleSpeech = function () {
  let t = 0, left = 0, low = 0, mid = 0, hiss = 0;
  return (talking) => {
    t++;
    if (--left < 0) { left = 3 + Math.random() * 6; const k = Math.random(); low = k < 0.5 ? 0.5 + Math.random() * 0.5 : 0.1; mid = k > 0.3 && k < 0.86 ? 0.5 + Math.random() * 0.5 : 0.15; hiss = k > 0.8 ? 0.8 : 0; }
    return Array.from({ length: 16 }, (_, b) => !talking ? 0 : (b < 5 ? low : b < 11 ? mid : hiss) * (0.8 + 0.2 * Math.sin(t * 1.3 + b)));
  };
};
