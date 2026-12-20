use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use enigo::{Enigo, Keyboard};

use niceterminal_voice::audio::{MODEL_RATE, Recorder, SpeechFilter};
use niceterminal_voice::config::Config;
use niceterminal_voice::engine::{ParakeetEngine, SpeechEngine, TransducerFiles};
use niceterminal_voice::instance;
use niceterminal_voice::matcher::{MatcherConfig, Outcome, resolve};
use niceterminal_voice::ptt::{Action, KeyEvent, PushToTalk};

const USAGE: &str = "usage: niceterminal-voice listen [--commands <pack.toml>]
                                     hold Right Ctrl to dictate into the focused window;
                                     prints state lines: ready, recording, idle, typed <text>
       niceterminal-voice record [--seconds <n>]  record the microphone and print the transcript
       niceterminal-voice transcribe <file.wav>   transcribe a wav file
config: ./niceterminal-voice.toml in the working directory, else the built-in default";
/// Shorter holds are treated as accidental taps.
const MIN_HOLD: Duration = Duration::from_millis(250);

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["listen"] => listen(None),
        ["listen", "--commands", pack] => listen(Some(Path::new(pack))),
        ["record"] => record(4),
        ["record", "--seconds", n] => record(n.parse().context(USAGE)?),
        ["transcribe", wav] => transcribe(wav),
        _ => bail!(USAGE),
    }
}

/// Speech engine plus the VAD that guards it from silence.
struct Pipeline {
    filter: SpeechFilter,
    engine: ParakeetEngine,
    matcher: MatcherConfig,
}

impl Pipeline {
    /// Loads the config, plus an extra `[[commands]]` pack when given.
    fn load(commands: Option<&Path>) -> Result<Self> {
        let mut config = Config::load()?;
        if let Some(pack) = commands {
            let text = std::fs::read_to_string(pack)
                .with_context(|| format!("cannot read {}", pack.display()))?;
            config
                .add_commands(&text)
                .with_context(|| format!("invalid command pack {}", pack.display()))?;
        }
        let files = TransducerFiles::from_dir(&config.model_dir)?;
        Ok(Self {
            filter: SpeechFilter::load(&config.vad_model)?,
            engine: ParakeetEngine::load(&files, config.threads, &config.provider)?,
            matcher: config.matcher,
        })
    }

    /// Transcribes the voiced part of a recording; `None` when nobody spoke.
    fn understand(&self, samples: &[f32], rate: u32) -> Result<Option<Outcome>> {
        let Some(speech) = self.filter.speech(samples, rate)? else {
            return Ok(None);
        };
        let text = self.engine.transcribe(&speech, MODEL_RATE)?;
        Ok((!text.is_empty()).then(|| resolve(&text, &self.matcher)))
    }
}

fn listen(commands: Option<&Path>) -> Result<()> {
    // Tests run the daemon without keyboard hook or typing, so it can never touch real windows.
    if std::env::var_os("NICETERMINAL_VOICE_DRY_RUN").is_some() {
        Pipeline::load(commands)?;
        println!("ready");
        loop {
            std::thread::park();
        }
    }
    let _lock = instance::acquire(&std::env::temp_dir().join("niceterminal-voice.lock"))?;
    let pipeline = Pipeline::load(commands)?;
    let mut keyboard =
        Enigo::new(&enigo::Settings::default()).context("cannot simulate keyboard input")?;

    let (events, keys) = mpsc::channel();
    std::thread::spawn(move || {
        let hook = rdev::listen(move |event| {
            let key = match event.event_type {
                rdev::EventType::KeyPress(rdev::Key::ControlRight) => KeyEvent::TriggerDown,
                rdev::EventType::KeyRelease(rdev::Key::ControlRight) => KeyEvent::TriggerUp,
                rdev::EventType::KeyPress(_) => KeyEvent::OtherDown,
                _ => return,
            };
            let _ = events.send((key, Instant::now()));
        });
        eprintln!("keyboard hook stopped: {hook:?}");
    });

    // State lines on stdout are read by the Pi extension; diagnostics go to stderr.
    println!("ready");
    eprintln!("hold Right Ctrl, speak, release");
    let mut ptt = PushToTalk::new(MIN_HOLD);
    let mut recorder = None;
    for (key, at) in keys {
        match ptt.on(key, at) {
            Action::Start => match Recorder::start() {
                Ok(started) => {
                    recorder = Some(started);
                    println!("recording");
                }
                Err(e) => eprintln!("microphone: {e:#}"),
            },
            Action::Cancel => {
                if recorder.take().is_some() {
                    println!("idle");
                }
            }
            Action::Finish => {
                if let Some((samples, rate)) = recorder.take().map(Recorder::stop) {
                    match pipeline.understand(&samples, rate) {
                        // No Enter: the user reviews before sending.
                        Ok(Some(Outcome::Command { text, .. } | Outcome::Text(text))) => {
                            match keyboard.text(&text) {
                                Ok(()) => println!("typed {text}"),
                                Err(e) => eprintln!("typing: {e}"),
                            }
                        }
                        Ok(None) => {}
                        Err(e) => eprintln!("transcription: {e:#}"),
                    }
                    println!("idle");
                }
            }
            Action::Ignore => {}
        }
    }
    Ok(())
}

fn record(seconds: u64) -> Result<()> {
    let pipeline = Pipeline::load(None)?;
    eprintln!("recording {seconds} s...");
    let recorder = Recorder::start()?;
    std::thread::sleep(Duration::from_secs(seconds));
    let (samples, rate) = recorder.stop();
    print_outcome(pipeline.understand(&samples, rate)?);
    Ok(())
}

fn transcribe(wav: &str) -> Result<()> {
    let pipeline = Pipeline::load(None)?;
    let audio =
        sherpa_onnx::Wave::read(wav).with_context(|| format!("cannot read wav file {wav}"))?;
    let started = Instant::now();
    let outcome = pipeline.understand(audio.samples(), audio.sample_rate() as u32)?;
    eprintln!("transcribed in {} ms", started.elapsed().as_millis());
    print_outcome(outcome);
    Ok(())
}

fn print_outcome(outcome: Option<Outcome>) {
    match outcome {
        None => println!("no speech detected"),
        Some(Outcome::Command { text, score, .. }) => {
            println!("command: {text} (score {score:.2})")
        }
        Some(Outcome::Text(text)) => println!("text: {text}"),
    }
}
