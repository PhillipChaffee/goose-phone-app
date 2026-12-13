//! Independent ACP observer for the installed iOS pilot.
//! Run `ios_sessions before DIR` and `ios_sessions after DIR` around one UI run.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::PathBuf;

use goose_acp_client::{AcpClient, ConnectConfig, SessionKind, SessionQuery};
use serde_json::{json, Value};

#[cfg(test)]
#[path = "ios_sessions/tests.rs"]
mod tests;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Sessions = BTreeMap<String, String>;
const SEED: &str = "Seeded example chat";
const CERTIFICATE: &str = "Tailscale certificate rotation";

async fn sessions() -> Result<Sessions> {
    let (client, _events, _info) = AcpClient::connect(&ConnectConfig {
        base_url: "http://127.0.0.1:3285".into(),
        secret: "mock-secret".into(),
        fingerprint: None,
    })
    .await?;
    let mut sessions = Sessions::new();
    let mut ids = HashSet::new();
    let mut cursors = HashSet::new();
    let mut query = SessionQuery::new(&SessionKind::ALL, None);
    loop {
        let page = client.session_list(&query).await?;
        let next = query.next_page(&page);
        for row in page.sessions {
            let title = row.title.ok_or("missing title")?;
            if title.trim().is_empty()
                || row.session_id.trim().is_empty()
                || !ids.insert(row.session_id.clone())
                || sessions.insert(title, row.session_id).is_some()
            {
                return Err("missing or repeated session ID or title".into());
            }
        }
        let Some(next) = next else { break };
        let cursor = page.next_cursor.ok_or("missing cursor")?;
        if cursor.trim().is_empty() || !cursors.insert(cursor) || cursors.len() > 6 {
            return Err("invalid or repeated cursor".into());
        }
        query = next;
    }
    client.close();
    Ok(sessions)
}

fn verify_events(log: &str, seed: &str, certificate: &str) -> Result<()> {
    let events = log
        .lines()
        .map(serde_json::from_str::<Value>)
        .collect::<serde_json::Result<Vec<_>>>()?;
    let list = json!({"method": "session/list", "sessionId": null});
    let load_seed = json!({"method":"session/load","sessionId":seed});
    let load_certificate = json!({"method":"session/load","sessionId":certificate});
    let prompt = json!({"method":"session/prompt","sessionId":seed});
    let delete = json!({"method":"session/delete","sessionId":certificate});
    // Three observer pages and the initial Chats screen. Returning from a
    // chat requests page one. Each explicit refresh searches and clears,
    // producing two more completed list calls on either side of Cancel.
    let expected = [
        &list,
        &list,
        &list,
        &list,
        &load_seed,
        &prompt,
        &list,
        &load_certificate,
        &list,
        &list,
        &list,
        &list,
        &list,
        &delete,
        &list,
        &list,
        &load_seed,
    ];
    if !events.iter().eq(expected) {
        return Err("unexpected load, prompt, refresh or delete sequence".into());
    }
    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let [stage, directory] = args.as_slice() else {
        return Err("usage: ios_sessions before|after DIR".into());
    };
    let dir = PathBuf::from(directory);
    let snapshot = dir.join("before.json");
    let events = dir.join("events.jsonl");
    match stage.as_str() {
        "before" => {
            let starting = sessions().await?;
            if starting.len() != 7
                || !starting.contains_key(SEED)
                || !starting.contains_key(CERTIFICATE)
            {
                return Err("expected seven starting sessions including both pilot chats".into());
            }
            serde_json::to_writer(fs::File::create_new(snapshot)?, &starting)?;
        }
        "after" => {
            let mut expected: Sessions = serde_json::from_reader(fs::File::open(snapshot)?)?;
            let deleted = expected
                .remove(CERTIFICATE)
                .ok_or("missing certificate chat")?;
            let seed = expected.get(SEED).ok_or("missing seeded chat")?;
            // Freeze the pilot boundary before the observer issues any more lists.
            let pilot = fs::read_to_string(events)?;
            let observed = sessions().await?;
            if expected.len() != 6 || observed != expected {
                return Err(
                    "expected exactly the original sessions minus the certificate chat".into(),
                );
            }
            verify_events(&pilot, seed, &deleted)?;
        }
        _ => return Err("usage: ios_sessions before|after DIR".into()),
    }
    Ok(())
}
