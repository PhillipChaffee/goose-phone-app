use super::render_transcript;
use crate::attach::{restore_thumbnails, Attachment};
use crate::state::ChatItem;
use crate::testkit::render;
use crate::views::session_settings::mode_icon;
use dioxus::prelude::Element;
use std::collections::HashMap;

fn tool(title: &str, status: &str) -> ChatItem {
    ChatItem::Tool {
        id: title.to_owned(),
        title: title.to_owned(),
        kind: "read".to_owned(),
        status: status.to_owned(),
        output: String::new(),
        contents: Vec::new(),
    }
}

fn photo(size: u64, thumb: &str) -> Attachment {
    Attachment {
        name: "camera.jpg".to_owned(),
        mime: "image/jpeg".to_owned(),
        size,
        thumb: thumb.to_owned(),
    }
}

fn answer(text: &str) -> ChatItem {
    ChatItem::Assistant {
        message_id: None,
        text: text.to_owned(),
    }
}

fn mixed_transcript() -> Element {
    let mut items = [
        ChatItem::User {
            text: "photos first".to_owned(),
            attachments: vec![photo(7, "a2VwdA=="), photo(8, ""), photo(9, "")],
        },
        tool("single", "completed"),
        answer("first answer"),
        tool("pair A", "completed"),
        tool("pair B", "completed"),
        answer("next answer"),
        tool("open A", "completed"),
        tool("open B", "completed"),
        tool("waiting", "pending"),
        tool("broken", "failed"),
        tool("last", "completed"),
    ];
    let thumbs = HashMap::from([
        (("camera.jpg".to_owned(), 7), "c3RhbGU=".to_owned()),
        (("camera.jpg".to_owned(), 8), "bWF0Y2g=".to_owned()),
    ]);
    restore_thumbnails(&thumbs, &mut items);
    render_transcript(&items, &[(2, 3_600), (6, 7_200)])
}

#[test]
fn adjacent_completed_tools_only() {
    let html = render(mixed_transcript);
    let groups: Vec<_> = html
        .split(r#"<details class="tool-run">"#)
        .skip(1)
        .map(|group| group.split("</details>").next().unwrap_or_default())
        .collect();
    let collapsed_lengths: Vec<_> = groups
        .iter()
        .map(|group| group.matches(r#"class="tool status-"#).count())
        .collect();
    assert_eq!(collapsed_lengths, [2], "{html}");
    assert!(groups[0].contains("pair A") && groups[0].contains("pair B"));
    for label in ["Queued", "Failed"] {
        let status = format!(r#"class="tool-status">{label}</span>"#);
        assert!(
            html.contains(&status) && !groups[0].contains(&status),
            "{html}"
        );
    }

    let mut rest = Some(html.as_str());
    for label in [
        "photos first",
        "single",
        "01:00",
        "first answer",
        "pair A",
        "pair B",
        "next answer",
        "02:00",
        "open A",
        "open B",
        "waiting",
        "broken",
        "last",
    ] {
        rest = rest.and_then(|part| part.split_once(label).map(|(_, after)| after));
        assert!(rest.is_some(), "missing or out of order: {label} in {html}");
    }
    assert_eq!(html.matches("data:image/jpeg;base64,a2VwdA==").count(), 1);
    assert_eq!(html.matches("data:image/jpeg;base64,bWF0Y2g=").count(), 1);
    assert!(!html.contains("c3RhbGU="));
    assert_eq!(html.matches(r#"class="attach-file""#).count(), 1);
    assert_eq!(mode_icon("PLAN-chat"), "list");
    assert_eq!(mode_icon("unknown"), "bolt");
}
