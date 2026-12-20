//! Speech-to-text engines, loaded in-process (no server lifecycle).

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

/// Turns mono samples at any sample rate into text.
pub trait SpeechEngine {
    fn transcribe(&self, samples: &[f32], sample_rate: u32) -> Result<String>;
}

/// Files of a NeMo transducer exported for sherpa-onnx (e.g. Parakeet TDT v3).
#[derive(Debug, Clone, PartialEq)]
pub struct TransducerFiles {
    pub encoder: PathBuf,
    pub decoder: PathBuf,
    pub joiner: PathBuf,
    pub tokens: PathBuf,
}

impl TransducerFiles {
    /// Finds `encoder*.onnx`, `decoder*.onnx`, `joiner*.onnx` and `tokens.txt` in `dir`,
    /// preferring int8 variants when both exist.
    pub fn from_dir(dir: &Path) -> Result<Self> {
        let names: Vec<String> = std::fs::read_dir(dir)
            .with_context(|| format!("cannot open model directory {}", dir.display()))?
            .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
            .collect();
        let find = |prefix: &str| -> Result<PathBuf> {
            names
                .iter()
                .filter(|n| n.starts_with(prefix) && n.ends_with(".onnx"))
                .min_by_key(|n| !n.contains("int8"))
                .map(|n| dir.join(n))
                .with_context(|| format!("no {prefix}*.onnx in {}", dir.display()))
        };
        let tokens = dir.join("tokens.txt");
        if !tokens.is_file() {
            bail!("no tokens.txt in {}", dir.display());
        }
        Ok(Self {
            encoder: find("encoder")?,
            decoder: find("decoder")?,
            joiner: find("joiner")?,
            tokens,
        })
    }
}

/// Parakeet TDT (or any NeMo transducer) through sherpa-onnx.
pub struct ParakeetEngine {
    recognizer: sherpa_onnx::OfflineRecognizer,
}

impl ParakeetEngine {
    pub fn load(files: &TransducerFiles, num_threads: i32, provider: &str) -> Result<Self> {
        let path = |p: &Path| Some(p.to_string_lossy().into_owned());
        let mut config = sherpa_onnx::OfflineRecognizerConfig::default();
        config.model_config.transducer.encoder = path(&files.encoder);
        config.model_config.transducer.decoder = path(&files.decoder);
        config.model_config.transducer.joiner = path(&files.joiner);
        config.model_config.tokens = path(&files.tokens);
        config.model_config.model_type = Some("nemo_transducer".into());
        config.model_config.num_threads = num_threads;
        config.model_config.provider = Some(provider.into());
        let recognizer = sherpa_onnx::OfflineRecognizer::create(&config)
            .context("sherpa-onnx rejected the speech model")?;
        Ok(Self { recognizer })
    }
}

impl SpeechEngine for ParakeetEngine {
    fn transcribe(&self, samples: &[f32], sample_rate: u32) -> Result<String> {
        let stream = self.recognizer.create_stream();
        stream.accept_waveform(sample_rate as i32, samples);
        self.recognizer.decode(&stream);
        let result = stream
            .get_result()
            .context("the speech model returned no result")?;
        Ok(result.text.trim().to_string())
    }
}
