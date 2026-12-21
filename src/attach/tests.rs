use super::{
    accept, adopt_sent, base64_len_to_bytes, code_parts, display_name, format_bytes,
    from_content_block, from_part, goose_blocks, new_code_composer, picker_js, reading_for,
    refusal, refusal_summary, restore_thumbnails, restored_note, sent_attachments, thumbnail_index,
    track, AttachTarget, Attachment, ChatItem, PendingAttachment, Picked, PickedRejection,
    MAX_ATTACHMENTS, MAX_FILE_BYTES, MAX_TOTAL_BYTES, THUMB_MAX_CHARS,
};
use goose_acp_client::ContentBlock;
use opencode_client::Part;

fn pending(name: &str, mime: &str, size: u64) -> PendingAttachment {
    PendingAttachment {
        record: Attachment {
            name: name.to_owned(),
            mime: mime.to_owned(),
            size,
            thumb: "THUMB".to_owned(),
        },
        data: "QUJD".to_owned(),
        text: Some("hello".to_owned()),
    }
}

/// WHICH COMPOSER A PICK BELONGS TO IS NOW A QUESTION ABOUT THE SHELL —
/// #281.
///
/// The desktop's Code home creates the session in place, so
/// `CodeScreen::New` is a phone screen there and the composer for a
/// session that does not exist yet is on the plane's ROOT. Both arms run
/// here, which is the whole reason [`new_code_composer`] takes the shell
/// rather than reading it: `cargo test` builds for a desktop target, so
/// the phone's arm has no other check anywhere.
///
/// The row that matters most is the last one. Answering `true` for the
/// phone's Code list would send a pick made in the code CHAT into a tray
/// belonging to nothing — that list has no composer on it at all.
///
/// REPRODUCED: drop the `Shell` match and both shells take the desktop's
/// answer; the last assertion fails.
#[test]
fn the_new_session_tray_belongs_to_whichever_composer_this_shell_puts_it_on() {
    use crate::code::CodeScreen;
    use crate::shell::Shell;
    use crate::state::Tab;

    for shell in [Shell::Mobile, Shell::Desktop] {
        assert!(
            new_code_composer(shell, CodeScreen::New, Tab::Code),
            "{shell:?}: the new-session screen is the new-session composer \
             on both shells — the phone reaches it from two places"
        );
        assert!(
            !new_code_composer(shell, CodeScreen::Chat, Tab::Code),
            "{shell:?}: a pick made in an open code chat belongs to that \
             chat, not to a session about to exist"
        );
        assert!(
            !new_code_composer(shell, CodeScreen::List, Tab::Home),
            "{shell:?}: the Code plane is not even on screen"
        );
    }
    assert!(
        new_code_composer(Shell::Desktop, CodeScreen::List, Tab::Code),
        "the desktop's Code home is where its new-session composer lives \
         now, and a photo picked there would otherwise land in whichever \
         chat was last open"
    );
    assert!(
        !new_code_composer(Shell::Mobile, CodeScreen::List, Tab::Code),
        "the phone's Code list has no composer on it, so this would be \
         naming a tray for a screen that cannot fill one"
    );
}

/// The limits the browser enforces are the limits the messages quote, and
/// they get there by substitution — a token that stops matching would
/// otherwise ship as a `ReferenceError` inside a listener nobody watches.
#[test]
fn the_picker_script_carries_no_unfilled_placeholders() {
    let js = picker_js();
    assert!(
        !js.replace("__attachWired", "").contains("__"),
        "a __TOKEN__ in PICK_FILES was not substituted"
    );
    assert!(js.contains(&MAX_FILE_BYTES.to_string()));
}

/// Every cap reaches the browser, and every one that reaches it is used.
///
/// A pick is read, downscaled, base64'd and JSON-encoded twice before it
/// crosses the bridge, so a cap the script does not know is a cap paid for
/// in full and then refused on this side: six files at the per-file limit
/// is a 24 MB crossing — 56 MB for text, which travels decoded as well —
/// to enforce an 8 MB rule.
#[test]
fn the_picker_script_enforces_every_cap_and_not_just_the_per_file_one() {
    let js = picker_js();
    for (name, value) in [
        ("MAX_FILES", MAX_ATTACHMENTS.to_string()),
        ("MAX_TOTAL", MAX_TOTAL_BYTES.to_string()),
    ] {
        assert!(
            js.contains(&format!("{name} = {value}")),
            "{name} never reaches the browser"
        );
        // Declared is not enforced: it has to be read somewhere too.
        assert!(
            js.matches(name).count() > 1,
            "{name} is declared and never used"
        );
    }
}

/// A cap refused in the browser has to read exactly like the same cap
/// refused by the tray. They are one rule enforced twice, and a reason
/// name the Rust side does not know falls through to the raw string —
/// "notes.md — too-many".
#[test]
fn a_cap_refused_in_the_browser_reads_like_one_refused_by_the_tray() {
    let browser = |reason: &str| {
        refusal(&PickedRejection {
            name: "notes.md".to_owned(),
            reason: reason.to_owned(),
            ..PickedRejection::default()
        })
    };

    let mut full: Vec<PendingAttachment> = (0..MAX_ATTACHMENTS)
        .map(|i| pending(&format!("f{i}.txt"), "text/plain", 10))
        .collect();
    let tray = accept(&mut full, vec![pending("notes.md", "text/plain", 10)]);
    assert_eq!(tray, [browser("too-many")]);

    let mut heavy = vec![pending("big.pdf", "application/pdf", MAX_TOTAL_BYTES - 10)];
    let tray = accept(&mut heavy, vec![pending("notes.md", "text/plain", 100)]);
    assert_eq!(tray, [browser("too-heavy")]);

    assert!(
        !browser("too-many").contains("too-many"),
        "the reason name leaked into the toast"
    );
}

/// Two picks can be in flight at once — the change handler awaits every
/// file, and nothing stops a second tap while it does — so a result has
/// to end its own read and no other.
#[test]
fn one_pick_finishing_does_not_cancel_another_that_is_still_reading() {
    let mut picks = Vec::new();
    track(&mut picks, 1, AttachTarget::Code, "chat-1", Some(5));
    track(&mut picks, 2, AttachTarget::Goose, "sess-1", Some(1));
    assert_eq!(reading_for(&picks, AttachTarget::Goose, "sess-1"), 1);

    track(&mut picks, 1, AttachTarget::Code, "chat-1", None);
    assert_eq!(reading_for(&picks, AttachTarget::Code, "chat-1"), 0);
    assert_eq!(
        reading_for(&picks, AttachTarget::Goose, "sess-1"),
        1,
        "the other composer went quiet for the rest of its read"
    );
}

/// And a read belongs to the conversation it was started in, not just to
/// the composer: walking into another session empties that tray, and a
/// pick still running would land in it.
#[test]
fn a_read_is_only_announced_in_the_conversation_it_was_started_in() {
    let mut picks = Vec::new();
    track(&mut picks, 1, AttachTarget::Goose, "sess-a", Some(3));
    assert_eq!(reading_for(&picks, AttachTarget::Goose, "sess-b"), 0);
    assert_eq!(reading_for(&picks, AttachTarget::Code, "sess-a"), 0);

    // Two picks in one composer are one honest count, not the second
    // hiding the first.
    track(&mut picks, 2, AttachTarget::Goose, "sess-a", Some(2));
    assert_eq!(reading_for(&picks, AttachTarget::Goose, "sess-a"), 5);

    // A pick of nothing opens no row, so nothing is left to close.
    track(&mut picks, 3, AttachTarget::Goose, "sess-a", Some(0));
    assert_eq!(picks.len(), 2);
}

/// The contract with `PICK_FILES`, captured from a real run of it against
/// a photo, a markdown file, a video and an oversized PDF. Rename a key on
/// either side and this is what says so.
#[test]
fn a_picked_payload_decodes_the_way_the_script_writes_it() {
    // Doubled hashes: the markdown heading in the fixture is a literal
    // `"#`, which closes an r#"…"# string.
    let raw = r##"{"pick":7,"target":"code","conversation":"chat-1",
            "files":[
              {"name":"IMG_0042.jpg","mime":"image/jpeg","data":"QUJDRA==","thumb":"QUJD","text":null},
              {"name":"notes.md","mime":"text/markdown","data":"QUJD","thumb":"","text":"# notes"}],
            "rejected":[
              {"name":"clip.mov","reason":"unsupported","mime":"video/quicktime"},
              {"name":"huge.pdf","reason":"too-big","bytes":5000009}]}"##;
    let msg: Picked = serde_json::from_str(raw).unwrap();
    assert_eq!(msg.target, "code");
    assert_eq!(msg.reading, None);
    // Which pick, and which chat it was made in. Without the second, a
    // result lands in whatever conversation is open when it arrives.
    assert_eq!(msg.pick, 7);
    assert_eq!(msg.conversation, "chat-1");

    let picked: Vec<PendingAttachment> =
        msg.files.into_iter().map(PendingAttachment::from).collect();
    assert_eq!(picked[0].record.size, 4, "size comes from the payload");
    assert_eq!(picked[0].record.thumb, "QUJD");
    assert_eq!(picked[1].text.as_deref(), Some("# notes"));

    let refused: Vec<String> = msg.rejected.iter().map(refusal).collect();
    assert!(
        refused[0].contains("video/quicktime"),
        "got: {}",
        refused[0]
    );
    assert!(refused[1].contains("5.0 MB"), "got: {}", refused[1]);
}

#[test]
fn base64_length_gives_the_byte_count_back() {
    assert_eq!(base64_len_to_bytes("QUJD"), 3); // "ABC"
    assert_eq!(base64_len_to_bytes("QUJDRA=="), 4); // "ABCD"
    assert_eq!(base64_len_to_bytes(""), 0);
}

#[test]
fn sizes_read_the_way_the_phone_writes_them() {
    assert_eq!(format_bytes(512), "512 B");
    assert_eq!(format_bytes(4_096), "4 kB");
    assert_eq!(format_bytes(4_000_000), "4.0 MB");
}

/// The caps that depend on what is already in the tray are this side's to
/// enforce, and every refusal has to name the file it is about.
#[test]
fn the_tray_fills_up_and_says_what_it_turned_away() {
    let mut tray = Vec::new();
    let picked: Vec<PendingAttachment> = (0..MAX_ATTACHMENTS + 2)
        .map(|i| pending(&format!("f{i}.txt"), "text/plain", 10))
        .collect();
    let refused = accept(&mut tray, picked);
    assert_eq!(tray.len(), MAX_ATTACHMENTS);
    assert_eq!(refused.len(), 2);
    assert!(refused[0].starts_with("f6.txt —"), "got: {}", refused[0]);
}

#[test]
fn a_message_that_would_be_too_heavy_altogether_is_refused_by_name() {
    let mut tray = vec![pending("big.pdf", "application/pdf", MAX_TOTAL_BYTES - 10)];
    let refused = accept(&mut tray, vec![pending("more.pdf", "application/pdf", 100)]);
    assert_eq!(tray.len(), 1, "the second file must not be taken");
    assert_eq!(
        refused,
        ["more.pdf — one message carries at most 8.0 MB in total"]
    );
}

#[test]
fn image_failure_stage_is_bounded_and_kept_out_of_the_toast() {
    for (stage, label) in [
        ("file-access", "FileAccess"),
        ("file-read", "FileRead"),
        ("read-abort", "ReadAbort"),
        ("read-throw", "ReadThrow"),
        ("read-denied", "ReadDenied"),
        ("read-missing", "ReadMissing"),
        ("not-readable", "NotReadable"),
        ("read-timeout", "ReadTimeout"),
        ("decode", "Decode"),
        ("decode-timeout", "DecodeTimeout"),
        ("context", "Context"),
        ("draw", "Draw"),
        ("encode", "Encode"),
        ("private path", "Unknown"),
    ] {
        let raw = serde_json::json!({"name": "photo.png", "reason": "unreadable", "stage": stage});
        let rejection: PickedRejection = serde_json::from_value(raw).unwrap();
        assert_eq!(refusal(&rejection), "photo.png could not be read");
        assert_eq!(format!("{:?}", rejection.stage.unwrap()), label);
    }
}

#[test]
fn every_refusal_reason_becomes_something_a_person_can_act_on() {
    let reject = |reason: &str, bytes: u64, mime: &str| {
        refusal(&PickedRejection {
            name: "clip.mov".to_owned(),
            reason: reason.to_owned(),
            bytes,
            mime: mime.to_owned(),
            stage: None,
        })
    };
    assert_eq!(
        reject("too-big", 9_000_000, ""),
        "clip.mov is 9.0 MB — the limit is 4.0 MB a file"
    );
    assert_eq!(
        reject("unsupported", 0, "video/quicktime"),
        "clip.mov is video/quicktime — only images, text files and PDFs can be attached"
    );
    assert_eq!(reject("unreadable", 0, ""), "clip.mov could not be read");
    assert!(reject("unsupported", 0, "").contains("an unrecognised type"));
}

#[test]
fn one_toast_names_the_first_failure_and_counts_the_rest() {
    assert_eq!(refusal_summary(&[]), None);
    assert_eq!(
        refusal_summary(&["a is big".to_owned()]).as_deref(),
        Some("Not attached: a is big")
    );
    assert_eq!(
        refusal_summary(&["a is big".to_owned(), "b too".to_owned(), "c".to_owned()]).as_deref(),
        Some("Not attached: a is big (and 2 more)")
    );
}

/// Each backend gets the encoding it can actually read: an image inline,
/// a text file as text, and anything else as bytes with a name.
#[test]
fn each_kind_is_encoded_the_way_its_backend_takes_it() {
    let files = vec![
        pending("shot.jpg", "image/jpeg", 100),
        pending("notes.md", "text/markdown", 20),
        pending("spec.pdf", "application/pdf", 30),
    ];
    let blocks = goose_blocks("look", &files);
    assert_eq!(
        serde_json::to_value(&blocks).unwrap(),
        serde_json::json!([
            {"type": "text", "text": "look"},
            {"type": "image", "data": "QUJD", "mimeType": "image/jpeg"},
            {"type": "resource", "resource": {
                "uri": "attachment:notes.md", "mimeType": "text/markdown", "text": "hello"}},
            {"type": "resource", "resource": {
                "uri": "attachment:spec.pdf", "mimeType": "application/pdf", "blob": "QUJD"}},
        ])
    );

    assert_eq!(
        serde_json::to_value(code_parts("look", &files)).unwrap(),
        serde_json::json!([
            {"type": "text", "text": "look"},
            {"type": "file", "mime": "image/jpeg", "filename": "shot.jpg",
             "url": "data:image/jpeg;base64,QUJD"},
            {"type": "file", "mime": "text/plain", "filename": "notes.md",
             "url": "data:text/plain;base64,QUJD"},
            {"type": "file", "mime": "application/pdf", "filename": "spec.pdf",
             "url": "data:application/pdf;base64,QUJD"},
        ])
    );
}

/// A message can be attachments alone, and an empty text block is not a
/// message — ACP would carry a blank turn and `OpenCode` records one.
#[test]
fn attachments_alone_send_no_empty_text_block() {
    let files = vec![pending("shot.jpg", "image/jpeg", 100)];
    assert_eq!(goose_blocks("", &files).len(), 1);
    assert_eq!(code_parts("", &files).len(), 1);
}

/// Anything replayed at full size is a payload, not a thumbnail: keeping
/// it would put the bytes back into the structure the chat clones on
/// every keystroke.
#[test]
fn a_replayed_payload_is_only_kept_when_it_is_thumbnail_sized() {
    let small = ContentBlock::image("Q".repeat(100), "image/jpeg");
    assert_eq!(from_content_block(&small).thumb.len(), 100);

    let big = ContentBlock::image("Q".repeat(THUMB_MAX_CHARS + 1), "image/jpeg");
    let record = from_content_block(&big);
    assert!(record.thumb.is_empty(), "a full-size image is not a thumb");
    assert!(record.size > 0, "but it still reports what it weighs");
}

#[test]
fn a_replayed_resource_keeps_its_name_and_type() {
    let block = ContentBlock::resource_text("attachment:notes.md", "text/markdown", "hello");
    let record = from_content_block(&block);
    assert_eq!(record.name, "notes.md");
    assert_eq!(record.mime, "text/markdown");
    assert_eq!(record.size, 5);
    assert_eq!(display_name("data:image/png;base64,QQ=="), "Attachment");
    assert_eq!(display_name("file:///a/b/c.png"), "c.png");
}

#[test]
fn an_opencode_file_part_becomes_an_attachment() {
    let part = Part {
        kind: "file".to_owned(),
        mime: Some("image/jpeg".to_owned()),
        filename: Some("IMG_0042.jpg".to_owned()),
        url: Some("data:image/jpeg;base64,QUJD".to_owned()),
        ..Part::default()
    };
    let record = from_part(&part);
    assert_eq!(record.name, "IMG_0042.jpg");
    assert_eq!(record.size, 3);
    assert_eq!(record.thumb, "QUJD");
}

/// Two photos taken with the camera are both called `image.jpg`, so the
/// name alone cannot decide which thumbnail belongs to which.
#[test]
fn thumbnails_survive_a_history_reload_without_being_swapped() {
    let attachment = |size: u64, thumb: &str| Attachment {
        name: "image.jpg".to_owned(),
        mime: "image/jpeg".to_owned(),
        size,
        thumb: thumb.to_owned(),
    };
    let before = vec![ChatItem::User {
        text: "these two".to_owned(),
        attachments: vec![attachment(100, "FIRST"), attachment(200, "SECOND")],
    }];
    let index = thumbnail_index(&before);

    let mut after = vec![ChatItem::User {
        text: "these two".to_owned(),
        attachments: vec![attachment(200, ""), attachment(100, "")],
    }];
    restore_thumbnails(&index, &mut after);
    let ChatItem::User { attachments, .. } = &after[0] else {
        unreachable!()
    };
    assert_eq!(attachments[0].thumb, "SECOND");
    assert_eq!(attachments[1].thumb, "FIRST");
}

/// goose replays an image as bytes and a mime type and nothing else: no
/// name, and at the size it was sent, which is far too big to keep. The
/// transcript the replay is about to overwrite is the only thing left
/// that knows what the photo was called and what it looked like.
#[test]
fn a_replayed_photo_takes_back_the_name_and_picture_it_was_sent_with() {
    let photo = |name: &str, thumb: &str| Attachment {
        name: name.to_owned(),
        mime: "image/jpeg".to_owned(),
        // Two photos of exactly the same weight: the hard case, because
        // the weight is half of all the replay gives us to match on.
        size: 18_003,
        thumb: thumb.to_owned(),
    };
    let before = vec![ChatItem::User {
        text: "these two, and the spec".to_owned(),
        attachments: vec![
            photo("IMG_0042.jpg", "FIRST"),
            photo("IMG_0043.jpg", "SECOND"),
            Attachment {
                name: "spec.pdf".to_owned(),
                mime: "application/pdf".to_owned(),
                size: 18_003,
                thumb: String::new(),
            },
        ],
    }];
    let mut sent = sent_attachments(&before);
    assert_eq!(
        sent.len(),
        2,
        "a resource replays with its uri, so it needs no help"
    );

    let block = ContentBlock::image("Q".repeat(THUMB_MAX_CHARS + 4), "image/jpeg");
    let mut first = from_content_block(&block);
    assert_eq!(first.name, "Image", "which is all the replay itself knows");
    assert!(first.thumb.is_empty());

    adopt_sent(&mut sent, &mut first);
    assert_eq!(first.name, "IMG_0042.jpg");
    assert_eq!(first.thumb, "FIRST");

    let mut second = from_content_block(&block);
    adopt_sent(&mut sent, &mut second);
    assert_eq!(
        second.thumb, "SECOND",
        "a match is consumed, so the second photo is not given the first's"
    );
}

/// A send that fails on the wire has to say two things at once — why, and
/// what became of the files it was carrying. Two toasts would be one:
/// there is a single slot and the second erases the first.
#[test]
fn a_failed_send_says_what_became_of_its_attachments() {
    assert_eq!(restored_note(0, 0), "", "a message with no files says less");
    assert_eq!(
        restored_note(2, 2),
        " — its attachments are back in the composer"
    );
    assert_eq!(
        restored_note(1, 3),
        " — 1 of 3 attachments are back in the composer"
    );
    assert!(
        restored_note(0, 2).contains("not put back"),
        "a full tray keeps what the reader picked since, and says so"
    );
}
