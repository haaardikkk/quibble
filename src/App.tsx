import { getCurrentWindow } from "@tauri-apps/api/window";
import { isTauri } from "@tauri-apps/api/core";
import { Camera, Check, FolderInput, Images, Inbox, Layers, Mic, Minus, MoreHorizontal, Plus, Search, Settings as Cog, Square, Trash2, X } from "lucide-react";
import { useCallback, useEffect, useMemo, useState, type DragEvent } from "react";
import { clock, COLORS, count, fileUrl, invoke, useEvent, useTheme, words, type Live, type Note, type Project, type State, type Shot } from "./api";
import { Library } from "./Library";
import { NoteView } from "./NoteView";
import { Mark, Orb, OrbLook } from "./Orb";
import { SettingsDialog } from "./Settings";
import { ModelCard, Welcome } from "./Welcome";
import { Confirm, Dialog, Keys, Menu } from "./ui";

type Toast = { id: number; kind: string; text: string };
export type Ask = { title: string; body: string; action: string; onYes: () => void };

export function App() {
  const [st, setSt] = useState<State>();
  const [live, setLive] = useState<Live>(null);
  const [place, setPlace] = useState<string | null>(null);
  const [open, setOpen] = useState<string | null>(null);
  const [library, setLibrary] = useState(false);
  const [jump, setJump] = useState<string | null>(null);
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [panel, setPanel] = useState<"settings" | "search" | null>(null);
  const [project, setProject] = useState<Partial<Project> | null>(null);
  const [ask, setAsk] = useState<Ask | null>(null);
  const [toasts, setToasts] = useState<Toast[]>([]);
  useTheme(st?.settings.theme);

  const load = useCallback(() => invoke<State>("state").then(setSt), []);
  useEffect(() => { load(); invoke<Live>("live").then(setLive); }, [load]);
  useEvent("changed", load);
  useEvent<Live>("live", setLive);
  useEvent<Note>("note", (n) => setSt((s) => s && { ...s, notes: s.notes.map((x) => (x.id === n.id ? n : x)) }));
  useEvent<string>("saved", setOpen);
  const toast = useCallback((kind: string, text: string) => {
    const id = Date.now() + Math.random();
    setToasts((t) => [...t.slice(-2), { id, kind, text }]);
    setTimeout(() => setToasts((t) => t.filter((x) => x.id !== id)), kind === "done" || kind === "info" ? Math.max(3500, text.length * 70) : 9000);
  }, []);
  useEvent<{ kind: string; text: string }>("toast", (t) => toast(t.kind, t.text));
  // Things that happened before this window was there.
  const news = useCallback(() => { invoke<string[]>("news").then((l) => l.forEach((t) => toast("note", t))); }, [toast]);
  useEffect(news, [news]);
  useEvent("news", news);
  /** Runs a command and shows what went wrong, if anything did. */
  const run = useCallback(<T,>(cmd: string, args?: Record<string, unknown>) => invoke<T>(cmd, args).catch((e) => { toast("error", String(e)); return undefined; }), [toast]);

  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") { e.preventDefault(); setPanel("search"); }
      if (e.ctrlKey && e.key === ",") setPanel("settings");
      if (e.key === "Escape" && !document.querySelector("dialog[open]")) setPicked(new Set());
    };
    addEventListener("keydown", k);
    return () => removeEventListener("keydown", k);
  }, []);

  const notes = useMemo(() => st?.notes.filter((n) => n.project === place) ?? [], [st, place]);
  if (!st) return null;
  const note = open ? st.notes.find((n) => n.id === open) : undefined;
  const here = st.projects.find((p) => p.id === place);
  const go = (p: string | null) => { setPlace(p); setOpen(null); setLibrary(false); setPicked(new Set()); };
  const move = (ids: string[], to: string | null) => {
    run("move_notes", { ids, project: to });
    setPicked(new Set());
    toast("done", `Moved ${count(ids.length, "note")} to ${st.projects.find((p) => p.id === to)?.name ?? "Inbox"}`);
  };
  const remove = (ids: string[]) => setAsk({
    title: `Delete ${count(ids.length, "note")}?`, body: "The words, pictures and recording go to the Recycle Bin.", action: "Delete",
    onYes: () => { run("delete_notes", { ids }); setPicked(new Set()); setOpen(null); },
  });
  const merge = (ids: string[]) => setAsk({
    title: `Merge ${count(ids.length, "note")} into one?`, body: "Everything is kept, in the order you said it. This can't be undone.", action: "Merge",
    onYes: async () => { const id = await run<string>("merge_notes", { ids }); setPicked(new Set()); if (id) setOpen(id); },
  });

  if (!st.settings.welcomed) return <OrbLook value={st.settings}><Titlebar /><Welcome st={st} run={run} toast={toast} /><Toasts list={toasts} /></OrbLook>;

  return (
    <OrbLook value={st.settings}>
      <Titlebar />
      <div className="shell">
        <nav className="side" aria-label="Projects">
          <button className="new" onClick={() => (live ? run("next_note", { typed: "" }) : run("save_settings", { settings: { ...st.settings, targetProject: place } }).then(() => run("talk", { note: null, hide: true })))} title={live ? "Save this and start a new note" : "Start talking"}><Plus />New note<Keys of={st.settings.talkShortcut} /></button>
          <button className="find" onClick={() => setPanel("search")}><Search />Search<Keys of="Ctrl+K" /></button>
          <Row name="Inbox" icon={<Inbox />} on={place === null && !note && !library} n={st.notes.filter((n) => !n.project).length} onClick={() => go(null)} onDrop={(i) => move(i, null)} />
          <Row name="Library" icon={<Images />} on={library && !note} n={st.notes.reduce((t, n) => t + n.blocks.filter((b) => b.kind === "shot" && !b.struck).length, 0)} onClick={() => { setLibrary(true); setOpen(null); setPicked(new Set()); }} onDrop={() => {}} />
          <div className="side-head"><span>Projects</span><button className="ghost icon" aria-label="New project" title="New project" onClick={() => setProject({ name: "", color: "sky" })}><Plus /></button></div>
          {[...st.projects].sort((a, b) => +b.pinned - +a.pinned || a.name.localeCompare(b.name)).map((p) => (
            <Row key={p.id} name={p.name} icon={<i className="dot" style={{ background: COLORS[p.color] }} />} on={place === p.id && !note && !library} n={st.notes.filter((n) => n.project === p.id).length} onClick={() => go(p.id)} onDrop={(i) => move(i, p.id)} />
          ))}
          {!st.projects.length && <p className="dim side-hint">Make a project for each thing you're building.</p>}
          <span className="grow" />
          {st.update && (st.updating || st.settings.skipVersion !== st.update.version) && <UpdateCard st={st} run={run} />}
          <button className="row" onClick={() => setPanel("settings")}><Cog />Settings</button>
        </nav>
        <main key={note?.id ?? (library ? "library" : place ?? "inbox")}>
          {note ? (
            <NoteView jump={jump} st={st} note={note} live={live} run={run} toast={toast} onBack={() => { setOpen(null); setJump(null); if (!library) setPlace(note.project); }} onDelete={() => remove([note.id])} onProject={(p) => setProject(p)} />
          ) : library ? <Library st={st} onOpen={(n, b) => { setJump(b); setOpen(n); }} /> : (
            <div className="board">
              <header className="board-head">
                <h1>{here?.name ?? "Inbox"}</h1>
                {here && <Menu label="Project options" icon={<MoreHorizontal />}>
                  <button onClick={() => setProject(here)}>Edit project</button>
                  <button onClick={() => run("save_project", { project: { ...here, pinned: !here.pinned } })}>{here.pinned ? "Unpin" : "Pin to top"}</button>
                  <button onClick={() => setAsk({ title: `Delete ${here.name}?`, body: "Its notes move to the Inbox.", action: "Delete project", onYes: () => { run("delete_project", { id: here.id }); go(null); } })}>Delete project</button>
                </Menu>}
              </header>
              {!st.model && <ModelCard run={run} st={st} />}
              <Composer st={st} live={live} place={place} run={run} />
              {notes.length ? <Days notes={notes} root={st.root} live={live} picked={picked} onOpen={setOpen} onPick={(id) => setPicked((s) => { const n = new Set(s); n.has(id) ? n.delete(id) : n.add(id); return n; })} onStack={(a, b) => merge([...new Set([...a, b])])} />
                : <div className="blank"><p>{here ? `Nothing in ${here.name} yet.` : "Nothing here yet."}</p><p className="dim">Open what you're building, press <Keys of={st.settings.talkShortcut} /> and talk. Your notes land here.</p></div>}
            </div>
          )}
        </main>
      </div>
      {picked.size > 0 && !note && (
        <div className="picked" role="toolbar" aria-label="Selected notes">
          <b>{picked.size} selected</b>
          <Menu label="Move to project" icon={<><FolderInput />Move</>}>
            <button onClick={() => move([...picked], null)}>Inbox</button>
            {st.projects.map((p) => <button key={p.id} onClick={() => move([...picked], p.id)}>{p.name}</button>)}
          </Menu>
          {picked.size > 1 && <button className="ghost" onClick={() => merge([...picked])}><Layers />Merge</button>}
          <button className="ghost" onClick={() => remove([...picked])}><Trash2 />Delete</button>
          <button className="ghost icon" aria-label="Clear selection" onClick={() => setPicked(new Set())}><X /></button>
        </div>
      )}
      {panel === "settings" && <SettingsDialog st={st} run={run} toast={toast} onClose={() => setPanel(null)} />}
      {panel === "search" && <Finder st={st} onClose={() => setPanel(null)} onOpen={(id) => { setPanel(null); setOpen(id); }} />}
      {project && <ProjectDialog project={project} run={run} onClose={() => setProject(null)} onMade={go} />}
      {ask && <Confirm {...ask} onClose={() => setAsk(null)} />}
      <Toasts list={toasts} />
    </OrbLook>
  );
}

/** Nothing installs until the user presses the button. */
function UpdateCard({ st, run }: { st: State; run: Run }) {
  const [p, setP] = useState({ done: 0, total: 1 });
  useEvent<{ done: number; total: number }>("updating", setP);
  const v = st.update!.version;
  if (st.updating) return <div className="update" role="status"><b>Getting {v}</b><progress max={p.total} value={p.done} aria-label="Download progress" /><small>Quibble restarts by itself.</small></div>;
  return (
    <div className="update"><b>Quibble {v} is ready</b>
      <div><button className="primary" onClick={() => run("install_update")}>{st.installed ? "Update" : "Get it"}</button><button className="ghost" onClick={() => run("save_settings", { settings: { ...st.settings, skipVersion: v } })}>Not now</button></div>
    </div>
  );
}

export type Run = <T>(cmd: string, args?: Record<string, unknown>) => Promise<T | undefined>;
export type Say = (kind: string, text: string) => void;

function Titlebar() {
  const w = isTauri() ? getCurrentWindow() : null;
  return (
    <header className="titlebar" data-tauri-drag-region>
      <span className="brand" data-tauri-drag-region><Mark size={19} />Quibble</span>
      <button aria-label="Minimize" onClick={() => w?.minimize()}><Minus /></button>
      <button aria-label="Maximize" onClick={() => w?.toggleMaximize()}><Square /></button>
      <button aria-label="Close" title="Close (shortcuts keep working; quit from the tray)" className="close" onClick={() => w?.close()}><X /></button>
    </header>
  );
}

const Toasts = ({ list }: { list: Toast[] }) => (
  <div className="toasts" role="status">{list.map((t) => <p key={t.id} className={t.kind}>{t.kind === "done" && <Check />}{t.text}</p>)}</div>
);

const dragged = (e: DragEvent) => { try { return JSON.parse(e.dataTransfer.getData("text/quibble")) as string[]; } catch { return []; } };
/** Makes something accept dropped notes. */
function useDrop(onDrop: (ids: string[]) => void) {
  const [over, setOver] = useState(false);
  return [over, {
    onDragOver: (e: DragEvent) => { if (e.dataTransfer.types.includes("text/quibble")) { e.preventDefault(); setOver(true); } },
    onDragLeave: () => setOver(false),
    onDrop: (e: DragEvent) => { e.preventDefault(); setOver(false); const ids = dragged(e); if (ids.length) onDrop(ids); },
  }] as const;
}

function Row({ name, icon, on, n, onClick, onDrop }: { name: string; icon: React.ReactNode; on: boolean; n: number; onClick: () => void; onDrop: (ids: string[]) => void }) {
  const [over, drop] = useDrop(onDrop);
  return <button className={"row" + (on ? " on" : "") + (over ? " over" : "")} aria-current={on ? "page" : undefined} onClick={onClick} {...drop}>{icon}<span className="cut">{name}</span>{n > 0 && <small>{n}</small>}</button>;
}

function Composer({ st, live, place, run }: { st: State; live: Live; place: string | null; run: Run }) {
  const aim = () => (st.settings.targetProject === place ? Promise.resolve() : run("save_settings", { settings: { ...st.settings, targetProject: place } }));
  return (
    <section className={"composer" + (live ? " live" : "")}>
      <Orb muted={!!live?.muted} />
      <div className="composer-row">
        <p>{live ? "Listening. Say what's off." : "Something's off? Say so."}</p>
        <button className="quiet" onClick={() => aim().then(() => run("region", { note: live?.note ?? null, hide: !live && st.settings.hideMain }))}><Camera />Screenshot<Keys of={st.settings.shotShortcut} /></button>
        {live ? <button className="primary" onClick={() => run("finish", { keep: true, typed: "" })}><Check />Save</button>
          : <button className="primary" onClick={() => aim().then(() => run("talk", { note: null, hide: true }))}><Mic />Start talking<Keys of={st.settings.talkShortcut} /></button>}
      </div>
    </section>
  );
}

const dayName = (iso: string) => {
  const d = new Date(iso), start = (x: Date) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const ago = Math.round((start(new Date()) - start(d)) / 864e5);
  const date = d.toLocaleDateString("en", { weekday: "long", day: "numeric", month: "long", ...(ago > 300 && { year: "numeric" }) });
  return ago === 0 ? "Today" : ago === 1 ? "Yesterday" : date;
};

function Days({ notes, ...rest }: { notes: Note[]; root: string; live: Live; picked: Set<string>; onOpen: (id: string) => void; onPick: (id: string) => void; onStack: (ids: string[], on: string) => void }) {
  const days: [string, Note[]][] = [];
  for (const n of notes) {
    const d = dayName(n.created);
    days.at(-1)?.[0] === d ? days.at(-1)![1].push(n) : days.push([d, [n]]);
  }
  return days.map(([d, list]) => (
    <section key={d} className="day"><h2>{d}</h2><div className="cards">{list.map((n) => <Card key={n.id} n={n} {...rest} />)}</div></section>
  ));
}

function Card({ n, root, live, picked, onOpen, onPick, onStack }: { n: Note; root: string; live: Live; picked: Set<string>; onOpen: (id: string) => void; onPick: (id: string) => void; onStack: (ids: string[], on: string) => void }) {
  const shots = n.blocks.filter((b): b is Shot => b.kind === "shot" && !b.struck);
  const on = picked.has(n.id);
  const [over, drop] = useDrop((ids) => ids.some((i) => i !== n.id) && onStack(ids, n.id));
  const text = words(n);
  const more = text.startsWith(n.title.replace("…", "")) ? text.slice(n.title.replace("…", "").length).replace(/^[.\s]+/, "") : text;
  return (
    <article className={"card" + (on ? " on" : "") + (over ? " over" : "") + (shots.length ? "" : " wordy")} draggable {...drop}
      onDragStart={(e) => { e.dataTransfer.setData("text/quibble", JSON.stringify(on ? [...picked] : [n.id])); e.dataTransfer.effectAllowed = "move"; }}>
      <button className="card-open" aria-label={`Open ${n.title}`} onClick={(e) => (e.ctrlKey || picked.size ? onPick(n.id) : onOpen(n.id))} />
      {shots.length > 0 && <div className="card-shots"><img src={fileUrl(root, n.id, shots[0].file)} alt="" loading="lazy" draggable={false} />{shots.length > 1 && <span>+{shots.length - 1}</span>}</div>}
      <h3>{n.title}</h3>
      {more && <p>{more}</p>}
      <footer>
        {live?.note === n.id ? <b className="rec">Recording</b> : <time>{new Date(n.created).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" })}</time>}
        {n.duration > 0 && <span>{clock(n.duration)}</span>}
      </footer>
      <button className="tick" role="checkbox" aria-checked={on} aria-label={`Select ${n.title}`} onClick={() => onPick(n.id)}><Check /></button>
    </article>
  );
}

function Finder({ st, onClose, onOpen }: { st: State; onClose: () => void; onOpen: (id: string) => void }) {
  const [q, setQ] = useState("");
  const [at, setAt] = useState(0);
  const hits = useMemo(() => {
    const k = q.trim().toLowerCase();
    if (!k) return st.notes.slice(0, 7).map((n) => ({ n, from: 0, text: "" }));
    return st.notes.flatMap((n) => {
      const all = [words(n), ...n.blocks.flatMap((b) => (b.kind === "shot" && !b.struck && b.caption ? [b.caption] : []))].join(" · ");
      const i = all.toLowerCase().indexOf(k), t = n.title.toLowerCase().includes(k);
      if (i < 0 && !t) return [];
      const from = Math.max(0, i - 36);
      return [{ n, from: t ? 0 : 1, text: i < 0 ? "" : (from ? "…" : "") + all.slice(from, i + k.length + 80) }];
    }).sort((a, b) => a.from - b.from).slice(0, 30);
  }, [q, st.notes]);
  const mark = (t: string) => {
    const i = q.trim() ? t.toLowerCase().indexOf(q.trim().toLowerCase()) : -1, e = i + q.trim().length;
    return i < 0 ? t : <>{t.slice(0, i)}<mark>{t.slice(i, e)}</mark>{t.slice(e)}</>;
  };
  return (
    <Dialog title="Search" onClose={onClose} className="finder">
      <input autoFocus value={q} placeholder="Search every note and every word in it" aria-label="Search" onChange={(e) => { setQ(e.target.value); setAt(0); }}
        onKeyDown={(e) => {
          if (e.key === "ArrowDown") { e.preventDefault(); setAt((a) => Math.min(a + 1, hits.length - 1)); }
          if (e.key === "ArrowUp") { e.preventDefault(); setAt((a) => Math.max(a - 1, 0)); }
          if (e.key === "Enter" && hits[at]) onOpen(hits[at].n.id);
        }} />
      <div className="hits">
        {hits.map(({ n, text }, i) => (
          <button key={n.id} className={i === at ? "on" : ""} ref={(el) => { if (i === at) el?.scrollIntoView({ block: "nearest" }); }} onPointerMove={() => setAt(i)} onClick={() => onOpen(n.id)}>
            <b>{mark(n.title)}</b><small>{st.projects.find((p) => p.id === n.project)?.name ?? "Inbox"}, {dayName(n.created)}</small>{text && <span>{mark(text)}</span>}
          </button>
        ))}
        {!hits.length && <p className="dim">No note mentions "{q}".</p>}
      </div>
    </Dialog>
  );
}

function ProjectDialog({ project, run, onClose, onMade }: { project: Partial<Project>; run: Run; onClose: () => void; onMade: (id: string) => void }) {
  const [p, setP] = useState({ id: "", name: "", color: "", pinned: false, folder: null as string | null, created: "", ...project });
  const pickFolder = async () => {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const f = await open({ directory: true, title: "The project's code folder" });
    if (typeof f === "string") setP({ ...p, folder: f });
  };
  return (
    <Dialog title={p.id ? "Edit project" : "New project"} onClose={onClose} className="small">
      <form onSubmit={async (e) => { e.preventDefault(); if (!p.name.trim()) return; const made = await run<Project>("save_project", { project: p }); onClose(); if (!p.id && made) onMade(made.id); }}>
        <label className="field">Name<input autoFocus value={p.name} maxLength={80} placeholder="What are you building?" onChange={(e) => setP({ ...p, name: e.target.value })} /></label>
        <fieldset className="colors"><legend>Colour</legend>{Object.entries(COLORS).map(([k, c]) => <label key={k} style={{ background: c }} title={k || "grey"}><input type="radio" name="c" aria-label={k || "grey"} checked={p.color === k} onChange={() => setP({ ...p, color: k })} /></label>)}</fieldset>
        <div className="field">Code folder
          <div className="folder"><span className={"cut" + (p.folder ? "" : " dim")} title={p.folder ?? ""}>{p.folder ?? "Not set"}</span>{p.folder && <button type="button" className="ghost" onClick={() => setP({ ...p, folder: null })}>Clear</button>}<button type="button" className="quiet" onClick={pickFolder}>Choose</button></div>
          <small className="dim">Claude Code opens here when you hand it a note.</small>
        </div>
        <footer><button type="button" className="quiet" onClick={onClose}>Cancel</button><button className="primary" disabled={!p.name.trim()}>{p.id ? "Save" : "Create project"}</button></footer>
      </form>
    </Dialog>
  );
}
