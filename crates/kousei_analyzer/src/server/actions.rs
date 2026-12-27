use std::{collections::HashMap, ops::Range};

use kousei_ide::Document;
use kousei_lint::Finding;
use lsp_types::{
    CodeAction, CodeActionKind, CodeActionOrCommand, CodeActionParams, Command, TextEdit, Uri, WorkspaceEdit,
};
use serde_json::Value;

use crate::convert;

/// Corrects the whole document. An editor can do it on every save.
pub(super) const FIX_ALL: CodeActionKind = CodeActionKind::new("source.fixAll.kousei");

/// Commands of the client, which owns the settings: the word, or the id of the rule, is the argument.
const ALLOW_WORD: &str = "kousei.allowWord";
const DISABLE_RULE: &str = "kousei.disableRule";

/// Longer findings are sentences, which nobody wants to allow as a word. In characters.
const MAX_WORD: usize = 20;

/// What can be done at the range of `params`.
pub(super) fn actions(document: &Document, params: &CodeActionParams, has_commands: bool) -> Vec<CodeActionOrCommand> {
    let uri = &params.text_document.uri;
    let mut actions: Vec<CodeAction> = Vec::new();

    if is_wanted(params, &CodeActionKind::QUICKFIX) {
        let range = convert::bytes(document, params.range);
        let findings: Vec<&Finding> = document.findings_at(range).collect();
        actions.extend(findings.iter().filter_map(|finding| correction(document, uri, finding)));
        if has_commands {
            actions.extend(findings.iter().flat_map(|finding| settings(document, finding)));
        }
    }
    if is_wanted(params, &FIX_ALL) {
        let edits: Vec<_> =
            document.corrections().into_iter().map(|(range, fix)| edit(document, &range, fix)).collect();
        if !edits.is_empty() {
            actions.push(CodeAction {
                title: "校正の指摘をすべて修正".to_owned(),
                kind: Some(FIX_ALL),
                edit: Some(workspace_edit(uri, edits)),
                ..CodeAction::default()
            });
        }
    }
    actions.into_iter().map(CodeActionOrCommand::CodeAction).collect()
}

/// Does the client ask for `kind`? The kinds are hierarchical: `source` includes `source.fixAll.kousei`.
fn is_wanted(params: &CodeActionParams, kind: &CodeActionKind) -> bool {
    params.context.only.as_ref().is_none_or(|only| {
        only.iter().any(|wanted| {
            let rest = kind.as_str().strip_prefix(wanted.as_str());
            rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('.') || wanted.as_str().is_empty())
        })
    })
}

fn correction(document: &Document, uri: &Uri, finding: &Finding) -> Option<CodeAction> {
    let fix = finding.fix.as_deref()?;
    let old = document.text_of(finding);
    // The invisible characters, whose correction is to take them away.
    let title = if fix.is_empty() { "削除".to_owned() } else { format!("「{old}」を「{fix}」に修正") };
    Some(CodeAction {
        title,
        kind: Some(CodeActionKind::QUICKFIX),
        diagnostics: Some(vec![convert::diagnostic(document, finding)]),
        edit: Some(workspace_edit(uri, vec![edit(document, &finding.range, fix)])),
        is_preferred: Some(true),
        ..CodeAction::default()
    })
}

/// Turns off what found `finding`.
fn settings(document: &Document, finding: &Finding) -> impl Iterator<Item = CodeAction> {
    let command = |title: String, command: &str, argument: &str| CodeAction {
        title: title.clone(),
        kind: Some(CodeActionKind::QUICKFIX),
        diagnostics: Some(vec![convert::diagnostic(document, finding)]),
        command: Some(Command::new(title, command.to_owned(), Some(vec![Value::from(argument)]))),
        ..CodeAction::default()
    };
    let word = document.text_of(finding);
    let is_word = word.chars().count() <= MAX_WORD && !word.contains(char::is_control);
    let id = finding.rule.id();

    let allow = is_word.then(|| command(format!("「{word}」を指摘しない"), ALLOW_WORD, word));
    allow.into_iter().chain([command(format!("ルール{id}を無効にする"), DISABLE_RULE, id)])
}

fn edit(document: &Document, range: &Range<usize>, fix: &str) -> TextEdit {
    TextEdit::new(convert::range(document, range), fix.to_owned())
}

fn workspace_edit(uri: &Uri, edits: Vec<TextEdit>) -> WorkspaceEdit {
    WorkspaceEdit::new(HashMap::from([(uri.clone(), edits)]))
}
