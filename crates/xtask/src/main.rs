//! Generates what is made from other files. Run it after changing the dictionaries or the rules:
//!
//! ```console
//! cargo xtask gen          # writes the files
//! cargo xtask gen --check  # fails if one of them is not up to date
//! ```

mod pattern;
mod schema;
mod words;

use std::{fs, path::Path};

use anyhow::{Context as _, bail};

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let check = match args.as_slice() {
        ["gen"] => false,
        ["gen", "--check"] => true,
        _ => bail!("usage: cargo xtask gen [--check]"),
    };

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let table = words::table(&root.join("crates/xtask/data/icsmedia"))?;
    write(&root.join("crates/kousei_lint/src/words/table.rs"), &table, check)?;

    write(&root.join("kousei.schema.json"), &schema::config()?, check)?;

    update(&root.join("package.json"), schema::package_json, check)?;
    update(&root.join("readme.md"), schema::readme, check)
}

/// Changes the part of `path` that `new` makes from the text of it.
fn update(path: &Path, new: impl FnOnce(&str) -> anyhow::Result<String>, check: bool) -> anyhow::Result<()> {
    let old = fs::read_to_string(path).with_context(|| path.display().to_string())?;
    write(path, &new(&old)?, check)
}

/// Writes `text` to `path` if it differs. With `check`, a difference is an error.
fn write(path: &Path, text: &str, check: bool) -> anyhow::Result<()> {
    if fs::read_to_string(path).is_ok_and(|old| old == text) {
        return Ok(());
    }
    if check {
        bail!("{} is not up to date: run `cargo xtask gen`", path.display());
    }
    fs::write(path, text).with_context(|| path.display().to_string())
}
