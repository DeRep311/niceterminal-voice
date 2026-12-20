use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use enigo::{Enigo, Keyboard};

use niceterminal_voice::audio::{MODEL_RATE, Recorder, SpeechFilter};
use niceterminal_voice::engine::{ParakeetEngine, SpeechEngine, TransducerFiles};
use niceterminal_voice::matcher::{CommandSpec, MatcherConfig, Outcome, resolve};
use niceterminal_voice::ptt::{Action, KeyEvent, PushToTalk};

const USAGE: &str = "usage: niceterminal-voice listen                 hold Right Ctrl to dictate into the focused window
       niceterminal-voice record [--seconds <n>]  record the microphone and print the transcript
       niceterminal-voice transcribe <file.wav>   transcribe a wav file";
const MODEL_DIR: &str = "models/parakeet-tdt-0.6b-v3";
const VAD_MODEL: &str = "models/silero_vad.onnx";
/// Shorter holds are treated as accidental taps.
const MIN_HOLD: Duration = Duration::from_millis(250);

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["listen"] => listen(),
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
    fn load() -> Result<Self> {
        let files = TransducerFiles::from_dir(Path::new(MODEL_DIR))?;
        Ok(Self {
            filter: SpeechFilter::load(Path::new(VAD_MODEL))?,
            engine: ParakeetEngine::load(&files, 4, "cpu")?,
            matcher: default_matcher(),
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

fn listen() -> Result<()> {
    let pipeline = Pipeline::load()?;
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

    eprintln!("ready: hold Right Ctrl, speak, release");
    let mut ptt = PushToTalk::new(MIN_HOLD);
    let mut recorder = None;
    for (key, at) in keys {
        match ptt.on(key, at) {
            Action::Start => match Recorder::start() {
                Ok(started) => recorder = Some(started),
                Err(e) => eprintln!("microphone: {e:#}"),
            },
            Action::Cancel => recorder = None,
            Action::Finish => {
                let Some((samples, rate)) = recorder.take().map(Recorder::stop) else {
                    continue;
                };
                let typed = match pipeline.understand(&samples, rate) {
                    Ok(Some(Outcome::Command { text, .. } | Outcome::Text(text))) => text,
                    Ok(None) => continue,
                    Err(e) => {
                        eprintln!("transcription: {e:#}");
                        continue;
                    }
                };
                eprintln!("> {typed}");
                // No Enter: the user reviews before sending.
                if let Err(e) = keyboard.text(&typed) {
                    eprintln!("typing: {e}");
                }
            }
            Action::Ignore => {}
        }
    }
    Ok(())
}

fn record(seconds: u64) -> Result<()> {
    let pipeline = Pipeline::load()?;
    eprintln!("recording {seconds} s...");
    let recorder = Recorder::start()?;
    std::thread::sleep(Duration::from_secs(seconds));
    let (samples, rate) = recorder.stop();
    print_outcome(pipeline.understand(&samples, rate)?);
    Ok(())
}

fn transcribe(wav: &str) -> Result<()> {
    let pipeline = Pipeline::load()?;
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

/// Temporary built-in command list until the config file lands (T5).
fn default_matcher() -> MatcherConfig {
    MatcherConfig {
        commands: vec![
            CommandSpec::new("/gentle:guide", &["guia"]),
            CommandSpec::new("/gentle:changes", &["cambios"]),
            CommandSpec::new("/btw", &["de paso"]),
            CommandSpec::new("/skill-creation", &["crear skill"]),
        ],
        ..MatcherConfig::default()
    }
}
