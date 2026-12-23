//! Verify v1 through the same ACP connection used by the app.
#![expect(clippy::unwrap_used, reason = "A failed protocol call fails the test")]

mod common;

use std::io::Write;
use std::process::Command;
use std::time::{Duration, Instant};

use goose_acp_client::{
    AcpClient, AcpEvent, ContentBlock, SessionKind, SessionQuery, SessionUpdate,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

async fn reset(scenario: &str) -> (common::Server, AcpClient) {
    let invocation = format!(
        "{}-{scenario}-{:?}",
        std::process::id(),
        std::thread::current().id()
    );
    reset_with(scenario, &invocation, &[]).await
}

async fn reset_with(
    scenario: &str,
    invocation: &str,
    extra: &[(&str, &str)],
) -> (common::Server, AcpClient) {
    let path = std::env::temp_dir().join(format!("goose-{invocation}.json"));
    let config = json!({"version":1,"scenario":scenario,"invocation":invocation});
    std::fs::File::create_new(&path)
        .unwrap()
        .write_all(config.to_string().as_bytes())
        .unwrap();
    let mut env = extra.to_vec();
    env.push(("MOCK_WORKLOAD", path.to_str().unwrap()));
    let pair = common::spawn_mock_with(&env).await;
    std::fs::remove_file(path).unwrap();
    pair
}

fn check_bytes(scenario: &str, payload: &str) -> Value {
    let manifest: Value =
        serde_json::from_slice(&std::fs::read("../../tests/fixtures/performance/v1.json").unwrap())
            .unwrap();
    assert_eq!(manifest["version"], 1);
    let expected = &manifest["scenarios"][scenario];
    assert_eq!(expected["bytes"], payload.len());
    assert_eq!(
        expected["digest"],
        format!("{:x}", Sha256::digest(payload.as_bytes()))
    );
    expected.clone()
}

// Drain concurrently since the largest replay can fill the client's bounded queue.
async fn observe(
    server: &mut common::Server,
    request: impl std::future::Future<Output = ()>,
) -> (Vec<(Duration, SessionUpdate)>, Duration) {
    let start = Instant::now();
    let mut updates = Vec::new();
    tokio::pin!(request);
    loop {
        tokio::select! {
            biased;
            Some(event) = server.events.recv() => {
                if let AcpEvent::Update {update,..} = event { updates.push((start.elapsed(),update)); }
            }
            () = &mut request => return (updates,start.elapsed()),
        }
    }
}

async fn replay(
    server: &mut common::Server,
    client: &AcpClient,
) -> (Vec<String>, Duration, Duration) {
    let page = client
        .session_list(&SessionQuery::new(&[SessionKind::User], None))
        .await
        .unwrap();
    let sid = &page
        .sessions
        .iter()
        .find(|s| s.display_title() == "Seeded example chat")
        .unwrap()
        .session_id;
    let (updates, done) = observe(server, async {
        client.session_load(sid, "/home/demo").await.unwrap();
    })
    .await;
    let last = updates.last().unwrap().0;
    let mut items = Vec::new();
    let mut pending = None;
    let mut ids = std::collections::HashSet::new();
    for (_, update) in updates {
        match update {
            SessionUpdate::UserMessageChunk(chunk) => {
                assert_eq!(items.len() % 3, 0);
                items.push(chunk.content.text_repr());
            }
            SessionUpdate::ToolCall(call) => {
                assert_eq!(items.len() % 3, 1);
                assert!(ids.insert(call.tool_call_id.clone()));
                assert!(pending.replace(call.tool_call_id).is_none());
                items.push(call.title.unwrap());
            }
            SessionUpdate::ToolCallUpdate(call) => {
                assert_eq!(pending.take(), Some(call.tool_call_id));
                assert_eq!(call.status.as_deref(), Some("completed"));
            }
            SessionUpdate::AgentMessageChunk(chunk) => {
                assert_eq!(items.len() % 3, 2);
                assert!(pending.is_none());
                items.push(chunk.content.text_repr());
            }
            _ => unreachable!("unexpected replay update"),
        }
    }
    assert!(pending.is_none());
    (items, last, done.checked_sub(last).unwrap())
}

#[tokio::test]
async fn workload_matches_manifest_after_reset() {
    for count in [50, 200, 600] {
        let scenario = format!("history-{count}");
        let (mut server, client) = reset(&scenario).await;
        let query = SessionQuery::new(&[SessionKind::User], None);
        let page = client.session_list(&query).await.unwrap();
        assert!(query.next_page(&page).is_some(), "missing Load more cursor");
        let start = page
            .sessions
            .iter()
            .find(|s| s.display_title() == "Tailscale certificate rotation")
            .unwrap();
        let (updates, _) = observe(&mut server, async {
            client
                .session_load(&start.session_id, "/home/demo")
                .await
                .unwrap();
        })
        .await;
        assert!(matches!(
            &updates[0].1,
            SessionUpdate::UserMessageChunk(chunk)
                if chunk.content.text_repr() == "The phone cannot reach the server since the certificate rotated."
        ));

        let (items, _, _) = replay(&mut server, &client).await;
        assert_eq!(items.len(), count);
        let expected = check_bytes(&scenario, &items.concat());
        assert_eq!(expected["items"], count);
    }
}

async fn answer(
    server: &mut common::Server,
    client: &AcpClient,
    text: &str,
) -> (Vec<String>, Vec<Duration>) {
    let sid = client.session_new("/home/demo").await.unwrap().session_id;
    let (updates, _) = observe(server, async {
        client
            .prompt(&sid, &[ContentBlock::text(text)])
            .await
            .unwrap();
    })
    .await;
    updates
        .into_iter()
        .filter_map(|(at, update)| match update {
            SessionUpdate::AgentMessageChunk(chunk) => Some((chunk.content.text_repr(), at)),
            _ => None,
        })
        .unzip()
}

#[tokio::test]
async fn stream_schedules_deliver_the_same_ordered_answer() {
    for (scenario, batch, interval_ms) in [("even", 1, 40), ("burst", 10, 400)] {
        let (mut server, client) = reset(scenario).await;
        let (chunks, times) = answer(&mut server, &client, "notool").await;
        assert_eq!(chunks.len(), 40);
        for (index, text) in chunks.iter().enumerate() {
            assert_eq!(text, &format!("Line {}\n\n", index + 1));
        }
        let expected = check_bytes(scenario, &chunks.concat());
        assert_eq!(expected["chunks"], chunks.len());
        assert_eq!(expected["batch"], batch);
        assert_eq!(expected["interval_ms"], interval_ms);
        // Both profiles keep two 150 ms thought chunks before the answer.
        assert!(
            times[0].abs_diff(Duration::from_millis(300 + interval_ms))
                < Duration::from_millis(170),
            "{scenario} {times:?}"
        );
        for (index, &at) in times.iter().enumerate() {
            let scheduled =
                Duration::from_millis(interval_ms * u64::try_from(index / batch).unwrap());
            let elapsed = at.abs_diff(times[0]);
            assert!(
                elapsed.abs_diff(scheduled) < Duration::from_millis(220),
                "{scenario} chunk {} after first: {elapsed:?}, expected {scheduled:?}",
                index + 1
            );
        }
    }
}

#[tokio::test]
async fn only_the_selected_reply_is_delayed() {
    for scenario in ["seeded", "answer-delay", "load-delay"] {
        let (mut server, client) = reset(scenario).await;
        let (items, last, gap) = replay(&mut server, &client).await;
        assert_eq!(items.len(), 3);
        let expected = check_bytes(scenario, &items.concat());
        let load_delay = expected["load_delay_ms"].as_u64().unwrap();
        let answer_delay = expected["answer_delay_ms"].as_u64().unwrap();
        assert_eq!(load_delay, if scenario == "load-delay" { 500 } else { 0 });
        assert_eq!(
            answer_delay,
            if scenario == "answer-delay" { 500 } else { 0 }
        );
        assert!(last < Duration::from_millis(350));
        assert!(
            gap.abs_diff(Duration::from_millis(load_delay)) < Duration::from_millis(160),
            "{scenario} {gap:?}"
        );
        let (_, times) = answer(&mut server, &client, "notool").await;
        assert!(
            times[0].abs_diff(Duration::from_millis(450 + answer_delay))
                < Duration::from_millis(180),
            "{scenario} {times:?}"
        );
        assert!(times[1].abs_diff(times[0]) < Duration::from_millis(400));
    }
}

#[tokio::test]
async fn load_timings_record_only_successes_separately_from_pilot_events() {
    let invocation = format!("timings-{}", std::process::id());
    let base = std::env::temp_dir().join(format!("goose-{invocation}"));
    let timings = base.with_extension("loads.jsonl");
    let pilot = base.with_extension("pilot.jsonl");
    std::fs::File::create_new(&pilot).unwrap();
    let (mut server, client) = reset_with(
        "load-delay",
        &invocation,
        &[
            ("MOCK_LOAD_TIMINGS", timings.to_str().unwrap()),
            ("MOCK_PILOT_LOG", pilot.to_str().unwrap()),
        ],
    )
    .await;
    replay(&mut server, &client).await;
    assert!(client.session_load("missing", "/home/demo").await.is_err());
    replay(&mut server, &client).await;

    // The client can receive the acknowledgement before the server finishes logging it.
    let trace = tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            let data = std::fs::read_to_string(&timings).unwrap();
            if data.ends_with('\n') && data.lines().count() >= 2 {
                break data;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    let events = std::fs::read_to_string(&pilot).unwrap();
    std::fs::remove_file(timings).unwrap();
    std::fs::remove_file(pilot).unwrap();

    let events: Vec<Value> = events
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let sid = events[1]["sessionId"].as_str().unwrap();
    let list = json!({"method": "session/list", "sessionId": null});
    let load = json!({"method": "session/load", "sessionId": sid});
    let missing = json!({"method": "session/load", "sessionId": null});
    assert_eq!(events, [list.clone(), load.clone(), missing, list, load]);

    assert_eq!(trace.lines().count(), 2);
    let mut previous_ack = 0;
    for line in trace.lines() {
        let row: Value = serde_json::from_str(line).unwrap();
        assert_eq!(row.as_object().unwrap().len(), 6);
        assert_eq!(row["invocation"], invocation);
        assert_eq!(row["sessionId"], sid);
        let dispatch = row["dispatch_ns"].as_u64().unwrap();
        let queued = row["dispatch_complete_ns"].as_u64().unwrap();
        let send_start = row["ack_send_start_ns"].as_u64().unwrap();
        let ack = row["ack_queued_ns"].as_u64().unwrap();
        assert!(previous_ack <= dispatch && dispatch <= queued, "{row}");
        assert!(
            send_start >= queued + 490_000_000 && send_start <= ack,
            "{row}"
        );
        previous_ack = ack;
    }
}

#[tokio::test]
async fn default_mock_keeps_the_seeded_pilot() {
    let (mut server, client) = common::spawn_mock().await;
    let (items, _, _) = replay(&mut server, &client).await;
    check_bytes("seeded", &items.concat());
}

#[test]
fn invalid_workload_exits_before_listening() {
    let path = std::env::temp_dir().join(format!("goose-{}-invalid.json", std::process::id()));
    for invalid in [
        json!({"version":2,"scenario":"seeded","invocation":"control"}),
        json!({"version":1,"scenario":"unknown","invocation":"control"}),
        json!({"version":1,"scenario":"seeded","invocation":""}),
    ] {
        std::fs::File::create_new(&path)
            .unwrap()
            .write_all(invalid.to_string().as_bytes())
            .unwrap();
        let result = Command::new(env!("CARGO_BIN_EXE_mock-goose-server"))
            .arg("0")
            .env("MOCK_WORKLOAD", &path)
            .output()
            .unwrap();
        std::fs::remove_file(&path).unwrap();
        assert!(!result.status.success());
        assert!(result.stdout.is_empty());
    }
}

#[tokio::test]
async fn slow_stream_retains_all_forty_chunks() {
    let (mut server, client) = reset("slow").await;
    let (chunks, times) = answer(&mut server, &client, "notool").await;
    assert_eq!(chunks.len(), 40);
    let expected = check_bytes("slow", &chunks.concat());
    assert_eq!(expected["chunks"], chunks.len());
    assert_eq!(expected["interval_ms"], 400);
    check_slow_cadence(&times);
}

#[test]
#[should_panic(expected = "slow chunk 1 ")]
fn slow_stream_rejects_missing_first_answer_pause() {
    // Two 400 ms thought chunks, then an immediate answer with normal spacing.
    let times: Vec<_> = (2..42).map(|i| Duration::from_millis(i * 400)).collect();
    check_slow_cadence(&times);
}

fn check_slow_cadence(times: &[Duration]) {
    // The slow profile emits two thoughts before the first answer pause.
    let mut previous = Duration::ZERO;
    for (index, &at) in times.iter().enumerate() {
        let expected = Duration::from_millis(if index == 0 { 1200 } else { 400 });
        let elapsed = at.checked_sub(previous).unwrap();
        assert!(
            elapsed.abs_diff(expected) < Duration::from_millis(180),
            "slow chunk {} at {at:?}: observed {elapsed:?}, expected {expected:?}",
            index + 1
        );
        previous = at;
    }
}

#[tokio::test]
async fn delayed_load_allows_concurrent_requests_and_immediate_errors() {
    let (mut server, client) = reset("load-delay").await;
    let page = client
        .session_list(&SessionQuery::new(&[SessionKind::User], None))
        .await
        .unwrap();
    let sid = &page.sessions[0].session_id;
    let load = client.session_load(sid, "/home/demo");
    tokio::pin!(load);
    tokio::select! {
        result = &mut load => unreachable!("load finished before replay: {result:?}"),
        Some(event)=server.events.recv()=>assert!(matches!(event,AcpEvent::Update{..})),
    }
    tokio::time::timeout(Duration::from_millis(350), async {
        assert!(client.session_load("missing", "/home/demo").await.is_err());
        client.session_new("/home/demo").await.unwrap();
    })
    .await
    .unwrap();
    load.await.unwrap();
}
