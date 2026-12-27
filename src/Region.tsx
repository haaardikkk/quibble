import { useEffect, useState } from "react";
import { invoke, useEvent, useTheme, type State } from "./api";

type P = { x: number; y: number };

/** Covers the screen while a rectangle is dragged. The picture is taken when the mouse is let go. */
export function Region() {
  const [from, setFrom] = useState<P>();
  const [at, setAt] = useState<P>();
  const [st, setSt] = useState<State>();
  useTheme(st?.settings.theme);
  useEffect(() => { invoke<State>("state").then(setSt); }, []);
  useEvent("region", () => { setFrom(undefined); setAt(undefined); });
  const done = (rect: number[] | null) => { setFrom(undefined); setAt(undefined); invoke("region_done", { rect }); };
  useEffect(() => {
    const k = (e: KeyboardEvent) => e.key === "Escape" && done(null);
    addEventListener("keydown", k);
    return () => removeEventListener("keydown", k);
  }, []);
  const box = from && at && { x: Math.min(from.x, at.x), y: Math.min(from.y, at.y), w: Math.abs(from.x - at.x), h: Math.abs(from.y - at.y) };
  const r = devicePixelRatio;
  return (
    <div className="region"
      onContextMenu={(e) => { e.preventDefault(); done(null); }}
      onPointerDown={(e) => { if (e.button) return; e.currentTarget.setPointerCapture(e.pointerId); setFrom({ x: e.clientX, y: e.clientY }); setAt({ x: e.clientX, y: e.clientY }); }}
      onPointerMove={(e) => from && setAt({ x: e.clientX, y: e.clientY })}
      onPointerUp={() => box && (box.w > 5 && box.h > 5 ? done([box.x * r, box.y * r, box.w * r, box.h * r].map(Math.round)) : (setFrom(undefined), setAt(undefined)))}>
      {box ? (
        <div className="region-box" style={{ left: box.x, top: box.y, width: box.w, height: box.h }}>
          <span>{Math.round(box.w * r)} × {Math.round(box.h * r)}</span>
        </div>
      ) : <><div className="region-dim" /><p>Drag across what's off. <kbd>Esc</kbd> to cancel.</p></>}
    </div>
  );
}
