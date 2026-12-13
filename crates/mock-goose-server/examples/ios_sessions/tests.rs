use super::verify_events;

fn events(symbols: &str) -> String {
    symbols
        .chars()
        .map(|symbol| {
            let (method, session_id) = match symbol {
                's' => ("session/load", Some("seed")),
                'c' => ("session/load", Some("certificate")),
                'p' => ("session/prompt", Some("seed")),
                'd' => ("session/delete", Some("certificate")),
                'x' => ("session/delete", Some("seed")),
                _ => ("session/list", None),
            };
            format!(
                "{}\n",
                serde_json::json!({"method": method, "sessionId": session_id})
            )
        })
        .collect()
}

#[test]
fn cancel_requires_an_independent_refresh_before_the_only_delete() {
    let check = |symbols| verify_events(&events(symbols), "seed", "certificate");
    assert!(check("....sp.c.....d..s").is_ok());
    for bad in [
        "....sp.c...d..s",
        "....sp.c...d..d..s",
        "....sp.c.....x..s",
        "....sp.c.....d..",
        "....spp.c.....d..s",
        "....sp.s.....d..s",
        "....sp.c.....d.s",
    ] {
        assert!(check(bad).is_err(), "accepted {bad}");
    }
}

fn message(role: &str, text: &str) -> goose_acp_client::SessionUpdate {
    goose_acp_client::SessionUpdate::from_value(serde_json::json!({
        "sessionUpdate": role,
        "content": {"type":"text","text":text},
        "toolCallId":"mock",
        "title":text,
    }))
}

#[test]
fn survivor_replay_requires_user_question_and_prompt_then_agent_answer() {
    let user = "user_message_chunk";
    let agent = "agent_message_chunk";
    let check = |question_role, prompt_role, answer_role, prompt| {
        super::verify_replay(&[
            message(question_role, "What files are in my project?"),
            message(agent, "Seeded answer"),
            message(prompt_role, prompt),
            message(agent, "Here's what I found:\n\n"),
            message(
                answer_role,
                "Anything ~~broken~~ else you'd like me to look at?",
            ),
        ])
    };
    assert!(check(user, user, agent, "notool").is_ok());
    assert!(check(agent, user, agent, "notool").is_err());
    assert!(check(user, agent, agent, "notool").is_err());
    assert!(check(user, user, user, "notool").is_err());
    assert!(check(user, user, "tool_call", "notool").is_err());
    assert!(check(user, user, "agent_thought_chunk", "notool").is_err());
    assert!(check(user, user, agent, "wrong notool").is_err());
}
