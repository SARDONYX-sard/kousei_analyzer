use std::{collections::BTreeMap, ops::Range};

use serde::Deserialize;

use crate::Rule;

/// What the user writes, in `kousei.toml` or the settings of an editor.
///
/// ```toml
/// allow = ["エディタ"]
///
/// [rules]
/// ja-no-weak-phrase = false
/// max-ten           = 5
/// sentence-length   = { limit = 80, severity = "info" }
/// typo              = "error"
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    /// Only for editors, which show it.
    #[serde(rename = "$schema")]
    pub schema: Option<String>,
    /// That of the rules without one of their own. [`Severity::Warn`] if no settings have it.
    pub severity: Option<Severity>,
    /// Nothing is reported in these words.
    pub allow: Vec<String>,
    /// By [`Rule::id`].
    pub rules: BTreeMap<String, Setting>,
}

/// How much a finding matters, from the most.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warn,
    Info,
    Hint,
}

impl Severity {
    pub const ALL: [Self; 4] = [Self::Error, Self::Warn, Self::Info, Self::Hint];

    /// The name in settings, e.g. `warn`
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warn => "warn",
            Self::Info => "info",
            Self::Hint => "hint",
        }
    }
}

/// All but `false` turn the rule on. What a setting does not tell is the default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum Setting {
    IsOn(bool),
    /// Another limit than that of [`crate::Info::limit`].
    Limit(usize),
    Severity(Severity),
    Level(Level),
}

/// How a rule that is on runs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Level {
    pub limit: Option<usize>,
    pub severity: Option<Severity>,
}

/// The settings have a rule that does not exist, or a limit for one that has none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownRule(pub String);

impl std::fmt::Display for UnknownRule {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "there is no rule `{}`, or it takes no number", self.0)
    }
}

impl std::error::Error for UnknownRule {}

/// Which rules run, and how.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// The rules that are on.
    rules: BTreeMap<Rule, Level>,
    severity: Severity,
    allow: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        let on = Rule::ALL.iter().filter(|rule| rule.info().is_default);
        let level = |rule: Rule| Level { limit: rule.info().limit, severity: None };
        Self { rules: on.map(|&rule| (rule, level(rule))).collect(), severity: Severity::Warn, allow: Vec::new() }
    }
}

impl Config {
    /// The defaults, changed by `settings`: the last ones count.
    ///
    /// # Errors
    /// The settings have an unknown rule.
    pub fn new<'a>(settings: impl IntoIterator<Item = &'a Settings>) -> Result<Self, UnknownRule> {
        let mut config = Self::default();
        for settings in settings {
            config.severity = settings.severity.unwrap_or(config.severity);
            config.allow.extend(settings.allow.iter().filter(|word| !word.is_empty()).cloned());
            for (id, &setting) in &settings.rules {
                config.set(id, setting).ok_or_else(|| UnknownRule(id.clone()))?;
            }
        }
        Ok(config)
    }

    fn set(&mut self, id: &str, setting: Setting) -> Option<()> {
        let rule = Rule::from_id(id)?;
        let level = match setting {
            Setting::IsOn(false) => {
                self.rules.remove(&rule);
                return Some(());
            }
            Setting::IsOn(true) => Level::default(),
            Setting::Limit(limit) => Level { limit: Some(limit), severity: None },
            Setting::Severity(severity) => Level { limit: None, severity: Some(severity) },
            Setting::Level(level) => level,
        };

        let default = rule.info().limit;
        if level.limit.is_some() && default.is_none() {
            return None;
        }
        self.rules.insert(rule, Level { limit: level.limit.or(default), ..level });
        Some(())
    }

    #[must_use]
    pub fn is_on(&self, rule: Rule) -> bool {
        self.rules.contains_key(&rule)
    }

    /// The limit of `rule`, if it is on.
    pub(crate) fn limit(&self, rule: Rule) -> Option<usize> {
        self.rules.get(&rule)?.limit
    }

    #[must_use]
    pub fn severity(&self, rule: Rule) -> Severity {
        self.rules.get(&rule).and_then(|level| level.severity).unwrap_or(self.severity)
    }

    /// Where the allowed words are in `text`.
    pub(crate) fn allowed_in(&self, text: &str) -> Vec<Range<usize>> {
        let places = |word: &'_ String| {
            let len = word.len();
            text.match_indices(word.as_str()).map(move |(at, _)| at..at.saturating_add(len)).collect::<Vec<_>>()
        };
        self.allow.iter().flat_map(places).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(rules: &[(&str, Setting)]) -> Settings {
        let rules = rules.iter().map(|&(id, setting)| (id.to_owned(), setting)).collect();
        Settings { rules, ..Settings::default() }
    }

    #[test]
    fn the_last_settings_count() {
        let editor = settings(&[("max-ten", Setting::Limit(2)), ("typo", Setting::IsOn(false))]);
        let project = settings(&[("max-ten", Setting::Limit(5)), ("sentence-length", Setting::IsOn(true))]);
        let config = Config::new([&editor, &project]).unwrap();
        assert_eq!(config.limit(Rule::MaxTen), Some(5));
        assert_eq!(config.limit(Rule::SentenceLength), Some(100));
        assert!(!config.is_on(Rule::Typo));
    }

    #[test]
    fn severities_are_those_of_the_rule_then_of_all() {
        let level = Level { limit: Some(80), severity: Some(Severity::Info) };
        let mut settings = settings(&[
            ("typo", Setting::Severity(Severity::Error)),
            ("sentence-length", Setting::Level(level)),
            ("max-ten", Setting::Limit(5)),
        ]);
        assert_eq!(Config::new([&settings]).unwrap().severity(Rule::MaxTen), Severity::Warn);

        settings.severity = Some(Severity::Hint);
        let config = Config::new([&settings]).unwrap();
        let severities = [Rule::Typo, Rule::SentenceLength, Rule::MaxTen].map(|rule| config.severity(rule));
        assert_eq!(severities, [Severity::Error, Severity::Info, Severity::Hint]);
        assert_eq!(config.limit(Rule::SentenceLength), Some(80));
    }

    #[test]
    fn unknown_rules_are_told() {
        let unknown = |id: &str, setting| Config::new([&settings(&[(id, setting)])]).unwrap_err().0;
        assert_eq!(unknown("max-ton", Setting::IsOn(true)), "max-ton");
        assert_eq!(unknown("typo", Setting::Limit(3)), "typo", "it has no limit");
    }

    #[test]
    fn ids_are_unique() {
        for &rule in Rule::ALL {
            assert_eq!(Rule::from_id(rule.id()), Some(rule));
        }
    }
}
