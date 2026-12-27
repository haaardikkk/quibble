import { useEffect, useRef, useState } from "react";
import { invoke, useEvent, type Live } from "./api";

type P = [number, number];
type Drawn = { box: true; a: P; b: P } | { box: false; line: P[] };

/** A clear sheet over the screen. Drag draws a box, with Shift a free line. It is part of the next screenshot. */
export function Ink() {
  const [pen, setPen] = useState(false);
  const [list, setList] = useState<Drawn[]>([]);
  const [now, setNow] = useState<Drawn | null>(null);
  const count = useRef(0);
  const put = (l: Drawn[]) => { count.current = l.length; setList(l); invoke("inked", { boxes: l.length }); };
  const clear = () => { setNow(null); count.current = 0; setList([]); };
  useEvent<Live>("live", (l) => { setPen(!!l?.pen); if (!l) clear(); });
  useEvent("wipe", clear);
  const undo = () => (list.length ? put(list.slice(0, -1)) : invoke("pen"));
  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      if (e.key === "Escape") invoke("pen");
      if (e.ctrlKey && e.key.toLowerCase() === "z") undo();
    };
    addEventListener("keydown", k);
    return () => removeEventListener("keydown", k);
  });
  const real = (d: Drawn) => (d.box ? Math.abs(d.a[0] - d.b[0]) > 8 && Math.abs(d.a[1] - d.b[1]) > 8 : d.line.length > 3);
  const shape = (d: Drawn, i: number) => {
    const p = d.box
      ? { d: `M${d.a[0]} ${d.a[1]}H${d.b[0]}V${d.b[1]}H${d.a[0]}Z` }
      : { d: "M" + d.line.map((q) => q.join(" ")).join("L") };
    return <g key={i}><path {...p} className="halo" /><path {...p} className="line" /></g>;
  };
  return (
    <svg className={"ink-sheet" + (pen ? " on" : "")}
      onContextMenu={(e) => { e.preventDefault(); undo(); }}
      onPointerDown={(e) => { if (e.button || !pen) return; e.currentTarget.setPointerCapture(e.pointerId); const p: P = [e.clientX, e.clientY]; setNow(e.shiftKey ? { box: false, line: [p] } : { box: true, a: p, b: p }); }}
      onPointerMove={(e) => { const p: P = [e.clientX, e.clientY]; setNow((d) => d && (d.box ? { ...d, b: p } : { ...d, line: [...d.line, p] })); }}
      onPointerUp={() => { if (now && real(now)) put([...list, now]); setNow(null); }}>
      {[...list, ...(now ? [now] : [])].map(shape)}
    </svg>
  );
}
