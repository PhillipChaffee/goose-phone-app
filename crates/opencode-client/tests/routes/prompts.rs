use opencode_client::{resolve_agent, CodeError, ModelInfo, PromptPart};
use serde_json::json;

use super::{bodies, lines, stub, Mode, CHAT};

/// The catalogue the model sheet renders, with each entry's provider filled in
/// from the provider that offered it — the models map keys them by id and
/// mostly leaves `providerID` off, and a reference missing its provider is not
/// something `prompt_async` can send.
#[tokio::test]
async fn the_model_catalogue_comes_off_the_older_route_when_it_answers() {
    let (client, log) = stub(Mode::Contract).await;
    let models = client.models(CHAT).await.unwrap();
    assert_eq!(
        lines(&log),
        ["GET /chat/notes-9f2c1a/config/providers"],
        "the newer route must not be asked once the older one has answered"
    );
    let refs: Vec<String> = models.iter().map(ModelInfo::reference).collect();
    assert_eq!(
        refs,
        ["opencode/claude-sonnet-4-5", "opencode/deepseek-v4-flash"],
        "ordered by the name a reader sees, not by the map key"
    );
    assert_eq!(models[0].limit.context_tokens(), Some(200_000));
    assert_eq!(
        models[0].efforts(),
        ["low", "high"],
        "weakest first: alphabetical would put high before low"
    );
    assert!(models[1].efforts().is_empty());
}

/// The container tracks a rolling `:latest` tag, so which of the two catalogue
/// routes exists is not something this client can know in advance. A build with
/// only the newer one has to work.
#[tokio::test]
async fn a_build_with_only_the_newer_catalogue_route_still_answers() {
    let (client, log) = stub(Mode::Contract).await;
    let models = client.models("onlynew").await.unwrap();
    assert_eq!(
        lines(&log),
        [
            "GET /chat/onlynew/config/providers",
            "GET /chat/onlynew/provider"
        ]
    );
    let [only] = models.as_slice() else {
        panic!("expected one model, got {models:?}")
    };
    assert_eq!(only.reference(), "openai/gpt-5.2");
    assert_eq!(
        only.name, "gpt-5.2",
        "a model the server named nothing is labelled with its id, not blank"
    );
}

/// When neither route holds a catalogue and the last one failed outright, the
/// failure is what the caller gets — an empty list would read as "this chat
/// offers no models", which is a different and wrong sentence.
#[tokio::test]
async fn both_catalogue_routes_failing_surfaces_the_last_failure() {
    let (client, _log) = stub(Mode::Contract).await;
    match client.models("nomodels").await {
        Err(e @ CodeError::Status { status: 500, .. }) => {
            assert_eq!(e.message(), "provider registry is down");
        }
        other => panic!("expected the fallback route's 500, got {other:?}"),
    }
}

/// One agent definition this client cannot read must not empty the picker, and
/// an agent with no name cannot be sent in a prompt body at all.
#[tokio::test]
async fn the_agent_list_drops_only_the_entries_it_cannot_use() {
    let (client, log) = stub(Mode::Contract).await;
    let list = client.agents(CHAT).await.unwrap();
    assert_eq!(lines(&log), ["GET /chat/notes-9f2c1a/agent"]);
    let names: Vec<&str> = list.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["build", "reviewer"]);
    assert!(list[0].is_primary());
    assert_eq!(list[0].description.as_deref(), Some("Writes code."));
    assert!(
        !list[1].is_primary(),
        "a subagent is invoked by another agent, never picked by a person"
    );
    assert_eq!(resolve_agent(None, &list), Some("build"));
}

/// The turn's three riders reach the wire in `OpenCode`'s own shape — a split
/// `providerID`/`modelID` pair rather than the `provider/model` string the app
/// speaks internally.
#[tokio::test]
async fn a_prompt_puts_its_parts_model_and_agent_on_the_wire() {
    let (client, log) = stub(Mode::Contract).await;
    client
        .prompt_async(
            CHAT,
            "ses_1",
            &[PromptPart::text("ship it")],
            Some("opencode/claude-sonnet-4-5"),
            Some("high"),
            Some("plan"),
        )
        .await
        .unwrap();
    assert_eq!(
        lines(&log),
        ["POST /chat/notes-9f2c1a/session/ses_1/prompt_async"]
    );
    assert_eq!(
        bodies(&log)[0],
        json!({
            "parts": [{"type": "text", "text": "ship it"}],
            "model": {"providerID": "opencode", "modelID": "claude-sonnet-4-5"},
            "variant": "high",
            "agent": "plan"
        })
    );
}

#[tokio::test]
async fn model_reference_controls_the_exact_request() {
    let (client, log) = stub(Mode::Contract).await;
    let parts = [
        PromptPart::text("ship it"),
        PromptPart::text_file("notes.txt", "QUJD"),
    ];
    for model in [None, Some("p/m"), Some("p/family/name")] {
        client
            .prompt_async(CHAT, "ses_1", &parts, model, Some("high"), Some("build"))
            .await
            .unwrap();
    }
    let expected_parts = json!([
        {"type": "text", "text": "ship it"},
        {"type": "file", "mime": "text/plain", "filename": "notes.txt",
         "url": "data:text/plain;base64,QUJD"}
    ]);
    let requests = bodies(&log);
    let [absent, simple, nested] = requests.as_slice() else {
        panic!("expected one request per selection, got {requests:?}");
    };
    assert_eq!(
        *absent,
        json!({"parts": expected_parts, "variant": "high", "agent": "build"})
    );
    for (body, id) in [(simple, "m"), (nested, "family/name")] {
        assert_eq!(
            *body,
            json!({
                "parts": expected_parts,
                "model": {"providerID": "p", "modelID": id},
                "variant": "high", "agent": "build"
            })
        );
    }

    for model in ["missing-slash", "/m", "p/", "", "  /m", "p/  "] {
        let result = client
            .prompt_async(
                CHAT,
                "ses_1",
                &parts,
                Some(model),
                Some("high"),
                Some("build"),
            )
            .await;
        assert_eq!(lines(&log).len(), 3, "sent invalid model {model:?}");
        assert!(matches!(result, Err(CodeError::Other(_))), "{model:?}");
    }
}

#[test]
fn session_model_requires_an_unambiguous_provider_and_nonblank_ids() {
    for (provider_id, id) in [(" ", "m"), ("p", " "), ("p/q", "m")] {
        let model = opencode_client::SessionModel {
            provider_id: provider_id.into(),
            id: id.into(),
            variant: None,
        };
        assert_eq!(model.reference(), None);
    }
}

/// A message with nothing in it is a 400 from the server and a woken container
/// for nothing. It is refused here, before the request exists.
#[tokio::test]
async fn an_empty_prompt_never_reaches_the_gateway() {
    let (client, log) = stub(Mode::Contract).await;
    match client
        .prompt_async(CHAT, "ses_1", &[], None, None, None)
        .await
    {
        Err(CodeError::Other(msg)) => assert_eq!(msg, "prompt has no content"),
        other => panic!("expected the empty-prompt refusal, got {other:?}"),
    }
    assert!(
        lines(&log).is_empty(),
        "an empty prompt must not wake a container to be told no"
    );
}

#[tokio::test]
async fn aborting_posts_to_the_sessions_own_abort() {
    let (client, log) = stub(Mode::Contract).await;
    client.abort(CHAT, "ses_1").await.unwrap();
    assert_eq!(lines(&log), ["POST /chat/notes-9f2c1a/session/ses_1/abort"]);
}
