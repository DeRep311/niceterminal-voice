# niceterminal-voice

<a href="https://github.com/Gentleman-Programming/gentle-ai">
  <img width="220" src="https://raw.githubusercontent.com/Gentleman-Programming/gentle-ai/main/docs/assets/brand/built-with-gentle-ai.png" alt="Built with Gentle-AI" />
</a>

Local push-to-talk dictation for the terminal, built for working with
[Gentle AI](https://github.com/Gentleman-Programming) / Pi. Hold **Right Ctrl**, speak, release:
the text is typed into the focused window **without pressing Enter**, so you review it first.

Say **"barra …"** and it becomes a slash command:

| You say | Typed |
|---|---|
| "barra gentle guide" | `/gentle:guide` |
| "barra guía" | `/gentle:guide` (alias) |
| "comando cambios" | `/gentle:changes` |
| "barra skill creation para reviews" | `/skill:skill-creation para reviews` |
| "arreglá el bug del login" | `arreglá el bug del login` (plain dictation) |

Everything runs locally and in-process: no server, no cloud, no Python.

## Quick start

Requirements: Rust (MSVC toolchain on Windows), a microphone, ~1 GB of disk for the models.

```sh
bash scripts/fetch-models.sh      # Parakeet TDT 0.6B v3 int8 (466 MiB, sha256-checked) + Silero VAD
cargo build --release
./target/release/niceterminal-voice listen
```

Run it from the repository folder (model paths in the config are relative to the working directory).

Other commands:

```sh
niceterminal-voice record --seconds 4     # record the microphone, print transcript and match
niceterminal-voice transcribe file.wav    # same for a wav file
```

## How it works

```
Right Ctrl held → microphone (cpal) → Silero VAD keeps only speech → Parakeet v3 (sherpa-onnx)
               → matcher: keyword + fuzzy match against commands/aliases → typed without Enter
```

- **Engine**: NVIDIA Parakeet TDT 0.6B v3 (25 European languages, Spanish included) through
  [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx), loaded once inside the process.
  About 80–320 ms per utterance on CPU.
- **VAD**: no speech, nothing typed. This also prevents the classic hallucinations on silence.
- **Push-to-talk**: holding Right Ctrl records. Pressing any other key while holding cancels
  (so Ctrl+C and friends keep working), and taps shorter than 250 ms are ignored.
- **Matcher**: only an utterance that *starts* with a keyword (`barra`, `slash`, `comando`) is a
  command. The words after it are compared (accents, case and punctuation ignored, spoken
  separators like "dos puntos" or "guion" skipped) against every command and alias; leftover
  words become arguments. Below the similarity threshold it stays plain text: it never guesses.

## Gentle Shell / Pi integration

`pi-extension/` is a Pi package that runs the daemon for you from inside Gentle Shell:

| Command | Effect |
|---|---|
| `/voz on` | starts `listen` with every slash command Pi knows (extensions, prompt templates, skills and built-ins) |
| `/voz off` | stops it |
| `/voz status` | tells whether it is running |

The footer shows `🎙 voz: mantené Ctrl der.` while ready and `🔴 voz: grabando` while you hold
the key. The daemon stops when you quit and comes back after `/reload` if it was on. Your
`niceterminal-voice.toml` aliases still apply on top of the synced list.

Install it by adding the folder to `packages` in your agent `settings.json`
(Gentle Shell: `~/.gentle-shell/agent/settings.json`), then `/reload`:

```json
"packages": ["C:/path/to/niceterminal-voice/pi-extension"]
```

The extension runs `target/release/niceterminal-voice` from this repository, so build it first.
Without the extension, `niceterminal-voice listen` in another terminal works the same way, with
only the commands from the config.

Tests: `node --test pi-extension/` (the end-to-end ones need the release build and `models/`).

## Configuration

`niceterminal-voice.toml` in the working directory; the same file is built into the binary as
the fallback.

```toml
keywords = ["barra", "slash", "comando"]
threshold = 0.8

[[commands]]
command = "/gentle:guide"
aliases = ["guia", "santal guide"]
```

**Teach it your voice.** `listen` logs what it heard (`> Barra Santal Guide.`). When a command
is misheard, add what it heard as an alias. Aliases are the reliable fix: biasing the model with
hotwords was tested and rejected because strong boosts dropped the rest of the sentence.

## GPU

The prebuilt sherpa-onnx libraries the crate downloads are CPU-only, which is already fast for
dictation. To use an NVIDIA GPU, point `SHERPA_ONNX_LIB_DIR` at a CUDA build of sherpa-onnx and
change the provider to `cuda`.

## Limitations

- Only one `listen` runs at a time (a second one refuses to start), so dictation is never typed twice.
- Windows does not deliver key events from elevated (administrator) windows to normal apps.
- On Linux Wayland, global key hooks need extra setup.
- The model paths are relative to the working directory.

## Roadmap

- Library of community packs (`library/*.toml`) with commands, aliases and full spoken prompts
  ("prompt revisión" → a stored prompt), contributed through pull requests.
- Optional Whisper backend behind the same `SpeechEngine` trait.
- Configurable hotkey.

## Prior art

Learned from [micme](https://github.com/senad-d/micme), [Handy](https://github.com/cjpais/Handy),
[pi-voice](https://github.com/earendil-works/pi-voice) and others. None of them map speech to
slash commands, which is what this project adds.

## License

MIT, see [LICENSE](LICENSE). The speech models are downloaded separately and keep their own
licenses (Parakeet TDT 0.6B v3: CC-BY-4.0, NVIDIA; Silero VAD: MIT).

## Development

```sh
cargo test                          # unit tests
cargo test -- --include-ignored     # plus model-backed tests (needs models/)
cargo clippy --all-targets
node --test pi-extension/           # Pi extension (Node 23.6+, runs .ts natively)
```

`NICETERMINAL_VOICE_DRY_RUN=1 niceterminal-voice listen` loads everything and reports `ready`
but installs no keyboard hook and types nothing; the end-to-end tests use it so they can never
type into your windows.
