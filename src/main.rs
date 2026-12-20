use std::path::{Path, PathBuf};
use std::process::ExitCode;

use niceterminal_voice::audio::{MODEL_RATE, Recorder, SpeechFilter};
use niceterminal_voice::engine::{ParakeetEngine, SpeechEngine, TransducerFiles};
use niceterminal_voice::matcher::{CommandSpec, MatcherConfig, Outcome, resolve};

const USAGE: &str = "usage: niceterminal-voice transcribe <file.wav> [--model-dir <dir>]
       niceterminal-voice record [--seconds <n>]";
const DEFAULT_MODEL_DIR: &str = "models/parakeet-tdt-0.6b-v3";
const VAD_MODEL: &str = "models/silero_vad.onnx";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("transcribe") => transcribe(&args[1..]),
        Some("record") => record(&args[1..]),
        _ => Err(USAGE.to_string()),
    }
}

fn transcribe(args: &[String]) -> Result<(), String> {
    let mut wav = None;
    let mut model_dir = PathBuf::from(DEFAULT_MODEL_DIR);
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--model-dir" => {
                model_dir = iter.next().map(PathBuf::from).ok_or(USAGE)?;
            }
            other if wav.is_none() => wav = Some(other.to_string()),
            _ => return Err(USAGE.to_string()),
        }
    }
    let wav = wav.ok_or(USAGE)?;

    let audio =
        sherpa_onnx::Wave::read(&wav).ok_or_else(|| format!("cannot read wav file {wav}"))?;
    let files = TransducerFiles::from_dir(&model_dir).map_err(|e| e.to_string())?;
    let engine = ParakeetEngine::load(&files, 4, "cpu").map_err(|e| e.to_string())?;

    let started = std::time::Instant::now();
    let text = engine
        .transcribe(audio.samples(), audio.sample_rate() as u32)
        .map_err(|e| e.to_string())?;
    eprintln!("transcribed in {} ms", started.elapsed().as_millis());

    println!("transcript: {text}");
    match resolve(&text, &default_matcher()) {
        Outcome::Command { text, score, .. } => println!("command: {text} (score {score:.2})"),
        Outcome::Text(_) => println!("plain text"),
    }
    Ok(())
}

fn record(args: &[String]) -> Result<(), String> {
    let seconds: u64 = match args {
        [] => 4,
        [flag, n] if flag == "--seconds" => n.parse().map_err(|_| USAGE.to_string())?,
        _ => return Err(USAGE.to_string()),
    };
    let filter = SpeechFilter::load(Path::new(VAD_MODEL)).map_err(|e| e.to_string())?;
    let files =
        TransducerFiles::from_dir(Path::new(DEFAULT_MODEL_DIR)).map_err(|e| e.to_string())?;
    let engine = ParakeetEngine::load(&files, 4, "cpu").map_err(|e| e.to_string())?;

    eprintln!("recording {seconds} s...");
    let recorder = Recorder::start().map_err(|e| e.to_string())?;
    std::thread::sleep(std::time::Duration::from_secs(seconds));
    let (samples, rate) = recorder.stop();
    eprintln!("captured {} samples at {rate} Hz", samples.len());

    let Some(speech) = filter.speech(&samples, rate).map_err(|e| e.to_string())? else {
        println!("no speech detected");
        return Ok(());
    };
    let text = engine
        .transcribe(&speech, MODEL_RATE)
        .map_err(|e| e.to_string())?;
    println!("transcript: {text}");
    Ok(())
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
