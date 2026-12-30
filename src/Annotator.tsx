import { ArrowUpRight, Circle, Crop, Highlighter, Pencil, RotateCcw, Square, Type, Undo2 } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import type { Shot } from "./api";
import { Dialog } from "./ui";

type P = [number, number];
type Tool = "pen" | "arrow" | "box" | "ring" | "highlight" | "text" | "crop";
type Mark = { tool: Tool; pts: P[]; color: string; text?: string };
const TOOLS: [Tool, string, typeof Pencil][] = [["pen", "Pencil", Pencil], ["arrow", "Arrow", ArrowUpRight], ["ring", "Circle", Circle], ["box", "Box", Square], ["highlight", "Highlight", Highlighter], ["text", "Text", Type], ["crop", "Crop", Crop]];
const PENS = ["#f03e28", "#1f7fe0", "#1d9a5b", "#17212b", "#ffffff"];

export function Annotator({ src, shot, onSave, onClose }: { src: string; shot: Shot; onSave: (png: string | null) => Promise<void>; onClose: () => void }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const [img, setImg] = useState<HTMLImageElement>();
  const [tool, setTool] = useState<Tool>("pen");
  const [color, setColor] = useState(PENS[0]);
  const [marks, setMarks] = useState<Mark[]>([]);
  const [now, setNow] = useState<Mark | null>(null);
  const [typing, setTyping] = useState<{ at: P; x: number; y: number } | null>(null);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    const i = new Image();
    i.crossOrigin = "anonymous";
    i.onload = () => setImg(i);
    i.src = src;
  }, [src]);

  const W = img?.naturalWidth || shot.width, H = img?.naturalHeight || shot.height;
  // Strokes grow with the picture so they look the same on a crop and on a 4K screen.
  const u = Math.max(W, H) / 1100;
  const corners = (m: Mark) => { const [a, b] = [m.pts[0], m.pts.at(-1)!]; return [Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.abs(a[0] - b[0]), Math.abs(a[1] - b[1])] as const; };

  const paint = (g: CanvasRenderingContext2D, m: Mark) => {
    g.save();
    g.strokeStyle = g.fillStyle = m.color;
    g.lineWidth = 4 * u;
    g.lineCap = g.lineJoin = "round";
    const [x, y, w, h] = corners(m), [a, b] = [m.pts[0], m.pts.at(-1)!];
    g.beginPath();
    if (m.tool === "pen") { m.pts.forEach((p, i) => (i ? g.lineTo(...p) : g.moveTo(...p))); if (m.pts.length === 1) g.lineTo(a[0], a[1] + 0.1); g.stroke(); }
    else if (m.tool === "box") { g.roundRect(x, y, w, h, Math.min(8 * u, w / 2, h / 2)); g.stroke(); }
    else if (m.tool === "ring") { g.ellipse(x + w / 2, y + h / 2, w / 2, h / 2, 0, 0, 7); g.stroke(); }
    else if (m.tool === "highlight") { g.globalCompositeOperation = "multiply"; g.fillStyle = "#ffe45c"; g.fillRect(x, y, w, h); }
    else if (m.tool === "arrow") {
      const t = Math.atan2(b[1] - a[1], b[0] - a[0]), s = 20 * u;
      g.moveTo(...a); g.lineTo(...b);
      for (const d of [2.6, -2.6]) { g.moveTo(...b); g.lineTo(b[0] + Math.cos(t + d) * s, b[1] + Math.sin(t + d) * s); }
      g.stroke();
    } else if (m.tool === "text") {
      g.font = `600 ${24 * u}px "Hanken Grotesk Variable", sans-serif`;
      g.textBaseline = "top";
      g.lineWidth = 6 * u;
      g.strokeStyle = m.color === "#ffffff" ? "#17212b" : "#ffffff";
      g.strokeText(m.text!, ...a);
      g.fillText(m.text!, ...a);
    }
    g.restore();
  };
  const crop = [...marks].reverse().find((m) => m.tool === "crop");
  useEffect(() => {
    const c = canvas.current;
    if (!c || !img) return;
    c.width = W; c.height = H;
    const g = c.getContext("2d")!;
    g.drawImage(img, 0, 0);
    marks.filter((m) => m.tool !== "crop").forEach((m) => paint(g, m));
    if (now && now.tool !== "crop") paint(g, now);
    const cut = now?.tool === "crop" ? now : crop;
    if (cut) {
      const [x, y, w, h] = corners(cut);
      g.fillStyle = "rgb(10 16 22 / .62)";
      g.beginPath(); g.rect(0, 0, W, H); g.rect(x, y, w, h); g.fill("evenodd");
      g.strokeStyle = "#fff"; g.lineWidth = 2 * u; g.strokeRect(x, y, w, h);
    }
  }, [img, marks, now]);

  const undo = () => setMarks((m) => m.slice(0, -1));
  useEffect(() => {
    const k = (e: KeyboardEvent) => { if (e.ctrlKey && e.key === "z" && !(e.target instanceof HTMLInputElement)) { e.preventDefault(); undo(); } };
    addEventListener("keydown", k);
    return () => removeEventListener("keydown", k);
  }, []);

  const point = (e: React.PointerEvent): P => {
    const r = canvas.current!.getBoundingClientRect(), lim = (v: number, m: number) => Math.max(0, Math.min(m, v));
    return [lim(((e.clientX - r.left) / r.width) * W, W), lim(((e.clientY - r.top) / r.height) * H, H)];
  };
  const save = async () => {
    setSaving(true);
    const out = document.createElement("canvas");
    const [x, y, w, h] = crop ? corners(crop) : [0, 0, W, H];
    out.width = Math.round(w); out.height = Math.round(h);
    const g = out.getContext("2d")!;
    g.translate(-x, -y);
    g.drawImage(img!, 0, 0);
    marks.filter((m) => m.tool !== "crop").forEach((m) => paint(g, m));
    await onSave(out.toDataURL("image/png").split(",")[1]);
    setSaving(false);
  };

  return (
    <Dialog title="Mark up" onClose={onClose} className="annotator" keep={marks.length > 0}>
      <div className="pens" role="toolbar" aria-label="Tools">
        {TOOLS.map(([t, name, Icon]) => <button key={t} className="ghost icon" aria-pressed={tool === t} aria-label={name} title={name} onClick={() => setTool(t)}><Icon /></button>)}
        <span className="rule" />
        {PENS.map((c) => <button key={c} className="ink" aria-pressed={color === c} aria-label={`Colour ${c}`} style={{ background: c }} onClick={() => setColor(c)} />)}
        <span className="rule" />
        <button className="ghost icon" aria-label="Undo" title="Undo (Ctrl+Z)" disabled={!marks.length} onClick={undo}><Undo2 /></button>
        <span className="grow" />
        {shot.original && <button className="ghost" onClick={() => onSave(null)}><RotateCcw />Back to original</button>}
        <button className="primary" disabled={!marks.length || saving || !img} onClick={save}>Save</button>
      </div>
      <div className="desk">
        <div className="desk-in">
          <canvas ref={canvas} width={W} height={H} style={{ cursor: tool === "text" ? "text" : "crosshair" }}
            onPointerDown={(e) => {
              if (typing) return;
              const p = point(e);
              if (tool === "text") { e.preventDefault(); const r = canvas.current!.getBoundingClientRect(); return setTyping({ at: p, x: e.clientX - r.left, y: e.clientY - r.top }); }
              e.currentTarget.setPointerCapture(e.pointerId);
              setNow({ tool, pts: [p], color });
            }}
            onPointerMove={(e) => now && setNow({ ...now, pts: tool === "pen" ? [...now.pts, point(e)] : [now.pts[0], point(e)] })}
            onPointerUp={() => { if (!now) return; const [, , w, h] = corners(now); if (now.tool === "pen" || (now.tool === "arrow" ? w + h : Math.min(w, h)) > 4 * u) setMarks((m) => [...m, now]); setNow(null); }} />
          {typing && <input autoFocus className="desk-text" style={{ left: typing.x, top: typing.y, color }} aria-label="Text" onBlur={(e) => { const text = e.target.value.trim(); if (text) setMarks((m) => [...m, { tool: "text", pts: [typing.at], color, text }]); setTyping(null); }}
            onKeyDown={(e) => { if (e.key === "Enter") e.currentTarget.blur(); if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); e.currentTarget.value = ""; e.currentTarget.blur(); } }} />}
        </div>
      </div>
    </Dialog>
  );
}
