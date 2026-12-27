import { createContext, useContext, useEffect, useRef } from "react";
import "../site/orb.js";
import { useEvent, type Settings } from "./api";

type Look = { shape: string; color: string; dots: number; size: number; move: number };
type Sphere = { hear(bands: ArrayLike<number>): void; hush(on: boolean): void; beat(): void; style(look: Look): void; stop(): void };
declare const quibbleOrb: (c: HTMLCanvasElement, look?: Look) => Sphere;
declare const quibbleShapes: [string, string][];
declare const quibbleBlends: [string, string][];
declare const quibbleRing: (c: HTMLCanvasElement, radius: number, colors: string) => { style(colors: string): void; hear(bands: number[]): void; hush(on: boolean): void; stop(): void };
declare const quibbleSpeech: () => (talking: boolean) => number[];

/** How the user likes the sphere. */
export const OrbLook = createContext<Pick<Settings, "ring" | "ringSolid" | "ringColors" | "orbShape" | "orbColor" | "orbGlow" | "orbDots" | "orbSize" | "orbMove"> | undefined>(undefined);

export const SHAPES = quibbleShapes;
export const BLENDS = quibbleBlends;

/** The thin tube around the floating circle. */
export function Ring({ radius, muted = false }: { radius: number; muted?: boolean }) {
  const ref = useRef<HTMLCanvasElement>(null), it = useRef<ReturnType<typeof quibbleRing>>(null);
  const s = useContext(OrbLook), colors = (s?.ring === "solid" ? s.ringSolid : s?.ringColors) || "#ffffff";
  useEffect(() => { const o = (it.current = quibbleRing(ref.current!, radius, colors)); return () => o.stop(); }, []);
  useEffect(() => it.current?.style(colors), [colors]);
  useEffect(() => it.current?.hush(muted), [muted]);
  useEvent<{ bands: number[] }>("level", (l) => it.current?.hear(l.bands));
  return <canvas ref={ref} className="ring" style={{ width: radius * 2 + 28, height: radius * 2 + 28 }} aria-hidden />;
}

/** The shape of dots that moves with the voice. `acting` makes up a voice, to try a look. */
export function Orb({ muted = false, beat = 0, acting = false, shape }: { muted?: boolean; beat?: number; acting?: boolean; shape?: string }) {
  const ref = useRef<HTMLCanvasElement>(null);
  const it = useRef<Sphere>(null);
  const s = useContext(OrbLook);
  const look: Look = { shape: shape ?? s?.orbShape ?? "sphere", color: s?.orbColor ?? "", dots: s?.orbDots ?? 100, size: s?.orbSize ?? 100, move: s?.orbMove ?? 100 };
  useEffect(() => { const o = (it.current = quibbleOrb(ref.current!, look)); return () => o.stop(); }, []);
  useEffect(() => it.current?.style(look), [look.shape, look.color, look.dots, look.size, look.move]);
  useEffect(() => it.current?.hush(muted), [muted]);
  useEffect(() => { if (beat) it.current?.beat(); }, [beat]);
  useEffect(() => {
    if (!acting) return;
    const say = quibbleSpeech(), t0 = Date.now();
    const t = setInterval(() => it.current?.hear(say((Date.now() - t0) % 3600 < 2700)), 33);
    return () => { clearInterval(t); it.current?.hear([]); };
  }, [acting]);
  useEvent<{ bands: number[] }>("level", (l) => { if (!acting) it.current?.hear(l.bands); });
  // Nothing more to hear once a capture ends.
  useEvent("live", (l) => { if (!l) it.current?.hear([]); });
  return <canvas ref={ref} className="orb" aria-hidden />;
}

/** The mark: a loosely pencilled ring that is also a Q. */
export const Mark = ({ size = 22 }: { size?: number }) => (
  <svg width={size} height={size} viewBox="180 170 680 700" fill="none" stroke="currentColor" strokeWidth="84" strokeLinecap="round" aria-hidden>
    <path d="M672 262C560 176 330 214 268 420C206 640 372 800 548 776C742 750 832 566 760 400C706 276 566 232 436 268" />
    <path d="M560 598C640 660 716 738 800 822" />
  </svg>
);
