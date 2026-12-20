use std::fs;
use std::path::PathBuf;

use niceterminal_voice::engine::TransducerFiles;

/// A fresh temp directory holding empty files with the given names.
fn dir_with(test: &str, names: &[&str]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ntv-engine-{test}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    for name in names {
        fs::write(dir.join(name), b"").unwrap();
    }
    dir
}

#[test]
fn prefers_int8_files() {
    let dir = dir_with(
        "int8",
        &[
            "encoder.onnx",
            "encoder.int8.onnx",
            "decoder.onnx",
            "joiner.int8.onnx",
            "tokens.txt",
        ],
    );
    let files = TransducerFiles::from_dir(&dir).unwrap();
    assert!(files.encoder.ends_with("encoder.int8.onnx"));
    assert!(files.decoder.ends_with("decoder.onnx"));
    assert!(files.joiner.ends_with("joiner.int8.onnx"));
}

#[test]
fn matches_file_names_case_insensitively() {
    let dir = dir_with(
        "case",
        &[
            "Encoder.int8.onnx",
            "Decoder.int8.ONNX",
            "Joiner.int8.onnx",
            "tokens.txt",
        ],
    );
    let files = TransducerFiles::from_dir(&dir).unwrap();
    assert!(files.encoder.ends_with("Encoder.int8.onnx"));
    assert!(files.decoder.ends_with("Decoder.int8.ONNX"));
}

#[test]
fn missing_encoder_error_names_pattern_and_dir() {
    let dir = dir_with("missing", &["tokens.txt"]);
    let message = format!("{:#}", TransducerFiles::from_dir(&dir).unwrap_err());
    assert_eq!(message, format!("no encoder*.onnx in {}", dir.display()));
}

#[test]
fn missing_tokens_error_names_dir() {
    let dir = dir_with("tokens", &["encoder.onnx", "decoder.onnx", "joiner.onnx"]);
    let message = format!("{:#}", TransducerFiles::from_dir(&dir).unwrap_err());
    assert_eq!(message, format!("no tokens.txt in {}", dir.display()));
}
