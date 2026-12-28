// "Draw a box", "Take a screenshot", "Scratch that": three commands, each acted out the way the app does it.
{
  const still = matchMedia("(prefers-reduced-motion: reduce)").matches, all = (r, s) => [...r.querySelectorAll(s)];
  const stopped = Symbol(), { min, abs } = Math;
  /** One act: a ball that listens, the words next to it, and a story that starts when it comes into view or is asked for again. */
  const act = (id, reset, story) => {
    const root = document.getElementById(id), one = (s) => root.querySelector(s), words = one(".heard p"), ball = quibbleOrb(one(".heard canvas")), speech = quibbleSpeech();
    let turn = 0, loud = false, moves = [];
    setInterval(() => { if (!document.hidden && !still) ball.hear(speech(loud)); }, 33);
    const show = (t, cue) => { const e = document.createElement("span"); e.textContent = t; if (cue) { e.className = "cue"; ball.beat(); } words.replaceChildren(e); };
    const play = async () => {
      const me = ++turn, live = () => me === turn;
      loud = false; moves.forEach((m) => m.cancel()); moves = [];
      const kit = {
        root, one, show, wait: (ms) => new Promise((ok, no) => setTimeout(() => (live() ? ok() : no(stopped)), ms)),
        // Words arrive one by one; `each` hears every one of them.
        async say(line, each) { loud = true; let said = ""; for (const w of line.split(" ")) { said += (said && " ") + w; show(said); each?.(w); await kit.wait(170 + w.length * 24); } loud = false; },
        move: (el, frames, o) => { const m = el.animate(frames, { fill: "both", easing: "cubic-bezier(.5, 0, .15, 1)", ...o }); moves.push(m); return m.finished.then(() => { if (!live()) throw stopped; }, () => { throw stopped; }); },
      };
      reset(kit);
      try { await story(kit); } catch (e) { if (e !== stopped) throw e; }
    };
    if (still) { root.classList.add("done"); return { play() {}, stop() {} }; }
    reset({ root, one, show }); show("Listening");
    one(".again").onclick = play;
    // It plays when it comes into view, and again when it comes back.
    let inside = false;
    new IntersectionObserver(([e]) => { if (e.intersectionRatio > 0.55 && !inside) { inside = true; play(); } else if (!e.isIntersecting) { inside = false; turn++; loud = false; } }, { threshold: [0, 0.6] }).observe(one(".act"));
    return { play, stop() { turn++; loud = false; }, show };
  };
  const rect = (el, x, y, w, h) => { for (const [k, v] of Object.entries({ x, y, width: w, height: h })) el.setAttribute(k, v); };
  const inside = (el, root) => { const a = el.getBoundingClientRect(), b = root.getBoundingClientRect(); return { x: a.left - b.left, y: a.top - b.top, w: a.width, h: a.height }; };

  // Draw a box. The hand drags it around the labels; the visitor can drag one too.
  {
    const root = document.getElementById("draw"), stage = root.querySelector(".act"), ink = root.querySelector(".ink rect"), hand = root.querySelector(".hand");
    const to = (x, y) => (hand.style.translate = `${x}px ${y}px`);
    const around = () => { const r = inside(root.querySelector(".mess"), stage); return [r.x - 12, r.y - 9, r.w + 24, r.h + 18]; };
    const ctl = act("draw", ({ root }) => { root.classList.remove("done", "pen"); rect(ink, 0, 0, 0, 0); hand.style.transition = ""; hand.removeAttribute("hidden"); to(stage.clientWidth * 0.62, stage.clientHeight * 0.3); },
      async ({ root, wait, say, show }) => {
        await wait(500); await say("These labels are on top of each other."); await wait(350);
        await say("Draw a box."); root.classList.add("pen"); show("Drag a box", true);
        const [x, y, w, h] = around(); to(x, y); await wait(1050);
        hand.style.transition = "none";
        for (let i = 0, n = 46; i <= n; i++) { const t = i / n, e = t < 0.5 ? 4 * t ** 3 : 1 - (2 - 2 * t) ** 3 / 2; rect(ink, x, y, w * e, h * (e ** 0.8)); to(x + w * e, y + h * e ** 0.8); await wait(16); }
        hand.style.transition = ""; root.classList.remove("pen"); await wait(500); to(stage.clientWidth * 0.86, stage.clientHeight * 0.66);
        await say("Tilt them a little."); await wait(900); root.classList.add("done"); show("Listening");
      });
    if (still) { const end = () => { rect(ink, ...around()); hand.setAttribute("hidden", ""); }; end(); addEventListener("resize", end); }
    let from = null;
    const at = (e) => { const r = stage.getBoundingClientRect(); return [e.clientX - r.left, e.clientY - r.top]; };
    stage.addEventListener("pointerdown", (e) => { if (e.pointerType === "touch" || e.button) return; ctl.stop(); hand.setAttribute("hidden", ""); root.classList.add("pen"); from = at(e); rect(ink, ...from, 0, 0); stage.setPointerCapture(e.pointerId); });
    stage.addEventListener("pointermove", (e) => { if (!from) return; const p = at(e); rect(ink, min(p[0], from[0]), min(p[1], from[1]), abs(p[0] - from[0]), abs(p[1] - from[1])); });
    for (const k of ["pointerup", "pointercancel"]) stage.addEventListener(k, () => { if (from) { from = null; root.classList.remove("pen"); ctl.show?.("Now take a screenshot", true); } });

  }

  // Take a screenshot. The screen comes off as a picture and flies into the note, before the sentence is over.
  {
    const root = document.getElementById("shoot"), stage = root.querySelector(".act"), screen = root.querySelector(".screen"), slot = root.querySelector(".slot");
    const photo = screen.cloneNode(true); photo.className = "screen photo"; photo.setAttribute("aria-hidden", "true"); screen.parentElement.append(photo);
    slot.append(...[screen.cloneNode(true)]);
    const fit = () => slot.style.setProperty("--fit", slot.clientWidth / screen.offsetWidth); fit(); new ResizeObserver(fit).observe(stage);
    act("shoot", ({ root }) => { root.classList.remove("done", "shot"); },
      async ({ root, wait, say, show, move }) => {
        await wait(600);
        const fly = async () => {
          const a = { x: screen.offsetLeft, y: screen.offsetTop, w: screen.offsetWidth, h: screen.offsetHeight }, s = root.querySelector(".slot"), page = s.closest(".leaf"), b = { x: page.offsetLeft + s.offsetLeft, y: page.offsetTop + s.offsetTop, w: s.offsetWidth }, k = b.w / a.w;
          root.classList.add("shot");
          move(root.querySelector(".flash"), [{ opacity: 0.95 }, { opacity: 0 }], { duration: 420, easing: "ease-out" }).catch(() => {});
          move(screen, [{ transform: "none" }, { transform: "rotateX(16deg) rotateY(20deg) scale(.93)", offset: 0.28 }, { transform: "rotateX(16deg) rotateY(20deg) scale(.93)", offset: 0.55 }, { transform: "none" }], { duration: 2100 }).catch(() => {});
          await move(photo, [
            { opacity: 1, transform: "none" },
            { opacity: 1, transform: "translate3d(26px, -30px, 150px) rotateX(16deg) rotateY(20deg) scale(.93)", offset: 0.36, easing: "cubic-bezier(.45, 0, .4, 1)" },
            { opacity: 1, transform: `translate3d(${(b.x - a.x) * 0.72 + a.w * (k - 1) * 0.36}px, ${(b.y - a.y) * 0.4 - 46}px, 190px) rotateX(-10deg) rotateY(-24deg) rotateZ(5deg) scale(${(1 + k) / 2 - 0.12})`, offset: 0.7 },
            { opacity: 1, transform: `translate3d(${b.x - a.x + (a.w * (k - 1)) / 2}px, ${b.y - a.y + (a.h * (k - 1)) / 2}px, 0) scale(${k})` }], { duration: 1650 });
          root.classList.add("done"); show("Screenshot added", true);
        };
        let flight; await say("Take a screenshot over here, the button is hard to see.", (w) => { if (w === "over") { flight = fly(); flight.catch(() => {}); } });
        await flight; await wait(1500); show("Listening");
      });
    if (still) root.classList.add("shot");
  }

  // Scratch that. The pen goes through the sentence and its words fall off the page.
  act("scratch", ({ root }) => { root.classList.remove("done"); all(root, ".leaf p").forEach((p) => p.classList.toggle("off", p.className !== "first")); all(root, ".strike").forEach((s) => (s.style.scale = "0 1")); },
    async ({ one, root, wait, say, show, move }) => {
      const write = (p) => { p.classList.remove("off"); return move(p, [{ opacity: 0, transform: "translateY(12px)" }, { opacity: 1, transform: "none" }], { duration: 320 }); };
      const bad = one(".bad"), good = one(".good"), bits = all(bad, "span");
      await wait(600); await say("Make the title bright red."); await write(bad); await wait(650);
      await say("Scratch that."); show("Scratched", true);
      await move(one(".strike"), [{ scale: "0 1" }, { scale: "1 1" }], { duration: 380 }); await wait(160);
      const drop = root.querySelector(".act").clientHeight * 0.8;
      move(one(".strike"), [{ scale: "1 1", opacity: 1 }, { scale: "1 1", opacity: 0 }], { duration: 200 }).catch(() => {});
      await Promise.all(bits.map((b, i) => { const way = i - (bits.length - 1) / 2, spin = (i % 2 ? 1 : -1) * (16 + ((i * 37) % 40));
        return move(b, [{ transform: "none", opacity: 1, easing: "cubic-bezier(.2, .7, .6, 1)" }, { transform: `translate(${way * 7}px, -16px) rotate(${spin * 0.2}deg)`, opacity: 1, offset: 0.2, easing: "cubic-bezier(.5, 0, 1, .7)" }, { transform: `translate(${way * 26}px, ${drop}px) rotate(${spin * 2.2}deg)`, opacity: 1 }], { duration: 900 + ((i * 53) % 190), delay: i * 45 }); }));
      bad.classList.add("off"); await wait(250);
      await say("Just make it bigger."); await write(good); await wait(1200); root.classList.add("done"); show("Listening");
    });
}

// The computer that keeps the voice.
{
  const canvas = document.getElementById("pc"), room = canvas.closest(".pc-room");
  let ok = null; try { ok = globalThis.quibblePC?.(canvas, { label: room.querySelector(".tag") }); } catch (e) { console.warn(e); }
  room.classList.toggle("flat", !ok); globalThis.pcScene = ok;
}
