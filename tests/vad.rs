//! Needs the models from `scripts/fetch-models.sh`; run with `cargo test -- --ignored`.

use std::path::Path;

use niceterminal_voice::audio::{MODEL_RATE, SpeechFilter};
use niceterminal_voice::engine::{ParakeetEngine, SpeechEngine, TransducerFiles};

const VAD_MODEL: &str = "models/silero_vad.onnx";
const SPANISH_WAV: &str = "models/parakeet-tdt-0.6b-v3/test_wavs/es.wav";

fn filter() -> SpeechFilter {
    SpeechFilter::load(Path::new(VAD_MODEL)).expect("VAD model")
}

#[test]
#[ignore = "needs models/ (scripts/fetch-models.sh)"]
fn silence_has_no_speech() {
    let silence = vec![0.0; 3 * MODEL_RATE as usize];
    assert_eq!(filter().speech(&silence, MODEL_RATE).unwrap(), None);
}

#[test]
#[ignore = "needs models/ (scripts/fetch-models.sh)"]
fn padded_speech_is_trimmed_and_resampled() {
    let wave = sherpa_onnx::Wave::read(SPANISH_WAV).expect("test wav");
    let rate = wave.sample_rate() as u32;
    let pad = vec![0.0; 2 * rate as usize];
    let padded: Vec<f32> = pad
        .iter()
        .chain(wave.samples())
        .chain(&pad)
        .copied()
        .collect();

    let speech = filter().speech(&padded, rate).unwrap().expect("speech");

    let padded_at_model_rate = padded.len() as f64 * MODEL_RATE as f64 / rate as f64;
    let speech_secs = speech.len() as f64 / MODEL_RATE as f64;
    assert!(
        (speech.len() as f64) < padded_at_model_rate - 2.0 * MODEL_RATE as f64,
        "silence not trimmed"
    );
    assert!(speech_secs > 2.0, "speech lost: {speech_secs:.2}s");
}

#[test]
#[ignore = "needs models/ (scripts/fetch-models.sh)"]
fn trimmed_speech_transcribes_like_the_original() {
    let files = TransducerFiles::from_dir(Path::new("models/parakeet-tdt-0.6b-v3")).unwrap();
    let engine = ParakeetEngine::load(&files, 4, "cpu").unwrap();
    let wave = sherpa_onnx::Wave::read(SPANISH_WAV).expect("test wav");
    let rate = wave.sample_rate() as u32;
    let pad = vec![0.0; rate as usize];
    let padded: Vec<f32> = pad
        .iter()
        .chain(wave.samples())
        .chain(&pad)
        .copied()
        .collect();

    let speech = filter().speech(&padded, rate).unwrap().expect("speech");

    // Different resampling paths may flip one ambiguous word; losing speech would not.
    let trimmed = engine.transcribe(&speech, MODEL_RATE).unwrap();
    let original = engine.transcribe(wave.samples(), rate).unwrap();
    let similarity = strsim::normalized_levenshtein(&trimmed, &original);
    assert!(
        similarity > 0.9,
        "{similarity:.2}: {trimmed:?} vs {original:?}"
    );
}
