import { Check, Download } from "lucide-react";
import { useState } from "react";
import type { Run, Say } from "./App";
import { count, useEvent, type State } from "./api";
import { MicSelect } from "./Settings";
import { Orb } from "./Orb";
import { Keys } from "./ui";

type Step = { id: string; step: string; done?: number; total?: number; error?: string };

/** Fetches a speech model and shows how far it is. */
export function ModelButton({ run, st, id = "english", label = "Download speech model", quiet }: { run: Run; st: State; id?: string; label?: string; quiet?: boolean }) {
  const [s, setS] = useState<Step | null>(null);
  useEvent<Step>("model", (v) => v.id === id && setS(v));
  if (st.downloading === id) {
    const part = (s?.done ?? 0) / (s?.total || 1);
    return <div className="progress"><progress value={part} /><span>{s?.step === "unpacking" ? `Unpacking, ${Math.round(part * 100)}%` : (s?.total ?? 1) > 1 ? `${Math.round(s!.done! / 1e6)} of ${Math.round(s!.total! / 1e6)} MB` : "Connecting"}</span></div>;
  }
  const failed = s?.step === "failed";
  return <>{failed && <p className="bad">{s.error}</p>}<button className={quiet ? "quiet" : "primary"} disabled={!!st.downloading} onClick={() => run("download_model", { id })}><Download />{failed ? "Try again" : label}</button></>;
}

export const ModelCard = ({ run, st }: { run: Run; st: State }) => (
  <section className="notice"><div><b>Quibble needs its speech model</b><p className="dim">482 MB, downloaded once. After that everything runs on this PC, offline and free.</p></div><ModelButton run={run} st={st} /></section>
);

export function Welcome({ st, run, toast }: { st: State; run: Run; toast: Say }) {
  const [old, setOld] = useState<"no" | "busy" | "done">("no");
  const set = (s: Partial<State["settings"]>) => run("save_settings", { settings: { ...st.settings, ...s } });
  return (
    <div className="welcome">
      <div className="welcome-say">
        <Orb />
        <h1>Something's off?<br />Say so.</h1>
        <p>Press <Keys of={st.settings.talkShortcut} /> in any app, point at what bugs you and talk. Quibble writes it down, takes the picture when you say "this", and hands your coding agent the plan.</p>
      </div>
      <div className="welcome-set">
        <section>
          <h2>Speech model</h2>
          {st.model ? <p className="ok"><Check />Ready. It runs on this PC, offline and free.</p> : <><p className="dim">482 MB, downloaded once. Your voice never leaves this PC.</p><ModelButton run={run} st={st} /></>}
        </section>
        <section><h2>Microphone</h2><MicSelect value={st.settings.microphone} onChange={(microphone) => set({ microphone })} /></section>
        {st.oldNotes > 0 && (
          <section>
            <h2>Your earlier notes</h2>
            {old === "done" ? <p className="ok"><Check />Brought over.</p> : <>
              <p className="dim">{count(st.oldNotes, "note")} from the old app. Quibble copies them and listens to the recordings again.</p>
              <button className="quiet" disabled={old === "busy" || !st.model} onClick={async () => { setOld("busy"); const n = await run<number>("import_old"); setOld(n === undefined ? "no" : "done"); if (n) toast("done", `Brought over ${count(n, "note")}`); }}>{old === "busy" ? "Listening again…" : "Bring them over"}</button>
            </>}
          </section>
        )}
        <button className="primary big" onClick={() => set({ welcomed: true })}>{st.model ? "Open Quibble" : "Continue without it for now"}</button>
      </div>
    </div>
  );
}
