import { ArrowLeft, Camera, Check, Copy, FileDown, FolderOpen, MessageSquarePlus, Mic, MoreHorizontal, Pause, PenLine, Play, RotateCcw, SquareTerminal, Trash2, Undo2 } from "lucide-react";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { Run, Say } from "./App";
import { clock, fileUrl, invoke, type Block, type Live, type Note, type Project, type Shot, type State } from "./api";
import { Annotator } from "./Annotator";
import { Orb } from "./Orb";
import { Confirm, Editable, Menu } from "./ui";
import "../site/words.js";

declare const quibbleWords: (root: HTMLElement, to: "marked" | "clean") => Promise<void>;

export function NoteView({ jump, st, note, live, run, toast, onBack, onDelete, onProject }: { jump: string | null; st: State; note: Note; live: Live; run: Run; toast: Say; onBack: () => void; onDelete: () => void; onProject: (p: Project) => void }) {
  const [asSaid, setAsSaid] = useState(false);
  // While the words are on the move, they are shown as single words; afterwards they can be edited again.
  const [turning, setTurning] = useState(false);
  const page = useRef<HTMLElement>(null);
  const turn = (said: boolean) => { if (said !== asSaid && !turning) setTurning(true); };
  useLayoutEffect(() => {
    if (!turning) return;
    const root = page.current!;
    root.dataset.v = asSaid ? "marked" : "clean";
    let off = false;
    quibbleWords(root, asSaid ? "clean" : "marked").then(() => { if (!off) { setAsSaid(!asSaid); setTurning(false); } });
    return () => { off = true; };
  }, [turning]);
  useEffect(() => { if (jump) document.getElementById("b-" + jump)?.scrollIntoView({ block: "center" }); }, [jump]);
  const apart = asSaid || turning;
  const [draw, setDraw] = useState<Shot | null>(null);
  const [writing, setWriting] = useState(false);
  const [busy, setBusy] = useState(false);
  const [sure, setSure] = useState(false);
  const [copied, setCopied] = useState(false);
  const [at, setAt] = useState<number | null>(null);
  const player = useRef<{ seek: (ms: number) => void }>(null);
  const project = st.projects.find((p) => p.id === note.project);
  const recording = live?.note === note.id;
  const spoken = note.blocks.some((b) => b.kind === "speech");
  const tidied = note.blocks.some((b) => (b.kind === "speech" && b.text !== b.raw) || (b.kind === "shot" && b.struck));
  // Pictures share the number the agent sees in the plan.
  const numbers = new Map(note.blocks.filter((b) => b.kind === "shot" && !b.struck).map((b, i) => [b.id, i + 1]));

  const copy = async () => {
    const t = await run<string>("agent_text", { id: note.id });
    if (t === undefined) return;
    await navigator.clipboard.writeText(t);
    setCopied(true);
    setTimeout(() => setCopied(false), 1800);
  };
  const claude = async () => {
    const r = await run<{ prompt: string; problem: string | null }>("send_claude", { id: note.id, folder: project?.folder ?? null });
    if (!r) return;
    await navigator.clipboard.writeText(r.prompt).catch(() => {});
    r.problem ? toast("error", r.problem) : toast("done", project?.folder ? `Opened in ${project.folder}` : "Opened. Set a code folder on the project to start there.");
  };
  const exportHtml = async () => {
    const { save } = await import("@tauri-apps/plugin-dialog");
    const to = await save({ title: "Export", defaultPath: await invoke<string>("export_name", { title: note.title }), filters: [{ name: "Web page", extensions: ["html"] }] });
    if (to) run("export_html", { id: note.id, to });
  };
  const again = async () => {
    setBusy(true);
    const r = await run<null>("retranscribe", { id: note.id });
    setBusy(false);
    if (r !== undefined) toast("done", "Transcribed again");
  };
  const edit = (b: Block, value: string) => run("edit_block", { note: note.id, block: b.id, value });
  const drop = (b: Block) => run("delete_block", { note: note.id, block: b.id });

  return (
    <div className="note">
      <header className="note-bar">
        <button className="ghost icon" aria-label="Back" title="Back" onClick={onBack}><ArrowLeft /></button>
        <select value={note.project ?? ""} aria-label="Project" onChange={(e) => run("move_notes", { ids: [note.id], project: e.target.value || null })}>
          <option value="">Inbox</option>{st.projects.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}
        </select>
        <span className="grow" />
        <button className="quiet" onClick={copy} title="Copy the words and picture paths, for Cursor, Codex or any agent">{copied ? <Check /> : <Copy />}{copied ? "Copied" : "Copy for agent"}</button>
        <button className="primary" onClick={claude}><SquareTerminal />Open in Claude Code</button>
        <Menu label="More" icon={<MoreHorizontal />}>
          <button onClick={exportHtml}><FileDown />Export as a web page</button>
          {project && <button onClick={() => onProject(project)}><FolderOpen />{project.folder ? "Change code folder" : "Set code folder"}</button>}
          {note.audio.length > 0 && !recording && <button disabled={busy} onClick={() => (note.blocks.some((b) => b.kind === "speech" && b.edited) ? setSure(true) : again())}><RotateCcw />Transcribe again</button>}
          <button onClick={onDelete} disabled={recording}><Trash2 />Delete note</button>
        </Menu>
      </header>

      <article className="doc" ref={page} data-v={turning ? undefined : asSaid ? "marked" : "clean"}>
        <Editable className="title" label="Title" value={note.title} onSave={(title) => run("rename_note", { id: note.id, title })} />
        <div className="doc-meta">
          <time>{new Date(note.created).toLocaleString([], { weekday: "long", day: "numeric", month: "long", hour: "numeric", minute: "2-digit" })}</time>
          {tidied && <div className="seg"><button aria-pressed={asSaid === turning} onClick={() => turn(false)}>Cleaned up</button><button aria-pressed={asSaid !== turning} onClick={() => turn(true)}>As I said it</button></div>}
        </div>
        {note.audio.length > 0 && !recording && <Player ref={player} st={st} note={note} onTime={setAt} />}
        {busy && <p className="notice small">Listening to the recording again…</p>}
        {!busy && !recording && !spoken && note.audio.length > 0 && <div className="notice small"><p>{st.model ? "No words were found in this recording." : "This recording isn't transcribed yet. It needs the speech model."}</p>{st.model && <button className="quiet" onClick={again}><RotateCcw />Listen again</button>}</div>}

        {note.blocks.map((b) => {
          if (b.kind === "speech") {
            if (b.struck && !apart) return null;
            const now = at !== null && at >= b.at && at < b.end;
            return (
              <div key={b.id} data-drop={b.struck || undefined} className={"block speech" + (now ? " now" : "")}>
                <button className="stamp" disabled={!note.audio.length || recording} title="Play from here" onClick={() => player.current?.seek(b.at)}>{clock(b.at)}</button>
                {apart ? <p className="raw"><Diff raw={b.raw} text={b.struck ? "" : b.text} /></p>
                  : <Editable label="What you said" value={b.text} multiline onSave={(v) => edit(b, v)} />}
                <Tools>{b.struck && <button className="ghost icon" title="Bring back" aria-label="Bring back" onClick={() => edit(b, b.raw)}><Undo2 /></button>}{b.edited && <button className="ghost icon" title="Back to what I said" aria-label="Back to what I said" onClick={() => run("revert_block", { note: note.id, block: b.id })}><RotateCcw /></button>}<button className="ghost icon" title="Remove" aria-label="Remove" onClick={() => drop(b)}><Trash2 /></button></Tools>
              </div>
            );
          }
          if (b.kind === "shot" && b.struck && !apart) return null;
          if (b.kind === "shot") return (
            <figure key={b.id} id={"b-" + b.id} data-drop={b.struck || undefined} className={"block" + (b.struck ? " struck" : "")}>
              <span className={"stamp" + (b.struck ? "" : " num")}>{numbers.get(b.id)}</span>
              <div>
                <button className="shot" onClick={() => setDraw(b)} aria-label={`Mark up picture ${numbers.get(b.id)}`}><img src={fileUrl(st.root, note.id, b.file)} width={b.width} height={b.height} alt={b.caption || `Screenshot ${numbers.get(b.id)}`} loading="lazy" /><span><PenLine />Mark up</span></button>
                <Editable className="caption" label="Caption" value={b.caption} placeholder="Add a caption" onSave={(v) => edit(b, v)} />
              </div>
              <Tools>{b.struck && <button className="ghost icon" title="Bring back" aria-label="Bring back" onClick={() => edit(b, b.caption)}><Undo2 /></button>}<button className="ghost icon" title="Remove" aria-label="Remove" onClick={() => drop(b)}><Trash2 /></button></Tools>
            </figure>
          );
          return (
            <div key={b.id} className="block typed"><span className="stamp"><PenLine /></span><Editable label="Your note" value={b.text} multiline onSave={(v) => (v ? edit(b, v) : drop(b))} /><Tools><button className="ghost icon" title="Remove" aria-label="Remove" onClick={() => drop(b)}><Trash2 /></button></Tools></div>
          );
        })}

        {recording && <div className="block listening"><span className="stamp" /><Orb muted={live!.muted} /></div>}
        {writing && <form className="block typed" onSubmit={(e) => e.preventDefault()}><span className="stamp"><PenLine /></span>
          <textarea autoFocus rows={2} placeholder="Type a detail. Enter adds it." aria-label="New text" onBlur={(e) => { const text = e.target.value.trim(); if (text) run("add_text", { note: note.id, text }); setWriting(false); }}
            onKeyDown={(e) => { if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); e.currentTarget.blur(); } if (e.key === "Escape") { e.currentTarget.value = ""; e.currentTarget.blur(); } }} /></form>}
        <footer className="add">
          {!recording && <button className="quiet" onClick={() => run("talk", { note: note.id, hide: false })} disabled={!!live}><Mic />Keep talking</button>}
          <button className="quiet" onClick={() => run("region", { note: note.id, hide: true })}><Camera />Add screenshot</button>
          <button className="quiet" onClick={() => setWriting(true)}><MessageSquarePlus />Add text</button>
        </footer>
      </article>
      {draw && <Annotator src={fileUrl(st.root, note.id, draw.file)} shot={draw} onClose={() => setDraw(null)} onSave={async (png) => { if ((await run("mark_shot", { note: note.id, block: draw.id, png })) !== undefined) setDraw(null); }} />}
      {sure && <Confirm title="Transcribe again?" body="You changed some of these words by hand. Those changes are replaced by what is heard in the recording." action="Transcribe again" onYes={again} onClose={() => setSure(false)} />}
    </div>
  );
}

const Tools = ({ children }: { children: React.ReactNode }) => <span className="tools">{children}</span>;

/** What was said word by word: those the clean-up dropped, those it put in, and those that stayed. */
function Diff({ raw, text }: { raw: string; text: string }) {
  const parts = useMemo(() => {
    const cut = (s: string) => s.split(/\s+/).filter(Boolean), a = cut(raw), b = cut(text), k = (w: string) => w.toLowerCase().replace(/[^\p{L}\p{N}']/gu, "");
    const t = Array.from({ length: a.length + 1 }, () => new Uint16Array(b.length + 1));
    for (let i = a.length - 1; i >= 0; i--) for (let j = b.length - 1; j >= 0; j--) t[i][j] = k(a[i]) === k(b[j]) ? t[i + 1][j + 1] + 1 : Math.max(t[i + 1][j], t[i][j + 1]);
    const out: { w: string; is: "" | " gone" | " new" }[] = [];
    let i = 0, j = 0;
    while (i < a.length || j < b.length) {
      if (i < a.length && j < b.length && k(a[i]) === k(b[j])) { out.push({ w: a[i++], is: "" }); j++; }
      else if (i < a.length && (j >= b.length || t[i + 1][j] >= t[i][j + 1])) out.push({ w: a[i++], is: " gone" });
      else out.push({ w: b[j++], is: " new" });
    }
    return out;
  }, [raw, text]);
  return <>{parts.map((p, i) => <span key={i} className={"w" + p.is}>{p.w} </span>)}</>;
}

function Player({ st, note, onTime, ref }: { st: State; note: Note; onTime: (ms: number | null) => void; ref: React.Ref<{ seek: (ms: number) => void }> }) {
  const audio = useRef<HTMLAudioElement>(null);
  const [part, setPart] = useState(0);
  const [playing, setPlaying] = useState(false);
  const [ms, setMs] = useState(0);
  const want = useRef<{ at: number; play: boolean } | null>(null);
  const total = Math.max(1, ...note.audio.map((a) => a.start + a.len));
  const cur = note.audio[Math.min(part, note.audio.length - 1)];
  const ready = () => {
    const a = audio.current!;
    if (!want.current) return;
    a.currentTime = want.current.at / 1000;
    if (want.current.play) a.play().catch(() => {});
    want.current = null;
  };
  const seek = (to: number, play = true) => {
    const i = Math.max(0, note.audio.findLastIndex((a) => a.start <= to));
    want.current = { at: to - note.audio[i].start, play };
    setMs(to);
    i === part ? ready() : setPart(i);
  };
  if (ref && typeof ref === "object") ref.current = { seek };
  // Follow the sound itself, so the highlighted sentence doesn't lag.
  useEffect(() => {
    if (!playing) return;
    let raf = 0;
    const tick = () => { const t = cur.start + audio.current!.currentTime * 1000; setMs(t); onTime(t); raf = requestAnimationFrame(tick); };
    tick();
    return () => cancelAnimationFrame(raf);
  }, [playing, cur, onTime]);
  return (
    <div className="player">
      <audio ref={audio} src={fileUrl(st.root, note.id, cur.file) || undefined} preload="metadata" onLoadedMetadata={ready} onPlay={() => setPlaying(true)} onPause={() => { setPlaying(false); onTime(null); }}
        onEnded={() => (part + 1 < note.audio.length ? seek(note.audio[part + 1].start) : (setMs(0), setPart(0), (want.current = null)))} />
      <button className="tool on" aria-label={playing ? "Pause" : "Play"} onClick={() => (playing ? audio.current!.pause() : seek(ms))}>{playing ? <Pause /> : <Play />}</button>
      <div className="track">
        {note.blocks.map((b) => b.kind === "speech" ? <i key={b.id} style={{ left: `${(b.at / total) * 100}%`, width: `${((b.end - b.at) / total) * 100}%` }} /> : b.kind === "shot" && !b.struck ? <b key={b.id} style={{ left: `${(b.at / total) * 100}%` }} /> : null)}
        <span style={{ left: `${(ms / total) * 100}%` }} />
        <input type="range" min={0} max={total} value={ms} aria-label="Position in the recording" aria-valuetext={clock(ms)} onChange={(e) => seek(+e.target.value, playing)} />
      </div>
      <time>{clock(ms)} / {clock(total)}</time>
    </div>
  );
}
