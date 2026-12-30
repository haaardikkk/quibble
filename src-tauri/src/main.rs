#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Quibble: point at what's off, say it out loud, hand your coding agent the plan.

mod asr;
mod clean;
mod command;
mod models;
mod record;
mod screen;
mod share;
mod store;
mod update;

use record::{Event, Recorder};
use serde::Serialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use store::{new_id, AudioPart, Block, Hold, Note, Project, Settings, Store};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

type Res<T> = Result<T, String>;

/// One capture, from the shortcut to Save.
struct Live {
    note: String,
    /// The note was made for this capture, so discarding removes it.
    fresh: bool,
    file: String,
    offset: u64,
    /// Blocks that were there before, kept when the capture is discarded.
    before: Vec<String>,
    /// None when the microphone couldn't be used; typing and screenshots still work.
    recorder: Option<Recorder>,
    trouble: Option<String>,
    bring_back: bool,
}

struct App {
    store: Mutex<Store>,
    engine: Mutex<Option<Arc<asr::Engine>>>,
    models: Mutex<PathBuf>,
    live: Mutex<Option<Live>>,
    /// Starting or saving takes a moment; a second key press during it is ignored.
    switching: AtomicBool,
    /// The speech model being fetched.
    downloading: Mutex<Option<String>>,
    update: Mutex<Option<update::Found>>,
    updating: AtomicBool,
    shortcut_trouble: Mutex<Vec<String>>,
    /// Said once the main window is there to show it.
    news: Mutex<Vec<String>>,
    /// The speech model on the disk ends the program when it is loaded, so it isn't any more.
    broken: AtomicBool,
    /// Where the next region screenshot goes when nothing is being recorded.
    region_note: Mutex<Option<String>>,
    /// The pen is down on the screen, and there is something drawn.
    pen: AtomicBool,
    inked: AtomicBool,
    /// Asked for by voice: one box, then the mouse is the mouse again.
    one_box: AtomicBool,
    /// The bar is on the screen, and shows only its shape.
    bar_up: AtomicBool,
    bar_small: AtomicBool,
    /// The window that had the keyboard before the pen.
    front: std::sync::atomic::AtomicIsize,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct LiveInfo {
    note: String,
    muted: bool,
    ms: u64,
    listening: bool,
    trouble: Option<String>,
    /// The bar is a sphere until it is pointed at.
    small: bool,
    /// The mouse draws on the screen.
    pen: bool,
}

fn toast(h: &AppHandle, kind: &str, text: impl Into<String>) {
    let _ = h.emit("toast", json!({ "kind": kind, "text": text.into() }));
}
fn changed(h: &AppHandle) {
    let _ = h.emit("changed", ());
}
fn sent(h: &AppHandle, n: Option<Note>) {
    if let Some(n) = n {
        let _ = h.emit("note", n);
    }
}
fn win(h: &AppHandle, label: &str) -> Option<WebviewWindow> {
    h.get_webview_window(label)
}
fn live_info(h: &AppHandle) -> Option<LiveInfo> {
    let a = h.state::<App>();
    let small = a.store.hold().settings.small_bar;
    let info = a.live.hold().as_ref().map(|l| LiveInfo {
        note: l.note.clone(),
        muted: l.recorder.as_ref().is_some_and(|r| r.muted.load(Relaxed)),
        ms: l.recorder.as_ref().map(|r| r.at()).unwrap_or(l.offset),
        listening: l.recorder.is_some(),
        trouble: l.trouble.clone(),
        small,
        pen: a.pen.load(Relaxed),
    });
    info
}
fn tell_live(h: &AppHandle) {
    let _ = h.emit("live", live_info(h));
}

fn engine(a: &App) -> Res<Arc<asr::Engine>> {
    // The lock is held while loading, so a recording started right after launch waits for the model.
    let mut e = a.engine.hold();
    if let Some(e) = &*e {
        return Ok(e.clone());
    }
    let dir = a.models.hold().clone();
    if !asr::is_installed(&dir) {
        return Err("The speech model isn't installed yet.".into());
    }
    let (id, language, root) = {
        let s = a.store.hold();
        (s.settings.speech_model.clone(), s.settings.speech_language.clone(), s.root.clone())
    };
    let extra = root.join("models");
    let (m, english) = (models::Model::get(&id), &models::ALL[0]);
    let mut m = if m.id != english.id && m.is_in(&extra) { m } else { english };
    // A damaged model can end the whole program instead of reporting an error. After three starts that got no further, it is left alone.
    let failed = |id: &str| std::fs::read_to_string(root.join(LOADING)).ok().and_then(|t| t.strip_prefix(id)?.trim().parse::<u32>().ok()).unwrap_or(0);
    if m.id != english.id && failed(m.id) >= 3 {
        m = english;
        a.news.hold().push("The language model you picked is damaged, so Quibble listens in English. Remove it in Settings, Models, and download it again.".into());
    }
    if failed(m.id) >= 3 {
        a.broken.store(true, Relaxed);
        return Err("The speech model is damaged. Download it again.".into());
    }
    let _ = std::fs::write(root.join(LOADING), format!("{} {}", m.id, failed(m.id) + 1));
    let new = if m.id != english.id { asr::Engine::load(&dir, m, &extra, &language) } else { asr::Engine::load(&dir, english, &dir, "") };
    forget_loading(&root);
    let new = Arc::new(new?);
    *e = Some(new.clone());
    Ok(new)
}

/// Which model is being loaded, and how many times that was tried.
const LOADING: &str = "loading-model";
/// It worked, or Quibble is about to close in the ordinary way.
fn forget_loading(root: &Path) {
    let _ = std::fs::remove_file(root.join(LOADING));
}

// ------------------------------------------------------------------ capture

fn show_main(h: &AppHandle) {
    if let Some(w) = win(h, "main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

const BAR: (f64, f64) = (680.0, 148.0);
/// Half the width of the shape's circle, in the middle of the bar.
const SMALL: f64 = 42.0;

fn show_bar(h: &AppHandle) {
    let Some(w) = win(h, "bar") else { return };
    let (_, work) = screen::monitor();
    // Move first: the size has to be worked out with the scale of the monitor it lands on.
    let _ = w.set_position(tauri::PhysicalPosition::new(work.x + work.w / 3, work.y + work.h / 2));
    let s = w.scale_factor().unwrap_or(1.0);
    let (bw, bh) = ((BAR.0 * s) as i32, (BAR.1 * s) as i32);
    let _ = w.set_size(tauri::PhysicalSize::new(bw as u32, bh as u32));
    let _ = w.set_position(tauri::PhysicalPosition::new(work.x + (work.w - bw) / 2, work.y + work.h - bh - (12.0 * s) as i32));
    let small = h.state::<App>().store.hold().settings.small_bar;
    bar_size(h.clone(), small);
    h.state::<App>().bar_up.store(true, Relaxed);
    if let Some(x) = handle_of(&w) {
        screen::show_quietly(x);
    }
}

/// The window always has the size of the open bar, so opening and closing is one smooth movement inside it.
/// While only the shape shows, the mouse goes through everything beside it.
#[tauri::command]
fn bar_size(h: AppHandle, small: bool) {
    h.state::<App>().bar_small.store(small, Relaxed);
}
/// Keeps an eye on whether the pointer is over the shape, or over the open bar.
fn watch_pointer(h: AppHandle) {
    std::thread::spawn(move || {
        let a = h.state::<App>();
        let mut last = None;
        loop {
            std::thread::sleep(std::time::Duration::from_millis(if a.bar_up.load(Relaxed) { 25 } else { 150 }));
            if !a.bar_up.load(Relaxed) {
                last = None;
                continue;
            }
            let Some(w) = win(&h, "bar") else { continue };
            let (Ok(p), Ok(o), Some(x)) = (w.outer_position(), w.outer_size(), handle_of(&w)) else { continue };
            let (s, m) = (w.scale_factor().unwrap_or(1.0), screen::pointer());
            let (dx, dy) = ((m.0 - p.x) as f64 - o.width as f64 / 2.0, (m.1 - p.y) as f64 - o.height as f64 / 2.0);
            let over = if a.bar_small.load(Relaxed) { dx.hypot(dy) < SMALL * s } else { dx.abs() < (BAR.0 / 2.0 - 6.0) * s && dy.abs() < (BAR.1 / 2.0 - 8.0) * s };
            if last != Some(over) {
                last = Some(over);
                screen::let_through(x, !over);
                let _ = h.emit_to("bar", "over", over);
            }
        }
    });
}

/// Starts talking, into `note` or a new one. `hide` puts the main window away so the app behind it shows.
fn begin(h: &AppHandle, note: Option<String>, hide: bool) -> Res<String> {
    let a = h.state::<App>();
    if let Some(l) = &*a.live.hold() {
        return Ok(l.note.clone());
    }
    let (id, fresh, offset, before, file, opt) = {
        let mut s = a.store.hold();
        if screen::free_bytes(&s.root).is_some_and(|b| b < 300_000_000) {
            return Err("The disk is almost full, so nothing could be recorded.".into());
        }
        let (id, fresh) = match note.filter(|n| s.note(n).is_some()) {
            Some(n) => (n, false),
            None => {
                let target = s.settings.target_project.clone().filter(|p| s.project(Some(p)).is_some());
                let n = Note::new(target);
                let id = n.id.clone();
                s.add(n);
                (id, true)
            }
        };
        let offset = s.note(&id).map(|n| n.duration).unwrap_or(0);
        let before = s.note(&id).map(|n| n.blocks.iter().map(|b| b.id().to_string()).collect()).unwrap_or_default();
        let file = format!("voice-{}.wav", new_id());
        let opt = record::Options { file: s.dir(&id).join(&file), offset, mic: s.settings.microphone.clone(), auto_shots: s.settings.auto_shots };
        (id, fresh, offset, before, file, opt)
    };
    let main = win(h, "main");
    let was_open = main.as_ref().is_some_and(|w| w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false));
    if hide && was_open {
        let _ = main.unwrap().minimize();
    }
    show_bar(h);
    let engine = engine(&a);
    let mut trouble = engine.as_ref().err().map(|e| format!("{e} Your voice is still recorded, and can be transcribed later."));
    let recorder = {
        let (h, note) = (h.clone(), id.clone());
        let quiet_sent = AtomicBool::new(false);
        Recorder::start(opt, engine.ok(), move |e| on_event(&h, &note, offset, &quiet_sent, e))
    };
    let recorder = recorder.map_err(|e| trouble = Some(e)).ok();
    *a.live.hold() = Some(Live { note: id.clone(), fresh, file, offset, before, recorder, trouble, bring_back: hide && was_open });
    changed(h);
    tell_live(h);
    Ok(id)
}

/// Shows what the note says so far, exactly as it will be saved, with the sentence under way at the end.
fn tell_words(h: &AppHandle, note: &str, offset: u64, now: &str) {
    let a = h.state::<App>();
    let (mut said, vocab, on) = {
        let s = a.store.hold();
        let Some(n) = s.note(note) else { return };
        let said: Vec<Block> = n.blocks.iter().filter(|b| matches!(b, Block::Speech { at, .. } if *at >= offset)).cloned().collect();
        (said, s.settings.vocabulary.clone(), s.settings.clean_up)
    };
    said.push(Block::Speech { id: String::new(), at: u64::MAX, end: u64::MAX, raw: now.into(), text: String::new(), edited: false, struck: false });
    let back: usize = if on { said.iter().map(|b| if let Block::Speech { raw, .. } = b { clean::count_take_backs(raw) } else { 0 }).sum() } else { 0 };
    clean::clean_blocks(&mut said, &vocab, on);
    let mut lines: Vec<String> = said.into_iter().map(|b| if let Block::Speech { text, .. } = b { text } else { String::new() }).collect();
    let now = lines.pop().unwrap_or_default();
    lines.retain(|l| !l.is_empty());
    let _ = h.emit("words", json!({ "said": lines[lines.len().saturating_sub(4)..].join(" "), "now": now, "takenBack": back }));
}

fn on_event(h: &AppHandle, note: &str, offset: u64, quiet_sent: &AtomicBool, e: Event) {
    let a = h.state::<App>();
    match e {
        Event::Level { bands, ms, quiet_ms } => {
            let _ = h.emit("level", json!({ "bands": bands, "ms": ms, "quietMs": quiet_ms }));
            let limit = a.store.hold().settings.quiet_stop_secs * 1000;
            if limit > 0 && quiet_ms > limit && !quiet_sent.swap(true, Relaxed) {
                let h = h.clone();
                std::thread::spawn(move || {
                    let _turn = Turn::wait(&h);
                    end(&h, true, String::new())
                });
            }
        }
        Event::Partial(t) => tell_words(h, note, offset, &t),
        Event::Final { at, end, text } => {
            if text.is_empty() {
                return tell_words(h, note, offset, "");
            }
            let n = {
                let mut s = a.store.hold();
                let (vocab, on) = (s.settings.vocabulary.clone(), s.settings.clean_up);
                s.edit(note, |n| {
                    n.insert(Block::Speech { id: new_id(), at, end, raw: text.clone(), text, edited: false, struck: false });
                    clean::clean_blocks(&mut n.blocks, &vocab, on);
                })
            };
            sent(h, n);
            tell_words(h, note, offset, "");
        }
        Event::Pointed(p) => {
            if add_picture(h, note, p.image, Some(p.at), Some(p.pointer), true).is_ok() {
                let _ = h.emit("shutter", ());
            }
        }
        Event::Asked(p) => {
            // A box drawn on the screen says where to look; the ring around the pointer would only confuse.
            let drawn = a.inked.load(Relaxed);
            // Show that it was heard before the picture is written to disk.
            let _ = h.emit("shutter", ());
            let saved = add_picture(h, note, p.image, Some(p.at), (!drawn).then_some(p.pointer), true);
            if drawn || a.one_box.load(Relaxed) {
                wipe(h);
            }
            if let Err(e) = saved {
                toast(h, "error", e);
            }
        }
        Event::Draw => {
            let h = h.clone();
            std::thread::spawn(move || {
                let a = h.state::<App>();
                if !a.pen.load(Relaxed) && a.live.hold().is_some() {
                    a.one_box.store(true, Relaxed);
                    pen_on(&h, true);
                }
            });
        }
        // Said out loud, these do what the buttons on the bar do. What was typed there goes along.
        Event::End => drop(h.emit_to("bar", "save-now", ())),
        Event::Next => drop(h.emit_to("bar", "next-now", ())),
        Event::Trouble(t) => {
            if let Some(l) = a.live.hold().as_mut() {
                l.trouble = Some(t).filter(|t| !t.is_empty());
            }
            tell_live(h);
        }
    }
}

/// Files a picture. With a `pointer` it gets a ring there and keeps its clean original.
/// `spoken`: it was asked for by voice, so it can be taken back by voice.
fn add_picture(h: &AppHandle, note: &str, mut img: image::RgbaImage, at: Option<u64>, pointer: Option<(i32, i32)>, spoken: bool) -> Res<()> {
    let a = h.state::<App>();
    let id = new_id();
    let dir = a.store.hold().dir(note);
    let save = |img: &image::RgbaImage, name: &str| -> Res<()> {
        let done = if name.ends_with(".jpg") {
            std::fs::File::create(dir.join(name)).map_err(image::ImageError::from).and_then(|f| image::codecs::jpeg::JpegEncoder::new_with_quality(std::io::BufWriter::new(f), 90).encode_image(&image::DynamicImage::ImageRgba8(img.clone()).to_rgb8()))
        } else {
            img.save(dir.join(name))
        };
        done.map_err(|e| format!("Could not save the screenshot: {e}"))
    };
    let (file, original) = match pointer {
        Some((x, y)) => {
            let (file, orig) = (format!("shot-{id}.jpg"), format!("shot-{id}-original.jpg"));
            save(&img, &orig)?;
            screen::ring(&mut img, x, y);
            save(&img, &file)?;
            (file, Some(orig))
        }
        None => {
            let file = format!("shot-{id}.png");
            save(&img, &file)?;
            (file, None)
        }
    };
    let live_at = a.live.hold().as_ref().filter(|l| l.note == note).and_then(|l| l.recorder.as_ref().map(|r| r.at()));
    let mut s = a.store.hold();
    let (vocab, on) = (s.settings.vocabulary.clone(), s.settings.clean_up);
    let n = s.edit(note, |n| {
        let at = at.or(live_at).unwrap_or(n.duration);
        n.insert(Block::Shot { id, at, file, original, width: img.width(), height: img.height(), caption: String::new(), auto: spoken, struck: false });
        // It may have been taken back while it was being saved.
        clean::clean_blocks(&mut n.blocks, &vocab, on);
    });
    drop(s);
    sent(h, n);
    Ok(())
}

/// Ends the capture: keeps it (with anything typed in the bar) or throws it away.
fn end(h: &AppHandle, keep: bool, typed: String) {
    let a = h.state::<App>();
    let Some(l) = a.live.hold().take() else { return };
    a.bar_up.store(false, Relaxed);
    put_away(h, "bar");
    wipe(h);
    if let Some(w) = win(h, "region") {
        let _ = w.hide();
    }
    let _ = h.emit("live", Value::Null);
    // Waits for the last words to be understood.
    let record::Done { mut len, spans, heard } = l.recorder.map(Recorder::finish).unwrap_or_default();
    let result = {
        let mut s = a.store.hold();
        let wav = s.dir(&l.note).join(&l.file);
        let spoken = record::keep(&spans, len);
        // A recording in which no speech was found, or that wasn't listened to in full, is kept whole.
        if keep && heard && s.settings.cut_silence && !spoken.is_empty() && record::cut(&wav, &spoken).is_ok() {
            s.edit(&l.note, |n| {
                for b in n.blocks.iter_mut().filter(|b| !l.before.iter().any(|id| id == b.id())) {
                    b.retime(|t| l.offset + record::moved(t.saturating_sub(l.offset), &spoken));
                }
            });
            len = record::moved(len, &spoken);
        }
        if keep && len > 0 {
            s.edit(&l.note, |n| {
                n.audio.push(AudioPart { file: l.file.clone(), start: l.offset, len });
                n.duration = l.offset + len;
            });
        } else {
            let _ = std::fs::remove_file(&wav);
        }
        let typed = typed.trim().to_string();
        if keep && !typed.is_empty() {
            s.edit(&l.note, |n| {
                let at = n.duration;
                n.insert(Block::Text { id: new_id(), at, text: typed })
            });
        }
        if !keep && !l.fresh {
            // Continuing an old note: take back only what this capture added.
            s.edit(&l.note, |n| n.blocks.retain(|b| l.before.iter().any(|id| id == b.id())));
        }
        let quiet = s.note(&l.note).is_some_and(|n| n.blocks.is_empty() && (len < 1500 || heard));
        if l.fresh && (!keep || quiet) {
            s.delete(&l.note).map(|_| if keep { ("info", "Nothing was said, so nothing was saved.".to_string()) } else { ("info", "Discarded. It's in the Recycle Bin.".to_string()) })
        } else {
            let place = s.note(&l.note).and_then(|n| s.project(n.project.as_deref())).map(|p| p.name.clone()).unwrap_or("Inbox".into());
            let unheard = keep && !heard && len >= 1500 && asr::is_installed(&a.models.hold());
            Ok(("done", if unheard { format!("Saved to {place}. Some of it wasn't written down: open the note and choose Transcribe again.") } else if keep { format!("Saved to {place}") } else { "Discarded what you just added.".into() }))
        }
    };
    if l.bring_back {
        show_main(h);
    }
    changed(h);
    match result {
        Ok((k, t)) => {
            toast(h, k, t);
            if keep {
                let _ = h.emit("saved", l.note);
            }
        }
        Err(e) => toast(h, "error", e),
    }
}

/// Starting and saving happen one at a time. Dropping it (also when something goes wrong) lets the next one in.
struct Turn(AppHandle);
impl Turn {
    fn now(h: &AppHandle) -> Option<Self> {
        (!h.state::<App>().switching.swap(true, std::sync::atomic::Ordering::AcqRel)).then(|| Self(h.clone()))
    }
    /// For what must not be skipped, such as closing Quibble while a note is still being saved.
    fn wait(h: &AppHandle) -> Self {
        loop {
            match Self::now(h) {
                Some(t) => return t,
                None => std::thread::sleep(std::time::Duration::from_millis(30)),
            }
        }
    }
}
impl Drop for Turn {
    fn drop(&mut self) {
        self.0.state::<App>().switching.store(false, std::sync::atomic::Ordering::Release);
    }
}

/// Runs a capture step off the main thread. A second key press while one is under way is ignored.
fn step(h: &AppHandle, f: impl FnOnce(&AppHandle) + Send + 'static) {
    let h = h.clone();
    std::thread::spawn(move || {
        if let Some(_turn) = Turn::now(&h) {
            f(&h);
        }
    });
}

fn handle_of(w: &WebviewWindow) -> Option<windows::Win32::Foundation::HWND> {
    w.hwnd().ok().map(|x| windows::Win32::Foundation::HWND(x.0 as _))
}
fn put_away(h: &AppHandle, label: &str) {
    if let Some(x) = win(h, label).as_ref().and_then(handle_of) {
        screen::hide(x);
    }
}

/// The pen: the mouse draws boxes on a clear sheet over the screen. The sheet shows up in screenshots.
/// Putting the pen down leaves the boxes there and gives the mouse back.
fn pen_on(h: &AppHandle, on: bool) {
    let a = h.state::<App>();
    let Some(w) = win(h, "ink") else { return };
    if on == a.pen.swap(on, Relaxed) {
        return;
    }
    if on {
        if !a.inked.load(Relaxed) {
            let (m, _) = screen::monitor();
            let _ = w.set_position(tauri::PhysicalPosition::new(m.x, m.y));
            let _ = w.set_size(tauri::PhysicalSize::new(m.w as u32, m.h as u32));
        }
        a.front.store(screen::front(), Relaxed);
        let _ = w.set_ignore_cursor_events(false);
        if let Some(x) = handle_of(&w) {
            screen::show_quietly(x);
        }
        // For Esc.
        let _ = w.set_focus();
        // The bar stays reachable above the sheet.
        if let Some(x) = win(h, "bar").as_ref().and_then(handle_of) {
            screen::show_quietly(x);
        }
    } else {
        let _ = w.set_ignore_cursor_events(true);
        if a.inked.load(Relaxed) {
            // Changing how it takes the mouse hides it (the window library thinks it isn't showing), so show it again.
            for label in ["ink", "bar"] {
                if let Some(x) = win(h, label).as_ref().and_then(handle_of) {
                    screen::show_quietly(x);
                }
            }
        } else {
            put_away(h, "ink");
        }
        screen::to_front(a.front.load(Relaxed));
    }
    tell_live(h);
}
/// Puts the pen down and clears the sheet.
fn wipe(h: &AppHandle) {
    let a = h.state::<App>();
    a.one_box.store(false, Relaxed);
    let was = a.inked.swap(false, Relaxed);
    if a.pen.load(Relaxed) {
        pen_on(h, false);
    } else if was {
        put_away(h, "ink");
    }
    let _ = h.emit_to("ink", "wipe", ());
}
/// From the bar or the shortcut. Without a capture under way it starts one.
fn toggle_pen(h: &AppHandle) {
    step(h, |h| {
        let a = h.state::<App>();
        if a.live.hold().is_none() {
            if let Err(e) = begin(h, None, false) {
                return toast(h, "error", e);
            }
        }
        a.one_box.store(false, Relaxed);
        pen_on(h, !a.pen.load(Relaxed));
    });
}
#[tauri::command]
fn pen(h: AppHandle) {
    toggle_pen(&h);
}
/// The sheet tells how many boxes are on it.
#[tauri::command]
fn inked(h: AppHandle, boxes: usize) {
    let a = h.state::<App>();
    a.inked.store(boxes > 0, Relaxed);
    if boxes > 0 && a.one_box.swap(false, Relaxed) {
        std::thread::spawn(move || pen_on(&h, false));
    }
}

/// Saves what is being said and starts a new note in the same breath.
#[tauri::command]
fn next_note(h: AppHandle, typed: String) {
    step(&h, move |h| {
        let a = h.state::<App>();
        // The main window comes back after the last note, not in between.
        let back = a.live.hold().as_mut().is_some_and(|l| std::mem::take(&mut l.bring_back));
        end(h, true, typed);
        match begin(h, None, false) {
            Ok(_) => {
                if let Some(l) = a.live.hold().as_mut() {
                    l.bring_back = back;
                }
            }
            Err(e) => {
                toast(h, "error", e);
                show_main(h);
            }
        }
    });
}

fn toggle_talk(h: &AppHandle) {
    step(h, |h| {
        if h.state::<App>().live.hold().is_some() {
            // What was typed in the bar lives in its window; it sends it back with the save.
            let _ = h.emit_to("bar", "save-now", ());
        } else if let Err(e) = begin(h, None, false) {
            toast(h, "error", e);
            show_main(h);
        }
    });
}

fn open_region(h: &AppHandle, note: Option<String>) {
    *h.state::<App>().region_note.hold() = note;
    let Some(w) = win(h, "region") else { return };
    let (m, _) = screen::monitor();
    let _ = w.set_position(tauri::PhysicalPosition::new(m.x, m.y));
    let _ = w.set_size(tauri::PhysicalSize::new(m.w as u32, m.h as u32));
    let _ = w.emit("region", ());
    let _ = w.show();
    let _ = w.set_focus();
}

// ------------------------------------------------------------------ commands

#[tauri::command]
fn state(a: State<App>) -> Value {
    let s = a.store.hold();
    let old = old_root();
    json!({
        "settings": s.settings, "projects": s.projects, "notes": s.notes, "root": s.root,
        "model": asr::is_installed(&a.models.hold()) && !a.broken.load(Relaxed), "downloading": *a.downloading.hold(),
        "models": models::ALL.iter().map(|m| json!({ "id": m.id, "mb": m.mb, "ready": if m.id == "english" { asr::is_installed(&a.models.hold()) } else { m.is_in(&s.root.join("models")) } })).collect::<Vec<_>>(),
        "version": env!("CARGO_PKG_VERSION"), "update": *a.update.hold(), "updating": a.updating.load(Relaxed), "updatesOn": update::connected(), "installed": update::installed(),
        "shortcutTrouble": *a.shortcut_trouble.hold(),
        "oldNotes": std::fs::read_dir(old.join("sessions")).map(|d| d.count()).unwrap_or(0),
    })
}
/// What happened before the window could show it. Told once.
#[tauri::command]
fn news(a: State<App>) -> Vec<String> {
    std::mem::take(&mut *a.news.hold())
}
#[tauri::command]
fn live(h: AppHandle) -> Option<LiveInfo> {
    live_info(&h)
}
#[tauri::command(async)]
fn microphones() -> Vec<String> {
    record::microphones()
}

#[tauri::command]
fn talk(h: AppHandle, note: Option<String>, hide: bool) {
    step(&h, move |h| {
        let hide = hide && h.state::<App>().store.hold().settings.hide_main;
        if let Err(e) = begin(h, note, hide) {
            toast(h, "error", e);
        }
    });
}
#[tauri::command]
fn finish(h: AppHandle, keep: bool, typed: String) {
    step(&h, move |h| end(h, keep, typed));
}
#[tauri::command]
fn mute(h: AppHandle, on: bool) {
    if let Some(r) = h.state::<App>().live.hold().as_ref().and_then(|l| l.recorder.as_ref()) {
        r.muted.store(on, Relaxed);
    }
    tell_live(&h);
}
#[tauri::command]
fn region(h: AppHandle, note: Option<String>, hide: bool) {
    std::thread::spawn(move || {
        if hide {
            if let Some(w) = win(&h, "main") {
                let _ = w.minimize();
                std::thread::sleep(std::time::Duration::from_millis(280));
            }
        }
        open_region(&h, note);
    });
}
/// The rectangle is in physical pixels, measured from the monitor's corner. None = cancelled.
#[tauri::command]
fn region_done(h: AppHandle, rect: Option<[i32; 4]>) {
    std::thread::spawn(move || {
        let a = h.state::<App>();
        let Some(w) = win(&h, "region") else { return };
        let at = w.outer_position().map(|p| (p.x, p.y)).unwrap_or((0, 0));
        let into = a.region_note.hold().take();
        let img = rect.filter(|r| r[2] >= 6 && r[3] >= 6).map(|r| {
            // Our own overlay is excluded from capture, so the pixels are exactly what was under it.
            screen::grab(screen::Rect { x: at.0 + r[0], y: at.1 + r[1], w: r[2], h: r[3] })
        });
        let _ = w.hide();
        let done = match img {
            None => Ok(()),
            Some(None) => Err("The screen could not be read.".into()),
            Some(Some(img)) => match into {
                Some(n) => add_picture(&h, &n, img, None, None, false),
                None => {
                    let begun = {
                        let _turn = Turn::wait(&h);
                        begin(&h, None, false)
                    };
                    begun.and_then(|n| add_picture(&h, &n, img, None, None, false))
                }
            },
        };
        if into_main(&h) {
            show_main(&h);
        }
        if let Err(e) = done {
            toast(&h, "error", e);
        }
    });
}
/// A screenshot asked for from an open note ends back in that note.
fn into_main(h: &AppHandle) -> bool {
    h.state::<App>().live.hold().is_none()
}

/// Another model or language was picked. A recording that is running keeps the one it started with.
fn listen_anew(h: &AppHandle) {
    let h = h.clone();
    std::thread::spawn(move || {
        let a = h.state::<App>();
        *a.engine.hold() = None;
        if let Err(e) = engine(&a) {
            toast(&h, "error", e);
        }
    });
}
#[tauri::command]
fn save_settings(h: AppHandle, a: State<App>, settings: Settings) {
    let (keys, ear) = {
        let mut s = a.store.hold();
        let old = std::mem::replace(&mut s.settings, settings);
        s.save_settings();
        (old.talk_shortcut != s.settings.talk_shortcut || old.shot_shortcut != s.settings.shot_shortcut || old.pen_shortcut != s.settings.pen_shortcut, old.speech_model != s.settings.speech_model || old.speech_language != s.settings.speech_language)
    };
    if ear {
        listen_anew(&h);
    }
    if keys {
        bind_shortcuts(&h);
    }
    changed(&h);
}
#[tauri::command]
fn save_project(h: AppHandle, a: State<App>, mut project: Project) -> Project {
    let mut s = a.store.hold();
    project.name = project.name.trim().chars().take(80).collect();
    match s.projects.iter_mut().find(|p| p.id == project.id) {
        Some(p) => *p = project.clone(),
        None => {
            project.id = new_id();
            project.created = store::now();
            s.projects.push(project.clone());
        }
    }
    s.save_projects();
    drop(s);
    changed(&h);
    project
}
/// Its notes go back to the Inbox.
#[tauri::command]
fn delete_project(h: AppHandle, a: State<App>, id: String) {
    let mut s = a.store.hold();
    s.projects.retain(|p| p.id != id);
    s.save_projects();
    let ids: Vec<String> = s.notes.iter().filter(|n| n.project.as_deref() == Some(&id)).map(|n| n.id.clone()).collect();
    for n in ids {
        s.edit(&n, |n| n.project = None);
    }
    if s.settings.target_project.as_deref() == Some(&id) {
        s.settings.target_project = None;
        s.save_settings();
    }
    drop(s);
    changed(&h);
}
#[tauri::command]
fn move_notes(h: AppHandle, a: State<App>, ids: Vec<String>, project: Option<String>) {
    let mut s = a.store.hold();
    for id in ids {
        s.edit(&id, |n| n.project = project.clone());
    }
    drop(s);
    changed(&h);
}
#[tauri::command(async)]
fn delete_notes(h: AppHandle, a: State<App>, ids: Vec<String>) -> Res<()> {
    if a.live.hold().as_ref().is_some_and(|l| ids.contains(&l.note)) {
        return Err("That note is still recording. Save or discard it first.".into());
    }
    let done = ids.iter().try_for_each(|id| a.store.hold().delete(id));
    changed(&h);
    done
}
#[tauri::command(async)]
fn merge_notes(h: AppHandle, a: State<App>, ids: Vec<String>) -> Res<String> {
    if a.live.hold().as_ref().is_some_and(|l| ids.contains(&l.note)) {
        return Err("One of these notes is still recording. Save it first.".into());
    }
    let r = a.store.hold().merge(&ids);
    changed(&h);
    r
}

#[tauri::command]
fn rename_note(h: AppHandle, a: State<App>, id: String, title: String) {
    let n = a.store.hold().edit(&id, |n| {
        n.auto_title = title.trim().is_empty();
        n.title = title.trim().into();
    });
    sent(&h, n);
}
/// Changes the words of a block: spoken text, typed text or a picture's caption.
#[tauri::command]
fn edit_block(h: AppHandle, a: State<App>, note: String, block: String, value: String) {
    let n = a.store.hold().edit(&note, |n| {
        for b in n.blocks.iter_mut().filter(|b| b.id() == block) {
            match b {
                Block::Speech { text, edited, struck, .. } => {
                    *struck = value.trim().is_empty();
                    *edited = true;
                    *text = value.clone();
                }
                Block::Text { text, .. } => *text = value.clone(),
                Block::Shot { caption, struck, auto, .. } => {
                    // Brought back by hand: "scratch that" doesn't take it away a second time.
                    if std::mem::take(struck) {
                        *auto = false;
                    }
                    *caption = value.clone();
                }
            }
        }
    });
    sent(&h, n);
}
/// Back to what was said, cleaned up again.
#[tauri::command]
fn revert_block(h: AppHandle, a: State<App>, note: String, block: String) {
    let mut s = a.store.hold();
    let (vocab, on) = (s.settings.vocabulary.clone(), s.settings.clean_up);
    let n = s.edit(&note, |n| {
        for b in n.blocks.iter_mut().filter(|b| b.id() == block) {
            if let Block::Speech { edited, .. } = b {
                *edited = false;
            }
        }
        clean::clean_blocks(&mut n.blocks, &vocab, on);
    });
    drop(s);
    sent(&h, n);
}
#[tauri::command]
fn add_text(h: AppHandle, a: State<App>, note: String, text: String) {
    let n = a.store.hold().edit(&note, |n| {
        let at = n.duration.max(n.blocks.last().map(|b| b.at()).unwrap_or(0));
        n.insert(Block::Text { id: new_id(), at, text });
    });
    sent(&h, n);
}
#[tauri::command(async)]
fn delete_block(h: AppHandle, a: State<App>, note: String, block: String) {
    let mut s = a.store.hold();
    let dir = s.dir(&note);
    let n = s.edit(&note, |n| {
        if let Some(i) = n.blocks.iter().position(|b| b.id() == block) {
            if let Block::Shot { file, original, .. } = n.blocks.remove(i) {
                for f in original.into_iter().chain([file]) {
                    let _ = trash::delete(dir.join(f));
                }
            }
        }
    });
    drop(s);
    sent(&h, n);
}
/// Saves a drawn-on picture (PNG, base64) next to its original, or with None goes back to the original.
#[tauri::command(async)]
fn mark_shot(h: AppHandle, a: State<App>, note: String, block: String, png: Option<String>) -> Res<()> {
    use base64::Engine as _;
    let mut s = a.store.hold();
    let dir = s.dir(&note);
    let decoded = match &png {
        Some(p) => {
            let bytes = base64::engine::general_purpose::STANDARD.decode(p).map_err(|e| e.to_string())?;
            let size = image::load_from_memory(&bytes).map_err(|e| format!("Could not read the drawing: {e}"))?;
            let name = format!("shot-{}.png", new_id());
            std::fs::write(dir.join(&name), bytes).map_err(|e| format!("Could not save the drawing: {e}"))?;
            Some((name, size.width(), size.height()))
        }
        None => None,
    };
    let n = s.edit(&note, |n| {
        for b in n.blocks.iter_mut().filter(|b| b.id() == block) {
            let Block::Shot { file, original, width, height, .. } = b else { continue };
            let before = std::mem::take(file);
            match decoded.clone() {
                Some((name, w, h)) => {
                    if original.is_some() {
                        let _ = std::fs::remove_file(dir.join(&before));
                    } else {
                        *original = Some(before);
                    }
                    (*file, *width, *height) = (name, w, h);
                }
                None => match original.take() {
                    Some(o) => {
                        let _ = std::fs::remove_file(dir.join(&before));
                        if let Ok((w, h)) = image::image_dimensions(dir.join(&o)) {
                            (*width, *height) = (w, h);
                        }
                        *file = o;
                    }
                    None => *file = before,
                },
            }
        }
    });
    drop(s);
    sent(&h, n);
    Ok(())
}

/// Listens to a note's recordings again and replaces its spoken text. Pictures and typed text stay.
fn retranscribe_now(h: &AppHandle, id: &str) -> Res<()> {
    let a = h.state::<App>();
    let e = engine(&a)?;
    let (audio, dir) = {
        let s = a.store.hold();
        let n = s.note(id).ok_or("That note is gone.")?;
        (n.audio.clone(), s.dir(id))
    };
    if audio.is_empty() {
        return Err("This note has no recording to listen to.".into());
    }
    let mut spoken = vec![];
    for p in &audio {
        for (at, end, heard) in asr::transcribe(&e, &asr::read_wav(&dir.join(&p.file))?)? {
            spoken.push(Block::Speech { id: new_id(), at: p.start + at, end: p.start + end, raw: heard.text.clone(), text: heard.text, edited: false, struck: false });
        }
    }
    let mut s = a.store.hold();
    let (vocab, on) = (s.settings.vocabulary.clone(), s.settings.clean_up);
    let n = s.edit(id, |n| {
        n.blocks.retain(|b| !matches!(b, Block::Speech { .. }));
        for b in spoken {
            n.insert(b);
        }
        clean::clean_blocks(&mut n.blocks, &vocab, on);
    });
    drop(s);
    sent(h, n);
    Ok(())
}
#[tauri::command]
async fn retranscribe(h: AppHandle, id: String) -> Res<()> {
    tauri::async_runtime::spawn_blocking(move || retranscribe_now(&h, &id)).await.map_err(|e| e.to_string())?
}

fn old_root() -> PathBuf {
    std::env::var_os("QUIBBLE_OLD").map(PathBuf::from).unwrap_or_else(|| std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_default().join("Aloud"))
}
/// Copies notes from the earlier version and listens to their recordings again with the better engine.
#[tauri::command]
async fn import_old(h: AppHandle) -> Res<usize> {
    tauri::async_runtime::spawn_blocking(move || {
        let a = h.state::<App>();
        let ids = a.store.hold().import_old(&old_root());
        changed(&h);
        for id in &ids {
            let _ = retranscribe_now(&h, id);
        }
        changed(&h);
        ids.len()
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn download_model(h: AppHandle, a: State<App>, id: String) {
    {
        let mut d = a.downloading.hold();
        if d.is_some() {
            return;
        }
        *d = Some(id.clone());
    }
    changed(&h);
    std::thread::spawn(move || {
        let a = h.state::<App>();
        let to = a.store.hold().root.join("models");
        let m = models::Model::get(&id);
        let tell = |step: &str, done: u64, total: u64| {
            let _ = h.emit("model", json!({ "id": m.id, "step": step, "done": done, "total": total }));
        };
        tell("downloading", 0, 1);
        let r = models::download(m, &to, &tell).and_then(|_| {
            if m.id == "english" {
                *a.models.hold() = to;
                a.broken.store(false, Relaxed);
            }
            forget_loading(&a.store.hold().root);
            // What was just fetched is what people want to use.
            let mut s = a.store.hold();
            s.settings.speech_model = m.id.into();
            s.save_settings();
            drop(s);
            *a.engine.hold() = None;
            engine(&a).map(|_| ())
        });
        *a.downloading.hold() = None;
        let _ = h.emit("model", match r {
            Ok(()) => json!({ "id": m.id, "step": "ready" }),
            Err(e) => json!({ "id": m.id, "step": "failed", "error": e }),
        });
        changed(&h);
    });
}

#[tauri::command]
async fn remove_model(h: AppHandle, id: String) -> Res<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let a = h.state::<App>();
        if a.live.hold().is_some() {
            return Err("Save what you're recording first.".to_string());
        }
        let m = models::Model::get(&id);
        let from = {
            let mut s = a.store.hold();
            if s.settings.speech_model == m.id {
                s.settings.speech_model = "english".into();
                s.save_settings();
            }
            s.root.join("models")
        };
        // Let go of its files. Not while holding the store: loading takes these two the other way round.
        *a.engine.hold() = None;
        let r = models::remove(m, &from);
        changed(&h);
        listen_anew(&h);
        r
    })
    .await
    .map_err(|e| e.to_string())?
}

fn find(a: &App, id: &str) -> Res<Note> {
    a.store.hold().note(id).cloned().ok_or_else(|| "That note is gone.".into())
}
#[tauri::command]
fn agent_text(a: State<App>, id: String) -> Res<String> {
    let n = find(&a, &id)?;
    let dir = a.store.hold().dir(&id);
    Ok(share::markdown(&n, |f| format!("<{}>", dir.join(f).display().to_string().replace('\\', "/"))))
}
/// Writes the plan and opens Claude Code on it. Returns the prompt, which the window also puts on the clipboard.
#[tauri::command(async)]
fn send_claude(a: State<App>, id: String, folder: Option<String>) -> Res<Value> {
    let n = find(&a, &id)?;
    let plan = share::write_plan(&a.store.hold(), &n)?;
    let folder = folder.map(PathBuf::from).filter(|f| f.is_dir()).unwrap_or_else(|| plan.parent().unwrap().into());
    let problem = share::open_claude(&plan, &folder).err();
    Ok(json!({ "prompt": share::prompt(&plan), "problem": problem }))
}
#[tauri::command(async)]
fn export_html(a: State<App>, id: String, to: String) -> Res<()> {
    let n = find(&a, &id)?;
    let page = share::html(&a.store.hold(), &n);
    std::fs::write(&to, page).map_err(|e| format!("Could not export: {e}"))?;
    reveal(Path::new(&to));
    Ok(())
}
#[tauri::command]
fn export_name(title: String) -> String {
    share::file_name(&title) + ".html"
}
fn reveal(p: &Path) {
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new("explorer").raw_arg(format!("/select,\"{}\"", p.display())).spawn();
}
#[tauri::command]
fn open_data_folder(a: State<App>) {
    let _ = std::process::Command::new("explorer").arg(&a.store.hold().root).spawn();
}

// ------------------------------------------------------------------ updates

fn look_for_update(h: &AppHandle) -> Res<bool> {
    let found = update::check()?;
    let any = found.is_some();
    *h.state::<App>().update.hold() = found;
    changed(h);
    Ok(any)
}
#[tauri::command]
async fn check_updates(h: AppHandle) -> Res<bool> {
    tauri::async_runtime::spawn_blocking(move || look_for_update(&h)).await.map_err(|e| e.to_string())?
}
/// The user said yes: download, check, install, start the new version.
#[tauri::command]
async fn install_update(h: AppHandle) -> Res<()> {
    tauri::async_runtime::spawn_blocking(move || update_now(&h, false)).await.map_err(|e| e.to_string())?
}
/// Its own window stays closed after an update nobody asked for.
const QUIETLY: &str = "updated-quietly";
fn update_now(h: &AppHandle, silent: bool) -> Res<()> {
    let a = h.state::<App>();
    let found = a.update.hold().clone().ok_or("There is no update to install.")?;
    if !update::installed() {
        return open_page(&found.page);
    }
    let busy = || if a.live.hold().is_some() { Err("Save what you're recording first, then update.".to_string()) } else { Ok(()) };
    busy()?;
    if a.updating.swap(true, Relaxed) {
        return Ok(());
    }
    changed(h);
    let done = update::download(&found, &|_, done, total| {
        let _ = h.emit("updating", json!({ "done": done, "total": total }));
    })
    .and_then(|setup| {
        // A note that is just being saved is finished first, and nothing new starts from here on.
        let turn = Turn::wait(h);
        busy()?;
        if silent && !win(h, "main").is_some_and(|w| w.is_visible().unwrap_or(false)) {
            let _ = std::fs::write(a.store.hold().root.join(QUIETLY), "");
        }
        update::run(&setup, silent)?;
        std::mem::forget(turn);
        Ok(())
    });
    a.updating.store(false, Relaxed);
    changed(h);
    done.map(|_| leave(h))
}
fn leave(h: &AppHandle) {
    let a = h.state::<App>();
    forget_loading(&a.store.hold().root);
    h.exit(0);
}
#[tauri::command]
fn open_coffee() -> Res<()> {
    std::process::Command::new("explorer").arg("https://buymeacoffee.com/haaardikkk").spawn().map(|_| ()).map_err(|e| e.to_string())
}
fn open_page(url: &str) -> Res<()> {
    if !url.starts_with("https://github.com/") {
        return Err("That page can't be opened.".into());
    }
    std::process::Command::new("explorer").arg(url).spawn().map(|_| ()).map_err(|e| e.to_string())
}

// ------------------------------------------------------------------ start-up

fn bind_shortcuts(h: &AppHandle) {
    let g = h.global_shortcut();
    let _ = g.unregister_all();
    let (talk, shot, pen) = {
        let a = h.state::<App>();
        let s = a.store.hold();
        (s.settings.talk_shortcut.clone(), s.settings.shot_shortcut.clone(), s.settings.pen_shortcut.clone())
    };
    let mut bad = vec![];
    if g.on_shortcut(talk.as_str(), |h, _, e| if e.state == ShortcutState::Pressed { toggle_talk(h) }).is_err() {
        bad.push(talk);
    }
    let shoot = |h: &AppHandle| {
        let h = h.clone();
        std::thread::spawn(move || {
            let note = h.state::<App>().live.hold().as_ref().map(|l| l.note.clone());
            open_region(&h, note);
        });
    };
    if g.on_shortcut(shot.as_str(), move |h, _, e| if e.state == ShortcutState::Pressed { shoot(h) }).is_err() {
        bad.push(shot);
    }
    if g.on_shortcut(pen.as_str(), |h, _, e| if e.state == ShortcutState::Pressed { toggle_pen(h) }).is_err() {
        bad.push(pen);
    }
    *h.state::<App>().shortcut_trouble.hold() = bad;
}

fn windows_setup(app: &tauri::App) -> tauri::Result<()> {
    // A test copy keeps its browser data to itself.
    let own = std::env::var_os("QUIBBLE_HOME").map(|h| PathBuf::from(h).join("webview"));
    let window = |label: &str, page: &str| {
        let w = WebviewWindowBuilder::new(app, label, WebviewUrl::App(page.into()));
        match &own {
            Some(d) => w.data_directory(d.clone()),
            None => w,
        }
    };
    let quietly = std::fs::remove_file(app.state::<App>().store.hold().root.join(QUIETLY)).is_ok();
    window("main", "index.html")
        .visible(!quietly)
        .title("Quibble")
        .inner_size(1280.0, 840.0)
        .min_inner_size(820.0, 560.0)
        .decorations(false)
        .center()
        .disable_drag_drop_handler()
        .build()?;
    let bar = window("bar", "index.html#bar")
        .title("Quibble capture")
        .inner_size(BAR.0, BAR.1)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .visible(false)
        .focused(false)
        .build()?;
    watch_pointer(app.handle().clone());
    let region = window("region", "index.html#region")
        .title("Quibble screenshot")
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .visible(false)
        .focused(false)
        .build()?;
    // Not hidden from screenshots: what is drawn on it belongs in them.
    window("ink", "index.html#ink")
        .title("Quibble pen")
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .visible(false)
        .focused(false)
        .build()?;
    app.webview_windows().values().for_each(mend);
    for w in [bar, region] {
        screen::hide_from_capture(windows::Win32::Foundation::HWND(w.hwnd()?.0 as _));
    }
    Ok(())
}

fn tray(app: &tauri::App) -> tauri::Result<()> {
    use tauri::menu::{Menu, MenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    let item = |id: &str, t: &str| MenuItem::with_id(app, id, t, true, None::<&str>);
    let menu = Menu::with_items(app, &[&item("talk", "Start or save a capture")?, &item("shot", "Take a screenshot")?, &item("open", "Open Quibble")?, &item("quit", "Quit")?])?;
    TrayIconBuilder::new()
        .icon(app.default_window_icon().unwrap().clone())
        .tooltip("Quibble")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|h, e| match e.id().as_ref() {
            "talk" => toggle_talk(h),
            "shot" => open_region(h, h.state::<App>().live.hold().as_ref().map(|l| l.note.clone())),
            "open" => show_main(h),
            _ => {
                let h = h.clone();
                std::thread::spawn(move || {
                    let _turn = Turn::wait(&h);
                    end(&h, true, String::new());
                    leave(&h);
                });
            }
        })
        .on_tray_icon_event(|t, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                show_main(t.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

/// Quibble's windows are drawn by Windows' own web view (WebView2), which can crash like any program. Then it would show
/// Microsoft's error page; instead a window loads again, and if all of it is gone, Quibble starts anew.
fn mend(w: &WebviewWindow) {
    use webview2_com::{Microsoft::Web::WebView2::Win32::*, ProcessFailedEventHandler};
    let h = w.app_handle().clone();
    let recent = Mutex::new(Vec::<std::time::Instant>::new());
    let _ = w.with_webview(move |v| unsafe {
        let Ok(view) = v.controller().CoreWebView2() else { return };
        if let Ok(s) = view.Settings() {
            let _ = s.SetIsBuiltInErrorPageEnabled(false);
        }
        let failed = ProcessFailedEventHandler::create(Box::new(move |view, e| {
            let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
            if let Some(e) = e {
                e.ProcessFailedKind(&mut kind)?;
            }
            match kind {
                COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED => revive(&h),
                COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED | COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE => {
                    let mut r = recent.hold();
                    r.retain(|t| t.elapsed().as_secs() < 60);
                    r.push(std::time::Instant::now());
                    // Loading again doesn't help if it keeps happening.
                    match view {
                        Some(v) if r.len() < 4 => v.Reload()?,
                        _ => revive(&h),
                    }
                }
                // The rest (graphics, sound, network) Windows starts again by itself.
                _ => {}
            }
            Ok(())
        }));
        let _ = view.add_ProcessFailed(&failed, &mut 0);
    });
}

/// Saves what is being said, starts Quibble again and goes on in the same note.
fn revive(h: &AppHandle) {
    static ONCE: AtomicBool = AtomicBool::new(false);
    if ONCE.swap(true, Relaxed) {
        return;
    }
    let h = h.clone();
    std::thread::spawn(move || {
        let a = h.state::<App>();
        let _turn = Turn::wait(&h);
        forget_loading(&a.store.hold().root);
        let note = a.live.hold().as_ref().map(|l| l.note.clone());
        if !win(&h, "main").is_some_and(|w| w.is_visible().unwrap_or(false)) {
            let _ = std::fs::write(a.store.hold().root.join(QUIETLY), "");
        }
        end(&h, true, String::new());
        // A crash long after the last one counts as the first.
        let tries = if STARTED.get().is_some_and(|t| t.elapsed().as_secs() > 60) { 0 } else { tries() };
        if tries < 6 && again(tries + 1, note) {
            std::process::exit(0);
        }
        give_up("The web view keeps closing.");
    });
}
static STARTED: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

fn again(tries: u64, note: Option<String>) -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    std::process::Command::new(exe).arg(format!("{RETRY}{tries}")).args(note.map(|n| format!("{GO_ON}{n}"))).spawn().is_ok()
}

/// The web view can stay busy for a moment after Quibble was last closed, and then no window can
/// open. A fresh start shortly after works, so try that a few times before giving up.
fn start_again(why: &str) -> ! {
    let tries = tries();
    if tries < 6 && why.contains("800700AA") && again(tries + 1, option(GO_ON)) {
        std::process::exit(0);
    }
    give_up(why)
}

fn give_up(why: &str) -> ! {
    use windows::Win32::UI::WindowsAndMessaging::*;
    let text = windows::core::HSTRING::from(format!("Quibble can't draw its window.\n\nIt uses WebView2, a free part of Windows that is missing or damaged on this PC. Your notes are safe.\n\nOpen Microsoft's download page now? Install it, then start Quibble again.\n\n({why})"));
    if unsafe { MessageBoxW(None, &text, windows::core::w!("Quibble"), MB_YESNO | MB_ICONINFORMATION | MB_SETFOREGROUND) } == IDYES {
        let _ = std::process::Command::new("explorer").arg("https://developer.microsoft.com/microsoft-edge/webview2/consumer/").spawn();
    }
    std::process::exit(1);
}

const RETRY: &str = "--retry=";
/// The note that was being recorded when the web view went away.
const GO_ON: &str = "--go-on=";
fn option(name: &str) -> Option<String> {
    std::env::args().find_map(|a| a.strip_prefix(name).map(String::from))
}
fn tries() -> u64 {
    option(RETRY).and_then(|n| n.parse().ok()).unwrap_or(0)
}

fn main() {
    std::thread::sleep(std::time::Duration::from_millis(500 * tries()));
    let _ = STARTED.set(std::time::Instant::now());
    // Asked before anything else, because Tauri has only a bare error for this.
    if tauri::webview_version().is_err() {
        give_up("WebView2 was not found.");
    }
    let mut store = Store::open(store::default_root());
    let mended = std::mem::take(&mut store.mended);
    let models = models::dir(&store.root);
    let mut app = tauri::Builder::default();
    // A test copy (QUIBBLE_HOME) may run beside the real one.
    if std::env::var_os("QUIBBLE_HOME").is_none() {
        app = app.plugin(tauri_plugin_single_instance::init(|h, _, _| show_main(h)));
    }
    app
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .manage(App {
            store: Mutex::new(store),
            engine: Mutex::new(None),
            models: Mutex::new(models),
            live: Mutex::new(None),
            switching: AtomicBool::new(false),
            downloading: Mutex::new(None),
            update: Mutex::new(None),
            updating: AtomicBool::new(false),
            shortcut_trouble: Mutex::new(vec![]),
            news: Mutex::new(mended),
            broken: AtomicBool::new(false),
            region_note: Mutex::new(None),
            pen: AtomicBool::new(false),
            inked: AtomicBool::new(false),
            one_box: AtomicBool::new(false),
            bar_up: AtomicBool::new(false),
            bar_small: AtomicBool::new(true),
            front: std::sync::atomic::AtomicIsize::new(0),
        })
        .invoke_handler(tauri::generate_handler![
            state, news, live, bar_size, pen, inked, next_note, microphones, talk, finish, mute, region, region_done, save_settings, save_project, delete_project, move_notes, delete_notes, merge_notes, rename_note, edit_block,
            revert_block, add_text, delete_block, mark_shot, retranscribe, import_old, check_updates, install_update, open_coffee, download_model, remove_model, agent_text, send_claude, export_html, export_name, open_data_folder
        ])
        .setup(|app| {
            let notes = app.state::<App>().store.hold().root.join("notes");
            let _ = std::fs::create_dir_all(&notes);
            app.asset_protocol_scope().allow_directory(&notes, true)?;
            // Said on the bar too: whoever is talking doesn't see the main window. On its own thread, because the notes are held while saving.
            let h = app.handle().clone();
            let last = Mutex::new(None::<std::time::Instant>);
            let _ = store::UNSAVED.set(Box::new(move |why| {
                if last.hold().replace(std::time::Instant::now()).is_some_and(|t| t.elapsed().as_secs() < 8) {
                    return;
                }
                let h = h.clone();
                std::thread::spawn(move || {
                    let text = format!("Your changes could not be saved ({why}). Is the disk full?");
                    if let Some(l) = h.state::<App>().live.hold().as_mut() {
                        l.trouble = Some(text.clone());
                    }
                    tell_live(&h);
                    toast(&h, "error", text);
                });
            }));
            // Another copy that is already running has made this one leave before it gets here, so nothing is being recorded.
            {
                let a = app.state::<App>();
                let n = a.store.hold().rescue();
                if n > 0 {
                    a.news.hold().push(if n == 1 { "Quibble closed in the middle of a recording. It's back in its note.".into() } else { format!("Quibble closed in the middle of {n} recordings. They're back in their notes.") });
                }
                let plans = a.store.hold().old_plans();
                std::thread::spawn(move || plans.iter().for_each(|p| drop(trash::delete(p))));
            }
            if let Err(e) = windows_setup(app) {
                start_again(&e.to_string());
            }
            tray(app)?;
            bind_shortcuts(app.handle());
            if let Some(n) = option(GO_ON) {
                step(app.handle(), move |h| {
                    if let Err(e) = begin(h, Some(n), false) {
                        toast(h, "error", e);
                    }
                });
            }
            // Load the speech model now so the first capture starts at once.
            let h = app.handle().clone();
            std::thread::spawn(move || {
                let a = h.state::<App>();
                let _ = engine(&a);
                // It may have turned out to be damaged.
                if a.broken.load(Relaxed) || !a.news.hold().is_empty() {
                    changed(&h);
                    let _ = h.emit("news", ());
                }
            });
            let h = app.handle().clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_secs(5));
                let on = h.state::<App>().store.hold().settings.check_updates;
                let mut done = true;
                if on && update::connected() && !h.state::<App>().updating.load(Relaxed) {
                    let found = look_for_update(&h);
                    let auto = h.state::<App>().store.hold().settings.auto_update;
                    done = match found {
                        Ok(true) if auto && update::installed() => update_now(&h, true).is_ok(),
                        found => found.is_ok(),
                    };
                }
                // No internet yet, or in the middle of a recording: soon again.
                std::thread::sleep(std::time::Duration::from_secs(if done { 12 * 3600 } else { 1800 }));
            });
            Ok(())
        })
        .on_window_event(|w, e| {
            // The shortcuts keep working after the window is closed; Quit is in the tray.
            if let tauri::WindowEvent::CloseRequested { api, .. } = e {
                api.prevent_close();
                let _ = w.hide();
            }
        })
        .run(tauri::generate_context!())
        .expect("Quibble could not start");
}
