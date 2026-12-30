import { Check, Coffee, Plus, X } from "lucide-react";
import { useEffect, useState } from "react";
import type { Run, Say } from "./App";
import { count, invoke, useEvent, type State } from "./api";
import { Dialog, Keys } from "./ui";
import { ModelButton } from "./Welcome";
import { BLENDS, Orb, Ring, SHAPES } from "./Orb";

export function MicSelect({ value, onChange }: { value: string | null; onChange: (v: string | null) => void }) {
  const [mics, setMics] = useState<string[]>([]);
  useEffect(() => { invoke<string[]>("microphones").then(setMics); }, []);
  return (
    <select value={value ?? ""} aria-label="Microphone" onChange={(e) => onChange(e.target.value || null)}>
      <option value="">Windows default</option>
      {[...new Set([...mics, ...(value ? [value] : [])])].map((m) => <option key={m} value={m}>{m}{mics.length && !mics.includes(m) ? " (not connected)" : ""}</option>)}
    </select>
  );
}

const Switch = ({ on, onChange, title, note }: { on: boolean; onChange: (v: boolean) => void; title: string; note?: string }) => (
  <label className="setting"><span><b>{title}</b>{note && <small>{note}</small>}</span><input type="checkbox" role="switch" checked={on} onChange={(e) => onChange(e.target.checked)} /></label>
);

function Shortcut({ value, onChange, title, taken }: { value: string; onChange: (v: string) => void; title: string; taken: boolean }) {
  const [listening, setListening] = useState(false);
  const [hint, setHint] = useState("");
  return (
    <div className="setting"><span><b>{title}</b>{(hint || taken) && <small className="bad">{hint || "Another app is using this one. Pick a different shortcut."}</small>}</span>
      <button className={"quiet shortcut" + (listening ? " on" : "")} onClick={() => setListening(true)} onBlur={() => { setListening(false); setHint(""); }}
        onKeyDown={(e) => {
          if (!listening || e.key === "Tab") return;
          e.preventDefault();
          e.stopPropagation();
          if (e.key === "Escape") return setListening(false);
          const m = /^(?:Key([A-Z])|Digit(\d)|(F\d+)|(Space))$/.exec(e.code);
          if (!m) return;
          const mods = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Super"].filter(Boolean) as string[];
          if (!mods.some((x) => x !== "Shift")) return setHint("Add Ctrl or Alt.");
          onChange([...mods, m[1] ?? m[2] ?? m[3] ?? m[4]].join("+"));
          setHint("");
          setListening(false);
        }}>{listening ? "Press the keys" : <Keys of={value} />}</button>
    </div>
  );
}

const TABS = ["General", "Look", "Speech", "Models", "Shortcuts", "Your notes", "About"] as const;

const INKS = [["", "Steel"], ["#ff6d4f", "Red pencil"], ["#f2b84b", "Brass"], ["#62d39a", "Green"], ["#5cc3ee", "Sky"], ["#a48bff", "Violet"], ["#ff7eb6", "Pink"]];

/** Everything about the shape of dots, with one that acts out a voice to try it on. */
function LookTab({ s, set }: { s: State["settings"]; set: (v: Partial<State["settings"]>) => void }) {
  const Slide = ({ title, k, min, max, ends }: { title: string; k: "orbDots" | "orbSize" | "orbMove"; min: number; max: number; ends: [string, string] }) => (
    <label className="setting"><span><b>{title}</b></span><span className="slide"><small>{ends[0]}</small><input type="range" min={min} max={max} step={5} value={s[k]} onChange={(e) => set({ [k]: +e.target.value })} /><small>{ends[1]}</small></span></label>
  );
  const own = ![...INKS, ...BLENDS].some(([c]) => c === s.orbColor), ends = (s.orbColor || "#eef1f3").split(",");
  const swatch = ([c, name]: string[]) => <button key={name} aria-pressed={s.orbColor === c} aria-label={name} title={name} style={{ background: c.includes(",") ? `linear-gradient(160deg, ${c})` : c || "linear-gradient(135deg, #f4f6f7, #59616a)" }} onClick={() => set({ orbColor: c })} />;
  const flow = s.ringColors.split(","), pour = (c: string[]) => set({ ringColors: c.join() });
  const mix = (a: string, b: string) => set({ orbColor: a === b ? a : `${a},${b}` });
  return <>
    <div className="try"><div className="try-ball"><Orb acting /></div>{s.orbGlow && <Ring radius={72} />}</div>
    <div className="shapes">{SHAPES.map(([k, name]) => <button key={k} aria-pressed={s.orbShape === k} onClick={() => set({ orbShape: k })}><Orb shape={k} />{name}</button>)}</div>
    <div className="setting"><span><b>Colour</b></span><div className="inks">{INKS.map(swatch)}</div></div>
    <div className="setting"><span><b>Gradient</b></span><div className="inks">{BLENDS.map(swatch)}</div></div>
    <div className="setting"><span><b>Your own</b><small>Pick the top and the bottom.</small></span><div className={"inks" + (own ? " mine" : "")}>
      <label style={{ background: ends[0] }}><input type="color" aria-label="Top colour" value={ends[0]} onChange={(e) => mix(e.target.value, ends.at(-1)!)} /></label>
      <label style={{ background: ends.at(-1) }}><input type="color" aria-label="Bottom colour" value={ends.at(-1)} onChange={(e) => mix(ends[0], e.target.value)} /></label></div></div>
    <Switch title="Outline" note="A thin line around the circle. It moves faster when you talk." on={s.orbGlow} onChange={(orbGlow) => set({ orbGlow })} />
    {s.orbGlow && <div className="setting"><span><b>Outline colour</b><small>{s.ring === "solid" ? "Pick any colour." : "Up to four, flowing into each other. Click one to change it."}</small></span><div className="outline">
      <div className="seg">{([["solid", "Solid"], ["flow", "Gradient"]] as const).map(([k, name]) => <button key={k} aria-pressed={s.ring === k} onClick={() => set({ ring: k })}>{name}</button>)}</div>
      <div className="inks">{s.ring === "solid" ? <label style={{ background: s.ringSolid }}><input type="color" aria-label="Outline colour" value={s.ringSolid} onChange={(e) => set({ ringSolid: e.target.value })} /></label> : <>
        {flow.map((c, i) => <span className="ink" key={i}><label style={{ background: c }}><input type="color" aria-label={`Colour ${i + 1}`} value={c} onChange={(e) => pour(flow.map((x, j) => (j === i ? e.target.value : x)))} /></label>
          {flow.length > 2 && <button aria-label={`Remove colour ${i + 1}`} title="Remove" onClick={() => pour(flow.filter((_, j) => j !== i))}><X /></button>}</span>)}
        {flow.length < 4 && <button className="more" aria-label="Add a colour" title="Add a colour" onClick={() => pour([...flow, ["#ffd23f", "#ff54b2", "#ffffff", "#3bd6ff"].find((c) => !flow.includes(c))!])}><Plus /></button>}</>}</div></div></div>}
    {Slide({ title: "Number of dots", k: "orbDots", min: 25, max: 200, ends: ["Few", "Many"] })}
    {Slide({ title: "Size of the dots", k: "orbSize", min: 50, max: 200, ends: ["Fine", "Bold"] })}
    {Slide({ title: "How much it moves", k: "orbMove", min: 25, max: 175, ends: ["Calm", "Lively"] })}
    <button className="quiet" onClick={() => set({ orbShape: "sphere", orbColor: "", orbGlow: true, ring: "flow", ringSolid: "#ffffff", ringColors: "#2fd673,#3b7cff,#ff4a4a", orbDots: 100, orbSize: 100, orbMove: 100 })}>Back to how it was</button>
  </>;
}

const MODELS = [
  { id: "english", name: "English", note: "Parakeet v2. The fastest and most exact one. Quibble always keeps it." },
  { id: "europe", name: "English and 24 European languages", note: "Parakeet Ultra. Just as fast. German, French, Spanish, Italian, Portuguese, Dutch, Polish, Russian, Ukrainian, Swedish, Greek and more, recognised by themselves." },
  { id: "world", name: "Hindi and about 100 languages", note: "Whisper Turbo. Also Tamil, Bengali, Urdu, Arabic, Chinese, Japanese and Korean. Slower: words appear a few seconds after each sentence, and it needs about 2 GB of memory." },
];
const TONGUES = "af sq am ar hy as az ba eu be bn bs br bg ca zh hr cs da nl en et fo fi fr gl ka de el gu ht ha haw he hi hu is id it ja jw kn kk km ko lo la lv ln lt lb mk mg ms ml mt mi mr mn my ne no nn oc ps fa pl pt pa ro ru sa sr sn sd si sk sl so es su sw sv tl tg ta tt te th bo tr tk uk ur uz vi cy yi yo".split(" ");
const tongue = new Intl.DisplayNames(["en"], { type: "language" });
const LANGUAGES = TONGUES.map((c) => [c, tongue.of(c === "jw" ? "jv" : c) ?? c]).sort((a, b) => a[1].localeCompare(b[1]));

const SPOKEN = [["Take a screenshot", "Add the screen as a picture"], ["Draw a box", "Mark something with the mouse"], ["Scratch that", "Take back the last sentence"], ["Delete the last word", "Take back one word"], ["Delete the last screenshot", "Take back a picture"], ["Start a new note", "Save this one and go on"], ["Stop the recording", "Save and finish"]];

function ModelsTab({ st, run, set }: { st: State; run: Run; set: (v: Partial<State["settings"]>) => void }) {
  const s = st.settings, ready = (id: string) => !!st.models.find((m) => m.id === id)?.ready, on = ready(s.speechModel) ? s.speechModel : "english";
  return <>
    <p className="dim">What you say is written down by one of these. They run on this PC, offline and free.</p>
    {MODELS.map((m) => <div key={m.id} className="setting model"><span><b>{m.name}</b><small>{m.note}</small></span>
      <div className="model-do">{!ready(m.id) ? <ModelButton run={run} st={st} id={m.id} quiet label={`Download, ${st.models.find((x) => x.id === m.id)?.mb} MB`} /> : on === m.id ? <span className="ok"><Check />In use</span> : <button className="quiet" onClick={() => set({ speechModel: m.id })}>Use</button>}
        {ready(m.id) && m.id !== "english" && <button className="ghost" onClick={() => run("remove_model", { id: m.id })}>Remove</button>}</div></div>)}
    {on === "world" && <label className="setting"><span><b>Language I speak</b><small>Picking it helps with short sentences.</small></span><select value={s.speechLanguage} onChange={(e) => set({ speechLanguage: e.target.value })}><option value="">Recognise it by itself</option>{LANGUAGES.map(([c, name]) => <option key={c} value={c}>{name}</option>)}</select></label>}
    {on !== "english" && <p className="dim">Spoken commands like "take a screenshot" and "scratch that" work in English. The shortcuts and buttons work in any language.</p>}
  </>;
}

export function SettingsDialog({ st, run, toast, onClose }: { st: State; run: Run; toast: Say; onClose: () => void }) {
  const [tab, setTab] = useState<(typeof TABS)[number]>("General");
  const [word, setWord] = useState("");
  const [busy, setBusy] = useState(false);
  const s = st.settings;
  const using = MODELS.find((m) => m.id === s.speechModel && st.models.some((x) => x.id === m.id && x.ready)) ?? MODELS[0];
  const [got, setGot] = useState({ done: 0, total: 0 });
  useEvent<{ done: number; total: number }>("updating", setGot);
  // One press: look, and if there is something new, install it and start again.
  const update = async () => {
    setBusy(true);
    const found = st.update ? true : await run<boolean>("check_updates");
    if (found === false) toast("done", "You have the latest version");
    if (found) await run("install_update");
    setBusy(false);
  };
  const set = (v: Partial<State["settings"]>) => run("save_settings", { settings: { ...s, ...v } });
  return (
    <Dialog title="Settings" onClose={onClose} className="settings">
      <div className="settings-in">
        <nav>{TABS.map((t) => <button key={t} className={"row" + (t === tab ? " on" : "")} aria-current={t === tab} onClick={() => setTab(t)}>{t}</button>)}</nav>
        <div className="settings-body">
          {tab === "General" && <>
            <div className="setting"><span><b>Appearance</b></span><div className="seg">{(["system", "light", "dark"] as const).map((t) => <button key={t} aria-pressed={s.theme === t} onClick={() => set({ theme: t })}>{t[0].toUpperCase() + t.slice(1)}</button>)}</div></div>
            <Switch title="Get out of the way" note="Minimize this window when a capture starts from it." on={s.hideMain} onChange={(hideMain) => set({ hideMain })} />
            <Switch title="Shrink the capture bar into its shape" note="It moves with your voice. Point at it for the words and buttons." on={s.smallBar} onChange={(smallBar) => set({ smallBar })} />
            <div className="setting"><span><b>Save by itself when I go quiet</b><small>So a forgotten microphone never stays on.</small></span>
              <select aria-label="Save by itself when I go quiet" value={s.quietStopSecs} onChange={(e) => set({ quietStopSecs: +e.target.value })}><option value={30}>After 30 seconds</option><option value={60}>After 1 minute</option><option value={180}>After 3 minutes</option><option value={0}>Never</option></select></div>
          </>}
          {tab === "Look" && <LookTab s={s} set={set} />}
          {tab === "Speech" && <>
            <div className="setting"><span><b>Speech model</b><small>{st.model ? `${using.name}. Runs on this PC, offline.` : "Not installed. 482 MB, downloaded once."}</small></span>{st.model ? <button className="quiet" onClick={() => setTab("Models")}>Languages</button> : <ModelButton run={run} st={st} />}</div>
            <div className="setting"><span><b>Microphone</b></span><MicSelect value={s.microphone} onChange={(microphone) => set({ microphone })} /></div>
            <Switch title="Clean up what I say" note={'Drops "um" and repeats in English. Say "scratch that" to take back your last sentence. The original words are always kept.'} on={s.cleanUp} onChange={(cleanUp) => set({ cleanUp })} />
            <Switch title="Cut out silences" note="Saved recordings hold only the parts where you talk." on={s.cutSilence} onChange={(cutSilence) => set({ cutSilence })} />
            <Switch title={'Take a picture when I say "this"'} note={'"This button", "right here", "that chart": the screen at that moment, with a ring around the pointer. "Take a screenshot" always works.'} on={s.autoShots} onChange={(autoShots) => set({ autoShots })} />
            <div className="setting tall"><span><b>Names and jargon</b><small>Spelled your way when they're heard, even as "super base".</small></span>
              <div className="words">{s.vocabulary.map((w) => <span key={w}>{w}<button aria-label={`Remove ${w}`} onClick={() => set({ vocabulary: s.vocabulary.filter((x) => x !== w) })}><X /></button></span>)}
                <form onSubmit={(e) => { e.preventDefault(); const w = word.trim(); if (w && !s.vocabulary.includes(w)) set({ vocabulary: [...s.vocabulary, w] }); setWord(""); }}><input value={word} placeholder="Add a word" aria-label="Add a word" onChange={(e) => setWord(e.target.value)} /></form></div></div>
          </>}
          {tab === "Models" && <ModelsTab st={st} run={run} set={set} />}
          {tab === "Shortcuts" && <>
            <Shortcut title="Start talking, and save" value={s.talkShortcut} taken={st.shortcutTrouble.includes(s.talkShortcut)} onChange={(talkShortcut) => [s.shotShortcut, s.penShortcut].includes(talkShortcut) ? toast("error", "That shortcut is already used here.") : set({ talkShortcut })} />
            <Shortcut title="Take a screenshot" value={s.shotShortcut} taken={st.shortcutTrouble.includes(s.shotShortcut)} onChange={(shotShortcut) => [s.talkShortcut, s.penShortcut].includes(shotShortcut) ? toast("error", "That shortcut is already used here.") : set({ shotShortcut })} />
            <Shortcut title="Draw a box on the screen" value={s.penShortcut} taken={st.shortcutTrouble.includes(s.penShortcut)} onChange={(penShortcut) => [s.talkShortcut, s.shotShortcut].includes(penShortcut) ? toast("error", "That shortcut is already used here.") : set({ penShortcut })} />
            <p className="dim">They work in every app while Quibble is running, even with this window closed. Quit from the icon by the clock.</p>
            <h3 className="spoken-title">Or say it while you talk</h3>
            <dl className="spoken">{SPOKEN.map(([say, does]) => <div key={say}><dt>"{say}"</dt><dd>{does}</dd></div>)}</dl>
            <p className="dim">Close is good enough: "make a box" or "grab a screenshot" work too. Pause for a moment after it.</p>
          </>}
          {tab === "Your notes" && <>
            <div className="setting"><span><b>Where they live</b><small className="path">{st.root}</small></span><button className="quiet" onClick={() => run("open_data_folder")}>Open folder</button></div>
            {st.oldNotes > 0 && <div className="setting"><span><b>Notes from the old app</b><small>Copies {count(st.oldNotes, "note")} and listens to the recordings again. Ones already here are skipped.</small></span>
              <button className="quiet" disabled={busy || !st.model} onClick={async () => { setBusy(true); const n = await run<number>("import_old"); setBusy(false); if (n !== undefined) toast("done", n ? `Brought over ${count(n, "note")}` : "They're all here already"); }}>{busy ? "Listening again…" : "Bring over"}</button></div>}
          </>}
          {tab === "About" && <div className="about">
            <div className="setting"><span><b>Version {st.version}</b>{st.updating ? <small>{got.total ? `Downloading, ${Math.round((got.done / got.total) * 100)}%.` : "Downloading."} Quibble restarts by itself.</small> : st.update && <small>{st.update.version} is out.</small>}</span>
              {st.updatesOn && <button className="primary" disabled={busy || st.updating} onClick={update}>{st.updating ? "Updating…" : busy ? "Checking…" : st.update ? (st.installed ? "Update now" : "Get it") : "Check for updates"}</button>}</div>
            {st.updatesOn && <>
              <Switch title="Look for updates by itself" note="Twice a day. Quibble tells you when there is a new version." on={s.checkUpdates} onChange={(checkUpdates) => set({ checkUpdates, ...(!checkUpdates && { autoUpdate: false }) })} />
              {st.installed && <Switch title="Install them by itself too" note="In the background, never while you're recording. Quibble restarts for a second." on={s.autoUpdate} onChange={(autoUpdate) => set({ autoUpdate, ...(autoUpdate && { checkUpdates: true }) })} />}
            </>}
            <div className="setting"><span><b>Made by one person</b><small>Quibble is free and stays free. If it saves you time, a coffee keeps it going.</small></span><button className="quiet coffee" onClick={() => run("open_coffee")}><Coffee />Buy me a coffee</button></div>
            <p className="after">Point at what's off, say it out loud, hand your coding agent the plan.</p>
            <p className="dim">Recording, transcription and clean-up happen on this PC. There is no account, no API key and no tracking. The internet is used to download speech models once{st.updatesOn ? ", and to look for updates" : ""}.</p>
            <p className="dim">Speech: NVIDIA Parakeet TDT 0.6B v2 and Ultra (CC BY 4.0) and OpenAI Whisper Turbo (MIT), run by sherpa-onnx (Apache 2.0), with Silero VAD (MIT).</p>
          </div>}
        </div>
      </div>
    </Dialog>
  );
}
