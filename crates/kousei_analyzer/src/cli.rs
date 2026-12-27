use std::{
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

use anyhow::Context as _;
use ignore::WalkBuilder;
use kousei_ide::Document;
use kousei_lint::{Rule, Settings, Severity};
use kousei_text::Format;

use crate::config_file::config_for;

/// Fails for an error or a warning.
pub(crate) fn check(paths: &[String]) -> anyhow::Result<ExitCode> {
    let mut is_clean = true;
    for file in files(paths)? {
        let document = read(&file)?;
        for finding in document.findings() {
            let start = document.position(finding.range.start);
            let (line, column) = (start.line.saturating_add(1), start.column.saturating_add(1));
            let (severity, rule) = (finding.severity.id(), finding.rule.id());
            println!("{}:{line}:{column}: {severity}: {} [{rule}]", file.display(), finding.message);
            is_clean &= finding.severity > Severity::Warn;
        }
    }
    Ok(if is_clean { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

pub(crate) fn fix(paths: &[String]) -> anyhow::Result<ExitCode> {
    for file in files(paths)? {
        let document = read(&file)?;
        let count = document.corrections().len();
        if count > 0 {
            fs::write(&file, document.corrected()).with_context(|| file.display().to_string())?;
            println!("{}: {count}", file.display());
        }
    }
    Ok(ExitCode::SUCCESS)
}

pub(crate) fn rules() {
    for rule in Rule::ALL {
        let info = rule.info();
        let state = if info.is_default { "on " } else { "off" };
        println!("{state} {:<36} {}（{}）", info.id, info.about, info.example);
    }
}

fn read(path: &Path) -> anyhow::Result<Document> {
    let name = || path.display().to_string();
    let text = fs::read_to_string(path).with_context(name)?;
    let absolute = std::path::absolute(path).with_context(name)?;
    let config = config_for(Some(&absolute), &Settings::default())?;
    Ok(Document::new(text, Format::of_path(path).unwrap_or(Format::Plain), &config))
}

/// The files of `paths`. In a directory, those of a known format that git does not ignore.
fn files(paths: &[String]) -> anyhow::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for path in paths.iter().map(Path::new) {
        if !path.is_dir() {
            files.push(path.to_owned());
            continue;
        }
        for entry in WalkBuilder::new(path).sort_by_file_name(Ord::cmp).build() {
            let path = entry?.into_path();
            if path.is_file() && Format::of_path(&path).is_some() {
                files.push(path);
            }
        }
    }
    Ok(files)
}
