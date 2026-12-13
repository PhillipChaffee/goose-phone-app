//! Independent ACP observer for the installed iOS pilot.
//! Run `ios_sessions before DIR` and `ios_sessions after DIR` around one UI run.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::PathBuf;

use goose_acp_client::{
    AcpClient, AcpEvent, ConnectConfig, SessionKind, SessionQuery, SessionUpdate,
};
use serde_json::{json, Value};

#[cfg(test)]
#[path = "ios_sessions/tests.rs"]
mod tests;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Sessions = BTreeMap<String, String>;
const SEED: &str = "Seeded example chat";
const CERTIFICATE: &str = "Tailscale certificate rotation";

fn verify_replay(updates: &[SessionUpdate]) -> Result<()> {
    const QUESTION: &str = "What files are in my project?";
    const PROMPT: &str = "notool";
    const FINAL: &str = "Anything ~~broken~~ else you'd like me to look at?";
    // The mock stores one chunk per user message and a separate final
    // Markdown paragraph. Tool titles and thought chunks have no vote.
    let mut expected = [QUESTION, PROMPT, FINAL].into_iter();
    for update in updates {
        let text = match update {
            SessionUpdate::UserMessageChunk(chunk) => {
                let text = chunk.content.text_repr();
                if text != QUESTION && text != PROMPT {
                    return Err("unexpected user message in survivor replay".into());
                }
                text
            }
            SessionUpdate::AgentMessageChunk(chunk) => {
                let text = chunk.content.text_repr();
                if text == QUESTION || text == PROMPT {
                    return Err("user message replayed as assistant".into());
                }
                if text != FINAL {
                    continue;
                }
                text
            }
            _ => continue,
        };
        if expected.next() != Some(text.as_str()) {
            return Err("duplicate or out-of-order survivor replay".into());
        }
    }
    if expected.next().is_some() {
        return Err("missing user message or completed assistant answer".into());
    }
    Ok(())
}

async fn sessions(replay: Option<&str>) -> Result<Sessions> {
    let (client, mut events, _info) = AcpClient::connect(&ConnectConfig {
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
    if let Some(seed) = replay {
        // The mock sends the whole history before the load response.
        client.session_load(seed, "/home/demo").await?;
        let mut updates = Vec::new();
        while let Ok(event) = events.try_recv() {
            if let AcpEvent::Update { session_id, update } = event {
                if session_id != seed {
                    return Err("unexpected replay session".into());
                }
                updates.push(update);
            }
        }
        verify_replay(&updates)?;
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
            let starting = sessions(None).await?;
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
            let observed = sessions(Some(seed)).await?;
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
