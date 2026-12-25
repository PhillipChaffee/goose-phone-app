use crate::code::{chat_lifecycle::apply_session_choices, CodeChatState};
use opencode_client::{SessionMeta, SessionModel};

#[test]
fn reconnect_keeps_each_user_choice_independently() {
    let session = SessionMeta {
        model: Some(SessionModel {
            provider_id: "server".into(),
            id: "family/name".into(),
            variant: Some("low".into()),
        }),
        agent: Some("plan".into()),
        ..SessionMeta::default()
    };
    for model in [false, true] {
        for agent in [false, true] {
            let mut chat = CodeChatState {
                model: Some("local/m".into()),
                effort: Some("high".into()),
                agent: Some("build".into()),
                model_or_effort_selected_by_user: model,
                agent_selected_by_user: agent,
                ..CodeChatState::default()
            };
            apply_session_choices(&mut chat, &session);
            assert_eq!(
                chat.model.as_deref(),
                Some(if model {
                    "local/m"
                } else {
                    "server/family/name"
                })
            );
            assert_eq!(
                chat.effort.as_deref(),
                Some(if model { "high" } else { "low" })
            );
            assert_eq!(
                chat.agent.as_deref(),
                Some(if agent { "build" } else { "plan" })
            );
        }
    }
}
