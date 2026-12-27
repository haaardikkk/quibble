// Turns a text from "as I said it" into "marked up" into "cleaned up" and back, shared by the app and the website.
// Words that go first turn grey, then a line is drawn through them, then they evaporate and the rest closes up.
// Inside `root`: .gone are words that were dropped, .new words that replaced them, [data-drop] whole blocks that go.
// root.dataset.v is "raw", "marked" or "clean", and the style sheet shows each of them at rest.

globalThis.quibbleWords = async function (root, to) {
  const from = root.dataset.v, order = ["raw", "marked", "clean"];
  if (from === to) return;
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) { root.dataset.v = to; return; }
  const me = (root.turn = (root.turn ?? 0) + 1), alive = () => root.turn === me;
  const all = (s) => [...root.querySelectorAll(s)];
  all("*").forEach((e) => e.getAnimations().forEach((a) => a.cancel()));
  const run = (els, frames, ms, gap = 0, easing = "ease-out") => Promise.all(els.map((e, i) => e.animate(frames, { duration: ms, delay: Math.min(i * gap, 420), easing, fill: "both" }).finished.catch(() => {}))).then(() => {});
  const calm = (els) => els.forEach((e) => e.getAnimations().forEach((a) => a.cancel()));
  // Changes the state at once, and lets every word that stays glide from where it was.
  const glide = async (state) => {
    const stay = all(".w").filter((e) => e.offsetParent), was = stay.map((e) => e.getBoundingClientRect());
    const drops = all("[data-drop]"), high = root.offsetHeight;
    root.dataset.v = state;
    const high2 = root.offsetHeight;
    const moves = stay.map((e, i) => {
      if (!e.offsetParent) return;
      const r = e.getBoundingClientRect(), x = was[i].left - r.left, y = was[i].top - r.top;
      if (!x && !y) return;
      // A word that changes lines fades across instead of flying through the text.
      const line = Math.abs(y) > 4 && Math.abs(x) > 60;
      return e.animate(line ? [{ opacity: 0, transform: `translate(${Math.sign(-x) * -14}px, 0)` }, { opacity: 1, transform: "none" }] : [{ transform: `translate(${x}px, ${y}px)` }, { transform: "none" }], { duration: 520, easing: "cubic-bezier(.3, .8, .25, 1)" }).finished.catch(() => {});
    });
    if (high !== high2 && !drops.length) moves.push(root.animate([{ height: high + "px" }, { height: high2 + "px" }], { duration: 520, easing: "cubic-bezier(.3, .8, .25, 1)" }).finished.catch(() => {}));
    await Promise.all(moves);
  };
  let at = order.indexOf(from);
  const goal = order.indexOf(to);
  while (alive() && at !== goal) {
    const gone = all(".gone"), fresh = all(".new"), drops = all("[data-drop]");
    if (goal > at && at === 0) {
      const ink = getComputedStyle(root).color;
      root.dataset.v = "marked";
      const lines = gone.map((e) => { const a = e.animate([{ backgroundSize: "0 var(--strike)" }, { backgroundSize: "0 var(--strike)" }], { duration: 1, fill: "both" }); return a; });
      const born = run(fresh, [{ opacity: 0 }, { opacity: 0 }], 1);
      await run(gone, [{ color: ink }, {}], 420, 30);
      if (!alive()) return;
      lines.forEach((a) => a.cancel());
      await born;
      await run(gone, [{ backgroundSize: "0 var(--strike)" }, { backgroundSize: "var(--len, 100%) var(--strike)" }], 300, 70, "cubic-bezier(.5, 0, .2, 1)");
      if (!alive()) return;
      calm(gone); calm(fresh);
      await run(fresh, [{ opacity: 0, transform: "translateY(6px)" }, { opacity: 1, transform: "none" }], 260);
      calm(fresh);
    } else if (goal > at) {
      await run([...gone, ...drops.filter((d) => !d.querySelector(".gone"))], [{ opacity: 1, transform: "none", filter: "blur(0)" }, { opacity: 0.5, transform: "translateY(-5px)", filter: "blur(2px)", offset: 0.45 }, { opacity: 0, transform: "translateY(-20px) scale(1.12)", filter: "blur(9px)" }], 620, 45, "ease-in");
      if (!alive()) return;
      // Whole blocks close like a drawer; the words left in a line move together.
      await Promise.all(drops.map((d) => d.animate([{ height: d.offsetHeight + "px", marginBottom: getComputedStyle(d).marginBottom, overflow: "hidden" }, { height: "0px", marginBottom: "0px", overflow: "hidden" }], { duration: 360, easing: "cubic-bezier(.4, 0, .2, 1)", fill: "both" }).finished.catch(() => {})));
      if (!alive()) return;
      calm(gone);
      await Promise.all([glide("clean")]);
      calm(drops);
    } else {
      const next = at === 2 ? "marked" : "raw";
      const slide = glide(next);
      const back = at === 2 ? run([...gone, ...drops], [{ opacity: 0, filter: "blur(6px)" }, { opacity: 1, filter: "blur(0)" }], 460, 25).then(() => { calm(gone); calm(drops); }) : null;
      await Promise.all([slide, back]);
    }
    at += goal > at ? 1 : -1;
  }
};
