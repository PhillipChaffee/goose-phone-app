//! Every route this client speaks, end to end against a stub gateway.
//!
//! `tests/pulls.rs` does this for the two pull-request routes; this file does
//! it for the rest, and for the same reason. A decode test pins what the client
//! does with an answer it was handed. It cannot pin **which question was
//! asked** — and that is where this client's mistakes would be: a manager route
//! written as a `/chat/<id>/` one wakes a container, a repo name spliced into a
//! path unencoded builds a request line the gateway rejects, a `purge` flag
//! dropped from the query string deletes a chat and silently keeps its
//! workspace. Every test below asserts the request line the stub saw as well as
//! the value that came back.
//!
//! The second stub — `Mode::Garbled` — answers every route 200 with a body no
//! version of this contract has ever produced. That is the shape a captive
//! portal or a half-deployed manager sends, and each route has a documented
//! answer for it: an empty list, `None`, or an error. Those answers are the
//! difference between a screen that shows less than it could and a screen that
//! lies, so they are asserted one route at a time.

// Test code: a failing unwrap, or a panic on the wrong variant, IS the failing
// check. Both are denied for shipped code. `expect` rather than `allow`: if a
// use goes away, so should its exception.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test harness: an unwrap, an expect or a wrong-variant panic is the assertion"
)]

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use opencode_client::{
    ChatMeta, CodeClient, CodeConfig, CodeError, CodeEvent, FileStatus, PromptPart,
};
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

#[path = "routes/events.rs"]
mod events;
#[path = "routes/history.rs"]
mod history;
#[path = "routes/permissions.rs"]
mod permissions;
#[path = "routes/prompts.rs"]
mod prompts;

const PASSWORD: &str = "stub-password";
const CHAT: &str = "notes-9f2c1a";

/// One request the stub saw: `METHOD PATH`, and the body that came with it.
#[derive(Clone, Debug)]
struct Seen {
    line: String,
    body: String,
}

type Log = Arc<Mutex<Vec<Seen>>>;

/// Which gateway the client is talking to.
#[derive(Clone, Copy)]
enum Mode {
    /// The contract, as the manager is asked to implement it.
    Contract,
    /// A 200 carrying a body outside every shape this client knows — a captive
    /// portal, a proxy error page, a manager mid-deploy.
    Garbled,
    Raw(&'static str),
    NoContent,
}

// --------------------------------------------------------------- fixtures

fn chats() -> Value {
    json!({"chats": [
        {
            "id": CHAT, "repo": "notes", "title": "Tighten the quickstart",
            "branch": "agent/notes-9f2c1a", "base": "main", "status": "running",
            "model": "opencode/deepseek-v4", "last_active": 1_756_000_000.0,
            // Spliced on by the manager's route from its sweep cache, and only
            // for a branch its compare could measure. The second row has no
            // `stat` at all, which is what a branch that was never pushed
            // looks like — the dominant steady state for a sleeping fleet.
            "stat": {
                "ahead": 3, "behind": 7, "commits": 3, "files": 2,
                "additions": 23, "deletions": 2, "truncated": false
            }
        },
        {"id": "scratch-1", "repo": "scratch", "status": "stopped"}
    ]})
}

fn providers() -> Value {
    json!({"providers": [{"id": "opencode", "models": {
        "deepseek-v4-flash": {"name": "DeepSeek V4 Flash", "limit": {"context": 163_840.0}},
        "claude-sonnet-4-5": {
            "name": "Claude Sonnet 4.5", "limit": {"context": 200_000.0},
            "variants": {"high": {}, "low": {}}
        }
    }}]})
}

fn agents() -> Value {
    json!([
        {"name": "build", "description": "Writes code.", "mode": "primary", "builtIn": true},
        {"name": "reviewer", "mode": "subagent", "builtIn": false},
        // No name: the name IS what the prompt body sends, so this is not an
        // agent anything could be run as.
        {"name": "", "mode": "primary"},
        // Undecodable on its own; must not take the list with it.
        {"name": 5}
    ])
}

fn diff() -> Value {
    json!([
        {
            "path": "src/lib.rs",
            "patch": "Index: src/lib.rs\n@@ -1,2 +1,3 @@\n a\n+b\n",
            "additions": 1, "deletions": 0, "status": "modified"
        },
        {"file": "assets/logo.png", "status": "added"},
        {"file": "gone.txt", "status": "deleted", "patch": "Index: gone.txt\n-x\n", "deletions": 1},
        {"file": 42}
    ])
}

/// The manager half of the contract.
fn manager_answer(method: &str, path: &str) -> Option<(&'static str, Value)> {
    Some(match (method, path) {
        ("GET", "/api/health") => ("200 OK", json!({"ok": true, "chats": 2})),
        ("GET", "/api/repos") => (
            "200 OK",
            json!({"repos": [
                {
                    "name": "notes", "url": "git@github.com:me/notes.git",
                    "edit_only": true, "allow_push": true, "public_throwaway": false
                },
                {"name": "scratch"}
            ]}),
        ),
        // The repo name arrives percent-encoded or not at all: the stub is
        // matching the literal request line the client built.
        ("GET", "/api/repos/shopping%20list/branches") => (
            "200 OK",
            json!({
                "default": "main", "truncated": true,
                "branches": [{"name": "main", "default": true}, {"name": "wip", "default": false}]
            }),
        ),
        ("GET", "/api/chats") => ("200 OK", chats()),
        ("GET", "/api/permissions") => (
            "200 OK",
            json!({
                "permissions": [{
                    "chatId": CHAT, "id": "per_1", "sessionID": "ses_1",
                    "type": "bash", "title": "Run git push",
                    "metadata": {"command": "git push"}
                }],
                "unreachable": ["scratch-1"]
            }),
        ),
        ("POST", "/api/chats") => (
            "200 OK",
            json!({"id": "made-1", "repo": "notes", "title": "new", "status": "running"}),
        ),
        // 204: the manager has nothing to say about a wake that worked.
        ("POST", "/api/chats/notes-9f2c1a/wake") => ("204 No Content", Value::Null),
        ("POST", "/api/chats/ghost/wake") => ("404 Not Found", json!({"error": "unknown chat"})),
        ("POST", "/api/chats/notes-9f2c1a/stop") => ("200 OK", json!({"status": "stopped"})),
        ("DELETE", "/api/chats/notes-9f2c1a" | "/api/chats/notes-9f2c1a?purge=1") => {
            ("200 OK", json!({"deleted": true}))
        }
        _ => return None,
    })
}

/// The per-chat half: everything proxied through to a chat's own server.
fn chat_answer(method: &str, path: &str) -> (&'static str, Value) {
    match (method, path) {
        ("GET", "/chat/notes-9f2c1a/config") => (
            "200 OK",
            json!({"model": "opencode/deepseek-v4-flash", "$schema": "https://opencode.ai"}),
        ),
        ("GET", "/chat/notes-9f2c1a/session") => (
            "200 OK",
            json!([{
                "id": "ses_1", "title": "Fix the quickstart", "directory": "/chat/workspace",
                "model": {"id": "deepseek-v4", "providerID": "opencode", "variant": "high"},
                "agent": "plan"
            }]),
        ),
        ("POST", "/chat/notes-9f2c1a/session?directory=/chat/workspace") => (
            "200 OK",
            json!({"id": "ses_new", "title": "", "directory": "/chat/workspace"}),
        ),
        ("GET", "/chat/notes-9f2c1a/config/providers") => ("200 OK", providers()),
        // A build that has only the newer route: the older one is not there.
        ("GET", "/chat/onlynew/config/providers") => {
            ("404 Not Found", json!({"error": "no such route"}))
        }
        ("GET", "/chat/onlynew/provider") => (
            "200 OK",
            json!({"all": [{"id": "openai", "models": {"gpt-5.2": {}}}], "connected": []}),
        ),
        // Neither route holds a catalogue, and the fallback fails outright.
        ("GET", "/chat/nomodels/config/providers") => ("200 OK", json!({"providers": []})),
        ("GET", "/chat/nomodels/provider") => (
            "500 Internal Server Error",
            json!({"error": "provider registry is down"}),
        ),
        ("GET", "/chat/notes-9f2c1a/agent") => ("200 OK", agents()),
        ("GET", "/chat/notes-9f2c1a/session/ses_1/message") => (
            "200 OK",
            json!([{
                "info": {"id": "msg_1", "role": "user", "sessionID": "ses_1"},
                "parts": [
                    {"id": "prt_1", "messageID": "msg_1", "type": "text", "text": "hello"},
                    {
                        "id": "prt_2", "messageID": "msg_1", "type": "file",
                        "mime": "image/jpeg", "filename": "IMG_0042.jpg",
                        "url": "data:image/jpeg;base64,QUJD"
                    }
                ]
            }]),
        ),
        (
            "POST",
            "/chat/notes-9f2c1a/session/ses_1/prompt_async"
            | "/chat/notes-9f2c1a/session/ses_1/abort"
            | "/chat/notes-9f2c1a/session/ses_1/permissions/per_1",
        ) => ("200 OK", json!({})),
        ("GET", "/chat/notes-9f2c1a/session/ses_1/diff") => ("200 OK", diff()),
        // A refusal whose body is far longer than anything worth carrying into
        // a toast.
        ("GET", "/chat/notes-9f2c1a/session/loud/diff") => (
            "500 Internal Server Error",
            json!({"error": "x".repeat(2000)}),
        ),
        ("GET", "/chat/notes-9f2c1a/permission") => (
            "200 OK",
            json!([{
                "id": "per_1", "sessionID": "ses_1", "type": "bash",
                "title": "Run git push", "metadata": {"command": "git push"}
            }]),
        ),
        _ => (
            "404 Not Found",
            json!({"error": format!("no route: {method} {path}")}),
        ),
    }
}

// ------------------------------------------------------------------- stub

/// The SSE stream `/chat/<id>/event` serves, cut in two so a frame straddles
/// the chunk boundary — the case the read loop's buffer exists for.
/// How many frames `/chat/chatty/event` would send if nobody hung up.
const CHATTY_FRAMES: u32 = 200;

const SSE_HEAD: &str = concat!(
    "event: message\ndata: {\"type\":\"server.connected\",\"properties\":{}}\n\n",
    "data: {\"type\":\"server.heartbeat\"}\n\n",
    "data: {\"type\":\"message.part.updated\",\"properties\":{\"part\":",
);
const SSE_TAIL: &str = concat!(
    "{\"id\":\"prt_1\",\"type\":\"text\",\"text\":\"Hello\"},\"delta\":\"Hello\"}}\n\n",
    "data: {\"type\":\"session.idle\",\"properties\":{\"sessionID\":\"ses_1\"}}\n\n",
);

/// A stream that never stops on its own, so the only thing that can end it is
/// the client walking away. The number of frames the stub got out before the
/// socket refused them goes into the log.
async fn serve_chatty(sock: &mut TcpStream, log: &Log) {
    let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\
                Cache-Control: no-cache\r\nConnection: close\r\n\r\n";
    let _ = sock.write_all(head.as_bytes()).await;
    let mut written = 0u32;
    for i in 0..CHATTY_FRAMES {
        let frame = format!(
            "data: {{\"type\":\"session.idle\",\"properties\":{{\"sessionID\":\"ses_{i}\"}}}}\n\n"
        );
        if sock.write_all(frame.as_bytes()).await.is_err() || sock.flush().await.is_err() {
            break;
        }
        written += 1;
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    log.lock().unwrap().push(Seen {
        line: format!("sse-frames-written {written}"),
        body: String::new(),
    });
}

async fn serve_sse(sock: &mut TcpStream, path: &str) {
    if path.starts_with("/chat/dead/") {
        let body = json!({"error": "chat container is gone"}).to_string();
        let resp = format!(
            "HTTP/1.1 503 Service Unavailable\r\nContent-Type: application/json\r\n\
             Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let _ = sock.write_all(resp.as_bytes()).await;
        return;
    }
    let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\
                Cache-Control: no-cache\r\nConnection: close\r\n\r\n";
    let _ = sock.write_all(head.as_bytes()).await;
    if let Some([line, blank]) = match path {
        "/chat/lf/event" => Some(["\n", "\n"]),
        "/chat/crlf/event" => Some(["\r\n", "\r\n"]),
        "/chat/cr/event" => Some(["\r", "\r"]),
        "/chat/mixed/event" => Some(["\n", "\r\n"]),
        _ => None,
    } {
        let stream = format!(
            "data: {{\"type\":\"session.idle\",\"properties\":{{\"sessionID\":\"one\"}}}}{line}{blank}\
             : keep-alive{line}{blank}\
             data: {{\"type\":\"session.idle\",{line}data: \"properties\":{{\"sessionID\":\"two\"}}}}{line}{blank}"
        );
        for byte in stream.bytes() {
            sock.write_u8(byte).await.unwrap();
        }
        return;
    }
    let _ = sock.write_all(SSE_HEAD.as_bytes()).await;
    let _ = sock.flush().await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    let _ = sock.write_all(SSE_TAIL.as_bytes()).await;
    let _ = sock.flush().await;
    // Closing the socket is how a chat spinning down ends its stream.
}

async fn handle(mut sock: TcpStream, log: Log, mode: Mode) {
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") && head.len() < 8192 {
        match sock.read(&mut byte).await {
            Ok(0) | Err(_) => return,
            Ok(_) => head.push(byte[0]),
        }
    }
    let text = String::from_utf8_lossy(&head).to_string();
    let mut start = text.lines().next().unwrap_or_default().split_whitespace();
    let method = start.next().unwrap_or_default().to_string();
    let path = start.next().unwrap_or_default().to_string();
    let length: usize = text
        .lines()
        .find_map(|l| {
            l.to_ascii_lowercase()
                .strip_prefix("content-length:")
                .and_then(|v| v.trim().parse().ok())
        })
        .unwrap_or(0);
    let mut body = vec![0u8; length];
    if length > 0 {
        let _ = sock.read_exact(&mut body).await;
    }
    log.lock().unwrap().push(Seen {
        line: format!("{method} {path}"),
        body: String::from_utf8_lossy(&body).to_string(),
    });

    if path == "/chat/chatty/event" {
        serve_chatty(&mut sock, &log).await;
        return;
    }
    if path.ends_with("/event") {
        serve_sse(&mut sock, &path).await;
        return;
    }
    let (code, body) = match mode {
        Mode::Raw(_) => ("200 OK", Value::Null),
        Mode::NoContent => ("204 No Content", Value::Null),
        Mode::Garbled => ("200 OK", json!("<html>sign in to the tailnet</html>")),
        Mode::Contract => {
            manager_answer(&method, &path).unwrap_or_else(|| chat_answer(&method, &path))
        }
    };
    let body = if let Mode::Raw(raw) = mode {
        raw.to_owned()
    } else if body.is_null() {
        String::new()
    } else {
        body.to_string()
    };
    let resp = format!(
        "HTTP/1.1 {code}\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = sock.write_all(resp.as_bytes()).await;
}

async fn stub(mode: Mode) -> (CodeClient, Log) {
    let log: Log = Arc::new(Mutex::new(Vec::new()));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr: SocketAddr = listener.local_addr().unwrap();
    let spawned = Arc::clone(&log);
    tokio::spawn(async move {
        loop {
            let Ok((sock, _)) = listener.accept().await else {
                continue;
            };
            tokio::spawn(handle(sock, Arc::clone(&spawned), mode));
        }
    });
    let client = CodeClient::new(&CodeConfig {
        // The trailing slash a hand-typed setting arrives with: joined onto a
        // path that already starts with one it would make `//api/health`.
        base_url: format!("http://{addr}/"),
        password: PASSWORD.to_owned(),
    })
    .unwrap();
    (client, log)
}

fn lines(log: &Log) -> Vec<String> {
    log.lock().unwrap().iter().map(|s| s.line.clone()).collect()
}

fn bodies(log: &Log) -> Vec<Value> {
    log.lock()
        .unwrap()
        .iter()
        .map(|s| serde_json::from_str(&s.body).unwrap_or(Value::Null))
        .collect()
}

// -------------------------------------------------------- manager routes

/// A base URL is a setting somebody types, so it arrives with the trailing
/// slash a browser would have added — and every path in this client starts with
/// one of its own. Left unstripped, every request in the app goes to `//api/…`.
#[tokio::test]
async fn a_typed_base_url_keeps_its_trailing_slash_out_of_every_path() {
    let (client, log) = stub(Mode::Contract).await;
    let health = client.health().await.unwrap();
    assert_eq!(lines(&log), ["GET /api/health"]);
    assert_eq!(health["ok"], json!(true));
}

/// A URL that is only whitespace is not a server, and building a client from
/// one would turn every later call into a confusing transport error instead of
/// the one thing the settings screen can act on.
#[test]
fn a_blank_base_url_is_refused_at_construction() {
    match CodeClient::new(&CodeConfig {
        base_url: "   \n".to_owned(),
        password: "x".to_owned(),
    }) {
        Err(CodeError::Other(msg)) => assert_eq!(msg, "code server URL is empty"),
        other => panic!("expected the empty-URL refusal, got {other:?}"),
    }
}

/// The allowlist's flags decide what the new-chat screen offers: an `edit_only`
/// repo gets no push, and losing a flag in the decode silently widens what the
/// agent is allowed to do with somebody's repository.
#[tokio::test]
async fn the_repo_allowlist_decodes_with_every_flag_it_carries() {
    let (client, log) = stub(Mode::Contract).await;
    let repos = client.repos().await.unwrap();
    assert_eq!(lines(&log), ["GET /api/repos"]);
    assert_eq!(repos.len(), 2);
    assert_eq!(repos[0].name, "notes");
    assert_eq!(repos[0].url, "git@github.com:me/notes.git");
    assert!(repos[0].edit_only);
    assert!(repos[0].allow_push);
    assert!(!repos[0].public_throwaway);
    assert_eq!(
        repos[1].url, "",
        "a repo the manager sent nothing but a name for is still a repo"
    );
    assert!(!repos[1].allow_push, "an absent flag is not a granted one");
}

/// The repo name goes in the path. It comes from the owner's own allowlist, so
/// it is trusted — but a space in one builds a request line with three tokens,
/// which the gateway answers 400 rather than routing.
#[tokio::test]
async fn a_repo_name_reaches_the_wire_percent_encoded() {
    let (client, log) = stub(Mode::Contract).await;
    let branches = client.branches("shopping list").await.unwrap();
    assert_eq!(
        lines(&log),
        ["GET /api/repos/shopping%20list/branches"],
        "an unencoded space would make this request line unparseable"
    );
    assert_eq!(branches.default_name(), Some("main"));
    assert_eq!(branches.names(), ["main", "wip"]);
    assert!(
        branches.truncated,
        "the picker says so above the rows; losing the flag makes a short list look complete"
    );
}

/// The index is what the chat list draws from, and `status` is what decides
/// whether a row is shown as awake.
#[tokio::test]
async fn the_chat_index_decodes_with_its_status_and_model() {
    let (client, log) = stub(Mode::Contract).await;
    let chats = client.chats().await.unwrap();
    assert_eq!(lines(&log), ["GET /api/chats"]);
    let [running, stopped] = chats.as_slice() else {
        panic!("expected two chats, got {chats:?}")
    };
    assert_eq!(running.id, CHAT);
    assert_eq!(running.title, "Tighten the quickstart");
    assert_eq!(running.branch, "agent/notes-9f2c1a");
    assert_eq!(running.base, "main");
    assert!(running.is_running());
    assert_eq!(running.model.as_deref(), Some("opencode/deepseek-v4"));
    assert!((running.last_active - 1_756_000_000.0).abs() < f64::EPSILON);

    assert!(!stopped.is_running());
    assert_eq!(stopped.model, None);
    assert_eq!(
        stopped.base, "",
        "a chat made before the base picker existed names no base"
    );

    let stat = running.stat.expect("a pushed branch is measured");
    assert_eq!(stat.ahead, Some(3));
    assert_eq!(stat.behind, Some(7));
    assert_eq!(stat.files, Some(2));
    assert_eq!(stat.diffstat(), Some((23, 2)));
    assert!(!stat.truncated);
    assert_eq!(
        stopped.stat, None,
        "a branch that was never pushed 404s the compare, and `0` there would \
         be the claim that it changed nothing"
    );
}

/// The three optional halves of a new chat. A model or a base sent as `""`
/// would be a model and a branch the manager goes looking for and does not
/// find, so nothing chosen means nothing sent.
#[tokio::test]
async fn creating_a_chat_sends_only_the_fields_that_were_chosen() {
    let (client, log) = stub(Mode::Contract).await;
    let made = client
        .create_chat(
            "notes",
            "tighten it",
            Some("opencode/deepseek-v4"),
            Some("dev"),
        )
        .await
        .unwrap();
    assert_eq!(made.id, "made-1");

    client
        .create_chat("notes", "tighten it", None, Some(""))
        .await
        .unwrap();

    assert_eq!(lines(&log), ["POST /api/chats", "POST /api/chats"]);
    let sent = bodies(&log);
    assert_eq!(
        sent[0],
        json!({
            "repo": "notes", "task": "tighten it",
            "model": "opencode/deepseek-v4", "base": "dev"
        })
    );
    assert_eq!(
        sent[1],
        json!({"repo": "notes", "task": "tighten it"}),
        "an empty base is a branch name the manager would go looking for"
    );
}

/// A wake that worked has nothing to report, and the manager says so with a
/// 204. Reading a body that is not there must not turn a success into an error.
#[tokio::test]
async fn a_wake_answered_with_no_content_still_succeeds() {
    let (client, log) = stub(Mode::Contract).await;
    client.wake_chat(CHAT).await.unwrap();
    client.stop_chat(CHAT).await.unwrap();
    assert_eq!(
        lines(&log),
        [
            "POST /api/chats/notes-9f2c1a/wake",
            "POST /api/chats/notes-9f2c1a/stop"
        ]
    );
}

#[tokio::test]
async fn waking_a_chat_the_manager_does_not_know_is_a_404() {
    let (client, _log) = stub(Mode::Contract).await;
    match client.wake_chat("ghost").await {
        Err(e @ CodeError::Status { status: 404, .. }) => assert_eq!(e.message(), "unknown chat"),
        other => panic!("expected 404, got {other:?}"),
    }
}

/// `purge` is the difference between "this conversation is over" and "the work
/// is gone". It rides the query string, so dropping it fails silently: the
/// delete still succeeds and the workspace it was meant to discard survives.
#[tokio::test]
async fn delete_chat_adds_purge_query_only_when_requested() {
    let (client, log) = stub(Mode::Contract).await;
    client.delete_chat(CHAT, true).await.unwrap();
    client.delete_chat(CHAT, false).await.unwrap();
    assert_eq!(
        lines(&log),
        [
            "DELETE /api/chats/notes-9f2c1a?purge=1",
            "DELETE /api/chats/notes-9f2c1a"
        ]
    );
}

// ------------------------------------------------------- per-chat routes

/// One entry this client cannot read is one file missing from the review
/// screen; a whole-array decode would make it "no changes", which is the same
/// thing the screen says when the agent has done nothing.
#[tokio::test]
async fn the_diff_drops_a_bad_entry_rather_than_the_whole_answer() {
    let (client, log) = stub(Mode::Contract).await;
    let files = client.diff(CHAT, "ses_1").await.unwrap();
    assert_eq!(lines(&log), ["GET /chat/notes-9f2c1a/session/ses_1/diff"]);
    let [edited, image, gone] = files.as_slice() else {
        panic!("expected three files, got {files:?}")
    };
    assert_eq!(
        edited.file, "src/lib.rs",
        "upstream names the field `file` and the mock names it `path`"
    );
    assert_eq!(edited.status, FileStatus::Modified);
    assert_eq!(edited.additions, 1);
    assert!(!edited.is_binary());

    assert_eq!(image.status, FileStatus::Added);
    assert!(
        image.is_binary(),
        "no patch is how the server says a file has no text to show"
    );
    assert_eq!(gone.status, FileStatus::Deleted);
    assert_eq!(gone.deletions, 1);
}

/// A refusal's body goes into a toast. The whole of a server's stack trace does
/// not fit in one, so the client keeps a readable prefix and no more.
#[tokio::test]
async fn a_long_refusal_body_is_cut_to_something_showable() {
    let (client, _log) = stub(Mode::Contract).await;
    match client.diff(CHAT, "loud").await {
        Err(CodeError::Status { status: 500, body }) => {
            assert_eq!(body.chars().count(), 300);
            assert!(body.starts_with(r#"{"error":"xxx"#));
        }
        other => panic!("expected a truncated 500, got {other:?}"),
    }
}

// ---------------------------------------------------------------- events

async fn next_event(rx: &mut tokio::sync::mpsc::Receiver<CodeEvent>) -> CodeEvent {
    tokio::time::timeout(Duration::from_secs(10), rx.recv())
        .await
        .expect("the event stream went silent")
        .expect("the channel closed before the disconnect arrived")
}

// ------------------------------------------------- a gateway talking nonsense

/// Required lists reject an unsupported envelope. Optional metadata and
/// partial aggregates retain their documented fallbacks.
#[tokio::test]
async fn a_gateway_talking_nonsense_degrades_route_by_route() {
    let (client, _log) = stub(Mode::Garbled).await;

    assert!(client.repos().await.is_err());
    assert!(client.chats().await.is_err());
    // An empty map and not an error, unlike the pending-ask aggregate beside
    // it: the caller MERGES this one into what it already holds, so a body the
    // client cannot read costs the board nothing it had.
    assert!(client.all_pulls().await.unwrap().is_empty());
    assert!(client.sessions(CHAT).await.is_err());
    assert!(client.messages(CHAT, "ses_1").await.is_err());
    assert!(client.diff(CHAT, "ses_1").await.is_err());
    assert!(client.permissions(CHAT).await.is_err());
    assert!(client.agents(CHAT).await.is_err());
    assert!(client.models(CHAT).await.unwrap().is_empty());
    assert_eq!(client.default_model(CHAT).await.unwrap(), None);

    assert!(client.branches("notes").await.is_err());
    assert!(client.pulls(CHAT).await.is_err());

    // A merge that did not report itself as merged is not one the app repaints
    // a row from.
    let outcome = client.merge_pull(CHAT, 12).await.unwrap();
    assert!(!outcome.merged);
    assert_eq!(outcome.sha, "");

    match client.create_chat("notes", "go", None, None).await {
        Err(CodeError::Other(msg)) => assert!(
            msg.starts_with("bad chat payload:"),
            "a chat that may not exist must not be handed back as one: {msg}"
        ),
        other => panic!("expected a refusal, got {other:?}"),
    }
    match client.create_session(CHAT).await {
        Err(CodeError::Other(msg)) => assert!(
            msg.starts_with("bad session payload:"),
            "a session id nobody sent cannot be prompted: {msg}"
        ),
        other => panic!("expected a refusal, got {other:?}"),
    }
    match client.pending_permissions().await {
        Err(CodeError::Other(msg)) => assert!(
            msg.starts_with("bad permission aggregate:"),
            "an unreadable aggregate must not read as `nothing is waiting on you`: {msg}"
        ),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

/// The debug line is what ends up in a log when a connection fails. The
/// derived form would print the gateway password into it verbatim.
#[tokio::test]
async fn the_clients_debug_line_carries_no_password() {
    let (client, _log) = stub(Mode::Contract).await;
    let shown = format!("{client:?}");
    assert!(
        !shown.contains(PASSWORD),
        "the gateway password must never reach a log line: {shown}"
    );
    assert!(shown.contains("<redacted>"));
    assert!(
        shown.contains("http://127.0.0.1:"),
        "the base URL is the half worth logging: {shown}"
    );
}

/// A chat id the manager does not know is a 404 on the manager's own routes,
/// and this client hands the status through rather than flattening it into a
/// generic failure — the app tells those two apart.
#[tokio::test]
async fn an_unrouted_request_keeps_its_status_and_sentence() {
    let (client, _log) = stub(Mode::Contract).await;
    match client.sessions("ghost").await {
        Err(e @ CodeError::Status { status: 404, .. }) => {
            assert_eq!(e.message(), "no route: GET /chat/ghost/session");
        }
        other => panic!("expected a 404, got {other:?}"),
    }
}

/// A gateway that is not there at all is a transport failure, not a status —
/// and it has to be, because there is no status to report.
#[tokio::test]
async fn an_unreachable_gateway_is_a_transport_error() {
    let client = CodeClient::new(&CodeConfig {
        // Port 1 on the loopback: nothing binds it, so the connect is refused
        // rather than left hanging.
        base_url: "http://127.0.0.1:1".to_owned(),
        password: PASSWORD.to_owned(),
    })
    .unwrap();
    match client.health().await {
        Err(CodeError::Http(e)) => assert!(
            e.is_connect() || e.is_request(),
            "a refused connection, not a status: {e}"
        ),
        other => panic!("expected a transport error, got {other:?}"),
    }
}

/// Every route, against a gateway that is not there.
///
/// A transport failure cannot establish that a list is empty.
#[tokio::test]
async fn every_route_reports_an_unreachable_gateway_rather_than_an_empty_answer() {
    // Port 1 on the loopback: nothing binds it, so the connect is refused at
    // once rather than left to time out.
    let client = CodeClient::new(&CodeConfig {
        base_url: "http://127.0.0.1:1".to_owned(),
        password: PASSWORD.to_owned(),
    })
    .unwrap();

    macro_rules! dead {
        ($label:literal, $call:expr) => {
            match $call.await {
                Err(CodeError::Http(_)) => {}
                Err(other) => panic!("{} reported {other:?}, not a transport failure", $label),
                Ok(value) => panic!(
                    "{} answered {value:?} from a gateway that is not there",
                    $label
                ),
            }
        };
    }

    dead!("health", client.health());
    dead!("repos", client.repos());
    dead!("branches", client.branches("notes"));
    dead!("chats", client.chats());
    dead!("pending_permissions", client.pending_permissions());
    dead!("create_chat", client.create_chat("notes", "go", None, None));
    dead!("wake_chat", client.wake_chat(CHAT));
    dead!("stop_chat", client.stop_chat(CHAT));
    dead!("delete_chat", client.delete_chat(CHAT, false));
    dead!("pulls", client.pulls(CHAT));
    dead!("all_pulls", client.all_pulls());
    dead!("merge_pull", client.merge_pull(CHAT, 12));
    dead!("default_model", client.default_model(CHAT));
    dead!("sessions", client.sessions(CHAT));
    dead!("models", client.models(CHAT));
    dead!("agents", client.agents(CHAT));
    dead!("create_session", client.create_session(CHAT));
    dead!("messages", client.messages(CHAT, "ses_1"));
    dead!(
        "prompt_async",
        client.prompt_async(CHAT, "ses_1", &[PromptPart::text("hi")], None, None, None)
    );
    dead!("abort", client.abort(CHAT, "ses_1"));
    dead!("diff", client.diff(CHAT, "ses_1"));
    dead!("permissions", client.permissions(CHAT));
    dead!(
        "reply_permission",
        client.reply_permission(CHAT, "ses_1", "per_1", "once")
    );

    // The stream has no return value to fail with, so it says the same thing
    // on the channel — and it has to say it, or the caller waits forever on a
    // socket that was never opened.
    let mut rx = client.events(CHAT);
    match next_event(&mut rx).await {
        CodeEvent::Disconnected { reason } => assert!(
            !reason.is_empty() && reason != "stream ended",
            "a stream that never opened must not look like one that ran and finished: {reason:?}"
        ),
        other => panic!("expected a disconnect, got {other:?}"),
    }
}

/// `ChatMeta` is public and constructed by the app's own tests as well as by
/// the wire, so its defaults are part of the contract.
#[test]
fn a_chat_is_running_only_when_the_manager_says_the_word() {
    for (status, running) in [
        ("running", true),
        ("stopped", false),
        ("absent", false),
        ("", false),
    ] {
        let chat: ChatMeta = serde_json::from_value(json!({"id": "c", "status": status})).unwrap();
        assert_eq!(
            chat.is_running(),
            running,
            "{status:?} must{} read as awake",
            if running { "" } else { " not" }
        );
    }
}

#[tokio::test]
async fn blank_targets_never_reach_the_gateway() {
    let (client, log) = stub(Mode::Contract).await;
    for (chat_id, session_id) in [(CHAT, ""), (CHAT, "  "), (" ", "ses_1")] {
        assert!(client
            .prompt_async(
                chat_id,
                session_id,
                &[PromptPart::text("hi")],
                None,
                None,
                None
            )
            .await
            .is_err());
        assert!(client.abort(chat_id, session_id).await.is_err());
        assert!(client.messages(chat_id, session_id).await.is_err());
        assert!(client.diff(chat_id, session_id).await.is_err());
        assert!(client
            .reply_permission(chat_id, session_id, "ask", "once")
            .await
            .is_err());
    }
    assert!(client.create_session(" ").await.is_err());
    assert!(client
        .reply_permission(CHAT, "ses_1", " ", "once")
        .await
        .is_err());
    assert!(lines(&log).is_empty());
}

#[tokio::test]
async fn pull_aggregate_omits_malformed_lists_and_keeps_explicit_empty_lists() {
    let (client, _) = stub(Mode::Raw(
        r#"{"pulls":{"one":{},"two":[],"three":[{"number":"bad"},{"number":7}]}}"#,
    ))
    .await;
    let pulls = client.all_pulls().await.unwrap();
    assert!(!pulls.contains_key("one"));
    assert!(pulls["two"].is_empty());
    assert_eq!(pulls["three"].len(), 1);
    assert_eq!(pulls["three"][0].number, 7);
}
