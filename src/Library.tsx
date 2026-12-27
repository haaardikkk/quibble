import { Images } from "lucide-react";
import { COLORS, count, fileUrl, type Shot, type State } from "./api";
import { Keys } from "./ui";

/** Every screenshot, sorted by project. A click opens the note at that picture. */
export function Library({ st, onOpen }: { st: State; onOpen: (note: string, block: string) => void }) {
  const groups = [...[...st.projects].sort((a, b) => +b.pinned - +a.pinned || a.name.localeCompare(b.name)), null].map((p) => ({
    p, shots: st.notes.filter((n) => (n.project ?? null) === (p?.id ?? null)).flatMap((n) => n.blocks.filter((b): b is Shot => b.kind === "shot" && !b.struck).map((b) => ({ n, b }))),
  })).filter((g) => g.shots.length);
  return (
    <div className="board library">
      <header className="board-head"><h1>Library</h1></header>
      {groups.map(({ p, shots }) => (
        <section key={p?.id ?? ""} className="day">
          <h2>{p && <i className="dot" style={{ background: COLORS[p.color] }} />}{p?.name ?? "Inbox"}<small>{count(shots.length, "screenshot")}</small></h2>
          <div className="shelf">{shots.map(({ n, b }) => (
            <button key={b.id} onClick={() => onOpen(n.id, b.id)} title={`Open in "${n.title}"`}>
              <img src={fileUrl(st.root, n.id, b.file)} alt={b.caption || ""} loading="lazy" draggable={false} />
              <b className="cut">{b.caption || n.title}</b>
              <time>{new Date(n.created).toLocaleDateString([], { day: "numeric", month: "short" })}</time>
            </button>
          ))}</div>
        </section>
      ))}
      {!groups.length && <div className="blank"><Images /><p>No screenshots yet.</p><p className="dim">While you talk, say "take a screenshot", or press <Keys of={st.settings.shotShortcut} />.</p></div>}
    </div>
  );
}
