#![windows_subsystem = "windows"]
//! The installer's window: pick a shape, press Install. The work is done by the NSIS installer inside, which runs
//! without a window of its own. Called with arguments (an update does that) it only passes them on.

use serde_json::{json, Value};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::windows::{IconExtWindows, WindowBuilderExtWindows, WindowExtWindows};
use tao::window::{Icon, WindowBuilder};
use wry::{http, WebContext, WebViewBuilder};

const PAYLOAD: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/payload.exe"));
const PAGE: &str = include_str!(concat!(env!("OUT_DIR"), "/page.html"));
const BRICOLAGE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/bricolage.woff2"));
const HANKEN: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/hanken.woff2"));
/// Another name is only for trying the installer out next to a real copy.
const NAME: &str = match option_env!("QUIBBLE_NAME") {
    Some(n) => n,
    None => "Quibble",
};
const LOOK: [&str; 6] = ["orbShape", "orbColor", "orbGlow", "ring", "ringSolid", "ringColors"];

enum Do {
    Drag,
    Minimize,
    Close,
    Tell(Value),
}

fn var(name: &str) -> PathBuf {
    std::env::var_os(name).map(PathBuf::from).unwrap_or_else(std::env::temp_dir)
}
fn default_folder() -> PathBuf {
    var("LOCALAPPDATA").join(NAME)
}
fn program(folder: &Path) -> PathBuf {
    folder.join(format!("{}.exe", if NAME == "Quibble" { "quibble" } else { NAME }))
}
fn settings_file() -> PathBuf {
    std::env::var_os("QUIBBLE_HOME").map(PathBuf::from).unwrap_or_else(|| var("APPDATA").join(NAME)).join("settings.json")
}
fn settings() -> Value {
    std::fs::read(settings_file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).filter(Value::is_object).unwrap_or(json!({}))
}
/// Changes only how the shape looks; everything else in the file stays.
fn keep_look(look: &Value) -> std::io::Result<()> {
    let (file, mut all) = (settings_file(), settings());
    // Quibble itself saves what it can from a damaged file; writing over it here would lose the rest.
    if std::fs::metadata(&file).is_ok_and(|m| m.len() > 0) && all == json!({}) && std::fs::read(&file)?.trim_ascii() != b"{}" {
        return Err(std::io::Error::other("the settings could not be read"));
    }
    for k in LOOK {
        if !look[k].is_null() {
            all[k] = look[k].clone();
        }
    }
    std::fs::create_dir_all(file.parent().unwrap())?;
    let new = file.with_extension("new");
    std::fs::write(&new, serde_json::to_vec_pretty(&all)?)?;
    std::fs::rename(new, file)
}

/// Runs the installer inside with these arguments, exactly as written, and waits for it.
fn run(args: &str) -> Result<(), String> {
    let dir = std::env::temp_dir().join(format!("quibble-setup-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| format!("There is no room to unpack: {e}"))?;
    let exe = dir.join("install.exe");
    let done = std::fs::write(&exe, PAYLOAD).and_then(|_| Command::new(&exe).raw_arg(args).status());
    // Virus scanners like to hold on to new files for a moment.
    for _ in 0..20 {
        if std::fs::remove_dir_all(&dir).is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    match done {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("Windows stopped the installation (code {}).", s.code().unwrap_or(-1))),
        Err(e) => Err(format!("The installation could not start: {e}")),
    }
}

/// A running program can't be opened for writing.
fn is_open(exe: &Path) -> bool {
    exe.is_file() && std::fs::OpenOptions::new().write(true).open(exe).is_err()
}

fn install(m: &Value) -> Result<Value, String> {
    let known = program(&default_folder()).is_file();
    let folder = PathBuf::from(m["folder"].as_str().unwrap_or("").trim().trim_end_matches('\\'));
    let folder = if known || folder.as_os_str().is_empty() { default_folder() } else { folder };
    if !folder.is_absolute() || folder.parent().is_none() || folder.to_string_lossy().contains(['"', '/', '<', '>', '|', '?', '*']) {
        return Err("That folder can't be used. Write a full path, like C:\\Apps\\Quibble.".into());
    }
    // The installer removes this folder's contents when Quibble is uninstalled, so it should be Quibble's own.
    let used = !program(&folder).is_file() && std::fs::read_dir(&folder).is_ok_and(|mut d| d.next().is_some());
    if used {
        return Err("That folder already has other things in it. Pick a new one.".into());
    }
    let exe = program(&folder);
    if is_open(&exe) && m["shut"] != true {
        return Ok(json!({ "step": "open" }));
    }
    // NSIS wants /D last and without quotes.
    run(&format!("/S /D={}", folder.display()))?;
    if !exe.is_file() {
        return Err("The files didn't arrive. A virus scanner may have stopped them.".into());
    }
    let look = keep_look(&m["look"]).is_ok();
    Ok(json!({ "step": "done", "exe": exe, "look": look }))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // Without Windows' web view there is no window to draw in; the installer inside brings it along.
    if !args.is_empty() || wry::webview_version().is_err() {
        if run(&args.join(" ")).is_err() {
            std::process::exit(1);
        }
        return;
    }
    let events = EventLoopBuilder::<Do>::with_user_event().build();
    let (icon, size) = (Icon::from_resource(1, None).ok(), LogicalSize::new(900.0, 580.0));
    let window = WindowBuilder::new().with_title("Quibble Setup").with_inner_size(size).with_resizable(false).with_decorations(false).with_undecorated_shadow(true).with_visible(false).with_window_icon(icon.clone()).with_taskbar_icon(icon).build(&events).expect("window");
    if let Some(m) = window.current_monitor() {
        let (o, s, p) = (window.outer_size(), m.size(), m.position());
        window.set_outer_position(tao::dpi::PhysicalPosition::new(p.x + (s.width as i32 - o.width as i32) / 2, p.y + (s.height as i32 - o.height as i32) / 2));
    }
    unsafe {
        use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
        let _ = DwmSetWindowAttribute(windows::Win32::Foundation::HWND(window.hwnd() as _), DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_ROUND as *const _ as _, 4);
    }

    let now = settings();
    let start = json!({
        "look": { "orbShape": now["orbShape"], "orbColor": now["orbColor"], "orbGlow": now["orbGlow"], "ring": now["ring"], "ringSolid": now["ringSolid"], "ringColors": now["ringColors"] },
        "folder": default_folder(), "update": program(&default_folder()).is_file(), "version": env!("CARGO_PKG_VERSION"),
    });
    let send = events.create_proxy();
    let browser = std::env::temp_dir().join("quibble-setup-view");
    let mut context = WebContext::new(Some(browser.clone()));
    let view = WebViewBuilder::new_with_web_context(&mut context)
        .with_background_color((38, 42, 46, 255))
        .with_initialization_script(format!("window.start = {start}"))
        .with_custom_protocol("quibble".into(), |_, r| {
            let (kind, body): (&str, &[u8]) = match r.uri().path() {
                "/bricolage.woff2" => ("font/woff2", BRICOLAGE),
                "/hanken.woff2" => ("font/woff2", HANKEN),
                _ => ("text/html; charset=utf-8", PAGE.as_bytes()),
            };
            http::Response::builder().header("Content-Type", kind).body(body.into()).unwrap()
        })
        .with_ipc_handler(move |r| {
            let Ok(m) = serde_json::from_str::<Value>(r.body()) else { return };
            let _ = match m["do"].as_str() {
                Some("drag") => send.send_event(Do::Drag),
                Some("minimize") => send.send_event(Do::Minimize),
                Some("close") => send.send_event(Do::Close),
                Some("install") => {
                    let send = send.clone();
                    std::thread::spawn(move || {
                        let done = install(&m).unwrap_or_else(|e| json!({ "step": "failed", "why": e }));
                        let _ = send.send_event(Do::Tell(done));
                    });
                    Ok(())
                }
                Some("start") => {
                    let exe = PathBuf::from(m["exe"].as_str().unwrap_or(""));
                    if exe == program(exe.parent().unwrap_or(Path::new(""))) {
                        let _ = Command::new(&exe).current_dir(exe.parent().unwrap()).spawn();
                    }
                    send.send_event(Do::Close)
                }
                _ => Ok(()),
            };
        })
        .with_url("quibble://localhost/")
        .build(&window);
    // The web view is there but broken: the plain installer inside does the job.
    let Ok(view) = view else {
        drop(window);
        let _ = run("");
        return;
    };
    window.set_visible(true);
    window.set_focus();

    events.run(move |e, _, flow| {
        *flow = ControlFlow::Wait;
        match e {
            Event::UserEvent(Do::Drag) => drop(window.drag_window()),
            Event::UserEvent(Do::Minimize) => window.set_minimized(true),
            Event::UserEvent(Do::Tell(v)) => drop(view.evaluate_script(&format!("tell({v})"))),
            Event::UserEvent(Do::Close) | Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => *flow = ControlFlow::Exit,
            _ => {}
        }
    });
}
