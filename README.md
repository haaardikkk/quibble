<div align="center">

<a href="https://haaardikkk.github.io/quibble/"><img src=".github/readme/banner.webp" width="100%" alt="Quibble. Something's off? Say so. Point, talk, and hand your coding agent the plan."></a>

<br>

<a href="https://github.com/haaardikkk/quibble/releases/latest/download/Quibble-Setup.exe"><img src=".github/readme/download.png" height="58" alt="Download for Windows"></a> <a href="https://haaardikkk.github.io/quibble/"><img src=".github/readme/website.png" height="58" alt="Website"></a> <a href="https://buymeacoffee.com/haaardikkk"><img src=".github/readme/coffee.png" height="58" alt="Buy me a coffee"></a>

[![Latest version](https://img.shields.io/github/v/release/haaardikkk/quibble?label=version&color=ff6243&labelColor=2b2f33)](https://github.com/haaardikkk/quibble/releases/latest) [![Downloads](https://img.shields.io/github/downloads/haaardikkk/quibble/total?color=ff6243&labelColor=2b2f33)](https://github.com/haaardikkk/quibble/releases) [![Stars](https://img.shields.io/github/stars/haaardikkk/quibble?color=ffc94d&labelColor=2b2f33)](https://github.com/haaardikkk/quibble/stargazers) [![MIT licence](https://img.shields.io/badge/licence-MIT-8a939b?labelColor=2b2f33)](LICENSE)

**A free Windows app that turns "ugh, this button" into a plan your coding agent can follow.**<br>
Everything you say is written down on your own PC. No account, no API key, no bill.

[Install](#install) · [What it does](#what-it-does) · [Shortcuts](#shortcuts) · [Languages](#languages) · [Privacy](#privacy) · [Build it](#build-it)

</div>

<br>

<div align="center">
<img src=".github/readme/demo.webp" width="860" alt="Someone says 'this button is basically invisible' while pointing at it. Quibble rings the button, takes the picture and writes the note.">
</div>

## Install

1. **[Download Quibble-Setup.exe](https://github.com/haaardikkk/quibble/releases/latest/download/Quibble-Setup.exe)** and open it.
2. If Windows says it "protected your PC", choose **More info**, then **Run anyway**. It says so because Quibble has no paid signing certificate.
3. Pick a shape and press **Install**. The first time it opens, Quibble downloads its speech model (482 MB, once). After that it works offline.

Then press <kbd>Alt</kbd> <kbd>Shift</kbd> <kbd>N</kbd> in any app and start talking.

When a new version is out, Quibble tells you. Press **Update**, or let it install updates by itself in Settings, About.

<details>
<summary><b>No installer, please</b></summary>
<br>

Download [Quibble-portable.zip](https://github.com/haaardikkk/quibble/releases/latest/download/Quibble-portable.zip), unzip it and run `Quibble.exe`. The speech model is already inside.
</details>

<details>
<summary><b>What it needs</b></summary>
<br>

64-bit Windows 10 or 11, a microphone, and about 1 GB of free memory while it runs. The windows are drawn with WebView2, which is part of Windows 11; the installer adds it if it's missing.
</details>

## What it does

### Say "this button" and it takes the picture

Say "this", "right here" or "that chart" and Quibble keeps the screen from that moment, with a ring around your pointer. "Take a screenshot over here" works too, and "draw a box" lets you mark the spot first.

### A small bar that stays out of the way

It floats over any app, never takes your keyboard, and shrinks to a shape that moves with your voice.

<div align="center">
<img src=".github/readme/bar.webp" width="620" alt="The bar opens when the pointer is on it, shows the words as they are spoken, takes a screenshot and shrinks back to a sphere of dots.">
</div>

### It writes what you meant

"Um", repeats and anything you took back with "scratch that" are dropped. Teach it your names, and "super base" comes out as Supabase. The original words are always one click away.

<div align="center">
<img src=".github/readme/words.webp" width="620" alt="Filler words and a taken-back sentence are crossed out in red, then disappear.">
</div>

### Make it yours

A sphere, a cube, a football or a dog, in any colour or gradient. The outline can be one colour, up to four that flow into each other, or off.

<div align="center">
<img src=".github/readme/look.webp" width="620" alt="The Look settings: the shape changes from a sphere to a cube, a football and a dog, in different gradients.">
</div>

### And then hand it over

Open the note in Claude Code, copy it for Cursor or Codex, or export one HTML file for a person. Notes live in projects, with a library of every screenshot and search in every word.

## Shortcuts

| Keys | What happens |
| --- | --- |
| <kbd>Alt</kbd> <kbd>Shift</kbd> <kbd>N</kbd> | Start talking. Again to save |
| <kbd>Alt</kbd> <kbd>Shift</kbd> <kbd>S</kbd> | Drag out a detail as a picture |
| <kbd>Alt</kbd> <kbd>Shift</kbd> <kbd>D</kbd> | Draw boxes on the screen. Hold <kbd>Shift</kbd> for a free line, <kbd>Esc</kbd> to stop |
| <kbd>Ctrl</kbd> <kbd>K</kbd> | Search your notes |

Or say it while you talk. It doesn't have to be word for word:

| Say | What happens |
| --- | --- |
| "Take a screenshot" | Adds the screen as a picture |
| "Draw a box" | Lets you mark something with the mouse |
| "Scratch that" | Takes back your last sentence |
| "Delete the last word" | Takes back one word |
| "Delete the last screenshot" | Takes back a picture |
| "Start a new note" | Saves this one and goes on |
| "Stop the recording" | Saves and finishes |

## Languages

English is built in. Add more under Settings, Models, once each:

| Model | Languages | Download |
| --- | --- | --- |
| Parakeet TDT 0.6B v2 | English | 482 MB |
| Parakeet TDT 0.6B Ultra | English and 24 European languages, recognised by themselves | 488 MB |
| Whisper Turbo | Hindi and about 100 more. Slower: words appear a few seconds after each sentence | 564 MB |

Spoken commands ("take a screenshot", "scratch that") and the clean-up are in English.

## Privacy

- Recording, transcription and clean-up happen on your PC. Notes are plain files in `%APPDATA%\Quibble`.
- While you record, the last half minute of your screen is held in memory, so Quibble can go back to the moment you said "this". Only the pictures that land in the note are saved.
- Quibble goes online to download speech models and to ask GitHub twice a day whether there is a new version. You can turn that check off.
- Your notes leave your PC only when you send them: "Open in Claude Code" lets Claude read that note and its pictures.

## Like it?

<div align="center">

Quibble is free and made by one person. **A star helps other people find it**, and a coffee keeps it going. Thank you!

<a href="https://github.com/haaardikkk/quibble"><img src=".github/readme/star.png" height="58" alt="Star Quibble"></a> <a href="https://buymeacoffee.com/haaardikkk"><img src=".github/readme/coffee.png" height="58" alt="Buy me a coffee"></a>

The star button is at the top right of this page. Found a bug? [Tell me about it](https://github.com/haaardikkk/quibble/issues/new).

</div>

## Build it

You need [Rust](https://rustup.rs), [Node](https://nodejs.org) 20 or newer, and the Visual Studio C++ build tools.

```
npm install
npm run tauri build
```

<details>
<summary><b>Work on it</b></summary>
<br>

`npm run dev` opens the interface in a browser with sample data. To test the app without a microphone, set `QUIBBLE_FAKE_MIC` to a WAV file.

| Where | What |
| --- | --- |
| `src-tauri/src/asr.rs` | Speech engine: voice detection, splitting, transcription |
| `src-tauri/src/models.rs` | The speech models and how they are downloaded |
| `src-tauri/src/command.rs` | Understanding what is said to the app, even misheard |
| `src-tauri/src/clean.rs` | Clean-up, vocabulary, spotting "this button" |
| `src-tauri/src/record.rs` | Microphone and the short screen memory |
| `src-tauri/src/store.rs` | Notes, projects, settings |
| `src-tauri/src/update.rs` | Looking for updates and installing them |
| `src-tauri/src/share.rs` | Agent plan and HTML export |
| `src-tauri/src/main.rs` | Windows, shortcuts, tray, commands |
| `src/` | Interface (React) |
| `setup/` | The installer's window, around the installer Tauri makes |
| `site/orb.js`, `site/words.js` | The shapes of dots and the word animations, shared by app, installer and website |
| `site/` | Website |

To check accuracy on your own recordings:

```
cargo run --release --example transcribe -- <models folder> <file.wav>
```
</details>

<details>
<summary><b>Release your own copy</b></summary>
<br>

1. In a copy of your own: put your repository's address in `repository` in `src-tauri/Cargo.toml` and in the `quibble-repo` line of `site/index.html`. This connects updates and the website's download buttons.
2. Raise `version` in `src-tauri/Cargo.toml`, `setup/Cargo.toml`, `src-tauri/tauri.conf.json` and `package.json`.
3. Put the speech model in `models/`, then run `npm run tauri build` and `scripts/portable.ps1 -Zip`. To keep your user folder's name out of the program files, first set `RUSTFLAGS` to `-C target-feature=+crt-static --remap-path-prefix=C:\Users\you=home`. The files land in `release/`.
4. Make a GitHub release tagged like `v0.2.0` and attach `Quibble-Setup.exe` and `Quibble-portable.zip` under exactly those names. Apps already installed find it by themselves.

`site/` is the website, plain files. Every push that changes it publishes it to GitHub Pages.
</details>

## Credits

Speech: [NVIDIA Parakeet TDT 0.6B v2](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v2) and Ultra (CC BY 4.0) and [OpenAI Whisper](https://github.com/openai/whisper) Turbo (MIT), run by [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) (Apache 2.0). Voice detection: [Silero VAD](https://github.com/snakers4/silero-vad) (MIT). Type: Bricolage Grotesque and Hanken Grotesk (OFL). Icons: Lucide (ISC). Built with [Tauri](https://tauri.app).

Quibble is MIT licensed.
