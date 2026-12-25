use crate::state::ChatItem;
use crate::views::sessions::pressing::Mounted;
use dioxus::dioxus_core::{generation, DynamicNode};
use dioxus::prelude::*;
use serde_json::json;

#[component]
fn Transcript() -> Element {
    // Render the real chat body in this scope so its generation counts transcript renders.
    crate::views::chat::ChatView()
}

#[expect(
    clippy::expect_used,
    reason = "both measured components must be mounted"
)]
fn child_scope(dom: &VirtualDom, parent: ScopeId, name: &str) -> ScopeId {
    let node = dom.get_scope(parent).expect("mounted parent").root_node();
    node.dynamic_nodes
        .iter()
        .enumerate()
        .find_map(|(index, child)| match child {
            DynamicNode::Component(component)
                if component.name.rsplit("::").next() == Some(name) =>
            {
                component.mounted_scope_id(index, node, dom)
            }
            _ => None,
        })
        .expect("mounted child component")
}

#[test]
#[expect(
    clippy::expect_used,
    reason = "a live round trip bounds the prompt observation"
)]
fn draft_only_redraws_the_composer() {
    let mut app = Mounted::mount(
        |ctx| {
            let mut chat = ctx.chats.chat;
            let mut state = chat.write();
            state.session_id = Some("writing".into());
            state.items.push(ChatItem::Assistant {
                message_id: None,
                text: "A settled reply".into(),
            });
        },
        || rsx! { Transcript {} },
    );
    let server = app.connect(|_, _| Ok(json!({})));
    app.settle();
    assert!(app.html().contains("A settled reply"));
    let transcript = child_scope(app.dom(), ScopeId::APP, "Transcript");
    let composer = child_scope(app.dom(), transcript, "ChatCompose");
    let before_transcript = app.dom().in_scope(transcript, generation);
    let mut last_composer = app.dom().in_scope(composer, generation);

    for text in ["d", "dr", "dra", "draf", "draft"] {
        app.type_into("Message goose…", text);
        assert_eq!(app.with(|ctx| ctx.chats.chat_draft.peek().clone()), text);
        assert!(
            app.html().contains(&format!(r#"value="{text}""#)),
            "rendered draft: {text}"
        );
        let after_composer = app.dom().in_scope(composer, generation);
        assert!(
            after_composer > last_composer,
            "composer did not redraw for {text}"
        );
        last_composer = after_composer;
    }

    let client = app.with(|ctx| ctx.client.peek().clone().expect("connected client"));
    app.pump_until(async {
        client
            .request("test/round-trip", json!({}))
            .await
            .expect("round trip");
    });
    assert_eq!(
        app.dom().in_scope(transcript, generation),
        before_transcript,
        "transcript redrew while typing"
    );
    assert_eq!(server.count("session/prompt"), 0);
}
