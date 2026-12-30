//! A live recording: microphone → file, voice detector → speech model, plus the last half minute of screen frames
//! so a picture can be taken from the moment "this button" was said, not from when it was understood.

use crate::command;
use crate::asr::{Engine, Follower, Resampler, Spoken, Splitter, Steady, RATE};
use crate::store::Hold;
use crate::{clean, screen};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub struct Picture {
    pub at: u64,
    pub image: image::RgbaImage,
    /// Where the pointer was, in the picture's pixels.
    pub pointer: (i32, i32),
}

pub enum Event {
    Level { bands: [f32; BANDS], ms: u64, quiet_ms: u64 },
    Partial(String),
    Final { at: u64, end: u64, text: String },
    Pointed(Picture),
    /// Someone asked for a screenshot out loud.
    Asked(Picture),
    /// "Draw a box" was said.
    Draw,
    /// "Stop the recording."
    End,
    /// "Start a new note."
    Next,
    /// The microphone failed or fell silent. Empty: it works again.
    Trouble(String),
}

/// Where someone spoke, in ms from the start of the recording.
type Spans = Arc<Mutex<Vec<(u64, u64)>>>;

/// The last second or so is kept as it was, older moments as JPEG.
#[derive(Clone)]
enum Seen {
    Raw(Arc<image::RgbaImage>),
    Jpeg(Arc<Vec<u8>>),
}
impl Seen {
    fn open(&self) -> Option<image::RgbaImage> {
        match self {
            Seen::Raw(i) => Some((**i).clone()),
            Seen::Jpeg(j) => image::load_from_memory(j).ok().map(|i| i.to_rgba8()),
        }
    }
}

struct Frame {
    at: u64,
    seen: Seen,
    print: Arc<Vec<u8>>,
    pointer: (i32, i32),
}

pub struct Recorder {
    stop: Arc<AtomicBool>,
    pub muted: Arc<AtomicBool>,
    ms: Arc<AtomicU64>,
    offset: u64,
    spans: Spans,
    /// Something that was said may not have been understood.
    missed: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
}

/// What is left of a recording when it is over.
#[derive(Default)]
pub struct Done {
    pub len: u64,
    /// The stretches with speech in them.
    pub spans: Vec<(u64, u64)>,
    /// All of it was listened to. If not, the recording is the only place where the words are.
    pub heard: bool,
}

/// An open microphone. Sound stops when it is dropped.
struct Mic {
    _stream: Option<cpal::Stream>,
    rx: Receiver<Result<Vec<f32>, String>>,
    rate: usize,
}

pub fn microphones() -> Vec<String> {
    cpal::default_host().input_devices().map(|d| d.filter_map(|d| d.name().ok()).collect()).unwrap_or_default()
}

fn open_mic(want: Option<&str>, tx: Sender<Result<Vec<f32>, String>>) -> Result<(cpal::Stream, usize), String> {
    const HELP: &str = "Check Windows Settings › Privacy & security › Microphone.";
    let host = cpal::default_host();
    let dev = want
        .and_then(|w| host.input_devices().ok()?.find(|d| d.name().is_ok_and(|n| n == w)))
        .or_else(|| host.default_input_device())
        .ok_or(format!("No microphone found. Plug one in, or allow access. {HELP}"))?;
    let conf = dev.default_input_config().map_err(|e| format!("The microphone isn't available ({e}). {HELP}"))?;
    let (rate, ch) = (conf.sample_rate().0 as usize, conf.channels().max(1) as usize);
    fn build<T: cpal::SizedSample + Send + 'static>(dev: &cpal::Device, conf: &cpal::StreamConfig, ch: usize, tx: Sender<Result<Vec<f32>, String>>, f: fn(T) -> f32) -> Result<cpal::Stream, cpal::BuildStreamError> {
        let err = tx.clone();
        dev.build_input_stream(
            conf,
            move |d: &[T], _: &cpal::InputCallbackInfo| {
                let _ = tx.send(Ok(d.chunks(ch).map(|c| c.iter().map(|s| f(*s)).sum::<f32>() / c.len() as f32).collect()));
            },
            move |e| {
                let _ = err.send(Err(format!("The microphone stopped: {e}")));
            },
            None,
        )
    }
    let c: cpal::StreamConfig = conf.clone().into();
    let stream = match conf.sample_format() {
        cpal::SampleFormat::F32 => build::<f32>(&dev, &c, ch, tx, |s| s),
        cpal::SampleFormat::I16 => build::<i16>(&dev, &c, ch, tx, |s| s as f32 / 32768.0),
        cpal::SampleFormat::I32 => build::<i32>(&dev, &c, ch, tx, |s| s as f32 / 2147483648.0),
        cpal::SampleFormat::U16 => build::<u16>(&dev, &c, ch, tx, |s| (s as f32 - 32768.0) / 32768.0),
        other => return Err(format!("This microphone uses a format Quibble can't read ({other:?}).")),
    }
    .map_err(|e| format!("The microphone isn't available ({e}). {HELP}"))?;
    stream.play().map_err(|e| format!("The microphone wouldn't start ({e}). {HELP}"))?;
    Ok((stream, rate))
}

/// Plays a WAV file as if it were spoken into the microphone (QUIBBLE_FAKE_MIC), for testing.
fn fake_mic(path: PathBuf, stop: Arc<AtomicBool>, tx: Sender<Result<Vec<f32>, String>>) -> Result<(), String> {
    let pcm = crate::asr::read_wav(&path)?;
    std::thread::spawn(move || {
        let t = Instant::now();
        for (i, c) in pcm.chunks(RATE / 50).map(<[f32]>::to_vec).chain(std::iter::repeat(vec![0.0; RATE / 50])).enumerate() {
            if stop.load(Relaxed) || tx.send(Ok(c)).is_err() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20 * (i as u64 + 1)).saturating_sub(t.elapsed()));
        }
    });
    Ok(())
}

pub struct Options {
    pub file: PathBuf,
    pub offset: u64,
    pub mic: Option<String>,
    pub auto_shots: bool,
}

impl Recorder {
    pub fn start(opt: Options, engine: Option<Arc<Engine>>, on: impl Fn(Event) + Send + Sync + 'static) -> Result<Self, String> {
        let on: Arc<dyn Fn(Event) + Send + Sync> = Arc::new(on);
        let (stop, muted, ms) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)), Arc::new(AtomicU64::new(0)));
        let speaking = Arc::new(AtomicBool::new(false));
        let frames: Arc<Mutex<VecDeque<Frame>>> = Default::default();
        let (ready_tx, ready_rx) = channel::<Result<(), String>>();
        let (job_tx, job_rx) = channel::<Spoken>();
        let mut threads = vec![];
        let offset = opt.offset;
        let watching = engine.is_some();
        let spans: Spans = Default::default();
        let missed = Arc::new(AtomicBool::new(engine.is_none()));

        {
            let (stop, muted, ms, speaking, on, engine, missed) = (stop.clone(), muted.clone(), ms.clone(), speaking.clone(), on.clone(), engine.clone(), missed.clone());
            threads.push(std::thread::spawn(move || {
                // The stream has to live on the thread that made it.
                let open = || {
                    let (tx, rx) = channel();
                    match std::env::var_os("QUIBBLE_FAKE_MIC") {
                        Some(p) => fake_mic(p.into(), stop.clone(), tx).map(|_| Mic { _stream: None, rx, rate: RATE }),
                        None => open_mic(opt.mic.as_deref(), tx).map(|(s, rate)| Mic { _stream: Some(s), rx, rate }),
                    }
                };
                let mic = match open() {
                    Ok(v) => v,
                    Err(e) => {
                        let _ = ready_tx.send(Err(e));
                        return;
                    }
                };
                let spec = hound::WavSpec { channels: 1, sample_rate: RATE as u32, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
                let wav = match hound::WavWriter::create(&opt.file, spec) {
                    Ok(w) => w,
                    Err(e) => {
                        let _ = ready_tx.send(Err(format!("Could not create the recording: {e}")));
                        return;
                    }
                };
                let split = engine.and_then(|e| e.vad().ok()).map(Splitter::new);
                if split.is_none() {
                    missed.store(true, Relaxed);
                }
                let _ = ready_tx.send(Ok(()));
                listen(mic, &open, wav, split, Shared { stop: stop.clone(), muted, ms, speaking }, job_tx, &*on);
            }));
        }
        {
            let (on, frames, auto, spans, missed) = (on.clone(), frames.clone(), opt.auto_shots, spans.clone(), missed.clone());
            threads.push(std::thread::spawn(move || {
                // Saving a picture takes a moment, and the next words shouldn't wait for it.
                let (tx, rx) = channel::<Event>();
                let saver = {
                    let on = on.clone();
                    std::thread::spawn(move || rx.iter().for_each(|e| on(e)))
                };
                if let Some(e) = engine {
                    let on = |e: Event| match e {
                        Event::Asked(_) | Event::Pointed(_) => drop(tx.send(e)),
                        e => on(e),
                    };
                    // If one sentence trips it up, the next ones are still heard.
                    let listen = || understand(&e, &job_rx, offset, auto, &frames, &spans, &on);
                    while std::panic::catch_unwind(std::panic::AssertUnwindSafe(listen)).is_err() {
                        missed.store(true, Relaxed);
                    }
                }
                drop(tx);
                let _ = saver.join();
            }));
        }
        ready_rx.recv().unwrap_or(Err("The recorder stopped unexpectedly.".into()))?;
        if watching {
            let (stop, muted, ms) = (stop.clone(), muted.clone(), ms.clone());
            threads.push(std::thread::spawn(move || watch(stop, muted, ms, speaking, offset, &frames)));
        }
        Ok(Self { stop, muted, ms, offset, spans, missed, threads })
    }

    /// Now, on the note's timeline.
    pub fn at(&self) -> u64 {
        self.offset + self.ms.load(Relaxed)
    }

    /// Stops the microphone and waits until everything that was said is transcribed.
    pub fn finish(self) -> Done {
        self.stop.store(true, Relaxed);
        for t in self.threads {
            if t.join().is_err() {
                self.missed.store(true, Relaxed);
            }
        }
        Done { len: self.ms.load(Relaxed), spans: std::mem::take(&mut *self.spans.hold()), heard: !self.missed.load(Relaxed) }
    }
}

pub const BANDS: usize = 16;

/// Splits the last instant of sound into bands from deep to hissing, for the sphere of dots.
struct Ear {
    recent: Vec<f32>,
    /// The loudest band lately, in dB, so a quiet microphone moves the dots as much as a loud one.
    top: f32,
}
impl Default for Ear {
    fn default() -> Self {
        Self { recent: vec![0.0; Self::SPAN], top: Self::FLOOR }
    }
}
impl Ear {
    const SPAN: usize = 512;
    const FLOOR: f32 = -52.0;
    fn push(&mut self, pcm: &[f32]) {
        self.recent.extend_from_slice(pcm);
        let extra = self.recent.len() - Self::SPAN;
        self.recent.drain(..extra);
    }
    fn bands(&mut self) -> [f32; BANDS] {
        let tau = std::f32::consts::TAU;
        // Every step of 31 Hz up to 7 kHz is measured (Goertzel) and counted in its band,
        // so no pitch falls between two bands.
        let step = RATE as f32 / Self::SPAN as f32;
        let mut power = [0f32; BANDS];
        for bin in 3..224 {
            let hz = bin as f32 * step;
            let k = 2.0 * (tau * bin as f32 / Self::SPAN as f32).cos();
            let (mut a, mut z) = (0f32, 0f32);
            for (i, s) in self.recent.iter().enumerate() {
                let hann = 0.5 - 0.5 * (tau * i as f32 / Self::SPAN as f32).cos();
                (a, z) = (s * hann + k * a - z, a);
            }
            let band = ((hz / 110.0).max(1.0).ln() / 63f32.ln() * BANDS as f32) as usize;
            power[band.min(BANDS - 1)] += (a * a + z * z - k * a * z).max(0.0) * 16.0 / (Self::SPAN * Self::SPAN) as f32;
        }
        let db: [f32; BANDS] = std::array::from_fn(|b| 10.0 * (power[b] + 1e-12).log10());
        self.top = db.iter().fold((self.top - 0.12).max(Self::FLOOR), |m, d| m.max(*d));
        db.map(|d| ((d - self.top + 30.0) / 30.0).clamp(0.0, 1.0) * ((self.top - Self::FLOOR) / 12.0).clamp(0.0, 1.0))
    }
}

/// How long to wait before looking for a lost microphone again.
const RETRY: Duration = Duration::from_millis(1000);

struct Shared {
    stop: Arc<AtomicBool>,
    muted: Arc<AtomicBool>,
    ms: Arc<AtomicU64>,
    speaking: Arc<AtomicBool>,
}

fn listen(mut mic: Mic, open: &dyn Fn() -> Result<Mic, String>, mut wav: hound::WavWriter<std::io::BufWriter<std::fs::File>>, mut split: Option<Splitter>, sh: Shared, jobs: Sender<Spoken>, on: &dyn Fn(Event)) {
    let mut res = Resampler::new(mic.rate);
    // Since when the microphone is gone, and whether the file can no longer be written.
    let (mut lost, mut full) = (None::<Instant>, false);
    let (mut written, mut last_voice, mut flushed, mut told) = (0usize, 0usize, 0usize, Instant::now());
    let (mut loudest, mut warned, mut was_muted) = (0f32, false, false);
    let mut ear = Ear::default();
    while !sh.stop.load(Relaxed) {
        let chunk = match mic.rx.recv_timeout(Duration::from_millis(100)) {
            Ok(Ok(c)) => c,
            Ok(Err(e)) => {
                if lost.replace(Instant::now()).is_none() {
                    sh.speaking.store(false, Relaxed);
                    on(Event::Trouble(format!("{e}. Plug it back in, and Quibble goes on by itself.")));
                }
                continue;
            }
            Err(e) => {
                // Unplugged, out of battery, or another device took over: look for it again until it is back.
                match lost {
                    Some(t) if t.elapsed() > RETRY => {
                        lost = Some(Instant::now());
                        if let Ok(m) = open() {
                            res = Resampler::new(m.rate);
                            mic = m;
                        }
                    }
                    None if e == RecvTimeoutError::Disconnected => break,
                    _ => std::thread::sleep(Duration::from_millis(20)),
                }
                continue;
            }
        };
        if lost.take().is_some() {
            on(Event::Trouble(String::new()));
        }
        let muted = sh.muted.load(Relaxed);
        if muted {
            if !was_muted {
                // Finish the sentence that was under way when the mic went off.
                if let Some(s) = split.as_mut().and_then(Splitter::finish) {
                    let _ = jobs.send(s);
                }
            }
            was_muted = true;
            sh.speaking.store(false, Relaxed);
            last_voice = written;
            if told.elapsed() > Duration::from_millis(66) {
                told = Instant::now();
                on(Event::Level { bands: [0.0; BANDS], ms: (written * 1000 / RATE) as u64, quiet_ms: 0 });
            }
            continue;
        }
        was_muted = false;
        let pcm = res.push(&chunk);
        let mut kept = Ok(());
        for s in &pcm {
            kept = kept.and(wav.write_sample((s.clamp(-1.0, 1.0) * 32767.0) as i16));
        }
        written += pcm.len();
        ear.push(&pcm);
        sh.ms.store((written * 1000 / RATE) as u64, Relaxed);
        let rms = (pcm.iter().map(|s| s * s).sum::<f32>() / pcm.len().max(1) as f32).sqrt();
        loudest = loudest.max(rms);
        if let Some(sp) = &mut split {
            for s in sp.push(&pcm) {
                let _ = jobs.send(s);
            }
            sh.speaking.store(sp.speaking(), Relaxed);
            if sp.speaking() {
                last_voice = written;
            }
        } else if rms > 0.01 {
            last_voice = written;
        }
        // A file that is always valid on disk: a crash costs two seconds at most.
        if written - flushed > RATE * 2 {
            flushed = written;
            kept = kept.and(wav.flush());
        }
        if let (Err(e), false) = (kept, full) {
            full = true;
            on(Event::Trouble(format!("Your voice can't be recorded any more ({e}). The words are still written down. Is the disk full?")));
        }
        if !warned && written > RATE * 4 && loudest < 0.0003 {
            warned = true;
            on(Event::Trouble("No sound is coming from the microphone. Is it muted, or is another one selected in Settings?".into()));
        }
        if warned && !full && loudest >= 0.0003 {
            warned = false;
            on(Event::Trouble(String::new()));
        }
        if told.elapsed() > Duration::from_millis(30) {
            told = Instant::now();
            on(Event::Level { bands: ear.bands(), ms: (written * 1000 / RATE) as u64, quiet_ms: ((written - last_voice) * 1000 / RATE) as u64 });
        }
    }
    if let Some(s) = split.as_mut().and_then(Splitter::finish) {
        let _ = jobs.send(s);
    }
    let _ = wav.finalize();
}

fn understand(engine: &Engine, jobs: &Receiver<Spoken>, offset: u64, auto: bool, frames: &Mutex<VecDeque<Frame>>, spans: &Mutex<Vec<(u64, u64)>>, on: &dyn Fn(Event)) {
    let mut last: Option<(u64, Arc<Vec<u8>>, (i32, i32))> = None;
    let ms = |n: usize| (n * 1000 / RATE) as u64;
    let mut queue: VecDeque<Spoken> = VecDeque::new();
    let mut steady = Steady::default();
    let mut follower = Follower::default();
    // When the screenshots already taken were asked for.
    let mut taken: Vec<u64> = vec![];
    let mut drawn: Vec<u64> = vec![];
    loop {
        if queue.is_empty() {
            match jobs.recv() {
                Ok(j) => queue.push_back(j),
                Err(_) => return,
            }
        }
        queue.extend(jobs.try_iter());
        if engine.slow && !matches!(queue.front(), Some(Spoken::Final { .. })) {
            queue.pop_front();
            continue;
        }
        let (start, samples, kind) = match queue.pop_front().unwrap() {
            // A newer version of this sentence is already waiting.
            Spoken::Partial { .. } if !queue.is_empty() => continue,
            Spoken::Partial { start, samples, breath } => (start, samples, Heard::Partial { breath }),
            Spoken::Final { start, samples } => (start, samples, Heard::Final),
        };
        let mut heard = if matches!(kind, Heard::Final) { engine.decode(&samples) } else { follower.hear(engine, start, &samples) };
        // Said on its own and followed by quiet: the moment to ask whether it was meant for the app.
        let mut fixed = false;
        if matches!(kind, Heard::Final | Heard::Partial { breath: true }) {
            let mut words = heard.words.clone();
            let short = samples.len() < RATE * 9 / 2;
            fixed = command::settle(&mut words, || if short { engine.hinted(&samples, command::HINTS) } else { String::new() });
            if fixed {
                heard = crate::asr::Heard { text: words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" "), words };
            }
        }
        // Where a misheard command starts is less certain.
        let near = if fixed { 2500 } else { 900 };
        let at = offset + ms(start);
        let when = |t: f32| at + (t * 1000.0) as u64;
        let words: Vec<(String, f32)> = heard.words.iter().map(|w| (w.text.clone(), w.at)).collect();
        // "Take a screenshot" is obeyed while the sentence is still going.
        let asked = clean::asked(&words);
        for c in &asked {
            let said = when(c.at);
            if taken.iter().any(|t| t.abs_diff(said) < near) {
                continue;
            }
            // The screen as it was when the word "screenshot" ended, however long it took to understand it.
            let Some((seen, print, pointer)) = look(frames, Some(when(heard.words[c.last].end))) else { continue };
            let Some(image) = seen.open() else { continue };
            taken.push(said);
            let t = when(c.spot.unwrap_or(c.at));
            last = Some((t, print, pointer));
            on(Event::Asked(Picture { at: t, image, pointer }));
        }
        for t in clean::drawing(&words) {
            let said = when(t);
            if !drawn.iter().any(|t| t.abs_diff(said) < near) {
                drawn.push(said);
                on(Event::Draw);
            }
        }
        match kind {
            Heard::Partial { .. } => {
                on(Event::Partial(if fixed { heard.text } else { steady.hear(&heard.text) }));
                continue;
            }
            Heard::Final => {}
        }
        steady = Default::default();
        spans.hold().push((ms(start), ms(start + samples.len())));
        let said = heard.text.clone();
        on(Event::Final { at, end: at + ms(samples.len()), text: heard.text });
        // Only when nothing comes after it.
        let order = clean::sentences(&said).last().and_then(|s| command::order(&s.split_whitespace().collect::<Vec<_>>()));
        match order {
            Some(command::Kind::End) => on(Event::End),
            Some(command::Kind::Next) => on(Event::Next),
            _ => {}
        }
        if !auto {
            continue;
        }
        for t in clean::pointing(&words) {
            // "Take a screenshot over here" has its picture already.
            if asked.iter().any(|c| (0.0..2.5).contains(&(t - c.at))) {
                continue;
            }
            let want = when(t) + 200;
            let Some((seen, print, pointer)) = look(frames, Some(want)) else { continue };
            if let Some((when, before, p)) = &last {
                let moved = (p.0 - pointer.0).abs().max((p.1 - pointer.1).abs());
                // The same thing on the same screen needs only one picture.
                if want.saturating_sub(*when) < 1200 || (moved < 60 && screen::differs(before, &print) < 0.012) {
                    continue;
                }
            }
            let Some(image) = seen.open() else { continue };
            last = Some((want, print, pointer));
            on(Event::Pointed(Picture { at: want, image, pointer }));
        }
    }
}

enum Heard {
    Partial { breath: bool },
    Final,
}

/// The screen at a remembered moment, or as it is right now.
fn look(frames: &Mutex<VecDeque<Frame>>, at: Option<u64>) -> Option<(Seen, Arc<Vec<u8>>, (i32, i32))> {
    if let Some(at) = at {
        let f = frames.hold();
        if let Some(f) = f.iter().min_by_key(|f| f.at.abs_diff(at)).filter(|f| f.at.abs_diff(at) < 1500) {
            return Some((f.seen.clone(), f.print.clone(), f.pointer));
        }
    }
    let (rect, _) = screen::monitor();
    let p = screen::pointer();
    let img = screen::grab(rect)?;
    let print = screen::thumbprint(&img);
    Some((Seen::Raw(Arc::new(img)), Arc::new(print), (p.0 - rect.x, p.1 - rect.y)))
}

fn jpeg(img: &image::RgbaImage) -> Vec<u8> {
    let mut out = vec![];
    let _ = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 90).encode_image(&image::DynamicImage::ImageRgba8(img.clone()).to_rgb8());
    out
}

/// Which stretches of a recording to keep: the speech, with pauses too short to notice left in.
pub fn keep(spans: &[(u64, u64)], len: u64) -> Vec<(u64, u64)> {
    let mut out: Vec<(u64, u64)> = vec![];
    for &(a, b) in spans {
        // With the quiet kept around speech this leaves about a second between sentences, which sounds
        // natural and lets the recording be split at the same places when it is transcribed again.
        let b = (b + 250).min(len);
        match out.last_mut() {
            Some(l) if a <= l.1 + 250 => l.1 = l.1.max(b),
            _ if a < b => out.push((a, b)),
            _ => {}
        }
    }
    out
}

/// Where a moment ends up once only `keep` is left.
pub fn moved(t: u64, keep: &[(u64, u64)]) -> u64 {
    keep.iter().map(|&(a, b)| t.clamp(a, b) - a).sum()
}

/// Rewrites a recording without its silences. The old file stays until the new one is complete.
pub fn cut(file: &std::path::Path, keep: &[(u64, u64)]) -> Result<(), String> {
    let fail = |e: hound::Error| format!("Could not shorten the recording: {e}");
    let mut r = hound::WavReader::open(file).map_err(fail)?;
    let spec = r.spec();
    let pcm: Vec<i16> = r.samples::<i16>().collect::<Result<_, _>>().map_err(fail)?;
    drop(r);
    let tmp = file.with_extension("tmp");
    let mut w = hound::WavWriter::create(&tmp, spec).map_err(fail)?;
    // A few milliseconds of fade on both sides, so joins don't click.
    const FADE: usize = RATE / 200;
    for &(a, b) in keep {
        let part = &pcm[(a as usize * RATE / 1000).min(pcm.len())..(b as usize * RATE / 1000).min(pcm.len())];
        for (i, s) in part.iter().enumerate() {
            let edge = i.min(part.len() - 1 - i).min(FADE);
            w.write_sample((*s as i32 * edge as i32 / FADE as i32) as i16).map_err(fail)?;
        }
    }
    w.finalize().map_err(fail)?;
    std::fs::rename(&tmp, file).map_err(|e| format!("Could not shorten the recording: {e}"))
}

/// Remembers what the screen looked like over the last half minute: ten times a second while someone is
/// talking, so a picture shows the moment it was asked for even if the page was scrolling.
fn watch(stop: Arc<AtomicBool>, muted: Arc<AtomicBool>, ms: Arc<AtomicU64>, speaking: Arc<AtomicBool>, offset: u64, frames: &Mutex<VecDeque<Frame>>) {
    let mut prev: Option<(Arc<image::RgbaImage>, Arc<Vec<u8>>, screen::Rect)> = None;
    let mut packed: Option<(Arc<image::RgbaImage>, Arc<Vec<u8>>)> = None;
    let mut rest = Instant::now();
    while !stop.load(Relaxed) {
        std::thread::sleep(Duration::from_millis(100).saturating_sub(rest.elapsed()));
        while !stop.load(Relaxed) && (muted.load(Relaxed) || (!speaking.load(Relaxed) && rest.elapsed() < Duration::from_millis(400))) {
            std::thread::sleep(Duration::from_millis(20));
        }
        rest = Instant::now();
        let at = offset + ms.load(Relaxed);
        let (rect, _) = screen::monitor();
        let p = screen::pointer();
        let Some(img) = screen::grab(rect) else { continue };
        let print = screen::thumbprint(&img);
        // Raw pictures are large; on a very big screen fewer of them are kept.
        let fresh = (160_000_000 / (img.as_raw().len() as u64).max(1) * 100).clamp(600, 1600);
        let same = prev.take().filter(|(_, b, r)| *r == rect && screen::differs(&print, b) == 0.0);
        let (img, print, _) = same.unwrap_or_else(|| (Arc::new(img), Arc::new(print), rect));
        prev = Some((img.clone(), print.clone(), rect));
        let old = {
            let mut f = frames.hold();
            f.push_back(Frame { at, seen: Seen::Raw(img), print, pointer: (p.0 - rect.x, p.1 - rect.y) });
            // Of the older moments, three a second are enough.
            let mut kept = 0;
            f.retain(|x| {
                let keep = at.saturating_sub(x.at) < fresh || matches!(x.seen, Seen::Jpeg(_)) || x.at >= kept + 330;
                if keep {
                    kept = x.at;
                }
                keep
            });
            while f.len() > 110 {
                f.pop_front();
            }
            f.iter().find_map(|x| match &x.seen {
                Seen::Raw(i) if at.saturating_sub(x.at) >= fresh => Some(i.clone()),
                _ => None,
            })
        };
        if let Some(old) = old {
            let small = match &packed {
                Some((i, j)) if Arc::ptr_eq(i, &old) => j.clone(),
                _ => Arc::new(jpeg(&old)),
            };
            for x in frames.hold().iter_mut() {
                if at.saturating_sub(x.at) >= fresh && matches!(&x.seen, Seen::Raw(i) if Arc::ptr_eq(i, &old)) {
                    x.seen = Seen::Jpeg(small.clone());
                }
            }
            packed = Some((old, small));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_ear_tells_pitches_apart() {
        let tone = |hz: f32, loud: f32| {
            let mut e = Ear::default();
            e.push(&(0..RATE / 10).map(|i| (std::f32::consts::TAU * hz * i as f32 / RATE as f32).sin() * loud).collect::<Vec<_>>());
            e.bands()
        };
        let loudest = |b: [f32; BANDS]| (0..BANDS).max_by(|x, y| b[*x].total_cmp(&b[*y])).unwrap();
        assert!(loudest(tone(150.0, 0.3)) <= 1);
        assert!(loudest(tone(5000.0, 0.3)) >= 14);
        assert_eq!(loudest(tone(800.0, 0.3)), loudest(tone(800.0, 0.02)));
        assert_eq!(tone(800.0, 0.0), [0.0; BANDS]);
    }

    #[test]
    fn a_lost_microphone_comes_back() {
        let f = std::env::temp_dir().join(format!("quibble-lost-{}.wav", std::process::id()));
        let spec = hound::WavSpec { channels: 1, sample_rate: RATE as u32, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mic = |sounds: Vec<Result<Vec<f32>, String>>, rate| {
            let (tx, rx) = channel();
            sounds.into_iter().for_each(|s| tx.send(s).unwrap());
            // The first one goes quiet without hanging up, like a pulled cable.
            Box::leak(Box::new(tx));
            Mic { _stream: None, rx, rate }
        };
        let stop = Arc::new(AtomicBool::new(false));
        let tries = AtomicU64::new(0);
        let open = || match tries.fetch_add(1, Relaxed) {
            0 => Err("still gone".to_string()),
            _ => Ok(mic(vec![Ok(vec![0.2; 48_000])], 48_000)),
        };
        let said = Mutex::new(vec![]);
        let sh = Shared { stop: stop.clone(), muted: Default::default(), ms: Default::default(), speaking: Default::default() };
        let ms = sh.ms.clone();
        listen(mic(vec![Ok(vec![0.1; RATE]), Err("The microphone stopped".into())], RATE), &open, hound::WavWriter::create(&f, spec).unwrap(), None, sh, channel().0, &|e| match e {
            Event::Trouble(t) => said.lock().unwrap().push(t),
            Event::Level { ms, .. } if ms > 1500 => stop.store(true, Relaxed),
            _ => {}
        });
        let said = said.into_inner().unwrap();
        assert!(said.len() == 2 && said[0].starts_with("The microphone stopped") && said[1].is_empty(), "{said:?}");
        assert!((1900..=2000).contains(&ms.load(Relaxed)));
        assert_eq!(hound::WavReader::open(&f).unwrap().duration() as u64 / 16, ms.load(Relaxed));
        std::fs::remove_file(f).unwrap();
    }

    #[test]
    fn silences_go() {
        let k = keep(&[(1000, 3000), (3100, 4000), (9000, 10_000)], 9800);
        assert_eq!(k, [(1000, 4250), (9000, 9800)]);
        let at: Vec<u64> = [0, 1000, 2500, 6000, 9000, 9500, 20_000].iter().map(|t| moved(*t, &k)).collect();
        assert_eq!(at, [0, 0, 1500, 3250, 3250, 3750, 4050]);
        let f = std::env::temp_dir().join(format!("quibble-cut-{}.wav", std::process::id()));
        let spec = hound::WavSpec { channels: 1, sample_rate: RATE as u32, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(&f, spec).unwrap();
        (0..RATE * 98 / 10).for_each(|_| w.write_sample(1000i16).unwrap());
        w.finalize().unwrap();
        cut(&f, &k).unwrap();
        assert_eq!(hound::WavReader::open(&f).unwrap().duration() as usize, RATE * 405 / 100);
        std::fs::remove_file(f).unwrap();
    }
}
