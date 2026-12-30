//! Drive the mounted composer and inspect only the request recorded on loopback.
#![expect(
    clippy::expect_used,
    reason = "a malformed picker fixture or missing wire field invalidates the scenario"
)]

use crate::support::Journey;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde_json::{json, Value};

#[derive(Clone, Copy)]
pub(super) enum Destination {
    Goose(&'static str),
    Code(&'static str),
}

impl Destination {
    fn send(self, app: &mut Journey) -> Vec<Value> {
        let route = match self {
            Self::Goose(_) => "session/prompt",
            Self::Code(route) => route,
        };
        let mut prompt = app.hold(route);
        app.tap("", "Send");
        app.received(&mut prompt);
        prompt.release();
        let mut calls = app.calls(route);
        assert_eq!(calls.len(), 1);
        let mut body = calls.remove(0);
        let parts = match self {
            Self::Goose(session_id) => {
                assert_eq!(body["sessionId"], session_id);
                &mut body["prompt"]
            }
            Self::Code(_) => {
                let prompts: Vec<_> = app
                    .routes()
                    .into_iter()
                    .filter(|r| r.contains("/prompt_async"))
                    .collect();
                assert_eq!(prompts, [route]);
                &mut body["parts"]
            }
        };
        std::mem::take(parts.as_array_mut().expect("prompt parts"))
    }

    pub(super) fn check_late_pick(self, mut app: Journey, late: &str) {
        app.finish_pick(late);
        assert!(!app.visible("late.txt"));
        assert!(!app.visible("ready.txt"));
        assert_eq!(app.draft(), "Other chat");
        let parts = self.send(&mut app);
        drop(app);
        assert_eq!(parts[0], json!({"type":"text","text":"Other chat"}));
        let files_in_other_chat = parts.len() - 1;
        assert_eq!(files_in_other_chat, 0);
    }

    fn decoded(self, part: &Value, file: &Value) -> Vec<u8> {
        let name = file["name"].as_str().expect("file name");
        let mime = file["mime"].as_str().expect("file type");
        let data = match self {
            Self::Goose(_) if mime == "image/jpeg" => {
                assert_eq!(part["type"], "image");
                assert_eq!(part["mimeType"], mime);
                part["data"].as_str()
            }
            Self::Goose(_) => {
                assert_eq!(part["type"], "resource");
                let resource = &part["resource"];
                assert_eq!(resource["uri"], format!("attachment:{name}"));
                assert_eq!(resource["mimeType"], mime);
                if mime == "text/markdown" {
                    return resource["text"]
                        .as_str()
                        .expect("inline text")
                        .as_bytes()
                        .to_vec();
                }
                resource["blob"].as_str()
            }
            Self::Code(_) => {
                let wire_mime = if mime == "text/markdown" {
                    "text/plain"
                } else {
                    mime
                };
                assert_eq!(part["type"], "file");
                assert_eq!(part["filename"], name);
                assert_eq!(part["mime"], wire_mime);
                part["url"]
                    .as_str()
                    .and_then(|url| url.strip_prefix(&format!("data:{wire_mime};base64,")))
            }
        };
        STANDARD
            .decode(data.expect("encoded payload"))
            .expect("valid base64")
    }
}

fn pick(app: &mut Journey, files: &[Value], rejected: Value) {
    let mut result = app.begin_pick(files.len());
    result["files"] = json!(files);
    result["rejected"] = rejected;
    app.finish_pick(&result.to_string());
}

fn binary(name: &str, bytes: &[u8]) -> Value {
    json!({"name":name, "mime":"application/pdf", "data":STANDARD.encode(bytes)})
}

fn assert_thumbnails(app: &Journey, images: &[Value], class: &str) {
    for image in images {
        let name = image["name"].as_str().expect("image name");
        let thumb = image["thumb"].as_str().expect("thumbnail");
        assert_ne!(image["data"], thumb);
        assert!(
            app.shows_thumbnail(class, name, thumb),
            "{class} for {name}"
        );
    }
}

pub(super) fn check_limits(open: fn() -> Journey, destination: Destination) {
    let mut app = open();
    // The picker converts camera and screenshot inputs to JPEG. Only the
    // thumbnail belongs in the transcript, including after the tray clears.
    let mut files: Vec<Value> =
        serde_json::from_str(include_str!("../fixtures/attachment-images.json")).expect("JPEGs");
    let text = "# Notes ✓\n";
    files.push(json!({"name":"notes.md", "mime":"text/markdown", "text":text, "data":STANDARD.encode(text)}));
    files.extend([
        binary("a.pdf", &[0, 255]),
        binary("b.pdf", &[1, 2, 3]),
        binary("c.pdf", &[4]),
    ]);
    pick(
        &mut app,
        &files,
        json!([{"name":"media.zip","mime":"application/zip","reason":"unsupported"}]),
    );
    assert!(app.error_text().contains("media.zip is application/zip"));
    assert_thumbnails(&app, &files[..2], "attach-thumb");
    let count = |app: &Journey| {
        files
            .iter()
            .filter(|file| app.visible(file["name"].as_str().expect("name")))
            .count()
    };
    let six = count(&app);
    pick(&mut app, &[binary("seventh.pdf", &[7])], json!([]));
    assert!(app.error_text().contains("seventh.pdf"));
    assert!(!app.visible("seventh.pdf"));
    let accepted_counts = [six, count(&app)];
    assert_eq!(accepted_counts, [6, 6]);
    let parts = destination.send(&mut app);
    assert_eq!(parts.len(), 6);
    for (file, part) in files.iter().zip(&parts) {
        let decoded_bytes = destination.decoded(part, file);
        let fixture_bytes = STANDARD
            .decode(file["data"].as_str().expect("fixture"))
            .expect("base64");
        assert_eq!(decoded_bytes, fixture_bytes);
    }
    assert_thumbnails(&app, &files[..2], "attach-image");
    drop(app);

    let mut app = open();
    // Separate picks force the tray to account for bytes already held.
    let first = vec![0xA5; 4_000_000];
    let second = vec![0x5A; 4_000_000];
    let files = [binary("first.pdf", &first), binary("second.pdf", &second)];
    pick(
        &mut app,
        &[binary("over.bin", &vec![0; 4_000_001])],
        json!([]),
    );
    let error_text = app.error_text();
    assert!(error_text.contains("over.bin"));
    assert!(!app.visible("over.bin"));
    pick(&mut app, &files[..1], json!([]));
    assert!(app.visible("first.pdf"));
    pick(&mut app, &files[1..], json!([]));
    assert!(app.visible("second.pdf"));
    pick(&mut app, &[binary("extra.pdf", &[1])], json!([]));
    assert!(app.error_text().contains("extra.pdf"));
    assert!(!app.visible("extra.pdf"));
    let parts = destination.send(&mut app);
    drop(app);
    assert_eq!(parts.len(), 2);
    let mut accepted_at_total_limit = 0;
    for ((part, file), bytes) in parts.iter().zip(&files).zip([first, second]) {
        let decoded = destination.decoded(part, file);
        assert!(decoded == bytes, "binary payload changed");
        accepted_at_total_limit += decoded.len();
    }
    assert_eq!(accepted_at_total_limit, 8_000_000);
}
