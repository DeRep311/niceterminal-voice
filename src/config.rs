//! User configuration: `./niceterminal-voice.toml`, or the embedded default.

use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::Deserialize;

use crate::matcher::MatcherConfig;

pub const FILE_NAME: &str = "niceterminal-voice.toml";
const EMBEDDED: &str = include_str!("../niceterminal-voice.toml");

#[derive(Debug, Deserialize)]
pub struct Config {
    pub model_dir: PathBuf,
    pub vad_model: PathBuf,
    #[serde(flatten)]
    pub matcher: MatcherConfig,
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
