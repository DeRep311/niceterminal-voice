//! Microphone capture and voice-activity trimming.

use std::path::Path;
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result, anyhow, bail};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};

/// Sample rate expected by the VAD and the speech models.
pub const MODEL_RATE: u32 = 16_000;

/// Silero VAD window at 16 kHz (32 ms).
const VAD_WINDOW: usize = 512;

/// Records the default input device as mono f32 until dropped or stopped.
pub struct Recorder {
    stream: cpal::Stream,
    samples: Arc<Mutex<Vec<f32>>>,
    sample_rate: u32,
}

impl Recorder {
    pub fn start() -> Result<Self> {
        let device = cpal::default_host()
            .default_input_device()
            .context("no default microphone found")?;
        let supported = device.default_input_config()?;
        let config = supported.config();
        let samples = Arc::new(Mutex::new(Vec::new()));
        let stream = match supported.sample_format() {
            SampleFormat::F32 => build::<f32>(&device, config, &samples)?,
            SampleFormat::I16 => build::<i16>(&device, config, &samples)?,
            SampleFormat::U16 => build::<u16>(&device, config, &samples)?,
            SampleFormat::I32 => build::<i32>(&device, config, &samples)?,
            other => bail!("unsupported microphone sample format {other:?}"),
        };
        stream.play()?;
        Ok(Self {
            stream,
            samples,
            sample_rate: config.sample_rate,
        })
    }

    /// Stops capturing and returns the mono samples with their sample rate.
    pub fn stop(self) -> (Vec<f32>, u32) {
        drop(self.stream);
        let samples = std::mem::take(&mut *self.samples.lock().unwrap());
        (samples, self.sample_rate)
    }
}

fn build<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    sink: &Arc<Mutex<Vec<f32>>>,
) -> Result<cpal::Stream>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = config.channels as usize;
    let sink = Arc::clone(sink);
    let stream = device.build_input_stream(
        config,
        move |data: &[T], _: &cpal::InputCallbackInfo| {
            let mono = data.chunks(channels).map(|frame| {
                frame.iter().map(|s| s.to_sample::<f32>()).sum::<f32>() / channels as f32
            });
            sink.lock().unwrap().extend(mono);
        },
        // WASAPI flags a discontinuity (xrun) on the first packet of every stream; a
        // dropped packet is harmless for dictation, so only real errors are reported.
        |err| {
            if !matches!(err.kind(), cpal::ErrorKind::Xrun) {
                eprintln!("microphone error: {err}");
            }
        },
        None,
    )?;
    Ok(stream)
}

/// Keeps only the voiced parts of a recording (Silero VAD).
pub struct SpeechFilter {
    vad: sherpa_onnx::VoiceActivityDetector,
}

impl SpeechFilter {
    pub fn load(model: &Path) -> Result<Self> {
        // The Rust API forwards zeros verbatim, so every tuning value is explicit.
        let silero_vad = sherpa_onnx::SileroVadModelConfig {
            model: Some(model.to_string_lossy().into_owned()),
            threshold: 0.5,
            min_silence_duration: 0.4,
            min_speech_duration: 0.1,
            window_size: VAD_WINDOW as i32,
            max_speech_duration: 30.0,
        };
        let config = sherpa_onnx::VadModelConfig {
            silero_vad,
            sample_rate: MODEL_RATE as i32,
            num_threads: 1,
            ..Default::default()
        };
        let vad = sherpa_onnx::VoiceActivityDetector::create(&config, 60.0)
            .ok_or_else(|| anyhow!("could not load VAD model {}", model.display()))?;
        Ok(Self { vad })
    }

    /// Returns the speech at 16 kHz, or `None` when the recording holds no speech.
    pub fn speech(&self, samples: &[f32], sample_rate: u32) -> Result<Option<Vec<f32>>> {
        let resampled;
        let samples = if sample_rate == MODEL_RATE {
            samples
        } else {
            resampled = sherpa_onnx::LinearResampler::create(sample_rate as i32, MODEL_RATE as i32)
                .context("could not create resampler")?
                .resample(samples, true);
            &resampled
        };

        self.vad.reset();
        for window in samples.chunks(VAD_WINDOW) {
            self.vad.accept_waveform(window);
        }
        self.vad.flush();
        let mut speech = Vec::new();
        while let Some(segment) = self.vad.front() {
            speech.extend_from_slice(segment.samples());
            self.vad.pop();
        }
        Ok((!speech.is_empty()).then_some(speech))
    }
}
