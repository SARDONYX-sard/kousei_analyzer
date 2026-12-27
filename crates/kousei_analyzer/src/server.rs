//! The language server: one thread that answers one message after the other.

mod actions;
#[cfg(test)]
mod tests;

use std::{
    collections::{BTreeMap, BTreeSet},
    panic,
    path::{Path, PathBuf},
};

use anyhow::Context as _;
use kousei_ide::Document;
use kousei_lint::{Config, Setting, Settings, Severity};
use kousei_text::Format;
use lsp_server::{Connection, ErrorCode, Message, Notification, Request, Response};
use lsp_types::{
    CodeActionKind, CodeActionOptions, CodeActionParams, CodeActionProviderCapability, DidChangeConfigurationParams,
    DidChangeTextDocumentParams, DidCloseTextDocumentParams, DidOpenTextDocumentParams, InitializeParams, MessageType,
    PublishDiagnosticsParams, ServerCapabilities, ShowMessageParams, TextDocumentItem, TextDocumentSyncCapability,
    TextDocumentSyncKind, Uri,
    notification::{
        DidChangeConfiguration, DidChangeTextDocument, DidChangeWatchedFiles, DidCloseTextDocument,
        DidOpenTextDocument, Notification as _, PublishDiagnostics, ShowMessage,
    },
    request::{CodeActionRequest, Request as _},
};
use rustc_hash::FxHashMap;
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::Value;

use crate::{config_file::config_for, convert};

/// Longer files are data, not text to read, and all of the text is proofread again on every change. In bytes.
const MAX_LEN: usize = 1024 * 1024;

/// What the client sends at the start, and again when its settings change.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct ClientOptions {
    severity: Option<Severity>,
    allow: Vec<String>,
    rules: BTreeMap<String, Setting>,
    /// The client has the commands of [`actions`] that change its settings.
    has_commands: bool,
}

struct Server<'a> {
    connection: &'a Connection,
    /// By their URI.
    documents: FxHashMap<String, Open>,
    settings: Settings,
    has_commands: bool,
}

/// An open document.
struct Open {
    uri: Uri,
    path: Option<PathBuf>,
    format: Format,
    version: i32,
    config: Config,
    /// The text as it is now, until it is proofread.
    changed: Option<String>,
    document: Document,
    /// The client does not have the findings of `document` yet.
    is_unpublished: bool,
}

impl Open {
    fn proofread(&mut self) {
        let Some(text) = self.changed.take() else { return };
        self.is_unpublished = true;
        if text.len() > MAX_LEN {
            log::info!("{}: too long to proofread", self.uri.as_str());
            self.document = Document::unchecked(text);
            return;
        }

        // One strange text must not end the server: it has no findings then. The message is on stderr.
        let proofread = panic::catch_unwind(|| Document::new(text.clone(), self.format, &self.config));
        self.document = proofread.unwrap_or_else(|_| Document::unchecked(text));
    }
}

pub(crate) fn run() -> anyhow::Result<()> {
    let (connection, threads) = Connection::stdio();
    let capabilities = ServerCapabilities {
        text_document_sync: Some(TextDocumentSyncCapability::Kind(TextDocumentSyncKind::FULL)),
        code_action_provider: Some(CodeActionProviderCapability::Options(CodeActionOptions {
            code_action_kinds: Some(vec![CodeActionKind::QUICKFIX, actions::FIX_ALL]),
            ..CodeActionOptions::default()
        })),
        ..ServerCapabilities::default()
    };
    let params = connection.initialize(serde_json::to_value(capabilities)?)?;
    let params: InitializeParams = serde_json::from_value(params)?;
    serve(&connection, params.initialization_options)?;

    // The writer thread ends when nothing can be sent any more.
    drop(connection);
    threads.join().context("the connection")
}

fn serve(connection: &Connection, options: Option<Value>) -> anyhow::Result<()> {
    let mut server =
        Server { connection, documents: FxHashMap::default(), settings: Settings::default(), has_commands: false };
    server.set_options(options);

    while let Ok(message) = connection.receiver.recv() {
        // Everything that has come in is read first: while typing, only the last text is worth to be proofread.
        for message in std::iter::once(message).chain(connection.receiver.try_iter()) {
            match message {
                Message::Request(request) => {
                    if connection.handle_shutdown(&request)? {
                        return Ok(());
                    }
                    let response = server.answer(request);
                    connection.sender.send(response.into())?;
                }
                Message::Notification(notification) => server.on_notification(notification)?,
                Message::Response(_) => {}
            }
        }
        server.proofread_changed()?;
    }
    Ok(())
}

impl Server<'_> {
    fn answer(&mut self, request: Request) -> Response {
        let Request { id, method, params } = request;
        if method != CodeActionRequest::METHOD {
            return Response::new_err(id, code_of(ErrorCode::MethodNotFound), method);
        }
        match serde_json::from_value::<CodeActionParams>(params) {
            Ok(params) => {
                let open = self.documents.get_mut(params.text_document.uri.as_str());
                let actions = open.map(|open| {
                    open.proofread();
                    actions::actions(&open.document, &params, self.has_commands)
                });
                Response::new_ok(id, actions)
            }
            Err(error) => Response::new_err(id, code_of(ErrorCode::InvalidParams), error.to_string()),
        }
    }

    fn on_notification(&mut self, notification: Notification) -> anyhow::Result<()> {
        let Notification { method, params } = notification;
        let mut errors = BTreeSet::new();

        match method.as_str() {
            DidOpenTextDocument::METHOD => {
                if let Some(DidOpenTextDocumentParams { text_document }) = read(params) {
                    self.open(text_document, &mut errors);
                }
            }
            DidChangeTextDocument::METHOD => {
                if let Some(DidChangeTextDocumentParams { text_document, content_changes }) = read(params)
                    && let Some(open) = self.documents.get_mut(text_document.uri.as_str())
                    && let Some(change) = content_changes.into_iter().next_back()
                {
                    open.version = text_document.version;
                    open.changed = Some(change.text);
                }
            }
            DidCloseTextDocument::METHOD => {
                if let Some(DidCloseTextDocumentParams { text_document }) = read(params) {
                    self.documents.remove(text_document.uri.as_str());
                    self.publish(PublishDiagnosticsParams::new(text_document.uri, Vec::new(), None))?;
                }
            }
            DidChangeConfiguration::METHOD => {
                self.set_options(read(params).map(|params: DidChangeConfigurationParams| params.settings));
                self.reload(&mut errors);
            }
            // Only `kousei.toml` is watched.
            DidChangeWatchedFiles::METHOD => self.reload(&mut errors),
            _ => {}
        }

        errors
            .into_iter()
            .try_for_each(|message| self.notify::<ShowMessage>(ShowMessageParams { typ: MessageType::ERROR, message }))
    }

    fn open(&mut self, item: TextDocumentItem, errors: &mut BTreeSet<String>) {
        let path = convert::path(&item.uri);
        let format = Format::of_language(&item.language_id)
            .or_else(|| path.as_deref().and_then(Format::of_path))
            .unwrap_or(Format::Plain);
        let config = self.config(path.as_deref(), errors);

        let key = item.uri.as_str().to_owned();
        let open = Open {
            uri: item.uri,
            path,
            format,
            version: item.version,
            config,
            changed: Some(item.text),
            document: Document::unchecked(String::new()),
            is_unpublished: true,
        };
        self.documents.insert(key, open);
    }

    fn set_options(&mut self, options: Option<Value>) {
        let options: ClientOptions = options.and_then(read).unwrap_or_default();
        let ClientOptions { severity, allow, rules, has_commands } = options;
        self.settings = Settings { schema: None, severity, allow, rules };
        self.has_commands = has_commands;
    }

    /// The settings have changed: everything is proofread again.
    fn reload(&mut self, errors: &mut BTreeSet<String>) {
        let mut documents = std::mem::take(&mut self.documents);
        for open in documents.values_mut() {
            open.config = self.config(open.path.as_deref(), errors);
            open.changed.get_or_insert_with(|| open.document.text().to_owned());
        }
        self.documents = documents;
    }

    /// If the settings cannot be read, the defaults take their place, and `errors` gets what the user is told: once,
    /// even if many documents have the same settings.
    fn config(&self, path: Option<&Path>, errors: &mut BTreeSet<String>) -> Config {
        config_for(path, &self.settings).unwrap_or_else(|error| {
            errors.insert(format!("kousei: {error:#}"));
            Config::default()
        })
    }

    fn proofread_changed(&mut self) -> anyhow::Result<()> {
        let mut published = Vec::new();
        for open in self.documents.values_mut() {
            open.proofread();
            if std::mem::take(&mut open.is_unpublished) {
                let document = &open.document;
                let diagnostics = document.findings().iter().map(|finding| convert::diagnostic(document, finding));
                let diagnostics = diagnostics.collect();
                published.push(PublishDiagnosticsParams::new(open.uri.clone(), diagnostics, Some(open.version)));
            }
        }
        published.into_iter().try_for_each(|params| self.publish(params))
    }

    fn publish(&self, params: PublishDiagnosticsParams) -> anyhow::Result<()> {
        self.notify::<PublishDiagnostics>(params)
    }

    fn notify<N: lsp_types::notification::Notification>(&self, params: N::Params) -> anyhow::Result<()> {
        Ok(self.connection.sender.send(Notification::new(N::METHOD.to_owned(), params).into())?)
    }
}

/// The parameters of a message. Those that are not as the protocol says are logged and left out.
fn read<T: DeserializeOwned>(params: Value) -> Option<T> {
    serde_json::from_value(params).inspect_err(|error| log::error!("parameters: {error}")).ok()
}

/// The number of an error on the wire.
#[expect(clippy::as_conversions, reason = "the only way to get the number of an enum")]
const fn code_of(code: ErrorCode) -> i32 {
    code as i32
}
