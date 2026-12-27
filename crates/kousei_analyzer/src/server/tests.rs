use std::time::Duration;

use serde_json::json;

use super::*;

const URI: &str = "untitled:a";

/// Runs a server on `messages`, then stops it. Returns all that it has sent.
///
/// Each message has its answer before the next one goes out: a request a response, all else new diagnostics. The server
/// would take those that wait together as one change.
fn session(messages: Vec<Message>) -> Vec<Message> {
    let (server, client) = Connection::memory();
    let thread = std::thread::spawn(move || serve(&server, Some(json!({ "hasCommands": true }))));
    let mut sent = Vec::new();
    for message in messages {
        let is_request = matches!(message, Message::Request(_));
        client.sender.send(message).unwrap();
        loop {
            // Far more than a slow machine needs: only a server that does not answer takes that long.
            let answer = client.receiver.recv_timeout(Duration::from_secs(30)).unwrap();
            let is_last = match &answer {
                Message::Notification(notification) => !is_request && notification.method == PublishDiagnostics::METHOD,
                _ => is_request,
            };
            sent.push(answer);
            if is_last {
                break;
            }
        }
    }

    client.sender.send(Request::new(99.into(), "shutdown".to_owned(), json!(null)).into()).unwrap();
    client.sender.send(notification("exit", json!(null))).unwrap();
    thread.join().unwrap().unwrap();
    sent.extend(client.receiver.iter());
    sent
}

fn notification(method: &str, params: Value) -> Message {
    Notification::new(method.to_owned(), params).into()
}

fn open(text: &str) -> Message {
    let document = json!({ "uri": URI, "languageId": "markdown", "version": 1, "text": text });
    notification("textDocument/didOpen", json!({ "textDocument": document }))
}

fn change(text: &str) -> Message {
    let document = json!({ "uri": URI, "version": 2 });
    notification("textDocument/didChange", json!({ "textDocument": document, "contentChanges": [{ "text": text }] }))
}

fn actions_at(character: u32, only: &Value) -> Message {
    let position = json!({ "line": 0, "character": character });
    let params = json!({
        "textDocument": { "uri": URI },
        "range": { "start": position, "end": position },
        "context": { "diagnostics": [], "only": only },
    });
    Request::new(1.into(), "textDocument/codeAction".to_owned(), params).into()
}

/// The titles of the actions that were sent.
fn titles(sent: &[Message]) -> Vec<String> {
    let answer = sent.iter().find_map(|message| match message {
        Message::Response(response) => {
            serde_json::to_value(response).ok().filter(|response| response["id"] == json!(1))
        }
        _ => None,
    });
    let answer = answer.unwrap();
    let actions = answer["result"].as_array().unwrap();
    actions.iter().map(|action| action["title"].as_str().unwrap().to_owned()).collect()
}

/// The rules of the diagnostics, for each time that they were sent.
fn published(sent: &[Message]) -> Vec<Vec<String>> {
    let of = |message: &Message| match message {
        Message::Notification(notification) if notification.method == PublishDiagnostics::METHOD => {
            let diagnostics = notification.params["diagnostics"].as_array()?.clone();
            Some(diagnostics.iter().map(|diagnostic| diagnostic["code"].as_str().unwrap().to_owned()).collect())
        }
        _ => None,
    };
    sent.iter().filter_map(of).collect()
}

#[test]
fn a_change_is_seen_by_the_next_request() {
    let sent = session(vec![open("良い。"), change("予め買う。"), actions_at(1, &json!(null))]);
    let expected = [
        "「予め」を「あらかじめ」に修正",
        "「予め」を指摘しない",
        "ルールopen-kanjiを無効にする",
        "校正の指摘をすべて修正",
    ];
    assert_eq!(titles(&sent), expected);
}

#[test]
fn only_the_wanted_actions_are_sent() {
    let titles = |only: &Value| titles(&session(vec![open("予め買う。"), actions_at(1, only)]));
    assert_eq!(titles(&json!(["source.fixAll"])), ["校正の指摘をすべて修正"]);
    assert_eq!(titles(&json!(["quickfix"])).len(), 3);
    assert!(titles(&json!(["refactor"])).is_empty());
}

#[test]
fn diagnostics_follow_the_settings() {
    let settings = |settings: Value| notification("workspace/didChangeConfiguration", json!({ "settings": settings }));
    let close = notification("textDocument/didClose", json!({ "textDocument": { "uri": URI } }));
    let sent = session(vec![
        open("予め買う。"),
        settings(json!({ "rules": { "open-kanji": false } })),
        settings(json!({ "rules": { "nonsense": false } })),
        close,
    ]);
    assert_eq!(published(&sent), [vec!["open-kanji"], vec![], vec!["open-kanji"], vec![]]);

    let errors = sent.iter().filter(
        |message| matches!(message, Message::Notification(notification) if notification.method == ShowMessage::METHOD),
    );
    assert_eq!(errors.count(), 1);
}

#[test]
fn severities_are_sent() {
    let settings = json!({ "severity": "info", "rules": { "typo": "error" } });
    let sent = session(vec![
        open("予めアボガドを買う。"),
        notification("workspace/didChangeConfiguration", json!({ "settings": settings })),
    ]);
    let last = sent.iter().rev().find_map(|message| match message {
        Message::Notification(notification) => notification.params["diagnostics"].as_array(),
        _ => None,
    });
    let severities: Vec<_> = last.unwrap().iter().map(|diagnostic| diagnostic["severity"].clone()).collect();
    assert_eq!(severities, [json!(3), json!(1)]);
}
