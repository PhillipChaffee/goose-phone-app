use super::*;
use tokio::sync::mpsc;

#[expect(clippy::expect_used, reason = "a failed load must fail the test")]
fn load(harness: &Harness, id: &'static str, done: &mpsc::UnboundedSender<&'static str>) {
    let done = done.clone();
    harness.with(|ctx| {
        let client = ctx.client.peek().clone().expect("connected client");
        spawn_forever(async move {
            client
                .session_load(id, "/demo")
                .await
                .expect("session loaded");
            done.send(id).expect("completion receiver");
        });
    });
}

#[test]
fn held_reply_belongs_to_one_server() {
    let (mut a, first) = Harness::connected(|_, _| ok(json!({})));
    let (mut b, second) = Harness::connected(|_, _| ok(json!({})));
    let mut a_gate = first.hold("session/load");
    let mut b_gate = second.hold("session/load");
    let (done, mut results) = mpsc::unbounded_channel();
    load(&a, "one", &done);
    load(&b, "two", &done);
    let a_params = a.pump_until(a_gate.received());
    let b_params = b.pump_until(b_gate.received());
    b_gate.release();
    let mut completed = vec![b.pump_until(results.recv()).unwrap_or_default()];

    // Pump A through another full round trip, even if its first reply is held.
    load(&a, "probe", &done);
    while let Some(id) = a.pump_until(results.recv()) {
        if id == "probe" {
            break;
        }
        completed.push(id);
    }
    assert_eq!(a_params["sessionId"], "one");
    assert_eq!(b_params["sessionId"], "two");
    assert_eq!(completed, ["two"]);
    a_gate.release();
    assert_eq!(a.pump_until(results.recv()), Some("one"));
}

#[test]
fn holds_match_in_arrival_order_even_when_released_in_reverse() {
    let (mut harness, server) = Harness::connected(|_, _| ok(json!({})));
    let _other = server.hold("session/list");
    let mut first = server.hold("session/load");
    let mut second = server.hold("session/load");
    let (done, mut results) = mpsc::unbounded_channel();

    load(&harness, "earlier", &done);
    assert_eq!(harness.pump_until(first.received())["sessionId"], "earlier");
    load(&harness, "later", &done);
    assert_eq!(harness.pump_until(second.received())["sessionId"], "later");
    second.release();
    assert_eq!(harness.pump_until(results.recv()), Some("later"));
    first.release();
    assert_eq!(harness.pump_until(results.recv()), Some("earlier"));
    assert_eq!(server.count("session/load"), 2);
}
