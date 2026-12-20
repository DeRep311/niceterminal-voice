use niceterminal_voice::matcher::{CommandSpec, MatcherConfig, Outcome, resolve};

fn spec(command: &str, aliases: &[&str]) -> CommandSpec {
    CommandSpec {
        command: command.into(),
        aliases: aliases.iter().map(|a| a.to_string()).collect(),
    }
}

fn config() -> MatcherConfig {
    MatcherConfig {
        commands: vec![
            spec("/gentle:guide", &["guia"]),
            spec("/gentle:changes", &["cambios"]),
            spec("/skill-creation", &[]),
            spec("/btw", &["de paso"]),
        ],
        ..MatcherConfig::default()
    }
}

fn command_text(transcript: &str) -> Option<String> {
    match resolve(transcript, &config()) {
        Outcome::Command { text, .. } => Some(text),
        Outcome::Text(_) => None,
    }
}

fn assert_plain(transcript: &str) {
    assert_eq!(
        resolve(transcript, &config()),
        Outcome::Text(transcript.to_string())
    );
}

#[test]
fn keyword_followed_by_command_name_yields_command() {
    assert_eq!(
        command_text("barra gentle guide").as_deref(),
        Some("/gentle:guide")
    );
}

#[test]
fn transcript_without_keyword_stays_plain_text() {
    assert_plain("arreglá el bug del login");
}

#[test]
fn keyword_in_the_middle_does_not_trigger_a_command() {
    assert_plain("eso no va en la barra de tareas");
}

#[test]
fn casing_accents_and_punctuation_are_ignored() {
    assert_eq!(
        command_text("Barra, Gentle guide.").as_deref(),
        Some("/gentle:guide")
    );
}

#[test]
fn spoken_separators_are_ignored_while_matching() {
    assert_eq!(
        command_text("barra gentle dos puntos changes").as_deref(),
        Some("/gentle:changes")
    );
    assert_eq!(
        command_text("barra skill guion creation").as_deref(),
        Some("/skill-creation")
    );
    assert_eq!(
        command_text("barra skill guion bajo creation ahora").as_deref(),
        Some("/skill-creation ahora")
    );
}

#[test]
fn aliases_resolve_to_their_command() {
    assert_eq!(command_text("barra guía").as_deref(), Some("/gentle:guide"));
    assert_eq!(command_text("barra de paso").as_deref(), Some("/btw"));
}

#[test]
fn small_transcription_errors_still_match() {
    assert_eq!(
        command_text("barra gentel guide").as_deref(),
        Some("/gentle:guide")
    );
}

#[test]
fn remaining_words_become_arguments() {
    assert_eq!(
        command_text("barra skill creation para hacer reviews.").as_deref(),
        Some("/skill-creation para hacer reviews")
    );
}

#[test]
fn low_confidence_falls_back_to_plain_text() {
    assert_plain("barra pizza con queso");
}

#[test]
fn keyword_alone_stays_plain_text() {
    assert_plain("barra");
}

#[test]
fn alternative_keywords_work() {
    assert_eq!(
        command_text("slash gentle guide").as_deref(),
        Some("/gentle:guide")
    );
    assert_eq!(
        command_text("Comando cambios").as_deref(),
        Some("/gentle:changes")
    );
}

#[test]
fn slightly_misheard_keyword_still_triggers() {
    // Real Parakeet output: "Barras" when the next word starts with an s.
    assert_eq!(
        command_text("Barras gentle guide.").as_deref(),
        Some("/gentle:guide")
    );
}

#[test]
fn unrelated_first_word_is_not_taken_as_keyword() {
    assert_plain("barco gentle guide");
}

#[test]
fn literal_slash_from_the_engine_is_matched() {
    assert_eq!(
        command_text("/gentle:guide").as_deref(),
        Some("/gentle:guide")
    );
}

#[test]
fn command_outcome_reports_command_and_score() {
    match resolve("barra gentle guide", &config()) {
        Outcome::Command { command, score, .. } => {
            assert_eq!(command, "/gentle:guide");
            assert!((score - 1.0).abs() < f64::EPSILON);
        }
        other => panic!("expected command, got {other:?}"),
    }
}
