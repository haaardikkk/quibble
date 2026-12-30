//! Getting a note out of the app: a plan with pictures for a coding agent, or one HTML file for a person.

use crate::store::{Block, Note, Store};
use base64::Engine as _;
use std::fs;
use std::path::{Path, PathBuf};

pub fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c)
        } else if !out.ends_with('-') {
            out.push('-')
        }
        if out.len() >= 48 {
            break;
        }
    }
    let s = out.trim_matches('-').to_string();
    if s.is_empty() { "note".into() } else { s }
}

pub fn file_name(title: &str) -> String {
    let s: String = title.chars().map(|c| if "\\/:*?\"<>|…".contains(c) || c.is_control() { ' ' } else { c }).take(80).collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let s = s.trim_end_matches('.').to_string();
    if s.is_empty() { "note".into() } else { s }
}

enum Part<'a> {
    Words(String),
    Typed(&'a str),
    Picture { file: &'a str, caption: &'a str, w: u32, h: u32 },
}

/// The note as it reads: spoken lines run together until something else comes between them.
fn parts(n: &Note) -> Vec<Part<'_>> {
    let mut out: Vec<Part> = vec![];
    for b in &n.blocks {
        match b {
            Block::Speech { text, struck: false, .. } if !text.trim().is_empty() => match out.last_mut() {
                Some(Part::Words(w)) => {
                    w.push(' ');
                    w.push_str(text.trim())
                }
                _ => out.push(Part::Words(text.trim().into())),
            },
            Block::Speech { .. } => {}
            Block::Text { text, .. } if text.trim().is_empty() => {}
            Block::Text { text, .. } => out.push(Part::Typed(text.trim())),
            Block::Shot { struck: true, .. } => {}
            Block::Shot { file, caption, width, height, .. } => out.push(Part::Picture { file, caption: caption.trim(), w: *width, h: *height }),
        }
    }
    out
}

pub fn markdown(n: &Note, picture: impl Fn(&str) -> String) -> String {
    let mut s = format!("# {}\n\n", n.title);
    s += "Feedback spoken aloud while looking at the screen, transcribed offline. A red ring in a picture marks where the speaker was pointing when they said \"this\" or \"here\". ";
    s += "Speech can wander: if the speaker changes their mind, the last decision counts. If a word makes no sense, assume it was misheard and work it out from the context.\n\n";
    let mut shots = 0;
    for p in parts(n) {
        match p {
            Part::Words(t) => s += &format!("{t}\n\n"),
            Part::Typed(t) => s += &format!("> {}\n\n", t.replace('\n', "\n> ")),
            Part::Picture { file, caption, .. } => {
                shots += 1;
                let label = if caption.is_empty() { format!("Screenshot {shots}") } else { caption.replace(['[', ']', '\n'], " ") };
                s += &format!("![{label}]({})\n\n", picture(file));
            }
        }
    }
    s
}

/// Writes plan.md and its pictures to a folder of their own and returns the plan's path.
pub fn write_plan(store: &Store, n: &Note) -> Result<PathBuf, String> {
    let dir = store.root.join("handoff").join(format!("{}-{}", slug(&n.title), &n.id[..n.id.len().min(6)]));
    let fail = |e: std::io::Error| format!("Could not write the plan: {e}");
    fs::create_dir_all(&dir).map_err(fail)?;
    for b in &n.blocks {
        if let Block::Shot { file, struck: false, .. } = b {
            fs::copy(store.dir(&n.id).join(file), dir.join(file)).map_err(fail)?;
        }
    }
    let path = dir.join("plan.md");
    let text = markdown(n, |f| f.to_string()) + "---\n\nTurn this into a short list of tasks, open each picture when its task comes up, then carry the tasks out one by one.\n";
    fs::write(&path, text).map_err(fail)?;
    Ok(path)
}

pub fn prompt(plan: &Path) -> String {
    format!("Read the plan at '{}' and carry it out. The pictures it names are image files in the same folder; open each one when its task comes up.", plan.display())
}

/// Claude Code on the PATH. By its full path, because cmd would prefer a "claude.bat" lying in the project's folder.
fn find_claude() -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let own = std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join(".local/bin"));
    std::env::split_paths(&path).chain(own).filter(|d| d.is_absolute()).flat_map(|d| ["claude.exe", "claude.cmd", "claude.bat"].map(|n| d.join(n))).find(|p| p.is_file())
}

/// Opens a terminal in the project's folder with Claude Code already reading the plan.
pub fn open_claude(plan: &Path, folder: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let Some(claude) = find_claude() else {
        return Err("Claude Code isn't installed. The prompt is on your clipboard, so you can paste it into any agent.".into());
    };
    let claude = claude.display().to_string();
    // cmd would act on these; a plan path containing one is unusual enough to hand over by clipboard instead.
    let prompt = prompt(plan);
    if (prompt.clone() + &claude).contains(['"', '%', '^', '&', '|', '<', '>', '!']) {
        return Err("The notes folder has a special character in its path. The prompt is on your clipboard; paste it into Claude Code.".into());
    }
    std::process::Command::new("cmd")
        .raw_arg(format!("/k \"\"{claude}\" \"{prompt}\"\""))
        .current_dir(folder)
        .creation_flags(0x0000_0010)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not open a terminal: {e}"))
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

pub fn html(store: &Store, n: &Note) -> String {
    let mut body = String::new();
    for p in parts(n) {
        match p {
            Part::Words(t) => body += &format!("<p>{}</p>\n", esc(&t)),
            Part::Typed(t) => body += &format!("<blockquote>{}</blockquote>\n", esc(t).replace('\n', "<br>")),
            Part::Picture { file, caption, w, h } => {
                let Ok(bytes) = fs::read(store.dir(&n.id).join(file)) else { continue };
                let kind = if file.ends_with(".jpg") { "jpeg" } else { "png" };
                let cap = if caption.is_empty() { String::new() } else { format!("<figcaption>{}</figcaption>", esc(caption)) };
                body += &format!("<figure><img width=\"{w}\" height=\"{h}\" alt=\"{}\" src=\"data:image/{kind};base64,{}\">{cap}</figure>\n", esc(if caption.is_empty() { "Screenshot" } else { caption }), base64::engine::general_purpose::STANDARD.encode(bytes));
            }
        }
    }
    let when = chrono::DateTime::parse_from_rfc3339(&n.created).map(|d| d.with_timezone(&chrono::Local).format("%-d %B %Y, %H:%M").to_string()).unwrap_or_default();
    format!(
        r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>{t}</title>
<style>
:root{{color-scheme:light dark;--bg:#ccd0d4;--card:#e2e5e8;--ink:#1a1e22;--dim:#474f56;--line:#a5acb3;--pen:#ad240d}}
@media (prefers-color-scheme:dark){{:root{{--bg:#2a2d31;--card:#373b40;--ink:#eef1f3;--dim:#b0b7bd;--line:#4d5359;--pen:#ff6d4f}}}}
*{{box-sizing:border-box}}body{{margin:0;background:var(--bg);color:var(--ink);font:17px/1.65 "Segoe UI Variable Text","Segoe UI",system-ui,sans-serif}}
main{{max-width:780px;margin:0 auto;padding:56px 20px 80px}}h1{{font-size:2rem;line-height:1.2;margin:0 0 8px;text-wrap:balance}}
time{{color:var(--dim);font-size:.9rem}}p{{margin:1.4em 0}}blockquote{{margin:1.4em 0;padding:12px 18px;background:var(--card);border-radius:10px}}
figure{{margin:28px 0}}img{{display:block;max-width:100%;height:auto;border-radius:10px;border:1px solid var(--line)}}figcaption{{margin-top:8px;color:var(--dim);font-size:.9rem}}
@media print{{body{{background:#fff}}figure{{break-inside:avoid}}}}
</style></head><body><main><h1>{t}</h1><time>{when}</time>
{body}</main></body></html>
"#,
        t = esc(&n.title)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plan_text() {
        let mut n = Note::new(None);
        let say = |at: u64, t: &str, struck| Block::Speech { id: at.to_string(), at, end: at, raw: t.into(), text: t.into(), edited: false, struck };
        n.blocks = vec![
            say(0, "This button is grey.", false),
            say(1, "Nobody finds it.", false),
            say(2, "Remove it.", true),
            Block::Shot { id: "s".into(), at: 3, file: "a.png".into(), original: None, width: 1, height: 1, caption: String::new(), auto: true, struck: false },
            Block::Text { id: "t".into(), at: 4, text: "one\ntwo".into() },
        ];
        let m = markdown(&n, |f| format!("C:/x/{f}"));
        assert!(m.contains("This button is grey. Nobody finds it.\n\n![Screenshot 1](C:/x/a.png)\n\n> one\n> two"), "{m}");
        assert!(!m.contains("Remove it"));
    }
    #[test]
    fn names() {
        assert_eq!(slug("Trail page: the button…"), "trail-page-the-button");
        assert_eq!(file_name("a/b: c?"), "a b c");
    }
}
