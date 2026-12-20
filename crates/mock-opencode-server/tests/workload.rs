//! Verify the protected Code workload from the same HTTP patches the app receives.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

use opencode_client::{CodeClient, CodeConfig, FileStatus};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn mock(workload: &Value) -> std::io::Result<(Command, std::path::PathBuf)> {
    let path = std::env::temp_dir().join(format!(
        "code-workload-{}-{:?}.json",
        std::process::id(),
        std::thread::current().id()
    ));
    fs::File::create_new(&path)?.write_all(workload.to_string().as_bytes())?;
    let mut command = Command::new(env!("CARGO_BIN_EXE_mock-opencode-server"));
    command
        .arg("0")
        .env("MOCK_WORKLOAD", &path)
        .env("MOCK_CODE_PASSWORD", "test-pass")
        .env_remove("MOCK_FIXTURES")
        .env_remove("MOCK_SILENT");
    Ok((command, path))
}

#[test]
fn invalid_workloads_fail_before_the_listening_banner() -> TestResult {
    for request in [
        json!({"version":2, "scenario":"code-diff", "invocation":"second"}),
        json!({"version":1, "scenario":"unknown", "invocation":"second"}),
        json!({"version":1, "scenario":"code-diff", "invocation":""}),
    ] {
        let (mut command, path) = mock(&request)?;
        let output = command.output()?;
        fs::remove_file(path)?;
        assert!(!output.status.success(), "{request}");
        assert!(output.stdout.is_empty());
    }
    Ok(())
}

fn start_diff() -> Result<(std::process::Child, CodeClient), Box<dyn std::error::Error>> {
    let (mut command, path) =
        mock(&json!({"version":1,"scenario":"code-diff","invocation":"first"}))?;
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut banner = String::new();
    BufReader::new(child.stdout.as_mut().ok_or("missing stdout")?).read_line(&mut banner)?;
    fs::remove_file(path)?;
    let base = banner
        .split_whitespace()
        .find(|word| word.starts_with("http://"))
        .ok_or("missing address")?;
    let client = CodeClient::new(&CodeConfig {
        base_url: base.to_owned(),
        password: "test-pass".to_owned(),
    })?;
    Ok((child, client))
}

#[tokio::test]
async fn only_the_second_review_history_read_waits_and_adds_a_message() -> TestResult {
    use std::time::{Duration, Instant};
    use tokio::time::timeout;

    let (mut child, client) = start_diff()?;
    let chats = client.chats().await?;
    let chat = chats
        .iter()
        .find(|chat| chat.title.contains("search box"))
        .ok_or("missing review chat")?;
    let sessions = client.sessions(&chat.id).await?;
    let session = &sessions.first().ok_or("missing session")?.id;
    let history = || client.messages(&chat.id, session);
    let quick = Duration::from_secs(1);
    let first = timeout(quick, history()).await??;
    assert_eq!(first.len(), 2);
    let mut events = client.events(&chat.id);
    client
        .prompt_async(
            &chat.id,
            session,
            &[opencode_client::PromptPart::Text {
                text: "slow notool".to_owned(),
            }],
            None,
            None,
            None,
        )
        .await?;

    let mut answer = None;
    loop {
        let event = timeout(quick, events.recv())
            .await?
            .ok_or("stream closed")?;
        match event {
            opencode_client::CodeEvent::PartUpdated { part, .. } if part.kind == "text" => {
                answer = part.text;
            }
            opencode_client::CodeEvent::SessionIdle { .. } => break,
            _ => {}
        }
    }
    drop(events);
    let answer = answer.ok_or("no streamed reply")?;

    let start = Instant::now();
    let second = history();
    tokio::pin!(second);
    assert!(timeout(Duration::from_millis(100), &mut second)
        .await
        .is_err());
    timeout(quick, client.chats()).await??;
    let refreshed = second.await?;
    assert!(start.elapsed() >= Duration::from_secs(2));
    let later = timeout(quick, history()).await??;
    assert!(child.wait()?.success());
    for messages in [&refreshed, &later] {
        assert_eq!(messages.len(), first.len() + 3);
        let reply = &messages[first.len() + 1];
        assert_eq!(reply.info.role, "assistant");
        assert_eq!(reply.parts.len(), 2);
        assert_eq!(reply.parts[1].text.as_ref(), Some(&answer));
        let (last, previous) = messages.split_last().ok_or("no messages")?;
        assert_eq!(last.info.role, "assistant");
        assert!(previous.iter().all(|entry| entry.info.id != last.info.id));
        assert_eq!(last.parts[0].text.as_deref(), Some("History refreshed."));
    }
    Ok(())
}

#[tokio::test]
async fn workload_matches_manifest_after_reset() -> TestResult {
    let (mut child, client) = start_diff()?;
    let chats = client.chats().await?;
    let chat = chats
        .iter()
        .find(|chat| chat.title.contains("search box"))
        .ok_or("missing review chat")?;
    let sessions = client.sessions(&chat.id).await?;
    let diff = client
        .diff(&chat.id, &sessions.first().ok_or("missing session")?.id)
        .await?;
    assert!(child.wait()?.success());

    let files = diff.len();
    let changed_lines = diff
        .iter()
        .map(|entry| entry.additions + entry.deletions)
        .sum::<u32>();
    assert_eq!((files, changed_lines), (100, 2_000));
    let stat = chat.stat.as_ref().ok_or("missing compare")?;
    assert_eq!(
        (stat.files, stat.additions, stat.deletions),
        (Some(100), Some(2_000), Some(0))
    );
    let mut contents = String::new();
    for (index, entry) in diff.iter().enumerate() {
        let number = index + 1;
        assert_eq!(entry.file, format!("fixture-{number:03}.txt"));
        assert_eq!(entry.status, FileStatus::Added);
        assert_eq!((entry.additions, entry.deletions), (20, 0));
        let (_, hunk) = entry
            .patch
            .split_once("@@ -0,0 +1,20 @@\n")
            .ok_or("missing added-file hunk")?;
        assert_eq!(hunk.lines().count(), 20);
        for (line, addition) in hunk.split_inclusive('\n').enumerate() {
            assert_eq!(addition, format!("+File {number} line {}\n", line + 1));
            contents.push_str(addition.strip_prefix('+').ok_or("expected addition")?);
        }
    }

    let manifest: Value =
        serde_json::from_slice(&fs::read("../../tests/fixtures/performance/v1.json")?)?;
    assert_eq!(manifest["version"], 1);
    let expected = &manifest["scenarios"]["code-diff"];
    assert_eq!(expected["files"], files);
    assert_eq!(expected["changed_lines"], changed_lines);
    assert_eq!(expected["bytes"], contents.len());
    assert_eq!(
        expected["digest"],
        format!("{:x}", Sha256::digest(contents.as_bytes()))
    );
    Ok(())
}
