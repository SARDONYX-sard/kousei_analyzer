//! The prose of a file: only what a person reads, with where each part of it is in the source.
//!
//! | Format             | Prose                                              |
//! | ------------------ | -------------------------------------------------- |
//! | [`Format::Plain`]  | what is between blank lines                        |
//! | [`Format::Markdown`] | paragraphs, headings, list items and table cells |
//! | [`Format::Json`]   | the string values, e.g. those of a translation     |
//!
//! Code and URLs are no prose, but the sentence around them has to stay one. So a [`PLACEHOLDER`] is in their place:
//!
//! ```text
//! source: **値**は`foo`です
//! text:   値はXです
//! ```

mod json;
mod markdown;
mod plain;
mod prose;

use std::path::Path;

pub use self::prose::{Kind, Prose};

/// Stands for code and URLs in [`Prose::text`]. A letter, for the morphological analysis to take it as a noun.
pub const PLACEHOLDER: &str = "X";

/// How the prose of a file is found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Plain,
    Markdown,
    /// JSON, with or without comments.
    Json,
}

impl Format {
    /// By the extension. e.g. `README.md` -> [`Format::Markdown`], `main.rs` -> `None`
    #[must_use]
    pub fn of_path(path: &Path) -> Option<Self> {
        let extension = path.extension()?.to_str()?;
        let is_one_of = |all: &[&str]| all.iter().any(|one| extension.eq_ignore_ascii_case(one));

        if is_one_of(&["md", "markdown"]) {
            Some(Self::Markdown)
        } else if is_one_of(&["json", "jsonc", "json5"]) {
            Some(Self::Json)
        } else {
            is_one_of(&["txt"]).then_some(Self::Plain)
        }
    }

    /// By the language id of an editor. e.g. `markdown`, `jsonc`
    #[must_use]
    pub fn of_language(id: &str) -> Option<Self> {
        match id {
            "markdown" => Some(Self::Markdown),
            "json" | "jsonc" | "json5" => Some(Self::Json),
            "plaintext" => Some(Self::Plain),
            _ => None,
        }
    }

    /// Is the file one text? The strings of a JSON file have nothing to do with each other: a label may end in
    /// `である` and a message in `です`.
    #[must_use]
    pub const fn is_one_text(self) -> bool {
        matches!(self, Self::Plain | Self::Markdown)
    }

    /// The prose of `source`, first to last. Broken files are read as far as they make sense.
    #[must_use]
    pub fn prose(self, source: &str) -> Vec<Prose<'_>> {
        match self {
            Self::Plain => plain::prose(source),
            Self::Markdown => markdown::prose(source),
            Self::Json => json::prose(source),
        }
    }
}
