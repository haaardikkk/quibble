//! Tidies spoken text without any AI service: fillers, stutters, "scrap that", and the user's own vocabulary.
//! It only removes what is safe to remove; anything ambiguous stays for the reader (or agent) to judge.

use crate::command::{self, Kind};
use crate::store::Block;

const FILLERS: [&str; 9] = ["um", "umm", "uh", "uhh", "uhm", "erm", "hmm", "mm", "mhm"];
const MAY_REPEAT: [&str; 9] = ["that", "had", "very", "really", "no", "yes", "so", "bye", "way"];
const TAKE_BACK: [&[&str]; 15] = [
    &["undo", "that"],
    &["scratch", "that"], &["scratched", "that"], &["scrap", "that"], &["strike", "that"], &["forget", "that"], &["cancel", "that"], &["never", "mind", "that"], &["nevermind", "that"], &["ignore", "that"],
    &["forget", "what", "i", "said"], &["delete", "that", "last", "sentence"], &["delete", "the", "last", "sentence"], &["delete", "that", "last", "part"], &["delete", "that", "last", "bit"],
];
/// Words that lead into a command without being part of the sentence.
pub const LEADS: [&str; 21] = ["actually", "wait", "no", "oh", "okay", "ok", "um", "uh", "sorry", "so", "and", "hmm", "now", "please", "also", "then", "alright", "yeah", "hey", "just", "well"];
/// "I want to scratch that" and "the scratch that" are talk about the app, not commands.
const NOT_BEFORE: [&str; 27] = ["don't", "dont", "not", "never", "to", "should", "could", "can", "can't", "we", "i", "you", "they", "would", "might", "must", "will", "didn't", "the", "a", "this", "when", "if", "users", "it", "cannot", "won't"];
/// How a new sentence starts, for when the model leaves out the full stop after the command.
const STARTERS: [&str; 41] = [
    "make", "let's", "lets", "i", "we", "it", "it's", "the", "this", "these", "use", "actually", "no", "put", "move", "change", "instead", "just", "and", "so", "keep", "add", "remove", "please", "can", "could", "should", "don't", "do", "okay",
    "um", "uh", "there", "what", "maybe", "take", "leave", "set", "try", "all", "in",
];

pub fn bare(w: &str) -> String {
    w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()
}
pub fn tail(w: &str) -> &str {
    &w[w.trim_end_matches(|c: char| !c.is_alphanumeric()).len()..]
}

/// Splits after . ? ! followed by a space, so "Next.js" and "2.5" stay whole. Hindi and Chinese full stops count too.
pub fn sentences(t: &str) -> Vec<&str> {
    let mut out = vec![];
    let mut from = 0;
    for (i, c) in t.char_indices() {
        let next = i + c.len_utf8();
        if matches!(c, '\u{964}' | '\u{3002}') || (matches!(c, '.' | '?' | '!') && t[next..].chars().next().is_none_or(char::is_whitespace)) {
            out.push(t[from..next].trim());
            from = next;
        }
    }
    out.push(t[from..].trim());
    out.retain(|s| !s.is_empty());
    out
}

/// "um" is a word in German and Portuguese, and "die, die" is no stutter there, so only English is tidied.
fn foreign(text: &str) -> bool {
    const ENGLISH: [&str; 34] = [
        "the", "and", "is", "it", "to", "of", "this", "that", "you", "i", "we", "on", "for", "with", "be", "are", "it's", "should", "make", "here", "not", "button", "page", "take", "so", "okay", "but", "just", "my", "have", "what", "a", "in", "at",
    ];
    const OTHERS: [&str; 58] = [
        "der", "die", "das", "und", "ist", "nicht", "ich", "ein", "eine", "mit", "auf", "zu", "el", "los", "las", "que", "es", "un", "una", "para", "con", "por", "le", "les", "des", "du", "et", "est", "pas", "je", "ce", "il", "di", "che", "non", "sono", "per", "uma", "um",
        "o", "os", "em", "het", "een", "van", "niet", "ik", "och", "att", "det", "som", "jest", "nie", "na", "og", "ja", "si", "hai",
    ];
    let (mut ours, mut theirs) = (0, 0);
    for w in text.split_whitespace().map(bare) {
        if ENGLISH.contains(&w.as_str()) {
            ours += 1;
        } else if w != "um" && (OTHERS.contains(&w.as_str()) || w.chars().any(|c| c.is_alphabetic() && !c.is_ascii())) {
            theirs += 1;
        }
    }
    theirs > ours
}

pub fn tidy(raw: &str) -> String {
    let mut out: Vec<String> = vec![];
    let words: Vec<&str> = raw.split_whitespace().collect();
    let mut i = 0;
    while i < words.len() {
        let w = words[i];
        let b = bare(w);
        let end = tail(w);
        // ", like," and ", you know," are only filler when set off by commas.
        let after_comma = out.last().is_none_or(|p| p.ends_with([',', '.', '?', '!']));
        let two = words.get(i + 1).map(|n| format!("{b} {}", bare(n))).unwrap_or_default();
        if (two == "you know" || two == "i mean") && after_comma && end.is_empty() && tail(words[i + 1]) == "," {
            i += 2;
            continue;
        }
        if FILLERS.contains(&b.as_str()) || (b == "like" && after_comma && end == ",") {
            // Keep a full stop the filler was carrying.
            if end.starts_with(['.', '?', '!']) {
                if let Some(p) = out.last_mut() {
                    if !p.ends_with(['.', '?', '!']) {
                        *p = format!("{}{}", p.trim_end_matches(','), &end[..1]);
                    }
                }
            }
            i += 1;
            continue;
        }
        if let Some(p) = out.last_mut() {
            // "the, the" → "the"; "two, three" or "that that" are left alone.
            if !b.is_empty() && bare(p) == b && !p.ends_with(['.', '?', '!']) && !MAY_REPEAT.contains(&b.as_str()) && !b.chars().all(|c| c.is_numeric()) {
                let first = p.trim_end_matches(',').to_string();
                *p = format!("{first}{end}");
                i += 1;
                continue;
            }
        }
        out.push(w.into());
        i += 1;
    }
    let mut text = String::new();
    for w in out {
        let start = text.is_empty() || text.ends_with(['.', '?', '!']);
        if !text.is_empty() {
            text.push(' ');
        }
        let mut c = w.chars();
        match c.next() {
            // A sentence that lost its first word still starts with a capital; "iPhone" keeps its shape.
            Some(f) if start && f.is_lowercase() && !w.chars().any(char::is_uppercase) => text.extend(f.to_uppercase().chain(c)),
            _ => text.push_str(&w),
        }
    }
    text.trim_end_matches(',').to_string()
}

/// Lets "super base" become "Supabase" when that is in the user's vocabulary.
pub fn apply_vocabulary(text: &str, vocab: &[String]) -> String {
    let mut words: Vec<String> = text.split_whitespace().map(String::from).collect();
    for term in vocab.iter().filter(|t| !t.trim().is_empty()) {
        let key: String = term.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
        if key.is_empty() {
            continue;
        }
        let span = term.split_whitespace().count();
        let mut i = 0;
        while i < words.len() {
            for n in (1..=span + 2).rev() {
                if i + n > words.len() || words[i..i + n - 1].iter().any(|w| !tail(w).is_empty()) {
                    continue;
                }
                let heard: String = words[i..i + n].iter().map(|w| bare(w)).collect::<String>().chars().filter(|c| c.is_alphanumeric()).collect();
                if sounds_like(&heard, &key) {
                    let end = tail(&words[i + n - 1]).to_string();
                    let own = if bare(&words[i + n - 1]).ends_with("'s") { "'s" } else { "" };
                    words.splice(i..i + n, [format!("{term}{own}{end}")]);
                    break;
                }
            }
            i += 1;
        }
    }
    words.join(" ")
}

fn sounds_like(heard: &str, key: &str) -> bool {
    if heard == key {
        return true;
    }
    // Short words are too easy to confuse ("figs" / "Figma").
    let len = key.chars().count();
    if len < 7 || heard.chars().next() != key.chars().next() {
        return false;
    }
    distance(heard, key) <= if len >= 10 { 2 } else { 1 } || (skeleton(heard) == skeleton(key) && distance(heard, key) <= 2)
}
/// Consonants only, since vowels are what speech models get wrong in names.
fn skeleton(w: &str) -> String {
    let mut s: String = w.chars().filter(|c| !"aeiouyhr".contains(*c)).map(|c| if c == 'c' || c == 'q' { 'k' } else { c }).collect();
    s = s.chars().fold(String::new(), |mut a, c| {
        if !a.ends_with(c) {
            a.push(c)
        }
        a
    });
    s
}
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut diag = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let next = (diag + (ca != *cb) as usize).min(row[j] + 1).min(row[j + 1] + 1);
            diag = row[j + 1];
            row[j + 1] = next;
        }
    }
    row[b.len()]
}

/// Recomputes the cleaned text of every spoken block that wasn't edited by hand.
pub fn clean_blocks(blocks: &mut [Block], vocab: &[String], on: bool) {
    for b in blocks.iter_mut() {
        if let Block::Shot { struck, .. } = b {
            *struck = false;
        }
    }
    for i in 0..blocks.len() {
        let Block::Speech { raw, text, edited: false, struck, .. } = &mut blocks[i] else { continue };
        *struck = false;
        *text = apply_vocabulary(raw, vocab);
        if !on {
            continue;
        }
        // What this block says so far; None stands for "take a screenshot", which is a job and not text.
        let mut kept: Vec<Option<String>> = vec![];
        let mut takes_back = 0;
        for p in pieces(text) {
            match p {
                Piece::Say(t) => kept.push(Some(t)),
                Piece::Shoot => kept.push(None),
                Piece::TakeBack => match kept.pop() {
                    Some(Some(_)) => {}
                    Some(None) => {
                        strike_picture(blocks, i);
                    }
                    None => takes_back += 1,
                },
                Piece::DropWord => match kept.iter_mut().rev().flatten().next() {
                    Some(t) => drop_word(t),
                    None => drop_word_before(blocks, i),
                },
                Piece::DropPicture => {
                    strike_last_picture(blocks, i);
                }
                Piece::Order => {}
            }
        }
        let left = kept.into_iter().flatten().collect::<Vec<_>>().join(" ");
        if let Block::Speech { text, struck, .. } = &mut blocks[i] {
            *struck = left.is_empty();
            *text = left;
        }
        for _ in 0..takes_back {
            take_back(blocks, i);
        }
    }
}

/// Removes the last thing said before block `i`: a sentence, or the screenshot that was asked for.
fn take_back(blocks: &mut [Block], i: usize) {
    for j in (0..i).rev() {
        let Block::Speech { raw, edited: false, .. } = &blocks[j] else { continue };
        if matches!(pieces(raw).last(), Some(Piece::Shoot)) && strike_picture(blocks, j) {
            return;
        }
        let Block::Speech { text, struck: struck @ false, .. } = &mut blocks[j] else { continue };
        let mut s = sentences(text);
        s.pop();
        let left = s.join(" ");
        *struck = left.is_empty();
        *text = left;
        if *struck {
            while strike_picture(blocks, j) {}
        }
        return;
    }
}

fn drop_word(t: &mut String) {
    let cut = t.trim_end().rfind(char::is_whitespace).unwrap_or(0);
    t.truncate(cut);
    let end = t.trim_end_matches(',').len();
    t.truncate(end);
}
fn drop_word_before(blocks: &mut [Block], i: usize) {
    for b in blocks[..i].iter_mut().rev() {
        if let Block::Speech { text, edited: false, struck: struck @ false, .. } = b {
            drop_word(text);
            *struck = text.is_empty();
            return;
        }
    }
}
/// "Delete the last screenshot": the newest automatic one taken before this was said.
fn strike_last_picture(blocks: &mut [Block], i: usize) {
    let Block::Speech { at: from, .. } = blocks[i] else { return };
    for b in blocks.iter_mut().rev() {
        if let Block::Shot { at, auto: true, struck: struck @ false, .. } = b {
            if *at <= from {
                *struck = true;
                return;
            }
        }
    }
}

/// Takes back the latest automatic picture that belongs to a spoken block.
fn strike_picture(blocks: &mut [Block], i: usize) -> bool {
    let Block::Speech { at: from, end, .. } = blocks[i] else { return false };
    for b in blocks.iter_mut().rev() {
        if let Block::Shot { at, auto: true, struck: struck @ false, .. } = b {
            if (from..=end + 800).contains(at) {
                *struck = true;
                return true;
            }
        }
    }
    false
}

#[derive(Debug, PartialEq)]
enum Piece {
    Say(String),
    /// "Scratch that" with nothing before it in the same sentence.
    TakeBack,
    /// "Take a screenshot over here."
    Shoot,
    DropWord,
    DropPicture,
    /// Meant for the app only: "Stop the recording."
    Order,
}

/// Reads spoken text as sentences and commands.
fn pieces(text: &str) -> Vec<Piece> {
    let mut out = vec![];
    let foreign = foreign(text);
    let tidy = |t: &str| if foreign { t.trim().to_string() } else { tidy(t) };
    for s in sentences(&tidy(text)) {
        let mut words: Vec<&str> = s.split_whitespace().collect();
        if let Some(k) = command::order(&words) {
            out.push(match k {
                Kind::DropWord => Piece::DropWord,
                Kind::DropPicture => Piece::DropPicture,
                _ => Piece::Order,
            });
            continue;
        }
        // Everything in the sentence before "scratch that" goes.
        while let Some((at, len)) = find_take_back(&words) {
            if words[..at].iter().all(|w| LEADS.contains(&bare(w).as_str())) {
                out.push(Piece::TakeBack);
            }
            words.drain(..at + len);
        }
        match find_shoot(&words).map(|c| (c, true)).or(find_draw(&words).map(|c| (c, false))) {
            Some(((before, after), shoot)) => {
                let say = |w: &[&str]| Piece::Say(tidy(w.join(" ").trim_end_matches(',')));
                if before > 0 {
                    out.push(say(&words[..before]));
                    if let Some(Piece::Say(t)) = out.last_mut() {
                        if !t.ends_with(['.', '?', '!']) {
                            t.push('.');
                        }
                    }
                }
                // "Draw a box" was only meant for the app; there is no picture to go with it yet.
                if shoot {
                    out.push(Piece::Shoot);
                }
                if after < words.len() {
                    out.push(say(&words[after..]));
                }
            }
            None if !words.is_empty() => out.push(Piece::Say(tidy(&words.join(" ")))),
            None => {}
        }
    }
    out
}

/// Whether the words hold a command in its proper wording.
pub fn has_command(words: &[&str]) -> bool {
    find_shoot_words(words).is_some() || find_draw_words(words).is_some() || find_take_back(words).is_some()
}

/// How many times something was taken back, so the bar can say so the moment it happens.
pub fn count_take_backs(text: &str) -> usize {
    sentences(&tidy(text))
        .iter()
        .map(|s| {
            let mut words: Vec<&str> = s.split_whitespace().collect();
            let mut n = matches!(command::order(&words), Some(Kind::DropWord | Kind::DropPicture)) as usize;
            while let Some((at, len)) = find_take_back(&words) {
                words.drain(..at + len);
                n += 1;
            }
            n
        })
        .sum()
}

fn find_take_back<W: AsRef<str>>(words: &[W]) -> Option<(usize, usize)> {
    let b: Vec<String> = words.iter().map(|w| bare(w.as_ref())).collect();
    (0..words.len()).find_map(|i| {
        let len = TAKE_BACK.iter().find(|p| b[i..].len() >= p.len() && p.iter().zip(&b[i..]).all(|(p, w)| p == w))?.len();
        let ends = i + len == words.len() || !tail(words[i + len - 1].as_ref()).is_empty() || STARTERS.contains(&b[i + len].as_str());
        let free = i == 0 || !tail(words[i - 1].as_ref()).is_empty() || !NOT_BEFORE.contains(&b[i - 1].as_str());
        (ends && free).then_some((i, len))
    })
}

/// "take a screenshot", "grab another screenshot", "screenshot this": (first word, words).
fn find_shoot_words<W: AsRef<str>>(words: &[W]) -> Option<(usize, usize)> {
    const TAKE: [&str; 9] = ["take", "grab", "capture", "get", "snap", "make", "click", "create", "do"];
    const BETWEEN: [&str; 8] = ["a", "an", "another", "the", "one", "more", "me", "quick"];
    const THING: [&str; 6] = ["screenshot", "screenshots", "screengrab", "snapshot", "screen-shot", "screenshort"];
    let b: Vec<String> = words.iter().map(|w| bare(w.as_ref())).collect();
    let get = |i: usize| b.get(i).map(String::as_str).unwrap_or("");
    let thing = |i: usize| if THING.contains(&get(i)) { 1 } else if get(i) == "screen" && get(i + 1) == "shot" { 2 } else { 0 };
    (0..b.len()).find_map(|i| {
        let mut j = i;
        if TAKE.contains(&get(i)) {
            j += 1;
            while j < i + 4 && BETWEEN.contains(&get(j)) {
                j += 1;
            }
        }
        // "Take a picture of this", but not "make a picture".
        let photo = j > i && matches!(get(i), "take" | "click" | "grab") && matches!(get(j), "picture" | "photo") && (j + 1 == b.len() || matches!(get(j + 1), "of" | "here" | "over" | "now"));
        let n = if photo { 1 } else { thing(j) };
        // On its own, "screenshot" is only a command as "screenshot this".
        if n == 0 || (j == i && !matches!(get(j + n), "this" | "here" | "that")) {
            return None;
        }
        if j == i && i > 0 && !LEADS.contains(&get(i - 1)) {
            return None;
        }
        let asked = i >= 2 && matches!((get(i - 2), get(i - 1)), ("can" | "could" | "would" | "want", "you") | ("you", "to"));
        let free = i == 0 || asked || !tail(words[i - 1].as_ref()).is_empty() || !NOT_BEFORE.contains(&get(i - 1));
        let named = ["button", "feature", "tool", "option", "icon", "shortcut", "function", "command"].contains(&get(j + n));
        (free && !named).then_some((i, j + n - i))
    })
}

/// "draw a box", "now draw a box here", "can you draw a rectangle": (first word, words).
fn find_draw_words<W: AsRef<str>>(words: &[W]) -> Option<(usize, usize)> {
    const BETWEEN: [&str; 9] = ["a", "an", "another", "the", "one", "more", "me", "new", "red"];
    let b: Vec<String> = words.iter().map(|w| bare(w.as_ref())).collect();
    let get = |i: usize| b.get(i).map(String::as_str).unwrap_or("");
    (0..b.len()).find_map(|i| {
        if get(i) != "draw" {
            return None;
        }
        let mut j = i + 1;
        while j < i + 4 && BETWEEN.contains(&get(j)) {
            j += 1;
        }
        if !matches!(get(j), "box" | "boxes" | "rectangle" | "square") {
            return None;
        }
        let asked = i >= 2 && matches!((get(i - 2), get(i - 1)), ("can" | "could" | "would" | "want", "you") | ("you" | "want" | "wanna", "to") | ("let", "me"));
        let free = i == 0 || asked || !tail(words[i - 1].as_ref()).is_empty() || LEADS.contains(&get(i - 1)) || matches!(get(i - 1), "let's" | "lets" | "again" | "gonna" | "like");
        // Talk about the feature, not a command.
        let named = tail(words[j].as_ref()).is_empty() && matches!(get(j + 1), "button" | "feature" | "tool" | "option" | "icon" | "shortcut" | "function" | "command" | "is" | "was" | "should" | "doesn't" | "does" | "works");
        (free && !named).then_some((i, j + 1 - i))
    })
}
/// The same as find_shoot, but only when nothing else is said about the box: "draw a box around the header" stays.
fn find_draw(words: &[&str]) -> Option<(usize, usize)> {
    let (at, len) = find_draw_words(words)?;
    let closed = |i: usize| i > 0 && !tail(words[i - 1]).is_empty();
    let mut after = at + len;
    while after < words.len() && !closed(after) && matches!(bare(words[after]).as_str(), "over" | "right" | "up" | "down" | "here" | "there" | "please" | "now" | "for" | "me" | "around" | "this" | "that" | "on" | "it") {
        after += 1;
    }
    if after < words.len() && !closed(after) {
        return None;
    }
    let lead = |w: &&str| LEADS.contains(&bare(w).as_str()) || matches!(bare(w).as_str(), "can" | "could" | "would" | "you" | "let" | "me" | "let's" | "lets" | "again" | "i" | "want" | "to");
    Some((if words[..at].iter().all(lead) { 0 } else { at }, after))
}
/// Seconds of every box asked for out loud.
pub fn drawing(words: &[(String, f32)]) -> Vec<f32> {
    let w: Vec<&str> = words.iter().map(|w| w.0.as_str()).collect();
    let (mut from, mut out) = (0, vec![]);
    while let Some((i, n)) = find_draw_words(&w[from..]) {
        out.push(words[from + i].1);
        from += i + n;
    }
    out
}

/// Splits a sentence around a screenshot command: (words before it, where the rest starts).
/// None when there is no command, or when cutting it out would leave a broken sentence.
fn find_shoot(words: &[&str]) -> Option<(usize, usize)> {
    const WHERE: [&str; 24] = ["of", "this", "that", "these", "over", "right", "up", "down", "in", "at", "here", "there", "please", "now", "for", "me", "real", "quick", "it", "page", "screen", "area", "part", "again"];
    let (at, len) = find_shoot_words(words)?;
    let from = at + len;
    let closed = |i: usize| i == 0 || !tail(words[i - 1]).is_empty();
    let mut after = from;
    while after < words.len() && (after == from || !closed(after)) && !(after == from && closed(after)) && WHERE.contains(&bare(words[after]).as_str()) {
        after += 1;
    }
    let left = words.len() - after;
    if !closed(after) && left > 0 {
        let end = (after..words.len()).find(|i| closed(i + 1)).map(|i| i + 1).unwrap_or(words.len());
        if end - from <= 5 {
            // "of the big blue chart"
            after = end;
        } else if words[from..after].iter().any(|w| bare(w) == "of") || after == from {
            return None;
        }
    }
    const ASK: [&str; 7] = ["can", "could", "would", "you", "want", "i", "to"];
    let before = if words[..at].iter().all(|w| LEADS.contains(&bare(w).as_str()) || ASK.contains(&bare(w).as_str())) { 0 } else { at };
    Some((before, after))
}

/// A screenshot asked for out loud.
pub struct Asked {
    /// Its last word.
    pub last: usize,
    /// Seconds of the first word, and of "here" or "this" if it was said.
    pub at: f32,
    pub spot: Option<f32>,
}
pub fn asked(words: &[(String, f32)]) -> Vec<Asked> {
    let w: Vec<&str> = words.iter().map(|w| w.0.as_str()).collect();
    let (mut from, mut out) = (0, vec![]);
    while let Some((i, n)) = find_shoot_words(&w[from..]) {
        let end = from + i + n;
        let spot = words.iter().skip(end).take(4).find(|(t, _)| matches!(bare(t).as_str(), "here" | "this" | "there" | "that"));
        out.push(Asked { last: end - 1, at: words[from + i].1, spot: spot.map(|s| s.1) });
        from = end;
    }
    out
}

/// Seconds at which the speaker pointed at something: "this button", "right here", "that chart".
pub fn pointing(words: &[(String, f32)]) -> Vec<f32> {
    const THINGS: [&str; 34] = [
        "button", "text", "label", "icon", "image", "picture", "page", "menu", "card", "header", "footer", "section", "link", "logo", "color", "colour", "font", "chart", "table", "box", "field", "form", "input", "screen", "bar",
        "title", "heading", "list", "row", "column", "corner", "area", "spacing", "one",
    ];
    let w: Vec<String> = words.iter().map(|(t, _)| bare(t)).collect();
    let mut out = vec![];
    // Nothing that was taken back in the same breath needs a picture.
    let mut gone = vec![false; w.len()];
    let mut from = 0;
    while let Some((i, n)) = find_take_back(&words[from..].iter().map(|w| w.0.as_str()).collect::<Vec<_>>()) {
        let i = from + i;
        let ends = |k: usize| words[k].0.ends_with(['.', '?', '!']);
        let mut k = i;
        while k > from && LEADS.contains(&w[k - 1].as_str()) {
            k -= 1;
        }
        if k > from {
            k -= 1;
        }
        while k > from && !ends(k - 1) {
            k -= 1;
        }
        gone[k..i + n].fill(true);
        from = i + n;
    }
    for (i, (_, at)) in words.iter().enumerate() {
        if gone[i] {
            continue;
        }
        let next = w.get(i + 1).map(String::as_str).unwrap_or("");
        let near = w.iter().skip(i + 1).take(3).any(|x| THINGS.contains(&x.trim_end_matches('s')));
        let hit = match w[i].as_str() {
            "this" | "these" => !matches!(next, "week" | "morning" | "time" | "year" | "month" | "afternoon" | "evening"),
            "here" => next != "is" || near,
            "that" | "those" => near,
            "there" => i > 0 && matches!(w[i - 1].as_str(), "right" | "over" | "up" | "down"),
            _ => false,
        };
        if hit {
            out.push(*at);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_box_on_command() {
        let w = |t: &str| t.split(' ').enumerate().map(|(i, w)| (w.to_string(), i as f32)).collect::<Vec<_>>();
        let of = |t: &str| drawing(&w(t)).iter().map(|d| *d as usize).collect::<Vec<_>>();
        assert_eq!(of("Draw a box."), [0]);
        assert_eq!(of("Again, now draw a box over here."), [2]);
        assert_eq!(of("Can you draw another box?"), [2]);
        assert_eq!(of("Like draw a box."), [1]);
        assert_eq!(of("The menu is too wide. Draw a rectangle here."), [5]);
        assert!(of("When the command draw a box is said").is_empty());
        assert!(of("Users should draw a box").is_empty());
        assert!(of("Draw a box button").is_empty());
        assert_eq!(texts(vec![say("The menu is too wide. Now draw a box over here. It should be green.")]), ["The menu is too wide. It should be green."]);
        assert_eq!(texts(vec![say("Draw a box around the header in red.")]), ["Draw a box around the header in red."]);
    }
    fn say(t: &str) -> Block {
        Block::Speech { id: t.into(), at: 0, end: 0, raw: t.into(), text: String::new(), edited: false, struck: false }
    }
    fn texts(mut b: Vec<Block>) -> Vec<String> {
        clean_blocks(&mut b, &[], true);
        b.iter().map(|b| if let Block::Speech { text, .. } = b { text.clone() } else { unreachable!() }).collect()
    }

    #[test]
    fn fillers_and_stutters() {
        assert_eq!(tidy("Um, so this button, uh, is the, the main one."), "So this button, is the main one.");
        assert_eq!(tidy("It is grey, you know, on grey, um."), "It is grey, on grey.");
        assert_eq!(tidy("I like the colour. Make it like the header."), "I like the colour. Make it like the header.");
        assert_eq!(tidy("I know that that works."), "I know that that works.");
        assert_eq!(tidy("Do you know, the one."), "Do you know, the one.");
    }

    #[test]
    fn taking_it_back() {
        assert_eq!(texts(vec![say("Make it blue. Drop the reviews. Scrap that. Keep the footer.")]), ["Make it blue. Keep the footer."]);
        assert_eq!(texts(vec![say("Drop the reviews."), say("Actually, scratch that, collapse them after three.")]), ["", "Collapse them after three."]);
        assert_eq!(texts(vec![say("Keep it. Don't scrap that.")]), ["Keep it. Don't scrap that."]);
        assert_eq!(texts(vec![say("Scrap that button. It is ugly.")]), ["Scrap that button. It is ugly."]);
        assert_eq!(texts(vec![say("Make the button blue, scratch that, make the button green.")]), ["Make the button green."]);
        assert_eq!(texts(vec![say("Keep it. Make it blue scratch that make it green")]), ["Keep it. Make it green"]);
        assert_eq!(texts(vec![say("Make it blue. Scratch that.")]), [""]);
        assert_eq!(texts(vec![say("Make it blue. Drop it."), say("Scratch that. Scratch that. Go.")]), ["", "Go."]);
        for t in ["The scratch that surface texture idea is nice.", "We should scrap that section.", "I want to scratch that."] {
            assert_eq!(texts(vec![say(t)]), [t]);
        }
    }

    #[test]
    fn screenshots_by_voice() {
        for (t, want) in [
            ("Take a screenshot over here.", ""),
            ("Okay, take a screenshot.", ""),
            ("Can you take a screenshot of this chart?", ""),
            ("This is off, take a screenshot here, the label is grey.", "This is off. The label is grey."),
            ("Take a screenshot over here the label is much too grey now.", "The label is much too grey now."),
            ("When you take a screenshot the app gets slow.", "When you take a screenshot the app gets slow."),
            ("The take a screenshot button is broken.", "The take a screenshot button is broken."),
            ("Take a screenshot of this chart because the labels all overlap.", "Take a screenshot of this chart because the labels all overlap."),
        ] {
            assert_eq!(texts(vec![say(t)]), [want], "{t}");
        }
        let w = |t: &str| t.split(' ').enumerate().map(|(i, w)| (w.to_string(), i as f32)).collect::<Vec<_>>();
        let of = |t: &str| asked(&w(t)).iter().map(|c| (c.at, c.last, c.spot)).collect::<Vec<_>>();
        assert_eq!(of("Take a screenshot over here."), [(0.0, 2, Some(4.0))]);
        assert_eq!(of("Oh, it's take a screenshot."), [(2.0, 4, None)]);
        assert!(asked(&w("When you take a screenshot the app")).is_empty());
        assert_eq!(pointing(&w("Move this button, scratch that, keep this label.")), [6.0]);
        assert_eq!(pointing(&w("Move this button. Actually, scratch that.")), Vec::<f32>::new());
    }

    #[test]
    fn orders_to_the_app() {
        assert_eq!(texts(vec![say("Make the button green. Delete the last word.")]), ["Make the button"]);
        assert_eq!(texts(vec![say("Make the button green."), say("Delete the last word."), say("Blue.")]), ["Make the button", "", "Blue."]);
        assert_eq!(texts(vec![say("The menu is off. Stop the recording.")]), ["The menu is off."]);
        assert_eq!(texts(vec![say("Can you take a picture of this?")]), [""]);
        assert_eq!(texts(vec![say("Users take a picture of their cat.")]), ["Users take a picture of their cat."]);
        assert_eq!(texts(vec![say("Make it blue. Undo that.")]), [""]);
    }

    #[test]
    fn taking_back_a_picture() {
        let shot = |at| Block::Shot { id: "s".into(), at, file: "a".into(), original: None, width: 1, height: 1, caption: String::new(), auto: true, struck: false };
        let at = |t: &str, at: u64| Block::Speech { id: t.into(), at, end: at + 1000, raw: t.into(), text: String::new(), edited: false, struck: false };
        let mut b = vec![at("Keep the footer.", 0), at("Take a screenshot here.", 2000), shot(2500), at("Scratch that.", 4000)];
        clean_blocks(&mut b, &[], true);
        assert!(matches!(&b[2], Block::Shot { struck: true, .. }));
        assert!(matches!(&b[0], Block::Speech { struck: false, .. }));
    }

    #[test]
    fn vocabulary() {
        let v: Vec<String> = ["Supabase", "Next.js", "GitHub", "Figma", "Claude Code"].map(String::from).to_vec();
        assert_eq!(apply_vocabulary("The super base table, and git hub.", &v), "The Supabase table, and GitHub.");
        assert_eq!(apply_vocabulary("Open next js in cloud code.", &v), "Open Next.js in Claude Code.");
        assert_eq!(apply_vocabulary("The figs and the superb base.", &v), "The figs and the superb base.");
        assert_eq!(apply_vocabulary("Next, just move it.", &v), "Next, just move it.");
    }

    #[test]
    fn pointing_words() {
        let w = |t: &str| t.split(' ').enumerate().map(|(i, w)| (w.to_string(), i as f32)).collect::<Vec<_>>();
        assert_eq!(pointing(&w("so this button is off")), [1.0]);
        assert_eq!(pointing(&w("I think that we should ship this week")), Vec::<f32>::new());
        assert_eq!(pointing(&w("look at that blue label right there")), [2.0, 6.0]);
    }
    #[test]
    fn other_languages_are_left_alone() {
        for t in ["Wir fahren um das Haus, und die, die warten, kommen mit.", "Ele tem um carro e uma casa para vender.", "\u{92f}\u{939} \u{92c}\u{91f}\u{928} \u{92c}\u{939}\u{941}\u{924} \u{91b}\u{94b}\u{91f}\u{93e} \u{939}\u{948}\u{964} \u{907}\u{938}\u{947} \u{92c}\u{921}\u{93c}\u{93e} \u{915}\u{930}\u{94b}\u{964}"] {
            assert_eq!(texts(vec![say(t)]), [t]);
        }
        assert_eq!(sentences("\u{939}\u{93e}\u{901}\u{964} \u{920}\u{940}\u{915}\u{964}").len(), 2);
        assert!(!foreign("um, the menu is, uh, too wide"));
        assert!(!foreign("um menu"));
    }
}
