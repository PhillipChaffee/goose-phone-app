//! The drawer must be able to recover with page two still on screen.
#![expect(
    clippy::unwrap_used,
    reason = "test harness: an unwrap is the assertion"
)]

mod common;

use goose_acp_client::{AcpClient, SessionKind, SessionQuery};

async fn paginate(client: &AcpClient, query: &SessionQuery) {
    let first = client.session_list(query).await.unwrap();
    let next = query.next_page(&first).unwrap();
    let second = client.session_list(&next).await.unwrap();
    assert!(second.next_cursor.is_some());
}

async fn assert_locked(client: &AcpClient, query: &SessionQuery) {
    let error = client.session_list(query).await.unwrap_err();
    assert!(error.to_string().contains("database is locked"), "{error}");
}

#[tokio::test]
async fn only_the_first_refresh_after_pagination_fails() {
    let (server, client) =
        common::spawn_mock_with(&[("MOCK_FAIL_SESSION_REFRESH_ONCE", "1")]).await;
    let query = SessionQuery::new(&SessionKind::ALL, None);
    client.session_list(&query).await.unwrap();
    paginate(&client, &query).await;
    assert_locked(&client, &query).await;
    assert!(!server.events.is_closed());
    paginate(&client, &query).await;
    paginate(&client, &query).await;
    client.close();
}

#[tokio::test]
async fn default_refresh_succeeds_after_pagination() {
    let (_server, client) = common::spawn_mock().await;
    let query = SessionQuery::new(&SessionKind::ALL, None);
    paginate(&client, &query).await;
    paginate(&client, &query).await;
    client.close();
}

#[tokio::test]
async fn broken_fails_only_the_initial_list() {
    let (_server, client) = common::spawn_mock_with(&[
        ("MOCK_FIXTURES", "broken"),
        ("MOCK_FAIL_SESSION_REFRESH_ONCE", "1"),
    ])
    .await;
    let query = SessionQuery::new(&SessionKind::ALL, None);
    assert_locked(&client, &query).await;
    paginate(&client, &query).await;
    paginate(&client, &query).await;
    client.close();
}
