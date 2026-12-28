import { Camera, Mic, MicOff, PenLine, Plus, Trash2, Undo2, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { clock, count, invoke, keys, useEvent, useTheme, type Live, type Note, type State } from "./api";
import { Orb, OrbLook, Ring } from "./Orb";

/** The little window that floats over whatever is being talked about. */
export function Bar() {
  const [st, setSt] = useState<State>();
  const [live, setLive] = useState<Live>(null);
  const [words, setWords] = useState({ said: "", now: "" });
  // A short "Screenshot added" or "Scratched" in place of the words.
  const [cue, setCue] = useState<"shot" | "back" | null>(null);
  const [near, setNear] = useState(false);
  const [beat, setBeat] = useState(0);
  const [shots, setShots] = useState(0);
  const [ms, setMs] = useState(0);
  const [typed, setTyped] = useState("");
  const typedNow = useRef("");
  typedNow.current = typed;
  const over = useRef(false);
  const wait = useRef(0), cueEnds = useRef(0), backs = useRef(0);
  const say = (c: "shot" | "back") => { setCue(c); setBeat((b) => b + 1); clearTimeout(cueEnds.current); cueEnds.current = window.setTimeout(() => setCue(null), 1400); };
  const small = !!live?.small && !near && !typed && !live.trouble;
  // The window makes room before the bar opens, and closes around the shape once the bar is back in it.
  const [slim, setSlim] = useState(true);
  useEffect(() => {
    if (!live) return;
    if (!small) { invoke("bar_size", { small }).then(() => setSlim(false)); return; }
    setSlim(true);
    const t = setTimeout(() => invoke("bar_size", { small }), 460);
    return () => clearTimeout(t);
  }, [small, live?.note]);
  const hover = (on: boolean, ms = 500) => {
    clearTimeout(wait.current);
    const go = () => {
      // Someone typing or picking a project is still using it, wherever the pointer is.
      const busy = document.hasFocus() && !!document.activeElement?.matches("input, select");
      if (on || (!busy && !over.current)) setNear(on);
    };
    wait.current = window.setTimeout(go, on ? 70 : ms);
  };
  const point = (on: boolean) => { if (on !== over.current) { over.current = on; hover(on); } };
  // The window lets clicks beside the shape through, so the app watches the pointer and tells.
  useEvent<boolean>("over", point);
  useEffect(() => {
    const away = () => { if (!over.current) hover(false); };
    addEventListener("blur", away);
    return () => removeEventListener("blur", away);
  }, []);
  // It floats over anything, so it is always the dark steel.
  useTheme("dark");
  const load = () => invoke<State>("state").then(setSt);
  useEffect(() => { load(); invoke<Live>("live").then(setLive); }, []);
  useEvent("changed", load);
  useEvent<Live>("live", (l) => {
    if (!l || l.note !== live?.note) { setTyped(""); setWords({ said: "", now: "" }); setShots(0); setCue(null); backs.current = 0; clearTimeout(wait.current); setNear(false); setSlim(true); }
    if (l) setMs(l.ms);
    setLive(l);
  });
  useEvent<{ said: string; now: string; takenBack: number }>("words", (w) => {
    setWords(w);
    if (w.takenBack > backs.current) { backs.current = w.takenBack; say("back"); }
  });
  useEvent("shutter", () => say("shot"));
  useEvent<{ ms: number }>("level", (l) => setMs(l.ms));
  useEvent<Note>("note", (n) => {
    if (n.id !== live?.note) return;
    setShots(n.blocks.filter((b) => b.kind === "shot" && !b.struck).length);
  });
  const finish = (keep: boolean) => invoke("finish", { keep, typed: typedNow.current });
  useEvent("save-now", () => finish(true));
  useEvent("next-now", () => invoke("next_note", { typed: typedNow.current }));

  if (!st) return null;
  const note = st.notes.find((n) => n.id === live?.note);
  const muted = !!live?.muted || !live?.listening;
  return (
    <OrbLook value={st.settings}><div className={"bar-room" + (slim ? " slim" : "")} key={live?.note}>
      <div className="bar" onMouseEnter={() => point(true)} onMouseLeave={() => point(false)}>
        <form className="bar-in" inert={slim} onSubmit={(e) => { e.preventDefault(); finish(true); }}>
          <div className="bar-side">
            <p className={"bar-words" + (!cue && words.said.length + words.now.length > 32 ? " long" : "")} data-tauri-drag-region aria-live="polite">
              {live?.trouble ? <span title={live.trouble}>{live.trouble}</span>
                : cue ? <span className="cue">{cue === "shot" ? <><Camera />Screenshot added</> : <><Undo2 />Scratched</>}</span>
                : <span>{(words.said || words.now) && !live?.pen ? <>{words.said} <b>{words.now}</b></> : live?.pen ? "Drag a box, then say \"take a screenshot\"." : muted ? "Mic is off. Type, or take a screenshot." : "Point at it and say what's off."}</span>}
            </p>
            <div className="bar-row">
              <input value={typed} onChange={(e) => setTyped(e.target.value)} placeholder="Type a detail" aria-label="Type a detail" />
              <select value={note?.project ?? ""} aria-label="Project" onChange={(e) => {
                const p = e.target.value || null;
                invoke("move_notes", { ids: [live?.note], project: p });
                invoke("save_settings", { settings: { ...st.settings, targetProject: p } });
              }}>
                <option value="">Inbox</option>
                {st.projects.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}
              </select>
            </div>
          </div>
          <div data-tauri-drag-region />
          <div className="bar-side">
            <div className="bar-corner" data-tauri-drag-region>
              <span className="bar-time">{clock(ms)}</span>
              <button type="button" title="Save this and start a new note" aria-label="Save this and start a new note" onClick={() => invoke("next_note", { typed: typedNow.current })}><Plus /></button>
              <button type="button" title="Throw this note away" aria-label="Throw this note away" onClick={() => finish(false)}><Trash2 /></button>
              <button type="button" className="bar-close" title="Close and save the note" aria-label="Close and save the note" onClick={() => finish(true)}><X /></button>
            </div>
            <div className="bar-row">
              <button type="button" className={"tool" + (muted ? "" : " on")} disabled={!live?.listening} title={muted ? "Turn the mic on" : "Turn the mic off"} aria-label={muted ? "Turn the mic on" : "Turn the mic off"} onClick={() => invoke("mute", { on: !live?.muted })}>
                {muted ? <MicOff /> : <Mic />}
              </button>
              <button type="button" className="tool" title={`Take a screenshot (${st.settings.shotShortcut})`} aria-label="Take a screenshot" onClick={() => invoke("region", { note: live?.note, hide: false })}>
                <Camera />{shots > 0 && <b title={count(shots, "screenshot")}>{shots}</b>}
              </button>
              <button type="button" className={"tool" + (live?.pen ? " on" : "")} aria-pressed={!!live?.pen} title={`Draw a box on the screen: say "draw a box", or press ${st.settings.penShortcut}. It's in your next screenshot.`} aria-label="Draw a box on the screen" onClick={() => invoke("pen")}><PenLine /></button>
              <button className="primary" title={`Save (Enter, or ${keys(st.settings.talkShortcut).join("+")})`}>Save</button>
            </div>
          </div>
        </form>
      </div>
      <div className="ball">{live && <Orb muted={muted} beat={beat} />}{slim && (cue ? <span>{cue === "shot" ? <Camera /> : <Undo2 />}</span> : live && muted && <span><MicOff /></span>)}</div>
      {live && st.settings.orbGlow && <Ring radius={42} muted={muted} />}
    </div></OrbLook>
  );
}
