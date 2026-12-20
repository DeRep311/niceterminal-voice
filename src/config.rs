//! User configuration: `./niceterminal-voice.toml`, or the embedded default.

use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::Deserialize;

use crate::matcher::MatcherConfig;

pub const FILE_NAME: &str = "niceterminal-voice.toml";
const EMBEDDED: &str = include_str!("../niceterminal-voice.toml");

#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct Config {
    pub model_dir: PathBuf,
    pub vad_model: PathBuf,
    /// ONNX Runtime provider: "cpu", or "cuda" with a CUDA build of sherpa-onnx.
    pub provider: String,
    pub threads: i32,
    #[serde(flatten)]
    pub matcher: MatcherConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            model_dir: "models/parakeet-tdt-0.6b-v3".into(),
            vad_model: "models/silero_vad.onnx".into(),
            provider: "cpu".into(),
            threads: 4,
            matcher: MatcherConfig::default(),
        }
    }
}

impl Config {
    pub fn parse(text: &str) -> Result<Self> {
        Ok(toml::from_str(text)?)
    }

    /// The working-directory file when present, otherwise the embedded default.
    pub fn load() -> Result<Self> {
        match std::fs::read_to_string(FILE_NAME) {
            Ok(text) => Self::parse(&text).with_context(|| format!("invalid {FILE_NAME}")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Self::embedded(),
            Err(e) => Err(e).with_context(|| format!("cannot read {FILE_NAME}")),
        }
    }

    pub fn embedded() -> Result<Self> {
        Self::parse(EMBEDDED)
    }
}
