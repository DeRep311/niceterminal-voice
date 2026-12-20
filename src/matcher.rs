//! Turns a transcript into either a slash command or plain text.
//!
//! Rules:
//! - Only an utterance that starts with a keyword ("barra", "slash", "comando",
//!   tolerating small mishearings such as "barras") or with a literal `/` is
//!   considered a command.
//! - The words after the keyword are fuzzy-matched against configured commands
//!   and their aliases; spoken separators ("dos puntos", "guion", "guion bajo")
//!   are ignored while matching.
//! - Words left after the matched command become its arguments.
//! - Without a confident match the transcript is returned unchanged as text.

/// One command the matcher can produce, e.g. `/gentle:guide`.
#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
pub struct CommandSpec {
    pub command: String,
    #[serde(default)]
    pub aliases: Vec<String>,
}

impl CommandSpec {
    pub fn new(command: &str, aliases: &[&str]) -> Self {
        Self {
            command: command.to_string(),
            aliases: aliases.iter().map(|a| a.to_string()).collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
#[serde(default)]
pub struct MatcherConfig {
    pub keywords: Vec<String>,
    pub commands: Vec<CommandSpec>,
    /// Minimum normalized similarity (0..=1) to accept a command.
    pub threshold: f64,
}

impl Default for MatcherConfig {
    fn default() -> Self {
        Self {
            keywords: vec!["barra".into(), "slash".into(), "comando".into()],
            commands: Vec::new(),
            threshold: 0.8,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// A recognized command; `text` is what gets typed (command plus arguments).
    Command {
        command: String,
        text: String,
        score: f64,
    },
    /// Plain dictation, typed as-is.
    Text(String),
}

/// Longest spoken command phrase considered, in words.
const MAX_COMMAND_WORDS: usize = 5;

/// Trailing punctuation the engine adds that must not reach the command line.
const TRAILING_PUNCTUATION: &[char] = &['.', ',', ';', '!', '?', '¿', '¡'];

pub fn resolve(transcript: &str, config: &MatcherConfig) -> Outcome {
    let plain = || Outcome::Text(transcript.to_string());
    let trimmed = transcript.trim();

    // A literal "/" from the engine acts as the keyword itself.
    let (words, after_keyword): (Vec<&str>, usize) = match trimmed.strip_prefix('/') {
        Some(rest) => (rest.split_whitespace().collect(), 0),
        None => {
            let words: Vec<&str> = trimmed.split_whitespace().collect();
            let starts_with_keyword = words.first().map(|w| compact(w)).is_some_and(|first| {
                config.keywords.iter().any(|k| {
                    strsim::normalized_levenshtein(&compact(k), &first) >= config.threshold
                })
            });
            if !starts_with_keyword {
                return plain();
            }
            (words, 1)
        }
    };

    let rest = &words[after_keyword..];
    let separators = separator_mask(rest);
    let targets = targets(config);

    // (score, words consumed, command); higher score wins, then longer phrase.
    let mut best: Option<(f64, usize, &str)> = None;
    for consumed in 1..=rest.len().min(MAX_COMMAND_WORDS) {
        let phrase: String = rest[..consumed]
            .iter()
            .zip(&separators)
            .filter(|(_, is_sep)| !**is_sep)
            .map(|(w, _)| compact(w))
            .collect();
        if phrase.is_empty() {
            continue;
        }
        for (key, command) in &targets {
            let score = strsim::normalized_levenshtein(&phrase, key);
            let better = match best {
                None => true,
                Some((s, c, _)) => score > s || (score == s && consumed > c),
            };
            if better {
                best = Some((score, consumed, command));
            }
        }
    }

    match best {
        Some((score, consumed, command)) if score >= config.threshold => {
            let args = rest[consumed..].join(" ");
            let args = args.trim_end_matches(TRAILING_PUNCTUATION).trim();
            let text = if args.is_empty() {
                command.to_string()
            } else {
                format!("{command} {args}")
            };
            Outcome::Command {
                command: command.to_string(),
                text,
                score,
            }
        }
        _ => plain(),
    }
}

/// Every comparable key (compacted command name and aliases) with its command.
fn targets(config: &MatcherConfig) -> Vec<(String, &str)> {
    config
        .commands
        .iter()
        .flat_map(|spec| {
            std::iter::once(compact(&spec.command))
                .chain(spec.aliases.iter().map(|a| compact(a)))
                .map(move |key| (key, spec.command.as_str()))
        })
        .filter(|(key, _)| !key.is_empty())
        .collect()
}

/// Marks spoken separators: "dos puntos", "guion", "guion bajo".
fn separator_mask(words: &[&str]) -> Vec<bool> {
    let compacted: Vec<String> = words.iter().map(|w| compact(w)).collect();
    let mut mask = vec![false; words.len()];
    for i in 0..compacted.len() {
        let next = compacted.get(i + 1).map(String::as_str);
        match (compacted[i].as_str(), next) {
            ("dos", Some("puntos")) => {
                mask[i] = true;
                mask[i + 1] = true;
            }
            ("guion", Some("bajo")) => {
                mask[i] = true;
                mask[i + 1] = true;
            }
            ("guion", _) => mask[i] = true,
            _ => {}
        }
    }
    mask
}

/// Lowercase, accents folded, only ASCII alphanumerics kept.
fn compact(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(fold_accent)
        .filter(char::is_ascii_alphanumeric)
        .collect()
}

fn fold_accent(c: char) -> char {
    match c {
        'á' | 'à' | 'ä' | 'â' => 'a',
        'é' | 'è' | 'ë' | 'ê' => 'e',
        'í' | 'ì' | 'ï' | 'î' => 'i',
        'ó' | 'ò' | 'ö' | 'ô' => 'o',
        'ú' | 'ù' | 'ü' | 'û' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        other => other,
    }
}
