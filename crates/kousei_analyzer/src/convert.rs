//! Between the types of the protocol and those of [`kousei_ide`].

use std::{ops::Range, path::PathBuf};

use kousei_ide::{Document, Position};
use kousei_lint::{Finding, Severity};
use lsp_types::{Diagnostic, DiagnosticSeverity, NumberOrString, Uri};

/// The name of the diagnostics in the editor.
pub(crate) const SOURCE: &str = "kousei";

/// `None` if it is no file, e.g. a new document that is not saved yet.
pub(crate) fn path(uri: &Uri) -> Option<PathBuf> {
    url::Url::parse(uri.as_str()).ok()?.to_file_path().ok()
}

pub(crate) fn range(document: &Document, range: &Range<usize>) -> lsp_types::Range {
    let position = |byte| {
        let Position { line, column } = document.position(byte);
        lsp_types::Position::new(line, column)
    };
    lsp_types::Range::new(position(range.start), position(range.end))
}

pub(crate) fn bytes(document: &Document, range: lsp_types::Range) -> Range<usize> {
    let byte =
        |position: lsp_types::Position| document.byte(Position { line: position.line, column: position.character });
    byte(range.start)..byte(range.end)
}

pub(crate) fn diagnostic(document: &Document, finding: &Finding) -> Diagnostic {
    Diagnostic {
        range: range(document, &finding.range),
        severity: Some(severity(finding.severity)),
        code: Some(NumberOrString::String(finding.rule.id().to_owned())),
        source: Some(SOURCE.to_owned()),
        message: finding.message.clone(),
        ..Diagnostic::default()
    }
}

const fn severity(severity: Severity) -> DiagnosticSeverity {
    match severity {
        Severity::Error => DiagnosticSeverity::ERROR,
        Severity::Warn => DiagnosticSeverity::WARNING,
        Severity::Info => DiagnosticSeverity::INFORMATION,
        Severity::Hint => DiagnosticSeverity::HINT,
    }
}
