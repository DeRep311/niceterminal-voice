//! Speech-to-text engines, loaded in-process (no server lifecycle).

use std::fmt;
use std::path::{Path, PathBuf};

/// Anything that turns 16 kHz-or-other mono samples into text.
pub trait SpeechEngine {
    fn transcribe(&self, samples: &[f32], sample_rate: u32) -> Result<String, EngineError>;
}

#[derive(Debug)]
pub enum EngineError {
    MissingModelFile { dir: PathBuf, pattern: &'static str },
    LoadFailed(String),
    DecodeFailed,
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingModelFile { dir, pattern } => {
                write!(
                    f,
                    "no {pattern} file found in model directory {}",
                    dir.display()
                )
            }
            Self::LoadFailed(why) => write!(f, "could not load the speech model: {why}"),
            Self::DecodeFailed => write!(f, "the speech model returned no result"),
        }
    }
}

impl std::error::Error for EngineError {}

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
    pub fn from_dir(dir: &Path) -> Result<Self, EngineError> {
        let entries: Vec<PathBuf> = std::fs::read_dir(dir)
            .map_err(|e| EngineError::LoadFailed(format!("{}: {e}", dir.display())))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .collect();
        let find = |prefix: &str, pattern: &'static str| -> Result<PathBuf, EngineError> {
            let mut candidates: Vec<&PathBuf> = entries
                .iter()
                .filter(|p| {
                    let name = file_name(p);
                    name.starts_with(prefix) && name.ends_with(".onnx")
                })
                .collect();
            candidates.sort_by_key(|p| !file_name(p).contains("int8"));
            candidates
                .first()
                .map(|p| (*p).clone())
                .ok_or(EngineError::MissingModelFile {
                    dir: dir.to_path_buf(),
                    pattern,
                })
        };
        let tokens = dir.join("tokens.txt");
        if !tokens.is_file() {
            return Err(EngineError::MissingModelFile {
                dir: dir.to_path_buf(),
                pattern: "tokens.txt",
            });
        }
        Ok(Self {
            encoder: find("encoder", "encoder*.onnx")?,
            decoder: find("decoder", "decoder*.onnx")?,
            joiner: find("joiner", "joiner*.onnx")?,
            tokens,
        })
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

/// Parakeet TDT (or any NeMo transducer) through sherpa-onnx.
pub struct ParakeetEngine {
    recognizer: sherpa_onnx::OfflineRecognizer,
}

impl ParakeetEngine {
    pub fn load(
        files: &TransducerFiles,
        num_threads: i32,
        provider: &str,
    ) -> Result<Self, EngineError> {
        let path = |p: &Path| Some(p.to_string_lossy().into_owned());
        let mut config = sherpa_onnx::OfflineRecognizerConfig::default();
        config.model_config.transducer.encoder = path(&files.encoder);
        config.model_config.transducer.decoder = path(&files.decoder);
        config.model_config.transducer.joiner = path(&files.joiner);
        config.model_config.tokens = path(&files.tokens);
        config.model_config.model_type = Some("nemo_transducer".into());
        config.model_config.num_threads = num_threads;
        config.model_config.provider = Some(provider.into());
        config.decoding_method = Some("greedy_search".into());
        let recognizer = sherpa_onnx::OfflineRecognizer::create(&config).ok_or_else(|| {
            EngineError::LoadFailed("sherpa-onnx rejected the model config".into())
        })?;
        Ok(Self { recognizer })
    }
}

impl SpeechEngine for ParakeetEngine {
    fn transcribe(&self, samples: &[f32], sample_rate: u32) -> Result<String, EngineError> {
        let stream = self.recognizer.create_stream();
        stream.accept_waveform(sample_rate as i32, samples);
        self.recognizer.decode(&stream);
        let result = stream.get_result().ok_or(EngineError::DecodeFailed)?;
        Ok(result.text.trim().to_string())
    }
}
