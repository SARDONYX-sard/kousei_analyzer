//! The proofreading rules. [`Rule`] lists them, [`lint`] runs those that a [`Config`] has turned on.
//!
//! | Module     | What it looks at                                                 |
//! | ---------- | ---------------------------------------------------------------- |
//! | `chars`    | single characters, e.g. half-width katakana                      |
//! | `words`    | a table of wrong and right words, e.g. `アボガド` -> `アボカド`  |
//! | `morph`    | the words of a sentence with their part of speech, e.g. `見れる` |

mod chars;
mod config;
mod morph;
mod rule;
mod sentence;
mod words;

use std::ops::Range;

use kousei_text::{Format, Prose};

pub use self::{
    config::{Config, Level, Setting, Settings, Severity, UnknownRule},
    rule::{Info, Rule},
};

/// Something to correct.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub rule: Rule,
    pub severity: Severity,
    /// Bytes of the source.
    pub range: Range<usize>,
    /// For the user, in Japanese.
    pub message: String,
    /// What to write in place of `range`, if that is clear.
    pub fix: Option<String>,
}

/// A [`Finding`] in a [`Prose`]: `range` is that of [`Prose::text`].
#[derive(Debug, PartialEq, Eq)]
struct Hit {
    rule: Rule,
    range: Range<usize>,
    message: String,
    fix: Option<String>,
}

/// Proofreads `source`. The findings are in the order of the source.
#[must_use]
pub fn lint(source: &str, format: Format, config: &Config) -> Vec<Finding> {
    let prose = format.prose(source);
    let mut findings = Vec::new();
    let mut styles = morph::Styles::default();

    for (at, prose) in prose.iter().enumerate() {
        let mut hits = Vec::new();
        chars::check(&prose.text, config, &mut hits);
        words::check(&prose.text, config, &mut hits);
        morph::check(&prose.text, config, &mut hits);
        if format.is_one_text() && config.is_on(Rule::NoMixDearuDesumasu) {
            styles.count(at, prose);
        }
        findings.extend(located(prose, hits, config));
    }
    for (at, hit) in styles.into_hits() {
        if let Some(prose) = prose.get(at) {
            findings.extend(located(prose, vec![hit], config));
        }
    }

    findings.sort_by_key(|finding| (finding.range.start, finding.range.end));
    findings
}

/// The findings of `hits`, without those in a word that the user allows.
fn located(prose: &Prose<'_>, hits: Vec<Hit>, config: &Config) -> impl Iterator<Item = Finding> {
    let allowed: Vec<Range<usize>> = if hits.is_empty() { Vec::new() } else { config.allowed_in(&prose.text) };
    hits.into_iter().filter_map(move |hit| {
        let is_allowed = allowed.iter().any(|word| word.start <= hit.range.start && hit.range.end <= word.end);
        (!is_allowed).then(|| Finding {
            rule: hit.rule,
            severity: config.severity(hit.rule),
            range: prose.source_range(&hit.range),
            message: hit.message,
            fix: hit.fix.filter(|_| prose.is_verbatim(&hit.range)),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(source: &str, format: Format, config: &Config) -> Vec<(Rule, String, Option<String>)> {
        lint(source, format, config)
            .into_iter()
            .map(|finding| (finding.rule, source[finding.range].to_owned(), finding.fix))
            .collect()
    }

    #[test]
    fn findings_are_located_in_the_source() {
        let source = "**アボガド**を`予め`予め買う。";
        let expected = [
            (Rule::Typo, "アボガド".to_owned(), Some("アボカド".to_owned())),
            (Rule::OpenKanji, "予め".to_owned(), Some("あらかじめ".to_owned())),
        ];
        assert_eq!(found(source, Format::Markdown, &Config::default()), expected);
    }

    #[test]
    fn what_is_written_in_another_way_has_no_fix() {
        let source = r#"{ "a": "\u4e88め買う" }"#;
        let expected = [(Rule::OpenKanji, r"\u4e88め".to_owned(), None)];
        assert_eq!(found(source, Format::Json, &Config::default()), expected);
    }

    #[test]
    fn allowed_words_are_left_alone() {
        let settings = Settings { allow: vec!["アボガド".to_owned()], ..Settings::default() };
        let config = Config::new([&settings]).unwrap();
        assert!(found("アボガドを買う。", Format::Plain, &config).is_empty());
    }

    #[test]
    fn styles_are_only_compared_within_one_text() {
        let texts = "これは本である。\n\nあれも本です。\n\nそれも本です。";
        let expected = [(Rule::NoMixDearuDesumasu, "である".to_owned(), None)];
        assert_eq!(found(texts, Format::Plain, &Config::default()), expected);
        assert!(found(r#"["これは本である。", "あれも本です。"]"#, Format::Json, &Config::default()).is_empty());
    }
}
