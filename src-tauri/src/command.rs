//! What people say to Quibble itself. Speech models mishear short commands ("Drawbots" for "draw a box"), so a
//! command is recognised by how it sounds and by standing on its own, not by its exact words. What was misheard is
//! put right in the text, and everything after that only has to know the proper wording.

use crate::asr::Word;
use crate::clean;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Shoot,
    Draw,
    TakeBack,
    DropWord,
    DropPicture,
    End,
    Next,
}

/// Wording, meaning, how far off it may sound on its own, and how far when a second, hinted listen hears it too.
/// 0 on its own means it always needs the second listen: "Stretch that" is a real thing to say.
const PHRASES: [(&str, Kind, f32, f32); 7] = [
    ("take a screenshot", Kind::Shoot, 0.21, 0.45),
    ("draw a box", Kind::Draw, 0.25, 0.5),
    ("scratch that", Kind::TakeBack, 0.0, 0.3),
    ("delete the last word", Kind::DropWord, 0.2, 0.35),
    ("delete the last sentence", Kind::TakeBack, 0.12, 0.3),
    ("stop the recording", Kind::End, 0.0, 0.3),
    ("start a new note", Kind::Next, 0.1, 0.3),
];
/// Given to the speech engine for the second listen.
pub const HINTS: &str = "draw a box/Draw a box/take a screenshot/Take a screenshot/scratch that/Scratch that/delete the last word/Delete the last word/stop the recording/Stop the recording/start a new note/Start a new note";

const POLITE: [&str; 9] = ["can", "could", "would", "will", "you", "please", "like", "again", "let's"];
fn leads(w: &str) -> bool {
    clean::LEADS.contains(&w) || POLITE.contains(&w)
}
/// The sentence without "okay, now" and "please".
fn core(words: &[String]) -> &[String] {
    let from = words.iter().position(|w| !leads(w)).unwrap_or(words.len());
    let to = words.iter().rposition(|w| !matches!(w.as_str(), "please" | "now" | "again")).map_or(from, |i| i + 1);
    &words[from..to.max(from)]
}

/// A whole sentence that is an order to the app, in any of its usual wordings.
pub fn order(sentence: &[&str]) -> Option<Kind> {
    let w: Vec<String> = sentence.iter().map(|w| clean::bare(w)).collect();
    let c: Vec<&str> = core(&w).iter().map(String::as_str).collect();
    let the = |w: &str| matches!(w, "the" | "this" | "that" | "my");
    let drop = |w: &str| matches!(w, "delete" | "remove" | "scratch" | "erase" | "undo" | "discard");
    Some(match c[..] {
        ["stop" | "end" | "finish", "recording"] => Kind::End,
        ["stop" | "end" | "finish" | "save", t, "recording"] if the(t) => Kind::End,
        ["save", "a", "note"] => Kind::End,
        ["save" | "finish" | "end", t, "note"] if the(t) => Kind::End,
        ["i'm", "done", "recording"] => Kind::End,
        ["new" | "next", "note"] => Kind::Next,
        ["start" | "make" | "create" | "begin" | "open" | "take", "a" | "another" | "the", "new" | "next", "note"] | ["start" | "begin" | "take", "another", "note"] => Kind::Next,
        [d, "last", "word"] if drop(d) => Kind::DropWord,
        [d, t, "last", "word"] if drop(d) && the(t) => Kind::DropWord,
        [d, t, "last", "screenshot" | "picture"] if drop(d) && the(t) => Kind::DropPicture,
        [d, "that", "screenshot"] | [d, "last", "screenshot"] if drop(d) => Kind::DropPicture,
        _ => return None,
    })
}

/// Puts misheard commands right. `hint` listens once more knowing what to expect; it costs time, so it is only
/// asked when something short sounds a bit like a command. Returns whether anything was changed.
pub fn settle(words: &mut Vec<Word>, hint: impl FnOnce() -> String) -> bool {
    let mut changed = false;
    let mut from = 0;
    let mut close: Vec<(usize, usize, usize)> = vec![];
    while from < words.len() {
        let to = (from..words.len()).find(|&i| words[i].text.ends_with(['.', '?', '!', ','])).map_or(words.len(), |i| i + 1);
        match look(&words[from..to]) {
            Look::Is(p, skip) => {
                changed = true;
                from = put(words, from + skip, to, PHRASES[p].0);
                continue;
            }
            Look::Maybe(p, skip) => close.push((p, from + skip, to)),
            Look::No => {}
        }
        from = to;
    }
    // Only when it is all that was said: the second listen covers the whole sound.
    if let ([(_, from, to)], true) = (&close[..], words.len() <= 8 && !changed) {
        let heard = hint();
        let h: Vec<Word> = heard.split_whitespace().map(|w| Word { text: w.into(), at: 0.0, end: 0.0 }).collect();
        let c: Vec<String> = h.iter().map(|w| clean::bare(&w.text)).collect();
        let c = core(&c).join(" ");
        if let Some(p) = PHRASES.iter().position(|p| p.0 == c) {
            let own: Vec<String> = words[*from..*to].iter().map(|w| clean::bare(&w.text)).collect();
            if off(&sound(&own.join(" ")), &sound(PHRASES[p].0)) <= PHRASES[p].3 {
                put(words, *from, *to, PHRASES[p].0);
                changed = true;
            }
        }
    }
    changed | split(words)
}

/// "Draw a box, take a screenshot, stop the recording": orders given in one breath become sentences of their own.
/// "When it is quiet, stop the recording" is about something else and stays whole.
fn split(words: &mut [Word]) -> bool {
    let mut changed = false;
    let (mut from, mut before) = (0, false);
    for i in 0..words.len() {
        if !words[i].text.ends_with(['.', '?', '!', ',']) && i + 1 < words.len() {
            continue;
        }
        let c: Vec<&str> = words[from..=i].iter().map(|w| w.text.as_str()).collect();
        let bare: Vec<String> = c.iter().map(|w| clean::bare(w)).collect();
        let now = order(&c).is_some() || (clean::has_command(&c) && core(&bare).len() <= 5);
        if now && before && words[from - 1].text.ends_with(',') {
            let w = &mut words[from - 1].text;
            w.pop();
            w.push('.');
            words[from].text = capital(&words[from].text);
            changed = true;
        }
        (from, before) = (i + 1, now);
    }
    changed
}
fn capital(w: &str) -> String {
    let mut c = w.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

enum Look {
    Is(usize, usize),
    Maybe(usize, usize),
    No,
}

fn look(clause: &[Word]) -> Look {
    let w: Vec<String> = clause.iter().map(|w| clean::bare(&w.text)).collect();
    let text: Vec<&str> = clause.iter().map(|w| w.text.as_str()).collect();
    if w.len() > 7 || order(&text).is_some() || clean::has_command(&text) {
        return Look::No;
    }
    let c = core(&w);
    if c.is_empty() || c.len() > 5 {
        return Look::No;
    }
    let first = w.iter().position(|w| !leads(w)).unwrap_or(0);
    // "Make a box", "Click a box" with nothing else about it: where it goes is shown with the mouse.
    if let [verb, "a" | "another", "box"] = c.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        if ["make", "put", "place", "add", "create", "click", "do", "drew", "drop", "draws", "grow", "throw", "through"].contains(&verb) {
            return Look::Is(1, first);
        }
    }
    // Endings that are easily misheard, in sentences that mean nothing else.
    match c.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["start", "a", "new", "node" | "nodes" | "notes" | "not" | "nut" | "no"] => return Look::Is(6, first),
        ["stop", "the", "record" | "recordings" | "recorder" | "according"] => return Look::Is(5, first),
        _ => {}
    }
    // "Another screenshot."
    if let [.., "screenshot"] = c.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        if c.len() == 1 || matches!(c[0].as_str(), "another") || (c.len() == 3 && c[0] == "one" && c[1] == "more") {
            return Look::Is(0, first);
        }
    }
    // "Go fit a screenshot." Not "this is a screenshot", which is about the page.
    if let [.., verb, "a", "screenshot"] = c.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        let about = ["is", "was", "it's", "with", "need", "needs", "want", "use", "show", "see", "have", "has", "not", "from", "in", "of", "as", "for", "upload", "send", "attach"];
        if c.len() <= 4 && !c.iter().any(|w| about.contains(&w.as_str())) {
            return Look::Is(0, first + c.iter().position(|w| w == verb).unwrap_or(0));
        }
    }
    let mut near = Look::No;
    let mut best = 1.0;
    for (p, (say, kind, alone, hinted)) in PHRASES.iter().enumerate() {
        let target = sound(say);
        // A word or two of noise can come first: "who data screenshot".
        for skip in 0..c.len().min(3) {
            let rest = &c[skip..];
            let d = off(&sound(&rest.join(" ")), &target) + skip as f32 * 0.04;
            let fits = match kind {
                // "Robots" and "the row box" are too far from "draw" to be sure.
                Kind::Draw => skip == 0 && rest[0].starts_with('d') && rest[0] != "dropbox",
                // Something said about a screenshot, not a request for one.
                Kind::Shoot => rest.last().is_some_and(|l| l == "screenshot") && !rest.iter().any(|w| matches!(w.as_str(), "the" | "my" | "your" | "this" | "no" | "of" | "in" | "delete" | "remove" | "is" | "nice" | "good" | "great")),
                // What ends or removes something must name it properly: "delete the last row" is about a table.
                Kind::End if rest[0] == "start" => continue,
                _ => skip == 0 && rest.last().map(String::as_str) == say.split(' ').next_back(),
            };
            if d >= best {
                continue;
            }
            if fits && d <= *alone {
                (near, best) = (Look::Is(p, first + skip), d);
            } else if d <= *hinted {
                (near, best) = (Look::Maybe(p, first + skip), d);
            }
        }
    }
    near
}

/// Replaces words, spreading the new ones over the same time. Returns where the next word is.
fn put(words: &mut Vec<Word>, from: usize, to: usize, say: &str) -> usize {
    let (at, end) = (words[from].at, words[to - 1].end);
    let stop = clean::tail(&words[to - 1].text).to_string();
    let capital = from == 0 || words[from - 1].text.ends_with(['.', '?', '!']);
    let total = say.len() as f32 + 1.0;
    let mut done = 0.0;
    let mut new: Vec<Word> = say
        .split(' ')
        .map(|w| {
            let a = at + (end - at) * done / total;
            done += w.len() as f32 + 1.0;
            Word { text: w.into(), at: a, end: at + (end - at) * done / total }
        })
        .collect();
    if capital {
        new[0].text[..1].make_ascii_uppercase();
    }
    let n = new.len();
    new[n - 1].text.push_str(if stop.is_empty() { "." } else { &stop });
    words.splice(from..to, new);
    from + n
}

/// Roughly how it is said: one letter per sound, spaces gone. S is "sh", C "ch", T "th", J "dge".
fn sound(text: &str) -> Vec<char> {
    let c: Vec<char> = text.chars().filter(|c| c.is_ascii_alphabetic()).map(|c| c.to_ascii_lowercase()).collect();
    let mut out: Vec<char> = vec![];
    let mut i = 0;
    while i < c.len() {
        let next = c.get(i + 1).copied().unwrap_or(' ');
        let (s, n): (&[char], usize) = match (c[i], next) {
            ('s', 'h') => (&['S'], 2),
            ('t', 'c') if c.get(i + 2) == Some(&'h') => (&['C'], 3),
            ('c', 'h') => (&['C'], 2),
            ('t', 'h') => (&['T'], 2),
            ('p', 'h') => (&['f'], 2),
            ('c', 'k') => (&['k'], 2),
            ('a', 'w') | ('a', 'u') | ('o', 'w') | ('o', 'o') | ('o', 'u') => (&['o'], 2),
            ('c', 'e' | 'i') => (&['s'], 1),
            ('c' | 'q', _) => (&['k'], 1),
            ('x', _) => (&['k', 's'], 1),
            ('z', _) => (&['s'], 1),
            ('y', _) => (&['i'], 1),
            _ => (&c[i..i + 1], 1),
        };
        for s in s {
            if out.last() != Some(s) {
                out.push(*s);
            }
        }
        i += n;
    }
    out
}

/// How different two sounds are, from 0 to about 1.
fn off(heard: &[char], said: &[char]) -> f32 {
    let vowel = |c: char| "aeiou".contains(c);
    let swap = |a: char, b: char| {
        const ALIKE: [&str; 9] = ["bpvw", "tdT", "kg", "sSCJ", "fv", "lr", "mn", "rw", "jJC"];
        match () {
            _ if a == b => 0.0,
            _ if vowel(a) && vowel(b) => 0.3,
            _ if vowel(a) || vowel(b) => 1.2,
            _ if ALIKE.iter().any(|g| g.contains(a) && g.contains(b)) => 0.45,
            _ if "tkpdgb".contains(a) && "tkpdgb".contains(b) => 0.65,
            _ => 1.0,
        }
    };
    let gap = |c: char| if vowel(c) { 0.35 } else if "hwr".contains(c) { 0.5 } else { 0.8 };
    let mut row: Vec<f32> = std::iter::once(0.0).chain(said.iter().scan(0.0, |s, c| { *s += gap(*c); Some(*s) })).collect();
    for a in heard {
        let mut diag = row[0];
        row[0] += gap(*a);
        for (j, b) in said.iter().enumerate() {
            let v = (diag + swap(*a, *b)).min(row[j] + gap(*b)).min(row[j + 1] + gap(*a));
            diag = std::mem::replace(&mut row[j + 1], v);
        }
    }
    row[said.len()] / said.len() as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    fn words(t: &str) -> Vec<Word> {
        t.split(' ').enumerate().map(|(i, w)| Word { text: w.into(), at: i as f32, end: i as f32 + 0.5 }).collect()
    }
    fn heard(t: &str, hint: &str) -> String {
        let mut w = words(t);
        settle(&mut w, || hint.into());
        w.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn misheard_commands_are_put_right() {
        // The first ones are what the model really made of people saying it.
        for t in ["Drawbots.", "Drawballs", "Drawbox.", "Drawer box.", "Draw our works.", "Click a box.", "Make a box.", "Draw a books.", "Drop a box.", "Drew a box."] {
            let got = heard(t, "");
            assert!(got.starts_with("Draw a box"), "{t} -> {got}");
        }
        for t in ["That's a screenshot.", "Data screenshot.", "Takes a screenshot.", "Take our screenshot.", "Another screenshot.", "Screenshot.", "Tick a screenshot.", "Fit a screenshot."] {
            assert_eq!(heard(t, ""), "Take a screenshot.", "{t}");
        }
        assert_eq!(heard("Like Drawbots.", ""), "Like draw a box.");
        assert_eq!(heard("like oh data screenshot.", ""), "like oh take a screenshot.");
        assert_eq!(heard("like who data screenshot.", ""), "like who take a screenshot.");
        assert_eq!(heard("Dread the last word.", ""), "Delete the last word.");
        assert_eq!(heard("The menu is too wide. Drawbots.", ""), "The menu is too wide. Draw a box.");
    }

    #[test]
    fn a_second_listen_settles_doubt() {
        assert_eq!(heard("Crash that.", "Scratch that."), "Scratch that.");
        assert_eq!(heard("Crash that.", "Crash that."), "Crash that.");
        assert_eq!(heard("Stretch that.", "Stretch that."), "Stretch that.");
        assert_eq!(heard("Like robots.", "Like draw a box."), "Like draw a box.");
        // The hinted listen makes things up when there is little to hear.
        assert_eq!(heard("Nice.", "Take a screenshot."), "Nice.");
        assert_eq!(heard("Like robots.", "Draw a box, draw a box."), "Like robots.");
    }

    #[test]
    fn orders_in_one_breath() {
        assert_eq!(heard("Draw a box, take a screenshot, stop the recording.", ""), "Draw a box. Take a screenshot. Stop the recording.");
        assert_eq!(heard("Drawbots, data screenshot.", ""), "Draw a box. Take a screenshot.");
        for t in ["When it is quiet, stop the recording.", "The header is off, take a screenshot.", "Move it left, make it blue."] {
            assert_eq!(heard(t, ""), t);
        }
        assert_eq!(heard("Start a new node.", ""), "Start a new note.");
        assert_eq!(heard("Stop the record.", ""), "Stop the recording.");
        assert_eq!(heard("Add a new node.", ""), "Add a new node.");
    }

    #[test]
    fn ordinary_sentences_stay() {
        for t in [
            "Draw a box.", "Take a screenshot.", "Delete the last row.", "Delete the last card.", "Nice screenshot.", "This is a screenshot.", "The screenshot is blurry.", "Remove the box.", "The box is too big.", "Fix the text box.",
            "Drop the box shadow.", "Draw attention to it.", "Make it blue.", "Make a list.", "Move the button.", "Crop that.", "Match that.", "Show a toast.", "Add a border.", "Add a button.", "Stop the video.", "Save the photo.",
            "Start a new row.", "Take a look.", "Take a second.", "Check the box.", "The row box.", "Robots.", "Row boats.", "Dry boxes are fine.", "Drawer.", "Draw books from the shelf.", "Draw the line.", "I like that.", "Okay, now let's test this.", "Start the recording.", "This works.", "True or false.", "Throw a warning.",
            "Open the inbox.", "Dropbox.", "Broad boxes.", "Take it slow.", "Fix the last word.", "Yeah, things like that.", "The last word.", "Keep that.", "Center that.",
        ] {
            assert_eq!(heard(t, ""), t);
        }
    }

    #[test]
    fn orders() {
        let of = |t: &str| order(&t.split(' ').collect::<Vec<_>>());
        assert_eq!(of("Stop the recording."), Some(Kind::End));
        assert_eq!(of("Okay, please save the note."), Some(Kind::End));
        assert_eq!(of("Start a new note."), Some(Kind::Next));
        assert_eq!(of("Delete the last word."), Some(Kind::DropWord));
        assert_eq!(of("Remove the last screenshot."), Some(Kind::DropPicture));
        for t in ["Stop the recording when it is quiet.", "Save the file.", "Delete the note.", "Users can stop the recording.", "Remove the screenshot.", "The next note is wrong."] {
            assert_eq!(of(t), None, "{t}");
        }
    }
}
