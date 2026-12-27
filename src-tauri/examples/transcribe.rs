//! `transcribe <models folder> <file.wav>… [--live] [--model=europe|world] [--language=hi]` prints what the speech engine hears. Used to check accuracy.
//! `--live` also counts how often words already on screen change while someone is talking.
#[path = "../src/asr.rs"]
#[allow(dead_code)]
mod asr;
#[path = "../src/models.rs"]
#[allow(dead_code)]
mod models;
mod screen {
    pub fn free_bytes(_: &std::path::Path) -> Option<u64> {
        None
    }
}
use std::time::Instant;

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let live = args.iter().any(|a| a == "--live");
    let pick = |k: &str| args.iter().find_map(|a| a.strip_prefix(k)).unwrap_or("").to_string();
    let (model, language) = (pick("--model="), pick("--language="));
    args.retain(|a| !a.starts_with("--"));
    let t = Instant::now();
    let e = asr::Engine::load(args[0].as_ref(), models::Model::get(&model), args[0].as_ref(), &language).expect("model");
    println!("loaded in {:.1}s", t.elapsed().as_secs_f32());
    for f in &args[1..] {
        let pcm = asr::read_wav(f.as_ref()).expect("wav");
        let rms = (pcm.iter().map(|s| s * s).sum::<f32>() / pcm.len() as f32).sqrt();
        let t = Instant::now();
        let out = asr::transcribe(&e, &pcm).expect("transcribe");
        let (took, len) = (t.elapsed().as_secs_f32(), pcm.len() as f32 / asr::RATE as f32);
        println!("\n{f}\n{len:.1}s of audio in {took:.1}s ({:.0}x), rms {rms:.4}", len / took);
        if live {
            watch(&e, &pcm);
        }
        for (a, b, h) in out {
            println!("  {a:>6}-{b:<6} {}", h.text);
        }
    }
}

fn watch(e: &asr::Engine, pcm: &[f32]) {
    let mut sp = asr::Splitter::new(e.vad().expect("vad"));
    let (mut steady, mut raw, mut held) = (asr::Steady::default(), String::new(), String::new());
    let (mut raw_changed, mut held_changed, mut listens) = (0, 0, 0);
    let changed = |a: &str, b: &str| {
        let k = |t: &str| t.split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()).collect::<Vec<_>>();
        let (a, b) = (k(a), k(b));
        a.len() - a.iter().zip(&b).take_while(|(x, y)| x == y).count()
    };
    for c in pcm.chunks(asr::RATE / 50) {
        for s in sp.push(c) {
            match s {
                asr::Spoken::Partial { samples, .. } => {
                    listens += 1;
                    let t = e.decode(&samples).text;
                    raw_changed += changed(&raw, &t);
                    let h = steady.hear(&t);
                    held_changed += changed(&held, &h);
                    println!("    {t:<70} | {h}");
                    (raw, held) = (t, h);
                }
                asr::Spoken::Quick { .. } => {}
                asr::Spoken::Final { start, samples } => {
                    let heard = e.decode(&samples);
                    let from = start as f32 / asr::RATE as f32;
                    println!("  {}", heard.words.iter().map(|w| format!("{} {:.2}-{:.2}", w.text, from + w.at, from + w.end)).collect::<Vec<_>>().join(" | "));
                    let t = heard.text;
                    println!("  = {t}");
                    raw_changed += changed(&raw, &t);
                    held_changed += changed(&held, &t);
                    (steady, raw, held) = Default::default();
                }
            }
        }
    }
    println!("  live: {listens} listens, words that changed on screen: {raw_changed} as guessed, {held_changed} held steady");
}
