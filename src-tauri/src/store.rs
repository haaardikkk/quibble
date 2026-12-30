//! Notes, projects and settings, kept as plain JSON files the user can read and back up.

use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};

/// Takes a lock even if whoever held it before crashed: one failed step must not take the rest of the app with it.
pub trait Hold<T> {
    fn hold(&self) -> MutexGuard<'_, T>;
}
impl<T> Hold<T> for Mutex<T> {
    fn hold(&self) -> MutexGuard<'_, T> {
        self.lock().unwrap_or_else(|e| e.into_inner())
    }
}

pub fn new_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()[..16].to_string()
}
pub fn now() -> String {
    Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub theme: String,
    pub talk_shortcut: String,
    pub shot_shortcut: String,
    pub pen_shortcut: String,
    pub microphone: Option<String>,
    /// Names and jargon the speech model should spell correctly.
    pub vocabulary: Vec<String>,
    /// Take a picture when the speaker says "this button", "right here"…
    pub auto_shots: bool,
    pub clean_up: bool,
    /// Save by itself after this many quiet seconds; 0 = never.
    pub quiet_stop_secs: u64,
    pub hide_main: bool,
    /// Shrink the capture bar into a sphere until it is pointed at.
    pub small_bar: bool,
    /// The shape of dots: which one, its colour (empty = steel, several with commas = gradient), whether it has an outline, and how many dots, how large and how lively, in percent.
    pub orb_shape: String,
    pub orb_color: String,
    pub orb_glow: bool,
    /// The outline around it: "flow" mixes up to four colours, "solid" is one.
    pub ring: String,
    pub ring_solid: String,
    pub ring_colors: String,
    pub orb_dots: u32,
    pub orb_size: u32,
    pub orb_move: u32,
    /// Leave the pauses out of saved recordings.
    pub cut_silence: bool,
    pub check_updates: bool,
    /// Install a new version without asking, while nothing is being recorded.
    pub auto_update: bool,
    /// Which of models::ALL listens, and for the ones that can be told, the language ("" = work it out).
    pub speech_model: String,
    pub speech_language: String,
    /// The user said no to this version; the next one is mentioned again.
    pub skip_version: Option<String>,
    pub target_project: Option<String>,
    pub welcomed: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "system".into(),
            talk_shortcut: "Alt+Shift+N".into(),
            shot_shortcut: "Alt+Shift+S".into(),
            pen_shortcut: "Alt+Shift+D".into(),
            microphone: None,
            vocabulary: ["GitHub", "TypeScript", "JavaScript", "Tailwind", "Supabase", "Vercel", "Figma", "Next.js", "Claude Code"].map(String::from).to_vec(),
            auto_shots: true,
            clean_up: true,
            quiet_stop_secs: 60,
            hide_main: true,
            small_bar: true,
            orb_shape: "sphere".into(),
            orb_color: String::new(),
            orb_glow: true,
            ring: "flow".into(),
            ring_solid: "#ffffff".into(),
            ring_colors: "#2fd673,#3b7cff,#ff4a4a".into(),
            orb_dots: 100,
            orb_size: 100,
            orb_move: 100,
            cut_silence: true,
            check_updates: true,
            auto_update: false,
            speech_model: "english".into(),
            speech_language: String::new(),
            skip_version: None,
            target_project: None,
            welcomed: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub pinned: bool,
    /// The code folder an agent should open for this project.
    #[serde(default)]
    pub folder: Option<String>,
    pub created: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Block {
    Speech {
        id: String,
        /// Position on the note's timeline.
        at: u64,
        end: u64,
        /// Exactly what the model heard.
        raw: String,
        /// Cleaned up, or edited by hand.
        text: String,
        #[serde(default)]
        edited: bool,
        /// Taken back by the speaker ("scrap that").
        #[serde(default)]
        struck: bool,
    },
    Shot {
        id: String,
        at: u64,
        file: String,
        /// The untouched picture, once something has been drawn on `file`.
        #[serde(default)]
        original: Option<String>,
        width: u32,
        height: u32,
        #[serde(default)]
        caption: String,
        #[serde(default)]
        auto: bool,
        /// Taken back by the speaker, like the words around it.
        #[serde(default)]
        struck: bool,
    },
    Text { id: String, at: u64, text: String },
}
impl Block {
    pub fn id(&self) -> &str {
        match self {
            Block::Speech { id, .. } | Block::Shot { id, .. } | Block::Text { id, .. } => id,
        }
    }
    pub fn at(&self) -> u64 {
        match self {
            Block::Speech { at, .. } | Block::Shot { at, .. } | Block::Text { at, .. } => *at,
        }
    }
    /// Moves the block's times, for when its recording gets shorter.
    pub fn retime(&mut self, f: impl Fn(u64) -> u64) {
        match self {
            Block::Speech { at, end, .. } => (*at, *end) = (f(*at), f(*end)),
            Block::Shot { at, .. } | Block::Text { at, .. } => *at = f(*at),
        }
    }
    fn shift(&mut self, by: u64) {
        match self {
            Block::Speech { at, end, .. } => {
                *at += by;
                *end += by
            }
            Block::Shot { at, .. } | Block::Text { at, .. } => *at += by,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioPart {
    pub file: String,
    pub start: u64,
    pub len: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: String,
    pub title: String,
    #[serde(default = "yes")]
    pub auto_title: bool,
    #[serde(default)]
    pub project: Option<String>,
    pub created: String,
    pub updated: String,
    #[serde(default)]
    pub duration: u64,
    #[serde(default)]
    pub blocks: Vec<Block>,
    #[serde(default)]
    pub audio: Vec<AudioPart>,
}
fn yes() -> bool {
    true
}

impl Note {
    pub fn new(project: Option<String>) -> Self {
        let t = now();
        Self { id: new_id(), title: "New note".into(), auto_title: true, project, created: t.clone(), updated: t, duration: 0, blocks: vec![], audio: vec![] }
    }

    /// Keeps the note in the order things happened: a sentence that began before a screenshot goes above it.
    pub fn insert(&mut self, b: Block) {
        let i = self.blocks.iter().rposition(|x| x.at() <= b.at()).map(|i| i + 1).unwrap_or(0);
        self.blocks.insert(i, b);
    }

    /// Adds the recordings among `files` that the note doesn't know about. Returns whether there were any.
    fn adopt(&mut self, dir: &Path, files: &[PathBuf]) -> bool {
        let mut any = false;
        for p in files {
            let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
            if !name.starts_with("voice-") || !name.ends_with(".wav") || self.audio.iter().any(|a| a.file == name) {
                continue;
            }
            let len = wav_ms(&dir.join(&name));
            if len >= 1000 {
                self.audio.push(AudioPart { file: name, start: self.duration, len });
                self.duration += len;
                any = true;
            }
        }
        any
    }

    pub fn touch(&mut self) {
        self.updated = now();
        if self.auto_title {
            self.title = self.make_title();
        }
    }

    fn make_title(&self) -> String {
        let typed = self.blocks.iter().find_map(|b| match b {
            Block::Text { text, .. } => text.lines().map(str::trim).find(|l| !l.is_empty()),
            _ => None,
        });
        // The first spoken sentence with some substance; "So, um." makes a poor name.
        let spoken = self
            .blocks
            .iter()
            .filter_map(|b| match b {
                Block::Speech { text, struck: false, .. } if !text.trim().is_empty() => Some(text.as_str()),
                _ => None,
            })
            .flat_map(crate::clean::sentences)
            .take(4)
            .fold(None::<String>, |best, s| match best {
                Some(b) if b.split_whitespace().count() >= 4 => Some(b),
                _ => Some(s.trim().to_string()),
            });
        // A detail typed on the side ("same on mobile") shouldn't name a note that was mostly spoken.
        let spoken = spoken.map(|s| strip_lead(&s));
        let t = match (spoken, typed) {
            (Some(s), Some(t)) if s.split_whitespace().count() < 4 => t.into(),
            (Some(s), _) => s,
            (None, t) => t.unwrap_or_default().into(),
        };
        let t = t.trim().trim_end_matches(['.', ',']).to_string();
        if t.is_empty() {
            return if self.blocks.is_empty() { "New note".into() } else { "Screenshot".into() };
        }
        if t.chars().count() <= 72 {
            return t;
        }
        let cut: String = t.chars().take(72).collect();
        let cut = cut.rsplit_once(' ').map(|(a, _)| a.to_string()).unwrap_or(cut);
        format!("{}…", cut.trim_end_matches([',', ' ']))
    }
}

/// "Okay so, the button is grey" → "The button is grey".
fn strip_lead(s: &str) -> String {
    let mut s = s.trim();
    while let Some((w, rest)) = s.split_once(' ') {
        let word = w.trim_end_matches(',').to_lowercase();
        if !["okay", "ok", "so", "and", "um", "uh", "well", "yeah", "alright", "also", "oh"].contains(&word.as_str()) || rest.split_whitespace().count() < 3 {
            break;
        }
        s = rest;
    }
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

pub struct Store {
    pub root: PathBuf,
    pub settings: Settings,
    pub projects: Vec<Project>,
    pub notes: Vec<Note>,
    /// Files that were damaged when they were opened, in words for the user.
    pub mended: Vec<String>,
}

fn read<T: serde::de::DeserializeOwned>(p: &Path) -> Option<T> {
    serde_json::from_slice(&fs::read(p).ok()?).ok()
}
/// A virus scanner or a backup may hold a file for a moment.
fn patiently<T>(f: impl Fn() -> std::io::Result<T>) -> std::io::Result<T> {
    for _ in 0..8 {
        match f() {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound && e.kind() != std::io::ErrorKind::StorageFull => std::thread::sleep(std::time::Duration::from_millis(40)),
            r => return r,
        }
    }
    f()
}
/// Told when something could not be saved.
pub static UNSAVED: OnceLock<Box<dyn Fn(String) + Send + Sync>> = OnceLock::new();
/// Writes beside the file and swaps it in, so neither a crash nor a power cut leaves half a note.
fn write<T: Serialize>(p: &Path, v: &T) {
    let _ = fs::create_dir_all(p.parent().unwrap());
    let tmp = p.with_extension("tmp");
    let done = serde_json::to_vec_pretty(v).map_err(std::io::Error::other).and_then(|b| {
        patiently(|| {
            let mut f = fs::File::create(&tmp)?;
            f.write_all(&b)?;
            f.sync_all()?;
            drop(f);
            fs::rename(&tmp, p)
        })
    });
    if let (Err(e), Some(tell)) = (done, UNSAVED.get()) {
        tell(e.to_string());
    }
}

/// Reads one of our files. What `whole` can't read is kept aside under another name, and `parts` saves what it can.
/// The flag says whether that was needed.
fn open_or_mend<T: serde::de::DeserializeOwned>(p: &Path, parts: impl FnOnce(serde_json::Value) -> Option<T>) -> (Option<T>, bool) {
    let Ok(bytes) = patiently(|| fs::read(p)) else { return (None, false) };
    if let Ok(v) = serde_json::from_slice(&bytes) {
        return (Some(v), false);
    }
    let name = format!("{}.damaged-{}.json", p.file_stem().unwrap_or_default().to_string_lossy(), chrono::Local::now().format("%Y%m%d-%H%M%S"));
    let _ = fs::write(p.with_file_name(name), &bytes);
    (parts(serde_json::from_slice(&bytes).unwrap_or_default()), true)
}
/// Every setting that still makes sense; one bad value doesn't cost the others.
fn settings_from(v: serde_json::Value) -> Option<Settings> {
    let mut good = serde_json::to_value(Settings::default()).ok()?;
    for (k, v) in v.as_object()?.clone() {
        let before = good[&k].clone();
        good[&k] = v;
        if serde_json::from_value::<Settings>(good.clone()).is_err() {
            good[&k] = before;
        }
    }
    serde_json::from_value(good).ok()
}
fn list_from<T: serde::de::DeserializeOwned>(v: &serde_json::Value) -> Vec<T> {
    v.as_array().into_iter().flatten().filter_map(|x| serde_json::from_value(x.clone()).ok()).collect()
}
/// A note from what is left of its file, or only from the pictures and recordings beside it.
fn note_from(dir: &Path, mut v: serde_json::Value) -> Option<Note> {
    let id = dir.file_name()?.to_str()?.to_string();
    if v.is_object() {
        v["blocks"] = serde_json::to_value(list_from::<Block>(&v["blocks"])).ok()?;
        v["audio"] = serde_json::to_value(list_from::<AudioPart>(&v["audio"])).ok()?;
        if let Ok(n) = serde_json::from_value(v) {
            return Some(n);
        }
    }
    let when = |p: &Path| fs::metadata(p).and_then(|m| m.modified()).ok();
    let mut files: Vec<PathBuf> = fs::read_dir(dir).ok()?.flatten().map(|f| f.path()).collect();
    files.sort_by_key(|p| when(p));
    let mut n = Note::new(None);
    n.id = id;
    n.title = "Rescued note".into();
    n.auto_title = false;
    if let Some(t) = files.first().and_then(|p| when(p)) {
        n.created = chrono::DateTime::<Utc>::from(t).to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    }
    for p in &files {
        let name = p.file_name()?.to_string_lossy().into_owned();
        let picture = name.starts_with("shot-") && [".png", ".jpg"].iter().any(|e| name.ends_with(e)) && !name.contains("-original");
        if let (true, Ok((width, height))) = (picture, image::image_dimensions(p)) {
            n.blocks.push(Block::Shot { id: new_id(), at: 0, file: name, original: None, width, height, caption: String::new(), auto: false, struck: false });
        }
    }
    n.adopt(dir, &files);
    (!n.blocks.is_empty() || !n.audio.is_empty()).then_some(n)
}
/// How long a recording is.
fn wav_ms(p: &Path) -> u64 {
    hound::WavReader::open(p).map(|r| r.duration() as u64 * 1000 / r.spec().sample_rate.max(1) as u64).unwrap_or(0)
}
/// Only the last part of a path that came from a file, so it can't point somewhere else.
fn plain(name: &str) -> Option<String> {
    let n = Path::new(name).file_name()?.to_str()?;
    (n == name && !n.contains(':')).then(|| n.to_string())
}

pub fn default_root() -> PathBuf {
    if let Some(p) = std::env::var_os("QUIBBLE_HOME") {
        return p.into();
    }
    std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join(option_env!("QUIBBLE_FOLDER").unwrap_or("Quibble"))
}

impl Store {
    pub fn open(root: PathBuf) -> Self {
        let (mut notes, mut bad) = (vec![], vec![]);
        for e in fs::read_dir(root.join("notes")).into_iter().flatten().flatten() {
            let (n, mended): (Option<Note>, bool) = open_or_mend(&e.path().join("note.json"), |v| note_from(&e.path(), v));
            if let (Some(n), true) = (&n, mended) {
                bad.push(n.id.clone());
            }
            notes.extend(n);
        }
        notes.sort_by(|a, b| b.created.cmp(&a.created));
        let (settings, bad_settings) = open_or_mend(&root.join("settings.json"), settings_from);
        let (projects, bad_projects) = open_or_mend(&root.join("projects.json"), |v| Some(list_from::<Project>(&v)));
        let mut settings: Settings = settings.unwrap_or_default();
        // There was a cat once.
        if settings.orb_shape == "cat" {
            settings.orb_shape = Settings::default().orb_shape;
        }
        let mut s = Self { settings, projects: projects.unwrap_or_default(), notes, root, mended: vec![] };
        // Write the good version back, or the next start would find the same damage again.
        if bad_settings {
            s.save_settings();
            s.mended.push("The settings file was damaged. Quibble kept what it could read.".into());
        }
        if bad_projects {
            s.save_projects();
            s.mended.push("The list of projects was damaged. Quibble kept what it could read.".into());
        }
        if !bad.is_empty() {
            bad.iter().for_each(|id| s.save(id));
            s.mended.push(if bad.len() == 1 { "A note's file was damaged. Quibble kept what it could read.".into() } else { format!("The files of {} notes were damaged. Quibble kept what it could read.", bad.len()) });
        }
        s
    }
    /// Recordings that were cut off by a crash or a power cut go back into their notes. Only while nothing is being recorded.
    pub fn rescue(&mut self) -> usize {
        let mut found = vec![];
        for n in &mut self.notes {
            let dir = self.root.join("notes").join(&n.id);
            let mut files: Vec<PathBuf> = fs::read_dir(&dir).into_iter().flatten().flatten().map(|f| f.path()).collect();
            files.sort_by_key(|p| fs::metadata(p).and_then(|m| m.modified()).ok());
            if n.adopt(&dir, &files) {
                found.push(n.id.clone());
            }
        }
        found.iter().for_each(|id| self.save(id));
        found.len()
    }
    /// Plans handed to an agent hold copies of the pictures. Those of deleted notes go after two weeks.
    pub fn old_plans(&self) -> Vec<PathBuf> {
        let old = |p: &Path| fs::metadata(p.join("plan.md")).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e.as_secs() > 14 * 86_400));
        let theirs = |p: &Path| p.file_name().and_then(|n| n.to_str()?.rsplit_once('-')).is_some_and(|(_, id)| id.len() == 6 && self.notes.iter().any(|n| n.id.starts_with(id)));
        fs::read_dir(self.root.join("handoff")).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| old(p) && !theirs(p)).collect()
    }
    pub fn dir(&self, note: &str) -> PathBuf {
        self.root.join("notes").join(note)
    }
    pub fn save_settings(&self) {
        write(&self.root.join("settings.json"), &self.settings);
    }
    pub fn save_projects(&self) {
        write(&self.root.join("projects.json"), &self.projects);
    }
    pub fn save(&self, id: &str) {
        if let Some(n) = self.note(id) {
            write(&self.dir(id).join("note.json"), n);
        }
    }
    pub fn note(&self, id: &str) -> Option<&Note> {
        self.notes.iter().find(|n| n.id == id)
    }
    /// Changes a note, refreshes its title and date, and saves it.
    pub fn edit(&mut self, id: &str, f: impl FnOnce(&mut Note)) -> Option<Note> {
        let n = self.notes.iter_mut().find(|n| n.id == id)?;
        f(n);
        n.touch();
        let n = n.clone();
        self.save(id);
        Some(n)
    }
    pub fn add(&mut self, n: Note) {
        let id = n.id.clone();
        self.notes.push(n);
        self.notes.sort_by(|a, b| b.created.cmp(&a.created));
        self.save(&id);
    }
    pub fn delete(&mut self, id: &str) -> Result<(), String> {
        let dir = self.dir(id);
        if dir.exists() {
            trash::delete(&dir).map_err(|e| format!("Could not move the note to the Recycle Bin: {e}"))?;
        }
        self.notes.retain(|n| n.id != id);
        Ok(())
    }
    pub fn project(&self, id: Option<&str>) -> Option<&Project> {
        self.projects.iter().find(|p| Some(p.id.as_str()) == id)
    }

    /// Folds several notes into the oldest one, in the order they were said.
    pub fn merge(&mut self, ids: &[String]) -> Result<String, String> {
        let mut parts: Vec<Note> = self.notes.iter().filter(|n| ids.contains(&n.id)).cloned().collect();
        if parts.len() < 2 {
            return Err("Pick at least two notes to merge.".into());
        }
        parts.sort_by(|a, b| a.created.cmp(&b.created));
        let mut into = parts.remove(0);
        let home = self.dir(&into.id);
        let mut copied: Vec<PathBuf> = vec![];
        for p in &mut parts {
            let by = into.duration;
            let mut files = vec![];
            for b in &mut p.blocks {
                if let Block::Shot { file, original, .. } = b {
                    files.push(file);
                    files.extend(original);
                }
            }
            files.extend(p.audio.iter_mut().map(|a| &mut a.file));
            for f in files {
                let from = self.root.join("notes").join(&p.id).join(&*f);
                // Notes from the old app all name their files alike.
                if home.join(&*f).exists() {
                    *f = format!("{}-{f}", new_id());
                }
                let to = home.join(&*f);
                // A picture that is already missing shouldn't keep the rest apart.
                if !from.exists() {
                    continue;
                }
                if let Err(e) = fs::copy(from, &to) {
                    copied.iter().chain([&to]).for_each(|c| drop(fs::remove_file(c)));
                    return Err(format!("Could not merge: {e}"));
                }
                copied.push(to);
            }
            into.blocks.extend(p.blocks.iter().cloned().map(|mut b| {
                b.shift(by);
                b
            }));
            into.audio.extend(p.audio.iter().cloned().map(|mut a| {
                a.start += by;
                a
            }));
            into.duration += p.duration;
        }
        let id = into.id.clone();
        self.edit(&id, |n| *n = into);
        for p in parts {
            self.delete(&p.id)?;
        }
        Ok(id)
    }

    /// Brings notes over from the earlier version of this app. Its files are only read.
    pub fn import_old(&mut self, old: &Path) -> Vec<String> {
        let mut added = vec![];
        for e in fs::read_dir(old.join("sessions")).into_iter().flatten().flatten() {
            let Some(v) = read::<serde_json::Value>(&e.path().join("session.json")) else { continue };
            let s = |v: &serde_json::Value, k: &str| v[k].as_str().unwrap_or("").to_string();
            let id: String = s(&v, "id").chars().filter(char::is_ascii_alphanumeric).take(16).collect();
            if id.is_empty() || self.note(&id).is_some() {
                continue;
            }
            let dir = self.dir(&id);
            let _ = fs::create_dir_all(&dir);
            let mut n = Note::new(None);
            n.id = id.clone();
            n.created = s(&v, "createdAtIso");
            n.duration = v["durationMs"].as_u64().unwrap_or(0);
            let list = |k: &str| v[k].as_array().cloned().unwrap_or_default();
            let mut start = 0;
            for f in list("audioFiles").iter().filter_map(|f| plain(f.as_str()?)) {
                if fs::copy(e.path().join(&f), dir.join(&f)).is_ok() {
                    let len = wav_ms(&dir.join(&f));
                    n.audio.push(AudioPart { file: f, start, len });
                    start += len;
                }
            }
            let mut at = 0;
            for b in list("document") {
                let find = |k: &str, key: &str| list(k).into_iter().find(|x| x["id"] == b[key]);
                if let Some(x) = find("segments", "segmentId") {
                    at = x["startMs"].as_u64().unwrap_or(at);
                    let t = s(&x, "text");
                    n.blocks.push(Block::Speech { id: new_id(), at, end: x["endMs"].as_u64().unwrap_or(at), raw: t.clone(), text: t, edited: false, struck: false });
                } else if let Some(x) = find("screenshots", "screenshotId") {
                    let Some(file) = plain(&s(&x, "fileName")) else { continue };
                    if fs::copy(e.path().join("shots").join(&file), dir.join(&file)).is_ok() {
                        at = x["timelineMs"].as_u64().unwrap_or(at);
                        n.blocks.push(Block::Shot { id: new_id(), at, file, original: None, width: x["width"].as_u64().unwrap_or(0) as u32, height: x["height"].as_u64().unwrap_or(0) as u32, caption: s(&x, "caption"), auto: x["auto"].as_bool().unwrap_or(false), struck: false });
                    }
                } else if let Some(x) = find("notes", "noteId") {
                    n.blocks.push(Block::Text { id: new_id(), at, text: s(&x, "text") });
                }
            }
            n.touch();
            self.add(n);
            added.push(id);
        }
        added
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn say(at: u64, t: &str) -> Block {
        Block::Speech { id: new_id(), at, end: at + 500, raw: t.into(), text: t.into(), edited: false, struck: false }
    }
    fn shot(at: u64) -> Block {
        Block::Shot { id: new_id(), at, file: "a.png".into(), original: None, width: 1, height: 1, caption: String::new(), auto: false, struck: false }
    }

    #[test]
    fn a_sentence_goes_above_the_shot_taken_during_it() {
        let mut n = Note::new(None);
        n.insert(shot(1500));
        n.insert(say(1000, "this button is grey"));
        n.insert(say(3000, "and this one too"));
        let order: Vec<u64> = n.blocks.iter().map(|b| b.at()).collect();
        assert_eq!(order, [1000, 1500, 3000]);
    }

    #[test]
    fn titles_skip_throat_clearing() {
        let mut n = Note::new(None);
        n.insert(say(0, "Okay so. The empty state reads like an error."));
        n.touch();
        assert_eq!(n.title, "The empty state reads like an error");
    }

    #[test]
    fn titles_prefer_what_was_said() {
        let mut n = Note::new(None);
        n.insert(say(0, "Okay so, this button is basically invisible."));
        n.insert(Block::Text { id: new_id(), at: 900, text: "Same on mobile".into() });
        n.touch();
        assert_eq!(n.title, "This button is basically invisible");
        n.blocks.remove(0);
        n.touch();
        assert_eq!(n.title, "Same on mobile");
    }

    #[test]
    fn the_cat_becomes_a_sphere() {
        let root = std::env::temp_dir().join(format!("quibble-test-{}", new_id()));
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("settings.json"), r#"{"orbGlow":false,"orbShape":"cat","talkShortcut":"Alt+T"}"#).unwrap();
        let s = Store::open(root.clone()).settings;
        assert_eq!((s.orb_glow, s.orb_shape.as_str(), s.talk_shortcut.as_str()), (false, "sphere", "Alt+T"));
        let _ = fs::remove_dir_all(root);
    }

    fn home() -> PathBuf {
        let root = std::env::temp_dir().join(format!("quibble-test-{}", new_id()));
        fs::create_dir_all(&root).unwrap();
        root
    }
    fn wav(p: &Path, seconds: u32) {
        let mut w = hound::WavWriter::create(p, hound::WavSpec { channels: 1, sample_rate: 16_000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int }).unwrap();
        (0..seconds * 16_000).for_each(|_| w.write_sample(9i16).unwrap());
        w.finalize().unwrap();
    }

    #[test]
    fn damage_costs_only_what_is_damaged() {
        let root = home();
        fs::write(root.join("settings.json"), r#"{"talkShortcut":"Alt+T","orbDots":"many","welcomed":true}"#).unwrap();
        fs::write(root.join("projects.json"), r#"[{"id":"a","name":"Shop","created":"x"},{"id":5}]"#).unwrap();
        // One with a block nobody knows, one that a power cut left empty.
        for id in ["odd", "empty"] {
            fs::create_dir_all(root.join("notes").join(id)).unwrap();
        }
        fs::write(root.join("notes/odd/note.json"), r#"{"id":"odd","title":"T","created":"2026","updated":"2026","blocks":[{"kind":"text","id":"1","at":0,"text":"kept"},{"kind":"hologram"}]}"#).unwrap();
        fs::write(root.join("notes/empty/note.json"), "").unwrap();
        wav(&root.join("notes/empty/voice-1.wav"), 2);
        let s = Store::open(root.clone());
        assert_eq!((s.settings.talk_shortcut.as_str(), s.settings.orb_dots, s.settings.welcomed), ("Alt+T", 100, true));
        assert_eq!(s.projects.len(), 1);
        assert_eq!(s.note("odd").unwrap().blocks.len(), 1);
        assert_eq!((s.note("empty").unwrap().audio.len(), s.note("empty").unwrap().duration), (1, 2000));
        assert_eq!(s.mended.len(), 3);
        // The damaged files are still there, and the next start has nothing to mend.
        assert_eq!(fs::read_dir(&root).unwrap().flatten().filter(|f| f.file_name().to_string_lossy().contains(".damaged-")).count(), 2);
        let again = Store::open(root.clone());
        assert!(again.mended.is_empty() && again.notes.len() == 2);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_recording_cut_off_by_a_crash_is_kept() {
        let mut s = Store::open(home());
        let mut n = Note::new(None);
        n.duration = 3000;
        n.audio.push(AudioPart { file: "voice-a.wav".into(), start: 0, len: 3000 });
        let id = n.id.clone();
        s.add(n);
        wav(&s.dir(&id).join("voice-a.wav"), 3);
        wav(&s.dir(&id).join("voice-b.wav"), 2);
        assert_eq!((s.rescue(), s.rescue()), (1, 0));
        let n = Store::open(s.root.clone()).note(&id).unwrap().clone();
        assert_eq!((n.audio[1].start, n.duration), (3000, 5000));
        let _ = fs::remove_dir_all(&s.root);
    }

    #[test]
    fn merging_files_with_the_same_name() {
        let mut s = Store::open(home());
        let ids: Vec<String> = ["one", "two"].iter().map(|text| {
            let mut n = Note::new(None);
            n.blocks.push(shot(0));
            let id = n.id.clone();
            s.add(n);
            fs::write(s.dir(&id).join("a.png"), text).unwrap();
            id
        }).collect();
        let kept = s.merge(&ids).unwrap();
        let mut seen: Vec<String> = s.note(&kept).unwrap().blocks.iter().map(|b| if let Block::Shot { file, .. } = b { fs::read_to_string(s.dir(&kept).join(file)).unwrap() } else { String::new() }).collect();
        seen.sort();
        assert_eq!(seen, ["one", "two"]);
        let _ = fs::remove_dir_all(&s.root);
    }

    #[test]
    fn names_from_files_stay_in_their_folder() {
        assert_eq!(plain("a.wav").as_deref(), Some("a.wav"));
        assert!(["..\\..\\x.wav", "../x", "C:\\x.wav", "C:x", "..", ""].iter().all(|n| plain(n).is_none()));
    }

    #[test]
    fn merging_keeps_order_files_and_time() {
        let root = std::env::temp_dir().join(format!("quibble-test-{}", new_id()));
        let mut s = Store::open(root.clone());
        let (mut a, mut b) = (Note::new(None), Note::new(None));
        a.created = "2026-01-01T00:00:00Z".into();
        a.duration = 2000;
        a.blocks.push(say(100, "first thing"));
        b.created = "2026-01-02T00:00:00Z".into();
        b.blocks.push(say(50, "second thing"));
        b.audio.push(AudioPart { file: "v.wav".into(), start: 0, len: 900 });
        let ids = [b.id.clone(), a.id.clone()];
        s.add(a);
        s.add(b);
        fs::write(s.dir(&ids[0]).join("v.wav"), b"x").unwrap();
        let kept = s.merge(&ids).unwrap();
        let n = Store::open(root.clone()).note(&kept).unwrap().clone();
        assert_eq!(n.blocks.iter().map(|b| b.at()).collect::<Vec<_>>(), [100, 2050]);
        assert_eq!(n.audio[0].start, 2000);
        assert!(s.dir(&kept).join("v.wav").exists());
        let _ = fs::remove_dir_all(root);
    }
}
