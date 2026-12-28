// "Your voice stays on your PC", in 3D, without a library. The internet cable is pulled, a dome of dots closes over the
// computer, and the voice streams into the screen as words. What strays outwards hits the dome and falls back in.
globalThis.quibblePC = function (canvas, { label } = {}) {
  const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const gl = canvas.getContext("webgl2", { antialias: true, alpha: true, premultipliedAlpha: true });
  if (!gl) return null;
  const { sin, cos, min, max, abs, hypot, PI, exp, sqrt, floor } = Math;
  const clamp = (v, a = 0, b = 1) => min(b, max(a, v)), ease = (t) => ((t = clamp(t)), t * t * (3 - 2 * t)), mixv = (a, b, t) => a.map((v, i) => v + (b[i] - v) * t);
  const norm = (v) => { const l = hypot(...v) || 1; return v.map((c) => c / l); }, sub = (a, b) => a.map((v, i) => v - b[i]), cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]], dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
  const rnd = (n) => { const x = sin(n * 127.1 + 11.7) * 43758.5453; return x - floor(x); };
  const mul = (a, b) => { const o = Array(16).fill(0); for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) for (let k = 0; k < 4; k++) o[c * 4 + r] += a[k * 4 + r] * b[c * 4 + k]; return o; };

  // The computer. y is up, the screen looks towards +z and leans back.
  const DOME = 3.45, LEAN = 0.3, HINGE = [0, 0.2, -1.02], LID = [1.62, 1.03], ORB = [-1.95, 1.35, 1.55];
  const onScreen = (u, v, out = 0) => { const y = 0.06 + v * LID[1] * 2, z = 0.045 + out; return [u * LID[0], HINGE[1] + y * cos(LEAN) + z * sin(LEAN), HINGE[2] - y * sin(LEAN) + z * cos(LEAN)]; };

  // Shapes: boxes with round edges, all in one list. Each corner has a place, a direction, and a colour or a spot on the screen's picture.
  const FLOATS = 10;
  const box = (list, c, h, r, col, kind = 0, seg = 3, turn = (p) => p) => {
    for (let f = 0; f < 6; f++) {
      const ax = f >> 1, s = f % 2 ? 1 : -1, u = (ax + 1) % 3, v = (ax + 2) % 3, grid = [];
      // Corners sit where the rounding starts, so that a flat side stays flat.
      const steps = (n) => { const o = []; for (let i = 0; i <= seg; i++) o.push(-h[n] + r * (1 - cos((i / seg) * PI / 2))); return [...o, ...o.map((x) => -x).reverse()]; };
      const us = steps(u), vs = steps(v);
      for (const a of us) for (const b of vs) {
        const p = [0, 0, 0]; p[ax] = s * h[ax]; p[u] = a; p[v] = b;
        const inn = p.map((x, i) => clamp(x, -h[i] + r, h[i] - r)), n = norm(sub(p, inn));
        const q = inn.map((x, i) => x + n[i] * r);
        grid.push([...turn(q.map((x, i) => x + c[i])), ...turn(n, true), ...col, kind]);
      }
      const w = vs.length;
      for (let i = 0; i + 1 < us.length; i++) for (let j = 0; j + 1 < w; j++) { const k = i * w + j, A = grid[k], B = grid[k + w], C = grid[k + w + 1], D = grid[k + 1]; list.push(...(s > 0 ? [A, B, C, A, C, D] : [A, C, B, A, D, C])); }
    }
  };
  const STEEL = [0.56, 0.6, 0.64], DARK = [0.055, 0.062, 0.07], KEY = [0.1, 0.11, 0.125];
  const pc = [], plug = [];
  box(pc, [0, 0.115, 0.05], [1.68, 0.085, 1.12], 0.07, STEEL);
  box(pc, [0, 0.192, -0.22], [1.44, 0.012, 0.56], 0.011, DARK, 1, 2);
  for (let r = 0; r < 5; r++) {
    const wide = r === 4 ? [1, 1, 1, 1.25, 5.2, 1.25, 1, 1, 1] : [1 + r * 0.22, ...Array(11).fill(1), 2.2 - r * 0.22], all = wide.reduce((a, b) => a + b), unit = 2.78 / all;
    let x = -1.39;
    for (const w of wide) { box(pc, [x + (w * unit) / 2, 0.212, -0.66 + r * 0.22], [(w * unit) / 2 - 0.016, 0.018, 0.092], 0.014, KEY, 1, 1); x += w * unit; }
  }
  box(pc, [0, 0.199, 0.74], [0.52, 0.004, 0.3], 0.003, [0.47, 0.51, 0.55], 0, 1);
  box(pc, [1.655, 0.12, 0.1], [0.03, 0.05, 0.13], 0.01, DARK, 1, 1);
  const lean = (p, dir) => { const c = cos(LEAN), s = sin(LEAN), [x, y, z] = p, q = [x, y * c + z * s, -y * s + z * c]; return dir ? q : q.map((v, i) => v + HINGE[i]); };
  box(pc, [0, 0.06 + LID[1], 0], [LID[0] + 0.06, LID[1] + 0.06, 0.036], 0.032, STEEL, 0, 3, lean);
  box(pc, [0, 0.06 + LID[1], 0.034], [LID[0] + 0.035, LID[1] + 0.035, 0.006], 0.005, DARK, 1, 1, lean);
  { const n = lean([0, 0, 1], true), at = (u, v) => [...onScreen(u, v, -0.002), ...n, (u + 1) / 2, 1 - v, 0, 2], [a, b, c, d] = [at(-1, 0), at(1, 0), at(1, 1), at(-1, 1)]; pc.push(a, b, c, a, c, d); }
  box(plug, [0.36, 0, 0], [0.2, 0.085, 0.16], 0.035, [0.16, 0.175, 0.19], 1, 3);
  box(plug, [0.09, 0, 0], [0.09, 0.04, 0.11], 0.008, [0.72, 0.75, 0.78], 0, 1);

  const shader = (vs, fs) => {
    const p = gl.createProgram();
    for (const [t, s] of [[gl.VERTEX_SHADER, vs], [gl.FRAGMENT_SHADER, fs]]) { const x = gl.createShader(t); gl.shaderSource(x, "#version 300 es\nprecision highp float;\n" + s); gl.compileShader(x); if (!gl.getShaderParameter(x, gl.COMPILE_STATUS) && !gl.isContextLost()) throw Error(gl.getShaderInfoLog(x)); gl.attachShader(p, x); }
    gl.linkProgram(p);
    return { p, u: (n) => gl.getUniformLocation(p, n) };
  };
  let solid, floorS, dots, pcBuf, plugBuf, cableBuf, floorBuf, dotBuf, tex;
  const mesh = (data, sizes, usage = gl.STATIC_DRAW) => {
    const vao = gl.createVertexArray(), b = gl.createBuffer(), stride = sizes.reduce((a, c) => a + c) * 4; let off = 0;
    gl.bindVertexArray(vao); gl.bindBuffer(gl.ARRAY_BUFFER, b); gl.bufferData(gl.ARRAY_BUFFER, data, usage);
    sizes.forEach((n, i) => { gl.enableVertexAttribArray(i); gl.vertexAttribPointer(i, n, gl.FLOAT, false, stride, off); off += n * 4; });
    return { vao, b, n: data.length / (stride / 4) };
  };

  // The note on the screen, written word by word.
  const NOTES = [["The menu closes too early", "The menu closes too early. Wait until I click outside of it, and give it a bit more room on the right."], ["This chart needs a legend", "This chart needs a legend. Put it under the title, and use the same blue as the buttons."]];
  const page = document.createElement("canvas"); page.width = 1024; page.height = 650;
  const g2 = page.getContext("2d");
  let spots = [], shownWords = -1, shownNote = -1;
  function lay(k) {
    g2.font = "500 43px Hanken, sans-serif"; spots = []; let x = 76, y = 262;
    for (const w of NOTES[k][1].split(" ")) { const m = g2.measureText(w).width; if (x + m > 948) { x = 76; y += 66; } spots.push([w, x, y, m]); x += m + 13; }
  }
  function write(k, count) {
    if (k === shownNote && count === shownWords) return;
    if (k !== shownNote) lay(k);
    shownNote = k; shownWords = count;
    g2.fillStyle = "#e6e9ec"; g2.fillRect(0, 0, 1024, 650);
    g2.fillStyle = "#cfd4d8"; g2.fillRect(0, 0, 1024, 62); g2.fillStyle = "#8d969d"; for (const x of [40, 74, 108]) { g2.beginPath(); g2.arc(x, 31, 9, 0, 7); g2.fill(); }
    g2.fillStyle = "#1a1e22"; g2.font = "740 62px Bricolage, sans-serif"; g2.fillText(count > 4 ? NOTES[k][0] : "New note", 74, 166);
    g2.font = "500 43px Hanken, sans-serif"; g2.fillStyle = "#2b3238";
    spots.slice(0, count).forEach(([w, x, y]) => g2.fillText(w, x, y));
    if (count >= spots.length) { g2.fillStyle = "#1f7a45"; g2.font = "650 34px Hanken, sans-serif"; g2.fillText("\u2713  Saved on this PC", 76, 588); }
    else { const [, x, y] = spots[count]; g2.fillStyle = "#ad240d"; g2.fillRect(x, y - 36, 5, 46); }
    gl.bindTexture(gl.TEXTURE_2D, tex); gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, page); gl.generateMipmap(gl.TEXTURE_2D);
  }

  // Dots: the dome, the voice, its stream, and the ones that stray.
  const dome = [], N = innerWidth < 700 ? 900 : 1500;
  for (let i = 0; i < N; i++) { const y = 1 - (i + 0.5) / N, a = i * 2.399963, r = sqrt(1 - y * y); dome.push([cos(a) * r, y, sin(a) * r]); }
  const ball = Array.from({ length: 420 }, (_, i) => { const y = 1 - (2 * i + 1) / 420, a = i * 2.399963, r = sqrt(1 - y * y); return [cos(a) * r, y, sin(a) * r]; });
  const STRANDS = 7, ALONG = 84, STRAYS = 7, TAIL = 12, PERIOD = 4.2;
  const cloud = new Float32Array((N + 420 + STRANDS * ALONG + STRAYS * TAIL) * 8);
  const TAN = Math.tan(0.27);

  function setup() {
    solid = shader(`layout(location=0) in vec3 p; layout(location=1) in vec3 n; layout(location=2) in vec4 c; uniform mat4 vp; uniform vec3 move; out vec3 P, N; out vec4 C; void main(){ P=p+move; N=n; C=c; gl_Position=vp*vec4(P,1.); }`,
      `in vec3 P, N; in vec4 C; uniform vec3 eye, glow, lamp; uniform sampler2D pic; out vec4 o;
      float h(float x){ return fract(sin(x*127.1)*43758.5453); }
      float streak(float x){ float i=floor(x); return mix(h(i),h(i+1.),smoothstep(0.,1.,x-i)); }
      vec3 room(vec3 d){ float up=smoothstep(-.35,.95,d.y); vec3 c=mix(vec3(.05,.056,.064),vec3(.5,.54,.58),up*up); c+=vec3(1.05,1.08,1.1)*smoothstep(.55,.95,dot(d,normalize(vec3(-.55,.72,.42)))); return c+vec3(.34,.38,.42)*smoothstep(.6,.98,dot(d,normalize(vec3(.95,.25,-.1)))); }
      void main(){
        vec3 V=normalize(eye-P), n=normalize(N), c;
        if(C.a>1.5){ vec3 pic3=pow(texture(pic,C.xy).rgb,vec3(2.2)); float sheen=pow(1.-max(dot(n,V),0.),3.); c=pic3*1.02+room(reflect(-V,n))*(.03+.3*sheen); }
        else {
          bool metal=C.a<.5; vec3 base=C.rgb*C.rgb;
          if(metal){ float s=streak(P.z*95.+P.y*95.)*.6+streak(P.z*41.+P.y*37.)*.4-.5; n=normalize(n+vec3(0.,s*.05,s*.05)); base*=1.+s*.16; }
          vec3 L=normalize(vec3(-.5,.85,.5)), H=normalize(L+V); float d=max(dot(n,L),0.), f=pow(1.-max(dot(n,V),0.),4.);
          c=base*(.16+.2*(n.y*.5+.5)+1.05*d)+(metal?base*1.5:vec3(.05))*room(reflect(-V,n))+(metal?.35:.1)*pow(max(dot(n,H),0.),metal?28.:46.)+f*(metal?.16:.06);
          vec3 S=glow-P; float q=dot(S,S); c+=(base*1.5+.012)*vec3(.86,.93,1.)*max(dot(n,normalize(S)),0.)*1.5/(.6+q);
          vec3 B=lamp-P; c+=(base+.01)*vec3(1.)*max(dot(n,normalize(B)),0.)*.7/(.5+dot(B,B));
        }
        o=vec4(pow(c/(1.+c*.18),vec3(1./2.2)),1.); }`);
    floorS = shader(`layout(location=0) in vec2 p; uniform mat4 vp; out vec2 P; void main(){ P=p; gl_Position=vp*vec4(p.x,0.,p.y,1.); }`,
      `in vec2 P; uniform float up; uniform vec2 plugAt; out vec4 o; float rb(vec2 p, vec2 h, float r){ vec2 q=abs(p)-h+r; return length(max(q,0.))+min(max(q.x,q.y),0.)-r; }
      void main(){ float d=rb(P-vec2(.12,.02),vec2(1.72,1.16),.1), a=.78*exp(-max(d,0.)*3.6)*.75+.22*exp(-max(d,0.)*1.1); a=max(a,.55*exp(-max(rb(P-plugAt,vec2(.3,.14),.05),0.)*9.));
      float r=length(P)/${DOME.toFixed(2)}, ring=up*(.05*smoothstep(1.,.5,r)+.16*exp(-abs(r-1.)*26.)); a*=smoothstep(2.1,1.,r); o=vec4(vec3(.75,.85,.95)*ring,min(1.,a+ring*.3)); }`);
    dots = shader(`layout(location=0) in vec3 p; layout(location=1) in float s; layout(location=2) in vec4 c; uniform mat4 vp; uniform float px; out vec4 C; void main(){ C=c; gl_Position=vp*vec4(p,1.); gl_PointSize=max(1.,s*px/gl_Position.w); }`,
      `in vec4 C; out vec4 o; void main(){ float d=length(gl_PointCoord-.5)*2., a=C.a*(1.-smoothstep(.7,1.,d)); o=vec4(C.rgb*a,a); }`);
    pcBuf = mesh(new Float32Array(pc.flat()), [3, 3, 4]); plugBuf = mesh(new Float32Array(plug.flat()), [3, 3, 4]);
    cableBuf = mesh(new Float32Array(48 * 10 * 6 * FLOATS), [3, 3, 4], gl.DYNAMIC_DRAW);
    const R = 9; floorBuf = mesh(new Float32Array([-R, -R, R, -R, R, R, -R, -R, R, R, -R, R]), [2]);
    dotBuf = mesh(cloud, [3, 1, 4], gl.DYNAMIC_DRAW);
    tex = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, tex);
    for (const [k, v] of [[gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE], [gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
    const x = gl.getExtension("EXT_texture_filter_anisotropic"); if (x) gl.texParameterf(gl.TEXTURE_2D, x.TEXTURE_MAX_ANISOTROPY_EXT, 8);
    shownNote = -1; plugWas = -1;
  }

  // The cable: a tube from the plug to somewhere off the page.
  let plugWas = -1;
  function layCable(x, z) {
    if (x === plugWas) return; plugWas = x;
    const from = [x + 0.52, 0.12, z], via = [[x + 1.5, 0.0, z - 0.1], [x + 1.8, 0.05, z + 1.1]], to = [10, 0.055, z + 0.2], S = 48, K = 10, W = 0.045, out = new Float32Array(S * K * 6 * FLOATS); let o = 0;
    const at = (t) => [0, 1, 2].map((i) => (1 - t) ** 3 * from[i] + 3 * (1 - t) ** 2 * t * via[0][i] + 3 * (1 - t) * t * t * via[1][i] + t ** 3 * to[i]).map((v, i) => (i === 1 ? max(v, W) : v));
    const rings = Array.from({ length: S + 1 }, (_, i) => { const t = i / S, p = at(t), d = norm(sub(at(min(1, t + 0.01)), at(max(0, t - 0.01)))), a = norm(cross(d, [0, 1, 0])), b = cross(a, d); return Array.from({ length: K + 1 }, (_, j) => { const q = (j / K) * 2 * PI, n = a.map((v, k) => v * cos(q) + b[k] * sin(q)); return [...p.map((v, k) => v + n[k] * W), ...n, 0.2, 0.215, 0.235, 1]; }); });
    for (let i = 0; i < S; i++) for (let j = 0; j < K; j++) for (const v of [rings[i][j], rings[i + 1][j], rings[i + 1][j + 1], rings[i][j], rings[i + 1][j + 1], rings[i][j + 1]]) { out.set(v, o); o += FLOATS; }
    gl.bindBuffer(gl.ARRAY_BUFFER, cableBuf.b); gl.bufferSubData(gl.ARRAY_BUFFER, 0, out);
  }

  // Turned by the pointer.
  let yaw = 0.42, pitch = 0.4, wantYaw = yaw, wantPitch = pitch, grab = null, hoverX = 0, hoverY = 0;
  canvas.addEventListener("pointerdown", (e) => { grab = [e.clientX, e.clientY, wantYaw, wantPitch]; canvas.setPointerCapture(e.pointerId); });
  canvas.addEventListener("pointermove", (e) => {
    const r = canvas.getBoundingClientRect();
    if (grab) { wantYaw = grab[2] - (e.clientX - grab[0]) * 0.006; wantPitch = clamp(grab[3] + (e.clientY - grab[1]) * 0.004, 0.12, 1.1); if (still) { yaw = wantYaw; pitch = wantPitch; wake(); } }
    else if (e.pointerType === "mouse" && !still) { hoverX = (e.clientX - r.left) / r.width - 0.5; hoverY = (e.clientY - r.top) / r.height - 0.5; }
  });
  for (const k of ["pointerup", "pointercancel"]) canvas.addEventListener(k, () => { grab = null; });
  canvas.addEventListener("pointerleave", () => { hoverX = hoverY = 0; });

  /** How loud the voice is at a moment, made up of syllables and pauses. */
  const voice = (t) => { const say = clamp(sin(t * 0.9) * 2 + 1.5); return say * (0.35 + 0.65 * abs(sin(t * 5.3) * sin(t * 3.1 + 1))); };
  const WORDS = 3.1, HOLD = 3.4;
  const lens = NOTES.map((n) => n[1].split(" ").length / WORDS + HOLD), LOOP = lens[0] + lens[1];

  let T = still ? 9.4 : 0, before = 0, raf = 0, seen = still, begun = still, lost = false;
  function draw(now) {
    raf = 0; if (lost) return;
    const dt = min(0.05, before ? (now - before) / 1000 : 0.016); before = now;
    if (!still) { T += dt; const k = 1 - exp(-dt * 7); yaw += (wantYaw + hoverX * 0.34 + sin(T * 0.22) * 0.07 - yaw) * k; pitch += (wantPitch + hoverY * 0.14 - pitch) * k; }
    const px = min(2, devicePixelRatio || 1), w = canvas.clientWidth, h = canvas.clientHeight; if (!w) return;
    if (canvas.width !== Math.round(w * px) || canvas.height !== Math.round(h * px)) { canvas.width = Math.round(w * px); canvas.height = Math.round(h * px); }

    // What happens when: the plug is pulled, the dome closes, the voice begins.
    const pull = ease((T - 0.7) / 0.9), plugX = 1.66 + pull * 1.6, plugZ = 0.1 + pull * pull * 2, plugY = 0.12 - 0.03 * pull + sin(pull * PI) * 0.22, close = ease((T - 1.5) / 1.5), on = ease((T - 2.6) / 0.8);
    const far = 11.3 * max(1, 1.22 / (w / h)), look = [w / h > 1.2 ? 0.1 : 0, 0.72, 0], eye = [look[0] + sin(yaw) * cos(pitch) * far, look[1] + sin(pitch) * far, look[2] + cos(yaw) * cos(pitch) * far];
    const z = norm(sub(eye, look)), x = norm(cross([0, 1, 0], z)), y = cross(z, x), a = w / h, n0 = 1, f0 = 60;
    const vp = mul([1 / (TAN * a), 0, 0, 0, 0, 1 / TAN, 0, 0, 0, 0, (f0 + n0) / (n0 - f0), -1, 0, 0, (2 * f0 * n0) / (n0 - f0), 0], [x[0], y[0], z[0], 0, x[1], y[1], z[1], 0, x[2], y[2], z[2], 0, -dot(x, eye), -dot(y, eye), -dot(z, eye), 1]);

    let t = max(0, T - 3.2) % LOOP, k = 0; if (t > lens[0]) { t -= lens[0]; k = 1; }
    const total = NOTES[k][1].split(" ").length, count = min(total, floor(t * WORDS)), talking = on * (count < total ? 1 : exp(-(t - total / WORDS) * 3));
    write(k, count);
    const [, sx, sy, sm] = spots[min(count, total - 1)], aim = onScreen(((sx + sm / 2) / 1024) * 2 - 1, 1 - (sy - 14) / 650, 0.02);

    let o = 0; const put = (p, s, r, g, b, al) => { cloud.set([p[0], p[1], p[2], s, r, g, b, al], o); o += 8; };
    // The strays. Everything about them follows from the time, so that the dome knows when it is hit.
    const hits = [], path = [];
    for (let i = 0; i < STRAYS; i++) {
      const at = T - 3 + (i * PERIOD) / STRAYS, c = floor(at / PERIOD), u = at - c * PERIOD, s = c * 13 + i;
      const az = -0.9 + rnd(s) * 3.1, up = 0.18 + rnd(s + 0.5) * 0.62, H = [sin(az) * sqrt(1 - up * up), up, cos(az) * sqrt(1 - up * up)], live = T > 3.2 + (i * PERIOD) / STRAYS;
      if (live && u > 0.75) hits.push([H, u - 0.75]);
      path.push({ u, live, hit: H.map((v) => v * DOME * 0.985), home: [(rnd(s + 0.2) - 0.5) * 2.2, 0.24, -0.5 + rnd(s + 0.8) * 0.9] });
    }
    const toEye = norm(eye);
    for (const d of dome) {
      const rise = close * 1.12, show = clamp((rise - d[1]) * 12), lead = still ? 0 : exp(-(((rise - d[1]) / 0.05) ** 2)) * (close < 0.995 ? 1 : 0);
      let hot = 0, push = 0;
      for (const [H, age] of hits) { const ang = Math.acos(clamp(dot(d, H), -1, 1)); if (ang > 1.5) continue; const wave = exp(-(((ang - age * 0.95) / 0.075) ** 2)) * exp(-age * 2.1), core = exp(-ang * ang * 60) * exp(-age * 3.2); hot += wave * 0.9 + core * 1.5; push += wave * 0.1 - core * 0.05; }
      hot = min(1, hot);
      const view = dot(d, toEye), rim = (1 - abs(view)) ** 2.4, back = view < 0 ? 0.6 : 1, q = min(1, hot * 1.3), r = DOME * (1 + push);
      put([d[0] * r, d[1] * r, d[2] * r], 0.026 + hot * 0.034 + lead * 0.02, 0.86 + 0.14 * q, 0.92 - 0.5 * q, 0.97 - 0.68 * q, show * min(1, (0.1 + 0.62 * rim) * back + hot + lead * 0.8));
    }
    const loud = voice(T) * talking, spin = T * 0.35;
    for (const b of ball) {
      const c = cos(spin), s = sin(spin), q = [b[0] * c + b[2] * s, b[1], b[2] * c - b[0] * s], wob = 1 + loud * (0.2 * abs(b[1]) ** 3 + 0.12 * sin(abs(b[1]) * 8.5 - T * 9)), near = dot(q, toEye) * 0.5 + 0.5;
      put(q.map((v, i) => ORB[i] + v * 0.46 * wob), 0.02 + near * 0.022, 0.96, 0.97, 0.98, on * (0.12 + near * near * 0.85));
    }
    // The stream: strands of one wave, from the voice to the word being written.
    const p1 = [ORB[0] + 1.0, ORB[1] + 0.9, ORB[2] + 0.35], p2 = [aim[0] - 0.1, aim[1] + 0.25, aim[2] + 1.5];
    for (let s = 0; s < STRANDS; s++) for (let i = 0; i < ALONG; i++) {
      const v = (i / ALONG + T * 0.21 + s * 0.013) % 1, m = 1 - v, line = [0, 1, 2].map((q) => m ** 3 * ORB[q] + 3 * m * m * v * p1[q] + 3 * m * v * v * p2[q] + v ** 3 * aim[q]);
      const amp = sin(PI * v) ** 0.8 * (0.06 + 0.42 * voice(T - v * 1.5)) * (1 - 0.5 * v), off = sin(v * 15 - T * 4.2 + s * 0.24) * amp, lift = (s / (STRANDS - 1) - 0.5) * 0.24 * sin(PI * v);
      line[1] += off + lift; line[2] += cos(v * 11 - T * 3 + s * 0.3) * amp * 0.5;
      const mid = 1 - abs(s / (STRANDS - 1) - 0.5) * 1.3;
      put(line, 0.024 + mid * 0.02, 0.95, 0.97, 1, talking * mid * min(1, v * 9) * min(1, m * 14) * (0.45 + 0.55 * voice(T - v * 1.5)));
    }
    for (const { u, live, hit, home } of path) for (let i = 0; i < TAIL; i++) {
      const q = u - i * 0.022, fade = (1 - i / TAIL) ** 1.6; let p = ORB, al = 0;
      if (live && q > 0 && q < 0.75) { const e = q / 0.75; p = mixv(ORB, hit, e * e * (2 - e)); al = min(1, e * 6); }
      else if (live && q >= 0.75 && q < 2.3) { const e = (q - 0.75) / 1.55, m = 1 - e, top = [hit[0] * 0.62, hit[1] * 0.72 + 0.7, hit[2] * 0.62]; p = [0, 1, 2].map((j) => m * m * hit[j] + 2 * m * e * top[j] + e * e * home[j]); al = min(1, m * 5); }
      const red = q >= 0.75 ? 1 : 0;
      put(p, 0.07 * (0.4 + 0.6 * fade), 0.96 + 0.04 * red, red ? 0.42 : 0.97, red ? 0.29 : 1, al * fade);
    }

    gl.viewport(0, 0, canvas.width, canvas.height); gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    gl.disable(gl.DEPTH_TEST); gl.useProgram(floorS.p); gl.uniformMatrix4fv(floorS.u("vp"), false, vp); gl.uniform1f(floorS.u("up"), close); gl.uniform2f(floorS.u("plugAt"), plugX + 0.3, plugZ + 0.02); gl.bindVertexArray(floorBuf.vao); gl.drawArrays(gl.TRIANGLES, 0, floorBuf.n);
    gl.enable(gl.DEPTH_TEST); gl.depthMask(true); gl.useProgram(solid.p); gl.uniformMatrix4fv(solid.u("vp"), false, vp); gl.uniform3fv(solid.u("eye"), eye); gl.uniform3fv(solid.u("glow"), onScreen(0, 0.4, 0.15)); gl.uniform3fv(solid.u("lamp"), ORB); gl.bindTexture(gl.TEXTURE_2D, tex);
    const at = (m, p) => { gl.uniform3fv(solid.u("move"), p); gl.bindVertexArray(m.vao); gl.drawArrays(gl.TRIANGLES, 0, m.n); };
    layCable(plugX, plugZ); at(pcBuf, [0, 0, 0]); at(plugBuf, [plugX, plugY, plugZ]); at(cableBuf, [0, 0, 0]);
    gl.depthMask(false); gl.useProgram(dots.p); gl.uniformMatrix4fv(dots.u("vp"), false, vp); gl.uniform1f(dots.u("px"), canvas.height / TAN / 2); gl.bindBuffer(gl.ARRAY_BUFFER, dotBuf.b); gl.bufferSubData(gl.ARRAY_BUFFER, 0, cloud); gl.bindVertexArray(dotBuf.vao); gl.drawArrays(gl.POINTS, 0, o / 8); gl.depthMask(true);

    if (label) { const p = [plugX + 0.75, 0.42, plugZ, 1], c = [0, 1, 3].map((r) => p.reduce((q, v, i) => q + v * vp[i * 4 + r], 0)); label.style.transform = `translate(-50%, -100%) translate(${min(((c[0] / c[2]) * 0.5 + 0.5) * w, w - label.offsetWidth / 2 - 14)}px, ${(0.5 - (c[1] / c[2]) * 0.5) * h}px)`; label.style.opacity = ease((T - 1.3) / 0.5); }
    if (!still && seen && begun) wake(); else before = 0;
  }
  const wake = () => { if (!raf) raf = requestAnimationFrame(draw); };
  setup();
  canvas.addEventListener("webglcontextlost", (e) => { e.preventDefault(); lost = true; });
  canvas.addEventListener("webglcontextrestored", () => { setup(); lost = false; wake(); });
  document.fonts.ready.then(() => { shownNote = -1; wake(); });
  new ResizeObserver(wake).observe(canvas);
  new IntersectionObserver(([e]) => { seen = e.isIntersecting; if (seen) wake(); }).observe(canvas);
  if (!still) new IntersectionObserver(([e], me) => { if (e.isIntersecting) { me.disconnect(); begun = true; wake(); } }, { threshold: 0.4 }).observe(canvas);
  return { /** For checking: jumps to a moment. */ to(s) { T = s; wake(); } };
};
