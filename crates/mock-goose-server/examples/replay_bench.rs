//! Measure public ACP replay against the resettable loopback workload controller.

use std::collections::HashMap;
use std::error::Error;
use std::fs::File;
use std::io::{BufWriter, Write as _};
use std::net::{Ipv4Addr, SocketAddrV4};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use goose_acp_client::{
    AcpClient, AcpEvent, ConnectConfig, ContentBlock, MessageChunk, SessionKind, SessionQuery,
    SessionUpdate,
};
use serde_json::{json, Value};
use sha2::{Digest as _, Sha256};
use tokio::sync::mpsc;
use uuid::Uuid;

const MANIFEST: &[u8] = include_bytes!("../../../tests/fixtures/performance/v1.json");
const LIMIT: Duration = Duration::from_secs(30);
type Diagnostic<T> = Result<T, &'static str>;

struct Options {
    controller: String,
    goose: ConnectConfig,
    revision: String,
    output: PathBuf,
}

fn is_digest(value: &str, length: usize) -> bool {
    value.len() == length
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

impl Options {
    fn parse() -> Result<Self, Box<dyn Error>> {
        let mut values = HashMap::new();
        let mut args = std::env::args().skip(1);
        while let Some(key) = args.next() {
            if !matches!(key.as_str(), "--controller" | "--revision" | "--output") {
                return Err("expected --controller URL --revision SHA --output PATH".into());
            }
            if values
                .insert(key, args.next().ok_or("missing option value")?)
                .is_some()
            {
                return Err("duplicate option".into());
            }
        }
        let controller = values.remove("--controller").ok_or("missing controller")?;
        let address: SocketAddrV4 = controller
            .trim_end_matches('/')
            .strip_prefix("http://")
            .ok_or("expected loopback HTTP controller")?
            .parse()?;
        if *address.ip() != Ipv4Addr::LOCALHOST || address.port() == 0 {
            return Err("expected loopback controller with a positive port".into());
        }
        let revision = values.remove("--revision").ok_or("missing revision")?;
        if !is_digest(&revision, 40) {
            return Err("expected lowercase commit SHA".into());
        }
        Ok(Self {
            controller: format!("http://{address}"),
            goose: ConnectConfig {
                // The fixture controller owns the mock on this fixed port after reset.
                base_url: "http://127.0.0.1:3285".to_owned(),
                secret: "mock-secret".to_owned(),
                fingerprint: None,
            },
            revision,
            output: values
                .remove("--output")
                .ok_or("missing output path")?
                .into(),
        })
    }
}

fn variable(name: &str) -> Result<String, Box<dyn Error>> {
    let value = std::env::var(name).map_err(|_| format!("missing {name}"))?;
    if value.trim().is_empty() || value.len() > 180 || value.chars().any(char::is_control) {
        return Err(format!("invalid {name}").into());
    }
    Ok(value)
}

fn machine(revision: &str) -> Result<Value, Box<dyn Error>> {
    if !cfg!(all(target_os = "linux", target_arch = "x86_64")) || cfg!(debug_assertions) {
        return Err("client-replay requires a Linux x86_64 release build".into());
    }
    let machine = variable("REPLAY_MACHINE_KEY")?;
    let image = variable("REPLAY_RUNNER_IMAGE")?;
    let mock = variable("REPLAY_MOCK_REVISION")?;
    if !is_digest(&machine, 64) || !is_digest(&image, 64) || !is_digest(&mock, 40) {
        return Err("invalid machine, image or mock identity".into());
    }
    let cpu = variable("REPLAY_CPU")?;
    let mut hash = Sha256::new();
    std::io::copy(&mut File::open(std::env::current_exe()?)?, &mut hash)?;
    Ok(json!({
        "profile":"client-replay", "case":"client-replay", "metric":"load_to_decoded_history",
        "unit":"ms", "method":"public-acp-session-load-v1", "route":"loopback",
        "cache":"fresh-reset", "cadence":"fixture", "scheme":"client-replay",
        "build_mode":"release", "source_sha":revision, "mock_revision":mock,
        "app_hash":format!("{:x}",hash.finalize()), "fixture_bytes":MANIFEST.len(),
        "fixture_digest":format!("{:x}",Sha256::digest(MANIFEST)),
        "device_key":machine, "machine_key":machine, "runner_image":image, "cpu":cpu,
        "device_model":cpu, "os":variable("REPLAY_OS")?, "rust":variable("REPLAY_RUST")?,
        "power":variable("REPLAY_POWER")?, "xcode":"not-applicable", "thermal":"not-applicable",
        "symbols":"not-applicable","trace":"none"
    }))
}

struct Fixture<'a> {
    name: String,
    size: usize,
    expected: &'a Value,
}

impl<'a> Fixture<'a> {
    fn history(manifest: &'a Value, size: usize) -> Diagnostic<Self> {
        let name = format!("history-{size}");
        let expected = &manifest["scenarios"][&name];
        if manifest["version"] != 1 || expected["items"] != size {
            return Err("invalid-fixture");
        }
        Ok(Self {
            name,
            size,
            expected,
        })
    }

    async fn reset(&self, http: &reqwest::Client, controller: &str, id: &str) -> Diagnostic<()> {
        let params = json!({"version":1, "scenario":self.name, "invocation":id});
        let receipt = post(http, controller, "reset", &params).await?;
        let mut expected = self.expected.clone();
        expected["version"] = json!(1);
        expected["scenario"] = json!(self.name);
        expected["invocation"] = json!(id);
        expected["ready"] = json!(true);
        if receipt != expected {
            return Err("wrong-reset-receipt");
        }
        Ok(())
    }
}

async fn post(
    http: &reqwest::Client,
    controller: &str,
    path: &str,
    body: &Value,
) -> Diagnostic<Value> {
    let response = http
        .post(format!("{controller}/{path}"))
        .json(body)
        .send()
        .await
        .map_err(|_| "controller-unreachable")?;
    // Both controller replies are small records; cap even a chunked reply
    // that omits Content-Length before handing its bytes to the JSON parser.
    let mut response = response
        .error_for_status()
        .map_err(|_| "controller-rejected")?;
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "invalid-controller-response")?
    {
        if chunk.len() > 4096 - bytes.len() {
            return Err("controller-response-too-large");
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|_| "invalid-controller-response")
}

fn text(chunk: MessageChunk) -> Diagnostic<String> {
    match chunk.content {
        ContentBlock::Text { text, .. } => Ok(text),
        _ => Err("unexpected-content"),
    }
}

fn item(index: usize, updates: &mut impl Iterator<Item = SessionUpdate>) -> Diagnostic<String> {
    match (index % 3, updates.next()) {
        (1, Some(SessionUpdate::UserMessageChunk(chunk))) if chunk.message_id.is_none() => {
            text(chunk)
        }
        (0, Some(SessionUpdate::AgentMessageChunk(chunk)))
            if chunk.message_id == Some(format!("answer_{index}")) =>
        {
            text(chunk)
        }
        (2, Some(SessionUpdate::ToolCall(call))) => {
            let id = format!("call_{index}");
            if call.tool_call_id != id
                || call.kind.as_deref() != Some("execute")
                || call.status.as_deref() != Some("pending")
            {
                return Err("wrong-tool-call");
            }
            match updates.next() {
                Some(SessionUpdate::ToolCallUpdate(done))
                    if done.tool_call_id == id && done.status.as_deref() == Some("completed") =>
                {
                    call.title.ok_or("missing-tool-title")
                }
                _ => Err("wrong-tool-completion"),
            }
        }
        _ => Err("wrong-update-order"),
    }
}

struct Measurement {
    elapsed: Duration,
    bytes: usize,
    digest: String,
}

fn verify(
    fixture: &Fixture<'_>,
    updates: Vec<SessionUpdate>,
    elapsed: Duration,
) -> Diagnostic<Measurement> {
    let mut updates = updates.into_iter();
    let mut hash = Sha256::new();
    let mut bytes = 0;
    for index in 1..=fixture.size {
        let content = item(index, &mut updates)?;
        hash.update(content.as_bytes());
        bytes += content.len();
    }
    let digest = format!("{:x}", hash.finalize());
    if updates.next().is_some()
        || fixture.expected["bytes"] != bytes
        || fixture.expected["digest"] != digest
    {
        return Err("wrong-replay-payload");
    }
    Ok(Measurement {
        elapsed,
        bytes,
        digest,
    })
}

async fn receive(
    events: &mut mpsc::Receiver<AcpEvent>,
    sid: &str,
    updates: &mut Vec<SessionUpdate>,
    total: usize,
) -> Diagnostic<()> {
    while updates.len() < total {
        match events.recv().await {
            Some(AcpEvent::Update { session_id, update }) if session_id == sid => {
                updates.push(update);
            }
            Some(_) => return Err("unexpected-event"),
            None => return Err("incomplete-replay"),
        }
    }
    Ok(())
}

async fn measure(opts: &Options, fixture: &Fixture<'_>) -> Diagnostic<Measurement> {
    let (client, mut events, _) = AcpClient::connect(&opts.goose)
        .await
        .map_err(|_| "connect-failed")?;
    let query = SessionQuery::new(&[SessionKind::User], None);
    let page = client
        .session_list(&query)
        .await
        .map_err(|_| "list-failed")?;
    let mut matching = page
        .sessions
        .into_iter()
        .filter(|row| row.display_title() == "Seeded example chat");
    let session = matching.next().ok_or("missing-seed")?;
    if matching.next().is_some() {
        return Err("ambiguous-seed");
    }
    let total = fixture.size + (fixture.size + 1) / 3;
    let mut updates = Vec::with_capacity(total);
    let sid = &session.session_id;
    let start = Instant::now();
    let load = async {
        client
            .session_load(sid, "/home/demo")
            .await
            .map_err(|_| "load-failed")
    };
    let _ = tokio::try_join!(load, receive(&mut events, sid, &mut updates, total))?;
    let elapsed = start.elapsed();
    // A subsequent reply on the same socket drains anything queued behind the expected updates.
    client
        .session_list(&query)
        .await
        .map_err(|_| "barrier-failed")?;
    if !events.is_empty() {
        return Err("extra-replay-event");
    }
    verify(fixture, updates, elapsed)
}

async fn invocation(
    http: &reqwest::Client,
    opts: &Options,
    fixture: &Fixture<'_>,
    id: &str,
) -> Diagnostic<Measurement> {
    fixture.reset(http, &opts.controller, id).await?;
    let measured = measure(opts, fixture).await?;
    let counts = post(http, &opts.controller, "counts", &json!({"invocation":id})).await?;
    if counts["invocation"] != id || counts["loads"] != 1 || counts["prompts"] != 0 {
        return Err("wrong-observed-workload");
    }
    Ok(measured)
}

fn observation(base: &Value, fixture: &Fixture<'_>, result: &Diagnostic<Measurement>) -> Value {
    let mut row = base.clone();
    row["scenario"] = json!(fixture.name);
    row["item_count"] = json!(fixture.size);
    row["pass"] = json!(result.is_ok());
    row["failure"] = json!(result.as_ref().err());
    row["value"] = json!(result
        .as_ref()
        .ok()
        .map(|m| m.elapsed.as_secs_f64() * 1000.0));
    row["decoded_items"] = json!(result.as_ref().ok().map(|_| fixture.size));
    row["decoded_bytes"] = json!(result.as_ref().ok().map(|m| m.bytes));
    row["decoded_digest"] = json!(result.as_ref().ok().map(|m| &m.digest));
    row
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let opts = Options::parse()?;
    let mut base = machine(&opts.revision)?;
    let manifest: Value = serde_json::from_slice(MANIFEST)?;
    let http = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .build()?;
    let mut output = BufWriter::new(File::create_new(&opts.output)?);
    let mut failed = false;
    for set in 1..=2 {
        base["run"] = json!(Uuid::new_v4().to_string());
        base["set"] = json!(set);
        for size in [50, 200, 600] {
            let fixture = Fixture::history(&manifest, size)?;
            for iteration in 0..=10 {
                let id = Uuid::new_v4().to_string();
                base["invocation"] = json!(id);
                base["iteration"] = json!(iteration);
                base["warmup"] = json!(iteration == 0);
                let measured = tokio::time::timeout(LIMIT, invocation(&http, &opts, &fixture, &id))
                    .await
                    .unwrap_or(Err("timeout"));
                failed |= measured.is_err();
                serde_json::to_writer(&mut output, &observation(&base, &fixture, &measured))?;
                writeln!(output)?;
                output.flush()?;
            }
        }
    }
    if failed {
        return Err("one or more replay invocations failed; see the JSONL output".into());
    }
    Ok(())
}
