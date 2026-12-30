// Sample data for working on the interface in a browser. Not part of the built app.
import type { Block, Note, Project, Settings, State } from "./api";

type L = (v: unknown) => void;
const on = new Map<string, Set<L>>();
export const listen = (n: string, f: L) => { (on.get(n) ?? on.set(n, new Set()).get(n)!).add(f); return () => on.get(n)!.delete(f); };
const emit = (n: string, v?: unknown) => on.get(n)?.forEach((f) => f(v));

const page = (a: string, b: string, kind: number) => {
  const shapes = [
    `<rect x="90" y="150" width="520" height="54" rx="8" fill="${b}"/><rect x="90" y="224" width="380" height="54" rx="8" fill="${b}"/><rect x="90" y="330" width="420" height="16" rx="8" fill="#9aa8b4"/><rect x="90" y="360" width="360" height="16" rx="8" fill="#9aa8b4"/><rect x="90" y="430" width="190" height="58" rx="29" fill="#c9d0d6"/><text x="185" y="467" text-anchor="middle" font-family="Segoe UI" font-size="22" fill="#b1bac2">Book a guide</text><rect x="700" y="130" width="410" height="430" rx="18" fill="${b}" opacity=".25"/><circle cx="185" cy="459" r="62" fill="none" stroke="#fff" stroke-width="12"/><circle cx="185" cy="459" r="62" fill="none" stroke="#f03e28" stroke-width="7"/>`,
    `<rect x="70" y="120" width="1060" height="500" rx="18" fill="#fff"/><path d="M110 520 C260 480 300 260 460 300 S700 470 820 340 1010 220 1090 250 V580 H110Z" fill="${b}" opacity=".25"/><path d="M110 520 C260 480 300 260 460 300 S700 470 820 340 1010 220 1090 250" stroke="${b}" stroke-width="7" fill="none"/>${Array.from({ length: 16 }, (_, i) => `<text x="${110 + i * 62}" y="606" font-family="Segoe UI" font-size="25" fill="#51606c">${(i * 0.8).toFixed(1)} km</text>`).join("")}`,
    `${[0, 1, 2].map((i) => `<rect x="${70 + i * 362}" y="150" width="336" height="430" rx="18" fill="#fff"/><rect x="${96 + i * 362}" y="180" width="150" height="24" rx="8" fill="${b}"/><rect x="${96 + i * 362}" y="236" width="${230 - i * 34}" height="58" rx="8" fill="#17212b"/><rect x="${96 + i * 362}" y="500" width="284" height="54" rx="12" fill="${i === 1 ? b : "#dfe6eb"}"/>`).join("")}`,
  ];
  return "data:image/svg+xml," + encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="720"><rect width="1200" height="720" fill="${a}"/><rect width="1200" height="70" fill="#fff"/><circle cx="60" cy="35" r="13" fill="${b}"/><rect x="860" y="26" width="80" height="18" rx="9" fill="#c5ced5"/><rect x="970" y="26" width="80" height="18" rx="9" fill="#c5ced5"/>${shapes[kind]}</svg>`);
};
let n = 0;
const id = () => `m${++n}`;
const say = (at: number, raw: string, text = raw): Block => ({ kind: "speech", id: id(), at, end: at + 3600, raw, text, edited: false, struck: text === "" });
const shot = (at: number, file: string, auto = true, caption = ""): Block => ({ kind: "shot", id: id(), at, file, original: auto ? file : null, width: 1200, height: 720, caption, auto });
const ago = (h: number) => new Date(Date.now() - h * 36e5).toISOString();
const note = (title: string, h: number, project: string | null, duration: number, blocks: Block[]): Note => ({ id: id(), title, autoTitle: true, project, created: ago(h), updated: ago(h), duration, blocks, audio: duration ? [{ file: "", start: 0, len: duration }] : [] });

const settings: Settings = { theme: (new URLSearchParams(location.search).get("theme") as Settings["theme"]) ?? "system", talkShortcut: "Alt+Shift+N", shotShortcut: "Alt+Shift+S", penShortcut: "Alt+Shift+D", microphone: null, vocabulary: ["Supabase", "Tailwind", "Next.js"], autoShots: true, cleanUp: true, quietStopSecs: 60, hideMain: true, smallBar: true, orbShape: new URLSearchParams(location.search).get("shape") ?? "sphere", orbColor: (new URLSearchParams(location.search).get("ink") ?? ""), orbGlow: true, ring: location.search.includes("solid") ? "solid" : "flow", ringSolid: "#ffffff", ringColors: "#2fd673,#3b7cff,#ff4a4a", autoUpdate: false, speechModel: location.search.includes("hindi") ? "world" : "english", speechLanguage: "", orbDots: 100, orbSize: 100, orbMove: 100, cutSilence: true, checkUpdates: true, skipVersion: null, targetProject: null, welcomed: !location.search.includes("welcome") };
const projects: Project[] = [
  { id: "p1", name: "Trailhead", color: "green", pinned: true, folder: "C:\\code\\trailhead", created: ago(900) },
  { id: "p2", name: "Pricing page", color: "violet", pinned: false, folder: null, created: ago(800) },
];
const st: State = {
  settings, projects, root: "C:\\Users\\you\\AppData\\Roaming\\Quibble", model: !location.search.includes("nomodel"), models: [{ id: "english", mb: 482, ready: true }, { id: "europe", mb: 488, ready: false }, { id: "world", mb: 564, ready: location.search.includes("hindi") }], downloading: null, shortcutTrouble: [], oldNotes: 3, version: "0.6.2", update: location.search.includes("update") ? { version: "0.7.0", notes: "", page: "" } : null, updating: false, updatesOn: true, installed: true,
  notes: location.search.includes("empty") ? [] : [
    note("The book a guide button is basically invisible", 0.2, "p1", 41000, [
      say(0, "Okay so, um, I'm on the trail page on staging and, uh, this button, the book a guide one, it's basically invisible.", "Okay so, I'm on the trail page on staging and, this button, the book a guide one, it's basically invisible."),
      shot(5200, page("#e9f1ea", "#2f7d55", 0)),
      say(8200, "It's grey on grey. Nobody's gonna find it. It should be the, the main thing on the page.", "It's grey on grey. Nobody's gonna find it. It should be the main thing on the page."),
      say(16000, "And the elevation chart, the labels down here are all on top of each other."),
      shot(18400, page("#dfe9ee", "#3aa6cf", 1)),
      say(25000, "And the reviews, let's just drop the reviews section entirely.", ""),
      say(30000, "Actually, scrap that. Keep them, just collapse it after three.", "Keep them, just collapse it after three."),
      { kind: "text", id: id(), at: 41000, text: "Same on mobile, please." },
    ]),
    note("Elevation labels overlap below 900 px", 1.3, "p1", 18000, [say(0, "Elevation labels overlap below nine hundred pixels. Show one every two kilometres."), shot(3000, page("#dfe9ee", "#3aa6cf", 1))]),
    note("The empty state reads like an error. It should tell people what to do next.", 3, null, 22000, [say(0, "The empty state reads like an error. It should tell people what to do next, and have one button.")]),
    note("The middle plan needs to stand out", 26, "p2", 33000, [say(0, "The middle plan needs to stand out more than this."), shot(2000, page("#ece8f8", "#8a6be0", 2)), shot(9000, page("#e9f1ea", "#2f7d55", 0), false)]),
    note("Settings search should find shortcuts too", 28, null, 0, [{ kind: "text", id: id(), at: 0, text: "Settings search should find shortcuts too. Typing \"mute\" gives nothing right now." }]),
  ],
};
let live: unknown = null, timer = 0;
export async function invoke(cmd: string, a: Record<string, any> = {}): Promise<unknown> {
  const find = (i: string) => st.notes.find((x) => x.id === i)!;
  const block = (f: (b: any) => void) => { const x = find(a.note); x.blocks.filter((b) => b.id === a.block).forEach(f); emit("note", structuredClone(x)); };
  switch (cmd) {
    case "state": return structuredClone(st);
    case "live": return location.hash === "#bar" ? (startLevels(), { note: st.notes[0]?.id, muted: false, ms: 9000, listening: true, trouble: null, small: location.search.includes("small"), pen: false }) : live;
    case "microphones": return ["Microphone Array (Realtek Audio)", "Headset (WH-1000XM5)"];
    case "talk": live = { note: a.note ?? st.notes[0].id, muted: false, ms: 0, listening: true, trouble: null, small: location.search.includes("small"), pen: false }; startLevels(); emit("live", live); return;
    case "finish": live = null; clearInterval(timer); emit("live", null); return;
    case "mute": live = { ...(live as object), muted: a.on }; emit("live", live); return;
    case "pen": case "inked": case "next_note": return;
    case "save_settings": st.settings = a.settings; emit("changed"); return;
    case "save_project": { const p = { ...a.project, id: a.project.id || id() }; const i = st.projects.findIndex((x) => x.id === p.id); if (i < 0) st.projects.push(p); else st.projects[i] = p; emit("changed"); return p; }
    case "delete_project": st.projects = st.projects.filter((p) => p.id !== a.id); emit("changed"); return;
    case "move_notes": a.ids.forEach((i: string) => (find(i).project = a.project)); emit("changed"); return;
    case "delete_notes": st.notes = st.notes.filter((x) => !a.ids.includes(x.id)); emit("changed"); return;
    case "edit_block": return block((b) => (b.kind === "shot" ? (b.caption = a.value) : ((b.text = a.value), (b.edited = true))));
    case "mark_shot": return block((b) => { b.original ??= b.file; b.file = a.png ? `data:image/png;base64,${a.png}` : b.original; });
    case "rename_note": { const x = find(a.id); x.title = a.title; emit("note", structuredClone(x)); return; }
    case "download_model": { let d = 0; const m = st.models.find((x) => x.id === a.id)!, total = m.mb * 1e6; st.downloading = m.id; emit("changed"); const t = window.setInterval(() => { d += 9e6; const done = d >= total; if (done) { clearInterval(t); m.ready = st.model = true; st.downloading = null; st.settings.speechModel = m.id; } emit("model", done ? { id: m.id, step: "ready" } : { id: m.id, step: "downloading", done: d, total }); if (done) emit("changed"); }, 60); return; }
    case "remove_model": st.models.find((x) => x.id === a.id)!.ready = false; st.settings.speechModel = "english"; emit("changed"); return;
    case "check_updates": st.update = { version: "0.7.0", notes: "", page: "" }; emit("changed"); return true;
    case "install_update": st.updating = true; emit("changed"); return;
    case "news": return location.search.includes("news") ? ["The settings file was damaged. Quibble kept what it could read."] : [];
    case "agent_text": return "text";
    case "send_claude": return { prompt: "", problem: null };
    default: return null;
  }
}
function startLevels() {
  clearInterval(timer);
  let t = 0;
  const speech = (globalThis as any).quibbleSpeech();
  const line = "and the labels down here are all on top of each other".split(" ");
  timer = window.setInterval(() => {
    t++;
    const speaking = t % 120 < 90;
    emit("level", { bands: speech(speaking), ms: 9000 + t * 50, quietMs: 0 });
    if (t % 8 === 0) emit("words", { said: "It's grey on grey. Nobody's gonna find it.", now: speaking ? line.slice(0, ((t % 120) / 8) | 0).join(" ") : "", takenBack: Math.floor(t / 120) });
    if (t % 240 === 60) emit("shutter");
  }, 50);
}
