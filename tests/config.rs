use std::path::Path;

use niceterminal_voice::config::Config;
use niceterminal_voice::matcher::{Outcome, resolve};

fn command(config: &Config, transcript: &str) -> Option<String> {
    match resolve(transcript, &config.matcher) {
        Outcome::Command { text, .. } => Some(text),
        Outcome::Text(_) => None,
    }
}

#[test]
fn embedded_default_resolves_gentle_commands() {
    let config = Config::embedded().unwrap();
    assert_eq!(config.model_dir, Path::new("models/parakeet-tdt-0.6b-v3"));
    assert_eq!(config.vad_model, Path::new("models/silero_vad.onnx"));
    assert_eq!(
        command(&config, "barra gentle guide").as_deref(),
        Some("/gentle:guide")
    );
    // Real mishearing from a live session, covered by an alias.
    assert_eq!(
        command(&config, "Barra Santal Guide.").as_deref(),
        Some("/gentle:guide")
    );
}

#[test]
fn user_file_defines_commands_and_aliases() {
    let config = Config::parse(
        r#"
        model_dir = "m"
        vad_model = "v.onnx"
        [[commands]]
        command = "/deploy"
        aliases = ["desplegar"]
        "#,
    )
    .unwrap();
    assert_eq!(
        command(&config, "barra desplegar staging").as_deref(),
        Some("/deploy staging")
    );
    assert_eq!(command(&config, "barra gentle guide"), None);
}

#[test]
fn omitted_values_use_defaults() {
    let config = Config::parse("").unwrap();
    assert_eq!(config.model_dir, Path::new("models/parakeet-tdt-0.6b-v3"));
    assert_eq!(config.provider, "cpu");
    assert_eq!(config.threads, 4);
    assert_eq!(config.matcher.keywords, ["barra", "slash", "comando"]);
    assert!((config.matcher.threshold - 0.8).abs() < f64::EPSILON);
    assert!(config.matcher.commands.is_empty());
}

#[test]
fn command_pack_adds_new_commands() {
    let mut config = Config::embedded().unwrap();
    config
        .add_commands(
            "[[commands]]\ncommand = \"/skill:skill-creation\"\naliases = [\"skill creation\"]",
        )
        .unwrap();
    assert_eq!(
        command(&config, "barra skill creation para reviews").as_deref(),
        Some("/skill:skill-creation para reviews")
    );
    assert_eq!(
        command(&config, "barra guia").as_deref(),
        Some("/gentle:guide")
    );
}

#[test]
fn command_pack_unites_aliases_of_existing_commands() {
    let mut config = Config::embedded().unwrap();
    let before = config.matcher.commands.len();
    config
        .add_commands("[[commands]]\ncommand = \"/gentle:guide\"\naliases = [\"tour\"]")
        .unwrap();
    assert_eq!(config.matcher.commands.len(), before);
    assert_eq!(
        command(&config, "barra tour").as_deref(),
        Some("/gentle:guide")
    );
    assert_eq!(
        command(&config, "barra santal guide").as_deref(),
        Some("/gentle:guide")
    );
}

#[test]
fn invalid_command_pack_is_rejected_without_changes() {
    let mut config = Config::embedded().unwrap();
    let before = config.matcher.commands.clone();
    assert!(
        config
            .add_commands("[[commands]]\naliases = [\"x\"]")
            .is_err()
    );
    assert_eq!(config.matcher.commands, before);
}

#[test]
fn invalid_file_reports_the_problem() {
    let error = Config::parse("model_dir = 3").unwrap_err();
    let message = format!("{error:#}");
    assert!(message.contains("model_dir"), "{message}");
}
