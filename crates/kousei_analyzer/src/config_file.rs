use std::{fs, path::Path};

use anyhow::Context as _;
use kousei_lint::{Config, Settings};

pub(crate) const FILE_NAME: &str = "kousei.toml";

/// The settings for the file `path`: those of the editor, then the nearest `kousei.toml` in the directories above it.
///
/// # Errors
/// The `kousei.toml` cannot be read, or one of the two has an unknown rule.
pub(crate) fn config_for(path: Option<&Path>, editor: &Settings) -> anyhow::Result<Config> {
    let file =
        path.and_then(|path| path.ancestors().skip(1).map(|dir| dir.join(FILE_NAME)).find(|file| file.is_file()));
    let Some(file) = file else { return Ok(Config::new([editor])?) };

    let read = || -> anyhow::Result<Config> {
        let project: Settings = toml::from_str(&fs::read_to_string(&file)?)?;
        Ok(Config::new([editor, &project])?)
    };
    read().with_context(|| file.display().to_string())
}

#[cfg(test)]
mod tests {
    use kousei_lint::Rule;

    use super::*;

    #[test]
    fn the_file_overrides_the_editor() {
        let dir = std::env::temp_dir().join(format!("kousei_config_{}", std::process::id()));
        fs::create_dir_all(dir.join("docs")).unwrap();
        let editor: Settings = toml::from_str("[rules]\ntypo = false\nlong-vowel = false").unwrap();
        let config = |text: &str| {
            fs::write(dir.join(FILE_NAME), text).unwrap();
            config_for(Some(&dir.join("docs/a.md")), &editor)
        };

        let read = config("[rules]\ntypo = true\nmax-ten = 2").unwrap();
        assert!(read.is_on(Rule::Typo) && !read.is_on(Rule::LongVowel));
        assert!(config("[rules]\ntypoo = true").is_err());
        assert!(config("rule = 1").is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
