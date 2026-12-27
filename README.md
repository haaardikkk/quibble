# Quibble

**Something's off? Say so.** Point at anything you're building, say what's wrong with it, and hand your coding agent a plan with the pictures in it.

[Website](https://haaardikkk.github.io/quibble/) · [Download](https://github.com/haaardikkk/quibble/releases/latest)

Quibble is a free Windows app. Speech is transcribed on your own PC: no account, no API key, no bill, no internet after setup.

## What it does

- **Talk in any app.** `Alt+Shift+N` starts, the same keys save. A small bar floats on top, shrinks into a shape of dots that moves with your voice, and never takes your keyboard. Make it a sphere, a cube, a football, a cat or a dog, in any colour or gradient, with a thin outline in one colour or up to four that flow into each other. `+` on the bar saves the note and starts the next one.
- **"This button" takes the picture.** When you say "this", "right here" or "that chart", Quibble keeps the screen from that moment, with a ring around your pointer.
- **"Take a screenshot over here."** The picture shows the screen as it was when the word "screenshot" ended, even if you kept scrolling.
- **Draw on the screen.** Say "draw a box" and drag it, or press `Alt+Shift+D` for as many as you like (hold Shift for a free line). It's in the next screenshot. Right-click takes the last one back, `Esc` puts the pen down.
- **Drag out a detail.** `Alt+Shift+S`, then drag. The picture joins the note you're talking into, or starts a new one.
- **It cleans up after you.** "Um", repeats and anything you took back with "scratch that" are dropped, and so are the silences in the recording. "As I said it" always shows the original words.
- **It learns your names.** Add "Supabase" to the vocabulary and "super base" comes out right.
- **Hand it over.** Open a note in Claude Code, copy it for Cursor or Codex, or export one HTML file for a person.
- **Keep it tidy.** Projects, a library of every screenshot, search in every word (`Ctrl+K`), drop a card on another to merge them, and mark up any screenshot. Originals are kept.

## Install

Download `Quibble-Setup.exe` from Releases. Quibble downloads the speech model (482 MB, once) the first time you open it. When a new version is out it tells you; press Update, or let it install them by itself in Settings, About.

Prefer no installer? Unzip `Quibble-portable.zip` and run `Quibble.exe`. The speech model is included.

Needs 64-bit Windows 10 or 11 and about 1 GB of free memory while it runs.

## Languages

The English model is the default and always stays. Under Settings, Models you can download more, once each:

| Model | Languages | Download |
| --- | --- | --- |
| Parakeet TDT 0.6B v2 | English | 482 MB |
| Parakeet TDT 0.6B Ultra | English and 24 European languages, recognised by themselves | 488 MB |
| Whisper Turbo | Hindi and about 100 more. Slower: words appear a few seconds after each sentence | 564 MB |

Spoken commands ("take a screenshot", "scratch that") and the clean-up are in English.

## Privacy

Recording, transcription and clean-up happen on your PC. Notes are plain files in `%APPDATA%\Quibble`. While you record, Quibble holds the last half minute of your screen in memory so it can go back to the moment you said "this"; only the pictures that land in the note are saved.

Quibble goes online for two things: downloading the speech model, and asking GitHub twice a day whether there is a new version, which you can turn off in Settings.

The one thing of yours that leaves your PC is what you send yourself: "Open in Claude Code" lets Claude read that note and its pictures.

## Build it

You need [Rust](https://rustup.rs), [Node](https://nodejs.org) 20 or newer, and the Visual Studio C++ build tools.

```
npm install
npm run tauri build
```

## Release it

1. In a copy of your own: put your repository's address in `repository` in `src-tauri/Cargo.toml` and in the `quibble-repo` line of `site/index.html`. This connects updates and the website's download buttons.
2. Raise `version` in `src-tauri/Cargo.toml`, `setup/Cargo.toml`, `src-tauri/tauri.conf.json` and `package.json`.
3. Put the speech model in `models/`, then run `npm run tauri build` and `scripts/portable.ps1 -Zip`. To keep your user folder's name out of the program files, first set `RUSTFLAGS` to `-C target-feature=+crt-static --remap-path-prefix=C:\Users\you=home`. The files land in `release/`.
4. Make a GitHub release tagged like `v0.2.0` and attach `Quibble-Setup.exe` and `Quibble-portable.zip` under exactly those names. Apps already installed find it by themselves.

`site/` is the website, plain files. Every push that changes it publishes it to GitHub Pages.

## Develop


`npm run dev` opens the interface in a browser with sample data. To test the app without a microphone, set `QUIBBLE_FAKE_MIC` to a WAV file.

| Where | What |
| --- | --- |
| `src-tauri/src/asr.rs` | Speech engine: voice detection, splitting, transcription |
| `src-tauri/src/models.rs` | The speech models and how they are downloaded |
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

## Support

Quibble is made by one person. If it saves you time: [buy me a coffee](https://buymeacoffee.com/haaardikkk).

## Credits

Speech: [NVIDIA Parakeet TDT 0.6B v2](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v2) and Ultra (CC BY 4.0) and [OpenAI Whisper](https://github.com/openai/whisper) Turbo (MIT), run by [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) (Apache 2.0). Voice detection: [Silero VAD](https://github.com/snakers4/silero-vad) (MIT). Type: Bricolage Grotesque and Hanken Grotesk (OFL). Icons: Lucide (ISC). Built with [Tauri](https://tauri.app).

Quibble is MIT licensed.
