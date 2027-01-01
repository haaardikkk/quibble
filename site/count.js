// Two mileage counters: downloads (GitHub knows them) and visits (a free counter adds one; no cookies, nothing about the visitor is stored here).
(() => {
  const VISITS = "haaardikkk-quibble/visits", COUNTER = "https://abacus.jasoncameron.dev/";
  const live = location.hostname === "haaardikkk.github.io";
  const repo = document.querySelector('meta[name="quibble-repo"]').content.replace("https://github.com/", "").replace(/\/$/, "");
  const ask = (url) => fetch(url, { credentials: "omit", referrerPolicy: "no-referrer" }).then((r) => (r.ok ? r.json() : Promise.reject(r.status)));
  const keep = { get: (k) => { try { return JSON.parse(sessionStorage.getItem(k)); } catch { return null; } }, set: (k, v) => { try { sessionStorage.setItem(k, JSON.stringify(v)); } catch {} } };
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));

  function counter(box) {
    const drums = box.querySelector(".drums"), name = box.dataset.count;
    let shown = [];
    const turn = (wheel, to, ms) => { wheel.style.transition = ms ? `translate ${ms}ms cubic-bezier(.16, .8, .2, 1.02)` : "none"; wheel.style.translate = `0 ${-to * 1.3}em`; };
    return (n) => {
      const digits = [...String(n).padStart(6, "0")].map(Number), first = !shown.length, zeros = digits.length - String(n).length;
      while (drums.children.length < digits.length) {
        const d = document.createElement("span"), w = document.createElement("span");
        w.textContent = "01234567890123456789".split("").join("\n");
        d.append(w); drums.prepend(d); if (!first) shown.unshift(0);
      }
      digits.forEach((to, i) => {
        const d = drums.children[i], w = d.firstChild, from = first ? 0 : shown[i];
        d.classList.toggle("blank", i < zeros);
        if (!first && from === to) return;
        // Wheels only ever turn forwards, like the real thing.
        turn(w, from, 0); w.getBoundingClientRect();
        turn(w, first || to < from ? to + 10 : to, first ? 1300 + i * 260 : 700);
      });
      shown = digits;
      drums.setAttribute("aria-label", `${n.toLocaleString("en")} ${name}`);
    };
  }

  const downloads = async () => {
    const had = keep.get("downloads");
    if (had && Date.now() - had.at < 6e5) return had.n;
    const all = await ask(`https://api.github.com/repos/${repo}/releases?per_page=100`);
    const n = all.flatMap((r) => r.assets).reduce((t, a) => t + a.download_count, 0);
    keep.set("downloads", { n, at: Date.now() });
    return n;
  };
  // One visit is one tab, however often it is reloaded. Previews and local copies only look.
  const visits = async () => {
    const mine = live && !keep.get("visited"), n = (await ask(`${COUNTER}${mine ? "hit" : "get"}/${VISITS}`)).value;
    if (mine) keep.set("visited", true);
    return { n, mine };
  };

  const room = document.querySelector("#counts"), [a, b] = ["downloads", "visits"].map((k) => room.querySelector(`[data-count="${k}"]`));
  const numbers = Promise.allSettled([downloads(), visits()]);
  // A number that can't be had isn't shown at all.
  numbers.then((r) => { [a, b].forEach((box, i) => (box.hidden = r[i].status !== "fulfilled")); room.hidden = a.hidden && b.hidden; });
  let near = false, started = false;
  new IntersectionObserver(async ([e]) => {
    near = e.isIntersecting;
    if (!near || started) return;
    started = true;
    const [d, v] = await numbers;
    if (d.status === "fulfilled") counter(a)(d.value);
    if (v.status !== "fulfilled") return;
    await wait(250);
    const show = counter(b), { n, mine } = v.value;
    show(mine ? n - 1 : n);
    if (mine) { await wait(3300); show(n); b.classList.add("you"); }
    // Someone else may come by while it is being looked at.
    setInterval(async () => { if (near && !document.hidden) ask(`${COUNTER}get/${VISITS}`).then((r) => r.value > n && show(r.value)).catch(() => {}); }, 30000);
  }, { threshold: 0.4 }).observe(room);
})();
