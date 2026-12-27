//! Finding the speech model, or fetching it once. After that the app never needs the internet.

use crate::asr;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const BASE: &str = "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models";
/// A speech model people can choose. The first one is needed; the others are extra.
pub struct Model {
    pub id: &'static str,
    /// Its folder.
    pub home: &'static str,
    pub archive: &'static str,
    sha: &'static str,
    pub mb: u32,
    pub whisper: bool,
    /// Archive name → name on disk.
    files: &'static [(&'static str, &'static str)],
}
const PARAKEET: &[(&str, &str)] = &[
    ("encoder.int8.onnx", "encoder.int8.onnx"), ("encoder.int8.weights", "encoder.int8.weights"), ("decoder.int8.onnx", "decoder.int8.onnx"),
    ("joiner.int8.onnx", "joiner.int8.onnx"), ("tokens.txt", "tokens.txt"),
];
pub const ALL: [Model; 3] = [
    Model { id: "english", home: "parakeet", archive: "sherpa-onnx-nemo-parakeet-tdt-0.6b-v2-int8.tar.bz2", sha: "32138e576b4f074155bb3c51f3a7c242c741948b5fce2c6e670cfbf43ccd4775", mb: 482, whisper: false, files: PARAKEET },
    Model { id: "europe", home: "parakeet-ultra", archive: "sherpa-onnx-nemo-parakeet-tdt-0.6b-ultra-int8.tar.bz2", sha: "daf0c8a415d98707b4d0815387d9fce02449725710f7447062578a5dd823d50b", mb: 488, whisper: false, files: PARAKEET },
    Model { id: "world", home: "whisper-turbo", archive: "sherpa-onnx-whisper-turbo.tar.bz2", sha: "b11acbbcd660b44a8e0df33724feb5aaa709cf65668f2823d59f656312544f22", mb: 564, whisper: true, files: &[
        ("turbo-encoder.int8.onnx", "encoder.int8.onnx"), ("turbo-decoder.int8.onnx", "decoder.int8.onnx"), ("turbo-tokens.txt", "tokens.txt"),
    ] },
];
impl Model {
    pub fn get(id: &str) -> &'static Model {
        ALL.iter().find(|m| m.id == id).unwrap_or(&ALL[0])
    }
    pub fn is_in(&self, dir: &Path) -> bool {
        self.files.iter().all(|(_, f)| dir.join(self.home).join(f).is_file())
    }
}
const VOICE: (&str, &str) = ("silero_vad.onnx", "9e2449e1087496d8d4caba907f23e0bd3f78d91fa552479bb9c23ac09cbb1fd6");

/// Beside the program first (the portable download ships with it), then the user's own folder.
pub fn dir(root: &Path) -> PathBuf {
    let own = root.join("models");
    std::env::var_os("QUIBBLE_MODELS")
        .map(PathBuf::from)
        .into_iter()
        .chain(std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join("models"))))
        .find(|p| asr::is_installed(p))
        .unwrap_or(own)
}

/// `progress` gets (what is happening, bytes done, bytes in all).
pub fn download(m: &Model, to: &Path, progress: &dyn Fn(&str, u64, u64)) -> Result<(), String> {
    fs::create_dir_all(to).map_err(|e| format!("Could not create the model folder: {e}"))?;
    if crate::screen::free_bytes(to).is_some_and(|b| b < 1_700_000_000) {
        return Err("A speech model needs about 1.7 GB free while it installs. Free up some space and try again.".into());
    }
    let archive = to.join(m.archive);
    fetch(&format!("{BASE}/{}", m.archive), m.sha, &archive, progress)?;
    let tmp = to.join(format!("{}.tmp", m.home));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let total = fs::metadata(&archive).map(|m| m.len()).unwrap_or(0);
    let file = Counting { inner: fs::File::open(&archive).map_err(|e| e.to_string())?, done: 0, told: 0, total, progress };
    let bad = |e: std::io::Error| format!("Could not unpack the speech model: {e}");
    let mut tar = tar::Archive::new(bzip2::read::BzDecoder::new(std::io::BufReader::with_capacity(1 << 20, file)));
    for e in tar.entries().map_err(bad)? {
        let mut e = e.map_err(bad)?;
        // Only the files the engine reads, by name, so nothing in the archive can land elsewhere.
        let name = e.path().ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_default();
        if let Some((_, own)) = m.files.iter().find(|(theirs, _)| *theirs == name) {
            let mut f = fs::File::create(tmp.join(own)).map_err(bad)?;
            std::io::copy(&mut e, &mut f).map_err(bad)?;
        }
    }
    if m.id == ALL[0].id {
        fetch(&format!("{BASE}/{}", VOICE.0), VOICE.1, &to.join(VOICE.0), &|_, _, _| {})?;
    }
    let home = to.join(m.home);
    let _ = fs::remove_dir_all(&home);
    fs::rename(&tmp, &home).map_err(|e| format!("Could not put the speech model in place: {e}"))?;
    let _ = fs::remove_file(&archive);
    if m.is_in(to) { Ok(()) } else { Err("The speech model download is missing files. Try again.".into()) }
}

/// Takes an extra model off the disk again. The English one stays.
pub fn remove(m: &Model, from: &Path) -> Result<(), String> {
    if m.id == ALL[0].id {
        return Err("Quibble needs this one.".into());
    }
    fs::remove_dir_all(from.join(m.home)).map_err(|e| format!("Could not remove it: {e}"))
}

struct Counting<'a, R> {
    inner: R,
    done: u64,
    told: u64,
    total: u64,
    progress: &'a dyn Fn(&str, u64, u64),
}
impl<R: Read> Read for Counting<'_, R> {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(b)?;
        self.done += n as u64;
        if self.done - self.told > 3_000_000 {
            self.told = self.done;
            (self.progress)("unpacking", self.done, self.total);
        }
        Ok(n)
    }
}

fn hash(p: &Path) -> Option<String> {
    let mut f = fs::File::open(p).ok()?;
    let mut h = Sha256::new();
    std::io::copy(&mut f, &mut h).ok()?;
    Some(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Downloads with resume, and refuses a file that isn't exactly the one expected.
pub fn fetch(url: &str, sha: &str, to: &Path, progress: &dyn Fn(&str, u64, u64)) -> Result<(), String> {
    if to.exists() && hash(to).as_deref() == Some(sha) {
        return Ok(());
    }
    let part = to.with_extension("part");
    let have = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    // No limit on the whole download, but a stalled connection gives up.
    let wait = std::time::Duration::from_secs(30);
    let agent = ureq::AgentBuilder::new().timeout_connect(wait).timeout_read(wait).build();
    let mut req = agent.get(url);
    if have > 0 {
        req = req.set("Range", &format!("bytes={have}-"));
    }
    let res = match req.call() {
        Ok(r) => r,
        Err(ureq::Error::Status(416, _)) => {
            let _ = fs::remove_file(&part);
            return Err("The download has to start over. Try again.".into());
        }
        Err(e) => return Err(format!("Could not reach the download. Check your internet connection. ({e})")),
    };
    let resumed = res.status() == 206;
    let mut done = if resumed { have } else { 0 };
    let total = done + res.header("Content-Length").and_then(|l| l.parse::<u64>().ok()).unwrap_or(0);
    let mut f = fs::OpenOptions::new().create(true).write(true).append(resumed).truncate(!resumed).open(&part).map_err(|e| format!("Could not save the download: {e}"))?;
    let mut r = res.into_reader();
    let mut buf = vec![0u8; 1 << 18];
    let mut told = std::time::Instant::now();
    loop {
        let n = r.read(&mut buf).map_err(|e| format!("The download was interrupted. Try again and it continues where it stopped. ({e})"))?;
        if n == 0 {
            break;
        }
        f.write_all(&buf[..n]).map_err(|e| format!("Could not save the download: {e}"))?;
        done += n as u64;
        if told.elapsed().as_millis() > 120 {
            told = std::time::Instant::now();
            progress("downloading", done, total);
        }
    }
    drop(f);
    if done < total {
        return Err("The download was interrupted. Try again and it continues where it stopped.".into());
    }
    if hash(&part).as_deref() != Some(sha) {
        let _ = fs::remove_file(&part);
        return Err("The downloaded file was damaged. Try again.".into());
    }
    fs::rename(&part, to).map_err(|e| e.to_string())
}
