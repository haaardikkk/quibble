//! Offline speech-to-text: Silero voice detection plus NVIDIA Parakeet, run locally by sherpa-onnx.

use sherpa_onnx::{OfflineRecognizer, OfflineRecognizerConfig, SileroVadModelConfig, VadModelConfig, VoiceActivityDetector};
use crate::models::{Model, ALL};
use std::path::{Path, PathBuf};

pub const RATE: usize = 16_000;
const WINDOW: usize = 512;

#[derive(Clone, Debug)]
pub struct Word {
    pub text: String,
    /// Seconds from the start of the audio that was decoded.
    pub at: f32,
    /// About when it was over.
    pub end: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Heard {
    pub text: String,
    pub words: Vec<Word>,
}

/// The English model and the voice detector: what Quibble can't do without.
pub fn is_installed(dir: &Path) -> bool {
    dir.join("silero_vad.onnx").is_file() && ALL[0].is_in(dir)
}

pub struct Engine {
    rec: OfflineRecognizer,
    /// It can be told what to expect.
    hints: bool,
    vad: PathBuf,
    /// Whisper listens to half a minute at a time whatever its length, so it can't follow along word by word.
    pub slow: bool,
}

impl Engine {
    /// `base` holds the English model and the voice detector, `dir` the model to use.
    pub fn load(base: &Path, m: &Model, dir: &Path, language: &str) -> Result<Self, String> {
        let p = |f: &str| Some(dir.join(m.home).join(f).to_string_lossy().into_owned());
        let mut c = OfflineRecognizerConfig::default();
        if m.whisper {
            c.model_config.whisper.encoder = p("encoder.int8.onnx");
            c.model_config.whisper.decoder = p("decoder.int8.onnx");
            c.model_config.whisper.language = Some(language.into());
            c.model_config.whisper.task = Some("transcribe".into());
            c.model_config.whisper.tail_paddings = -1;
        } else {
            c.model_config.transducer.encoder = p("encoder.int8.onnx");
            c.model_config.transducer.decoder = p("decoder.int8.onnx");
            c.model_config.transducer.joiner = p("joiner.int8.onnx");
            c.model_config.model_type = Some("nemo_transducer".into());
        }
        c.model_config.tokens = p("tokens.txt");
        // Physical cores do the work; leaving some free keeps the rest of the PC smooth.
        let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
        c.model_config.num_threads = (cores / 2).clamp(2, 6) as i32;
        c.decoding_method = Some("greedy_search".into());
        // Weighing a few readings of each sound hears short words better than picking the first, and lets it be given hints.
        let pieces = (m.id == "english").then(|| pieces(&dir.join(m.home))).flatten().and_then(readable);
        let hints = pieces.is_some();
        if hints {
            c.model_config.modeling_unit = Some("bpe".into());
            c.model_config.bpe_vocab = pieces;
            c.decoding_method = Some("modified_beam_search".into());
            c.max_active_paths = 4;
            // Stronger, and it hears commands that nobody said.
            c.hotwords_score = 1.5;
        }
        let rec = OfflineRecognizer::create(&c).ok_or("The speech model could not be loaded. Download it again in Settings.")?;
        Ok(Self { rec, hints, vad: base.join("silero_vad.onnx"), slow: m.whisper })
    }

    pub fn vad(&self) -> Result<VoiceActivityDetector, String> {
        let c = VadModelConfig {
            silero_vad: SileroVadModelConfig {
                model: Some(self.vad.to_string_lossy().into_owned()),
                threshold: 0.4,
                min_silence_duration: 0.25,
                min_speech_duration: 0.1,
                window_size: WINDOW as i32,
                max_speech_duration: 60.0,
            },
            sample_rate: RATE as i32,
            num_threads: 1,
            ..Default::default()
        };
        VoiceActivityDetector::create(&c, 5.0).ok_or_else(|| "The voice detector could not be loaded.".into())
    }

    /// Transcribes 16 kHz mono audio.
    pub fn decode(&self, samples: &[f32]) -> Heard {
        self.listen(samples, None)
    }

    /// Listens again, leaning towards these phrases (separated by "/"). It can hear them where there is nothing,
    /// so this is only a second opinion.
    pub fn hinted(&self, samples: &[f32], phrases: &str) -> String {
        if self.hints { self.listen(samples, Some(phrases)).text } else { String::new() }
    }

    fn listen(&self, samples: &[f32], phrases: Option<&str>) -> Heard {
        // Quiet laptop microphones are a common cause of bad transcripts, so bring speech up to a normal level.
        let peak = samples.iter().fold(0f32, |m, s| m.max(s.abs()));
        let gain = if peak > 0.001 { (0.8 / peak).clamp(1.0, 20.0) } else { 1.0 };
        let mut pcm: Vec<f32> = samples.iter().map(|s| s * gain).collect();
        pcm.resize(pcm.len() + RATE / 4, 0.0);
        let s = match phrases {
            Some(p) => self.rec.create_stream_with_hotwords(p),
            None => self.rec.create_stream(),
        };
        if self.slow {
            // The usual limits fit English. Hindi and others need several times the tokens, and were cut off mid-sentence.
            s.set_option("max_tokens_per_second", "40");
            s.set_option("max_context_tokens", "440");
        }
        s.accept_waveform(RATE as i32, &pcm);
        self.rec.decode(&s);
        let Some(r) = s.get_result() else { return Heard::default() };
        let stamps = r.timestamps.unwrap_or_default();
        if self.slow {
            return Heard { words: spread(&r.text, samples.len() as f32 / RATE as f32), text: r.text.trim().to_string() };
        }
        let mut words: Vec<Word> = vec![];
        for (i, t) in r.tokens.iter().enumerate() {
            let at = stamps.get(i).copied().unwrap_or(0.0);
            let starts = t.starts_with(' ') || t.starts_with('\u{2581}');
            let clean = t.trim_start_matches([' ', '\u{2581}']);
            match words.last_mut() {
                Some(w) if !starts => {
                    w.text.push_str(clean);
                    // The full stop is only decided on after a pause.
                    if clean.chars().any(char::is_alphanumeric) {
                        w.end = at + 0.14;
                    }
                }
                _ => words.push(Word { text: clean.into(), at, end: at + 0.14 }),
            }
        }
        Heard { text: r.text.trim().to_string(), words }
    }
}

/// The word pieces with their weights, which hints need. It is the model's own list in another form.
fn pieces(home: &Path) -> Option<String> {
    let file = home.join("bpe.vocab");
    if !file.is_file() {
        let list = std::fs::read_to_string(home.join("tokens.txt")).ok()?;
        let mut out = String::new();
        for l in list.lines() {
            let (piece, n) = l.rsplit_once(' ')?;
            let n: i32 = n.parse().ok()?;
            if piece != "<blk>" {
                out.push_str(&format!("{piece}\t{:.1}\n", if n == 0 { 0.0 } else { (1 - n) as f32 }));
            }
        }
        let tmp = home.join("bpe.tmp");
        std::fs::write(&tmp, out).ok()?;
        std::fs::rename(&tmp, &file).ok()?;
    }
    Some(file.to_string_lossy().into_owned())
}

/// The engine opens this one file the old way, which only works for letters Windows' own code page has, and ends the whole
/// program when it can't. The app's manifest asks for UTF-8; where Windows is too old for that, the file's short name may do.
fn readable(file: String) -> Option<String> {
    use windows::{core::HSTRING, Win32::{Globalization::GetACP, Storage::FileSystem::GetShortPathNameW}};
    if file.is_ascii() || unsafe { GetACP() } == 65001 {
        return Some(file);
    }
    let mut short = [0u16; 1024];
    let n = unsafe { GetShortPathNameW(&HSTRING::from(&file), Some(&mut short)) } as usize;
    // Without it commands are recognised a little less often, and nothing else changes.
    short.get(..n).and_then(|s| String::from_utf16(s).ok()).filter(|s| !s.is_empty() && s.is_ascii())
}

/// "Button" → "button", whatever letter it starts with.
fn uncapital(w: &str) -> String {
    let mut c = w.chars();
    c.next().map(|f| f.to_lowercase().chain(c).collect()).unwrap_or_default()
}

/// Whisper doesn't say when each word was spoken. Longer words take longer, which comes close.
fn spread(text: &str, seconds: f32) -> Vec<Word> {
    // Quiet that was kept before and after the words.
    let (from, len) = (0.35f32.min(seconds / 4.0), (seconds - 0.65).max(seconds / 2.0));
    let all = text.split_whitespace().map(|w| w.chars().count() + 1).sum::<usize>().max(1) as f32;
    let mut done = 0.0;
    text.split_whitespace()
        .map(|w| {
            let at = from + len * done / all;
            done += (w.chars().count() + 1) as f32;
            Word { text: w.into(), at, end: from + len * done / all }
        })
        .collect()
}

pub enum Spoken {
    /// The utterance so far; it can still change.
    /// `breath`: the speaker just went quiet, so it may be all there is.
    Partial { start: usize, samples: Vec<f32>, breath: bool },
    /// A finished utterance and the sample it starts at.
    Final { start: usize, samples: Vec<f32> },
}

/// Cuts a live stream into utterances. Quiet audio on both sides is kept so no first or last word is clipped.
pub struct Splitter {
    vad: VoiceActivityDetector,
    /// Audio not yet released; `base` is the stream position of its first sample.
    buf: Vec<f32>,
    base: usize,
    fed: usize,
    start: Option<usize>,
    last_voice: usize,
    last_partial: usize,
    breathed: bool,
}

impl Splitter {
    const PRE: usize = RATE * 4 / 10;
    const POST: usize = RATE * 3 / 10;
    /// A pause this long ends an utterance; long utterances accept a shorter one.
    const PAUSE: usize = RATE * 7 / 10;
    const LONG: usize = RATE * 14;
    const MAX: usize = RATE * 28;
    const PARTIAL_EVERY: usize = RATE * 2 / 10;
    /// The first quiet moment is worth a look too: the last word has just been completed.
    const BREATH: usize = RATE * 2 / 10;

    pub fn new(vad: VoiceActivityDetector) -> Self {
        Self { vad, buf: vec![], base: 0, fed: 0, start: None, last_voice: 0, last_partial: 0, breathed: false }
    }

    pub fn speaking(&self) -> bool {
        self.start.is_some()
    }

    pub fn push(&mut self, samples: &[f32]) -> Vec<Spoken> {
        self.buf.extend_from_slice(samples);
        let mut out = vec![];
        while self.base + self.buf.len() >= self.fed + WINDOW {
            let i = self.fed - self.base;
            self.vad.accept_waveform(&self.buf[i..i + WINDOW]);
            while !self.vad.is_empty() {
                self.vad.pop();
            }
            self.fed += WINDOW;
            let voice = self.vad.detected();
            if voice {
                self.last_voice = self.fed;
                if self.start.is_none() {
                    self.start = Some(self.fed.saturating_sub(Self::PRE).max(self.base));
                    self.last_partial = self.fed;
                }
            }
            if let Some(start) = self.start {
                let quiet = self.fed - self.last_voice;
                let len = self.fed - start;
                if quiet >= Self::PAUSE || (len > Self::LONG && quiet >= RATE / 5) || len >= Self::MAX {
                    out.push(self.cut(start));
                } else if (voice && self.fed - self.last_partial >= Self::PARTIAL_EVERY) || (self.last_voice > self.last_partial && quiet >= RATE / 12) || (quiet >= Self::BREATH && !self.breathed) {
                    self.last_partial = self.fed;
                    self.breathed = quiet >= Self::BREATH;
                    out.push(Spoken::Partial { start, samples: self.buf[start - self.base..self.fed - self.base].to_vec(), breath: self.breathed });
                }
                if voice {
                    self.breathed = false;
                }
            } else {
                let keep_from = self.fed.saturating_sub(Self::PRE);
                if keep_from > self.base + RATE {
                    self.buf.drain(..keep_from - self.base);
                    self.base = keep_from;
                }
            }
        }
        out
    }

    fn cut(&mut self, start: usize) -> Spoken {
        let end = (self.last_voice + Self::POST).min(self.fed);
        let samples = self.buf[start - self.base..end - self.base].to_vec();
        self.buf.drain(..end - self.base);
        self.base = end;
        self.start = None;
        Spoken::Final { start, samples }
    }

    /// The stream is over: whatever was being said is final now.
    pub fn finish(&mut self) -> Option<Spoken> {
        let start = self.start?;
        self.fed = self.base + self.buf.len();
        self.last_voice = self.fed;
        Some(self.cut(start))
    }
}

/// Follows a sentence while it is being said. Words that are a few seconds old are settled and not listened to again,
/// so keeping up with a long sentence is as quick as with a short one.
#[derive(Default)]
pub struct Follower {
    start: Option<usize>,
    /// Where the part that is still open begins, in samples from the start of the sentence.
    from: usize,
    settled: Vec<Word>,
}

impl Follower {
    const ENOUGH: f32 = 4.5;
    /// The newest words can still change.
    const FRESH: f32 = 2.2;

    pub fn hear(&mut self, engine: &Engine, start: usize, samples: &[f32]) -> Heard {
        if self.start != Some(start) || self.from >= samples.len() {
            *self = Self { start: Some(start), ..Default::default() };
        }
        let mut new = engine.decode(&samples[self.from..]).words;
        let shift = self.from as f32 / RATE as f32;
        for w in &mut new {
            w.at += shift;
            w.end += shift;
        }
        // Each listen starts with a capital, but this one may start in the middle of a sentence.
        if let (Some(last), Some(w)) = (self.settled.last(), new.first_mut()) {
            if !last.text.ends_with(['.', '?', '!']) && w.text.chars().skip(1).any(char::is_lowercase) && !w.text.starts_with("I'") {
                w.text = uncapital(&w.text);
            }
        }
        let mut words = self.settled.clone();
        words.extend(new.iter().cloned());
        let len = samples.len() as f32 / RATE as f32;
        if len - shift > Self::ENOUGH {
            // The longest pause between two words is the safest place to cut.
            let gap = |i: usize| new[i].at - new[i - 1].end;
            let best = (1..new.len()).filter(|&i| new[i].at > shift + 1.0 && new[i].at < len - Self::FRESH).max_by(|&a, &b| gap(a).total_cmp(&gap(b)));
            if let Some(i) = best.filter(|&i| gap(i) > 0.12 || len - shift > Self::ENOUGH * 1.5) {
                let cut = new[i].at - (gap(i) / 2.0).clamp(0.02, 0.3);
                self.from = (cut * RATE as f32) as usize;
                self.settled.extend(new.drain(..i));
            }
        }
        Heard { text: words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" "), words }
    }
}

/// Live words that don't jump around. The model guesses at half-heard sounds and changes its mind, so a
/// word is shown once two listens in a row agree on it, and replaced only when two agree on something else.
#[derive(Default)]
pub struct Steady {
    shown: Vec<String>,
    before: Vec<String>,
}

impl Steady {
    pub fn hear(&mut self, text: &str) -> String {
        fn agree(a: &[String], b: &[String]) -> usize {
            let key = |w: &String| w.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
            a.iter().zip(b).take_while(|(a, b)| key(a) == key(b)).count()
        }
        let new: Vec<String> = text.split_whitespace().map(String::from).collect();
        let sure = agree(&self.before, &new);
        if sure > self.shown.len() || (sure == self.shown.len() && agree(&self.shown, &new) < sure) {
            self.shown = new[..sure].to_vec();
        }
        self.before = new;
        // The full stop after the newest word is only there because the sound ends.
        self.shown.join(" ").trim_end_matches(['.', ',', '?', '!']).to_string()
    }
}

/// Any rate, any size: averages when going down so high frequencies don't fold into speech.
pub struct Resampler {
    step: f64,
    pos: f64,
    tail: Vec<f32>,
}

impl Resampler {
    pub fn new(from: usize) -> Self {
        Self { step: from as f64 / RATE as f64, pos: 0.0, tail: vec![] }
    }
    pub fn push(&mut self, input: &[f32]) -> Vec<f32> {
        if (self.step - 1.0).abs() < 1e-9 {
            return input.to_vec();
        }
        self.tail.extend_from_slice(input);
        let mut out = Vec::with_capacity((input.len() as f64 / self.step) as usize + 2);
        // Windowed-sinc low-pass centred on each output sample.
        let half = (8.0 * self.step.max(1.0)).ceil();
        let cutoff = 0.94 / self.step.max(1.0);
        while self.pos + half * 2.0 + 1.0 < self.tail.len() as f64 {
            let centre = self.pos + half;
            let (a, b) = ((centre - half).ceil() as usize, (centre + half).floor() as usize);
            let (mut sum, mut norm) = (0f64, 0f64);
            for i in a..=b {
                let x = i as f64 - centre;
                let s = if x.abs() < 1e-9 { 1.0 } else { (std::f64::consts::PI * x * cutoff).sin() / (std::f64::consts::PI * x * cutoff) };
                let w = s * (0.5 + 0.5 * (std::f64::consts::PI * x / half).cos());
                sum += w * self.tail[i] as f64;
                norm += w;
            }
            out.push((sum / norm) as f32);
            self.pos += self.step;
        }
        let drop = (self.pos.floor() as usize).min(self.tail.len());
        self.tail.drain(..drop);
        self.pos -= drop as f64;
        out
    }
}

pub fn read_wav(path: &Path) -> Result<Vec<f32>, String> {
    let mut r = hound::WavReader::open(path).map_err(|e| format!("Could not read the recording: {e}"))?;
    let spec = r.spec();
    let ch = spec.channels.max(1) as usize;
    let all: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => r.samples::<f32>().filter_map(Result::ok).collect(),
        hound::SampleFormat::Int => {
            let max = (1i64 << (spec.bits_per_sample - 1)) as f32;
            r.samples::<i32>().filter_map(Result::ok).map(|s| s as f32 / max).collect()
        }
    };
    let mono: Vec<f32> = all.chunks(ch).map(|c| c.iter().sum::<f32>() / c.len() as f32).collect();
    let mut out = Resampler::new(spec.sample_rate as usize).push(&mono);
    out.extend(std::iter::repeat_n(0.0, RATE / 2));
    Ok(out)
}

/// A whole recording as utterances: (start ms, end ms, words).
pub fn transcribe(engine: &Engine, pcm: &[f32]) -> Result<Vec<(u64, u64, Heard)>, String> {
    let mut sp = Splitter::new(engine.vad()?);
    let mut found = vec![];
    for chunk in pcm.chunks(RATE / 10) {
        found.extend(sp.push(chunk));
    }
    found.extend(sp.finish());
    let ms = |n: usize| (n * 1000 / RATE) as u64;
    Ok(found
        .into_iter()
        .filter_map(|s| match s {
            Spoken::Final { start, samples } => {
                let h = engine.decode(&samples);
                (!h.text.is_empty()).then(|| (ms(start), ms(start + samples.len()), h))
            }
            _ => None,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn capitals_with_accents() {
        assert_eq!(["École", "Über", "Привет", "Button", ""].map(uncapital), ["école", "über", "привет", "button", ""]);
    }

    #[test]
    fn live_words_hold_still() {
        let mut s = Steady::default();
        let seen: Vec<String> = ["Yeah.", "This but", "This button.", "This button is great.", "This button is grey on", "This button is grey on"].iter().map(|t| s.hear(t)).collect();
        assert_eq!(seen, ["", "", "This", "This button", "This button is", "This button is grey on"]);
    }
}
