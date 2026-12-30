import { X } from "lucide-react";
import { useEffect, useRef, type ReactNode } from "react";
import { keys } from "./api";

export const Keys = ({ of }: { of: string }) => <span className="keys">{keys(of).map((k) => <kbd key={k}>{k}</kbd>)}</span>;

/** `keep`: there is unsaved work in it, so a stray click beside it doesn't close it. */
export function Dialog({ title, onClose, children, className = "", keep }: { title: string; onClose: () => void; children: ReactNode; className?: string; keep?: boolean }) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const d = ref.current!;
    d.showModal();
    // Start in the field or on the answer, not on the close button.
    (d.querySelector<HTMLElement>("input:not([type]), footer .primary") ?? d).focus();
  }, []);
  return (
    <dialog ref={ref} tabIndex={-1} className={className} aria-label={title} onCancel={(e) => { e.preventDefault(); onClose(); }} onPointerDown={(e) => e.target === ref.current && !keep && onClose()}>
      <div className="dialog-in">
        <header><h2>{title}</h2><button className="ghost icon" aria-label="Close" onClick={onClose}><X /></button></header>
        {children}
      </div>
    </dialog>
  );
}

export function Confirm({ title, body, action, onYes, onClose }: { title: string; body: string; action: string; onYes: () => void; onClose: () => void }) {
  return (
    <Dialog title={title} onClose={onClose} className="small">
      <p className="dim">{body}</p>
      <footer><button className="quiet" onClick={onClose}>Cancel</button><button className="primary" autoFocus onClick={() => { onYes(); onClose(); }}>{action}</button></footer>
    </Dialog>
  );
}

/** A small menu under a button; closes on any click or Escape. */
export function Menu({ label, icon, children }: { label: string; icon: ReactNode; children: ReactNode }) {
  const ref = useRef<HTMLDetailsElement>(null);
  useEffect(() => {
    const shut = (e: Event) => {
      const d = ref.current;
      if (d?.open && (e instanceof KeyboardEvent ? e.key === "Escape" : !d.contains(e.target as Node))) d.open = false;
    };
    addEventListener("pointerdown", shut);
    addEventListener("keydown", shut);
    return () => { removeEventListener("pointerdown", shut); removeEventListener("keydown", shut); };
  }, []);
  return (
    <details className="menu" ref={ref}>
      <summary aria-label={label} title={label}>{icon}</summary>
      <div onClick={() => ref.current && (ref.current.open = false)}>{children}</div>
    </details>
  );
}

/** Text you can click and change in place. Enter or leaving it saves; Escape puts it back. */
export function Editable({ value, onSave, className, placeholder, label, multiline }: { value: string; onSave: (v: string) => void; className?: string; placeholder?: string; label: string; multiline?: boolean }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (ref.current && document.activeElement !== ref.current) ref.current.textContent = value;
  }, [value]);
  return (
    <div ref={ref} className={"editable " + (className ?? "")} role="textbox" aria-label={label} contentEditable="plaintext-only" suppressContentEditableWarning spellCheck={false} data-placeholder={placeholder}
      onKeyDown={(e) => {
        if (e.key === "Escape") { e.currentTarget.textContent = value; e.currentTarget.blur(); e.stopPropagation(); }
        if (e.key === "Enter" && !(multiline && e.shiftKey)) { e.preventDefault(); e.currentTarget.blur(); }
      }}
      onBlur={(e) => { const v = e.currentTarget.innerText.trim(); if (v !== value) onSave(v); }} />
  );
}
