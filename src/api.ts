import { convertFileSrc, invoke as tauriInvoke, isTauri } from "@tauri-apps/api/core";
import { listen as tauriListen } from "@tauri-apps/api/event";
import { useEffect, useRef } from "react";

export type Speech = { kind: "speech"; id: string; at: number; end: number; raw: string; text: string; edited: boolean; struck: boolean };
export type Shot = { kind: "shot"; id: string; at: number; file: string; original: string | null; width: number; height: number; caption: string; auto: boolean; struck?: boolean };
export type Typed = { kind: "text"; id: string; at: number; text: string };
export type Block = Speech | Shot | Typed;
export type Note = {
  id: string; title: string; autoTitle: boolean; project: string | null; created: string; updated: string;
  duration: number; blocks: Block[]; audio: { file: string; start: number; len: number }[];
};
export type Project = { id: string; name: string; color: string; pinned: boolean; folder: string | null; created: string };
export type Settings = {
  theme: "system" | "light" | "dark"; talkShortcut: string; shotShortcut: string; penShortcut: string; microphone: string | null; vocabulary: string[];
  autoShots: boolean; cleanUp: boolean; quietStopSecs: number; hideMain: boolean; smallBar: boolean; orbShape: string; orbColor: string; orbGlow: boolean; ring: "flow" | "solid"; ringSolid: string; ringColors: string; orbDots: number; orbSize: number; orbMove: number; cutSilence: boolean; checkUpdates: boolean; autoUpdate: boolean; speechModel: string; speechLanguage: string; skipVersion: string | null; targetProject: string | null; welcomed: boolean;
};
export type State = {
  settings: Settings; projects: Project[]; notes: Note[]; root: string; model: boolean; models: { id: string; mb: number; ready: boolean }[]; downloading: string | null; shortcutTrouble: string[]; oldNotes: number;
  version: string; update: { version: string; notes: string; page: string } | null; updating: boolean; updatesOn: boolean; installed: boolean;
};
export type Live = { note: string; muted: boolean; ms: number; listening: boolean; trouble: string | null; small: boolean; pen: boolean } | null;

// Outside the app (npm run dev in a browser) sample data stands in for the Rust side.
const mock = import.meta.env.DEV && !isTauri() ? import("./mock") : null;

export async function invoke<T = void>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  return mock ? (((await (await mock).invoke(cmd, args)) ?? null) as T) : tauriInvoke<T>(cmd, args);
}
export async function listen<T>(name: string, f: (v: T) => void): Promise<() => void> {
  return mock ? (await mock).listen(name, f as (v: unknown) => void) : tauriListen<T>(name, (e) => f(e.payload));
}
export function useEvent<T>(name: string, f: (v: T) => void) {
  const ref = useRef(f);
  ref.current = f;
  useEffect(() => {
    let off = () => {}, gone = false;
    listen<T>(name, (v) => ref.current(v)).then((u) => (gone ? u() : (off = u)));
    return () => { gone = true; off(); };
  }, [name]);
}
export const fileUrl = (root: string, note: string, file: string) => (mock ? file : convertFileSrc(`${root}\\notes\\${note}\\${file}`));

export const clock = (ms: number) => {
  const s = Math.floor(ms / 1000), p = (n: number) => String(n).padStart(2, "0");
  return s >= 3600 ? `${Math.floor(s / 3600)}:${p(Math.floor(s / 60) % 60)}:${p(s % 60)}` : `${Math.floor(s / 60)}:${p(s % 60)}`;
};
export const keys = (acc: string) => acc.split("+");
export const count = (n: number, one: string, many = one + "s") => `${n} ${n === 1 ? one : many}`;
export const words = (n: Note) => n.blocks.flatMap((b) => (b.kind === "speech" ? (b.struck ? [] : [b.text]) : b.kind === "text" ? [b.text] : [])).join(" ");

export const COLORS: Record<string, string> = { "": "#8797a3", red: "#ef4a3c", amber: "#e79a1c", green: "#35a86b", sky: "#3aa6cf", violet: "#8a6be0", pink: "#dd5c9f" };

export function useTheme(theme: Settings["theme"] | undefined) {
  useEffect(() => {
    if (!theme) return;
    const q = matchMedia("(prefers-color-scheme: dark)");
    const set = () => (document.documentElement.dataset.theme = theme === "system" ? (q.matches ? "dark" : "light") : theme);
    set();
    q.addEventListener("change", set);
    return () => q.removeEventListener("change", set);
  }, [theme]);
}
