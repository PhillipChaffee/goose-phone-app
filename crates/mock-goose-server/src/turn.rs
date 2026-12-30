use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value};
use tokio::sync::{oneshot, Notify};
use tokio_tungstenite::tungstenite::Message;

use crate::rpc::{error_frame, notify, session_update, Out};
use crate::state::{now_epoch, stamp, Shared};
use crate::workload::Scenario;

static SERVER_REQ_ID: AtomicU64 = AtomicU64::new(1);

pub(crate) type Pending = Arc<Mutex<HashMap<String, oneshot::Sender<Value>>>>;

pub(crate) type InFlight = Arc<Mutex<HashMap<String, Abandoned>>>;

pub(crate) struct Abandoned {
    sid: String,
    user_text: String,
    prompt: Vec<Value>,
}

pub(crate) fn abandon(state: &Shared, round: Abandoned) {
    let now = stamp(now_epoch()).rfc3339;
    let mut s = state.lock().unwrap();
    if let Some(data) = s.sessions.get_mut(&round.sid) {
        data.conversation.extend(round.prompt);
        data.message_count += 1;
        data.updated_at = now.clone();
        data.sort_at = now;
        if !data.user_set_name && data.title.is_empty() {
            data.title = auto_title(&round.user_text);
        }
    }
}

#[derive(Default)]
pub(crate) struct TurnCancellations(Mutex<HashMap<String, Arc<Notify>>>);

impl TurnCancellations {
    pub(crate) fn begin(&self, sid: &str) -> Arc<Notify> {
        let cancel = Arc::new(Notify::new());
        self.0
            .lock()
            .unwrap()
            .insert(sid.to_owned(), cancel.clone());
        cancel
    }

    pub(crate) fn stop(&self, sid: &str) {
        if let Some(cancel) = self.0.lock().unwrap().get(sid) {
            cancel.notify_one();
        }
    }

    pub(crate) fn finish(&self, sid: &str, cancel: &Arc<Notify>) {
        let mut active = self.0.lock().unwrap();
        if active
            .get(sid)
            .is_some_and(|current| Arc::ptr_eq(current, cancel))
        {
            active.remove(sid);
        }
    }
}

struct Turn {
    out: Out,
    sid: String,
    cancel: Arc<Notify>,
    delay: Duration,
    record: Vec<Value>,
    attachments: usize,
}

struct Cancelled;

impl Turn {
    fn emit(&mut self, update: Value) {
        session_update(&self.out, &self.sid, &update);
        self.record.push(update);
    }

    async fn step(&self) -> Result<(), Cancelled> {
        self.pause(self.delay).await
    }

    async fn pause(&self, delay: Duration) -> Result<(), Cancelled> {
        tokio::select! {
            biased;
            () = self.cancel.notified() => Err(Cancelled),
            () = tokio::time::sleep(delay) => Ok(()),
        }
    }

    async fn think(&mut self) -> Result<(), Cancelled> {
        for part in ["Let me think about ", "what you're asking…"] {
            self.step().await?;
            self.emit(
                json!({"sessionUpdate":"agent_thought_chunk","messageId":"th_1",
                       "content":{"type":"text","text":part}}),
            );
        }
        Ok(())
    }

    async fn ask_permission(&self, pending: &Pending) -> Result<bool, Cancelled> {
        let (tx, rx) = oneshot::channel();
        let request_id = format!("srv-{}", SERVER_REQ_ID.fetch_add(1, Ordering::Relaxed));
        pending
            .lock()
            .unwrap()
            .insert(format!("\"{request_id}\""), tx);
        let session_id = &self.sid;
        let frame = json!({"jsonrpc":"2.0","id":request_id,"method":"session/request_permission","params":{
        "sessionId": session_id,
        "toolCall": {"toolCallId":"tc_1","title":"shell: uname -a","kind":"execute","rawInput":{"command":"uname -a"}},
        "options": [
            {"optionId":"allow_always","name":"allow_always","kind":"allow_always"},
            {"optionId":"allow_once","name":"allow_once","kind":"allow_once"},
            {"optionId":"reject_once","name":"reject_once","kind":"reject_once"},
            {"optionId":"reject_always","name":"reject_always","kind":"reject_always"}
        ]}});
        let _ = self.out.send(Message::Text(frame.to_string().into()));

        let outcome = tokio::select! {
            r = rx => r.unwrap_or(Value::Null),
            () = self.cancel.notified() => return Err(Cancelled),
        };
        Ok(outcome
            .pointer("/outcome/optionId")
            .and_then(Value::as_str)
            .is_some_and(|o| o.starts_with("allow")))
    }

    async fn tool_call(&mut self, pending: &Pending) -> Result<(), Cancelled> {
        self.step().await?;
        self.emit(
            json!({"sessionUpdate":"tool_call","toolCallId":"tc_1","title":"shell: uname -a",
                   "kind":"execute","status":"pending","rawInput":{"command":"uname -a"},
                   "_meta":{"goose":{"toolCall":{"toolName":"developer__shell","extensionName":"developer"}}}}),
        );

        if self.ask_permission(pending).await? {
            self.emit(
                json!({"sessionUpdate":"tool_call_update","toolCallId":"tc_1","status":"in_progress"}),
            );
            self.step().await?;
            self.emit(
                json!({"sessionUpdate":"tool_call_update","toolCallId":"tc_1","status":"completed",
                       "content":[{"type":"content","content":{"type":"text","text":"Linux goose-box 6.8.0 x86_64 GNU/Linux"}}]}),
            );
        } else {
            self.emit(
                json!({"sessionUpdate":"tool_call_update","toolCallId":"tc_1","status":"failed",
                       "content":[{"type":"content","content":{"type":"text","text":"Tool call rejected by the user"}}]}),
            );
        }
        Ok(())
    }

    async fn edit_call(&mut self) -> Result<(), Cancelled> {
        self.step().await?;
        self.emit(
            json!({"sessionUpdate":"tool_call","toolCallId":"tc_2",
                   "title":"edit: src/scheduler.rs","kind":"edit","status":"in_progress",
                   "_meta":{"goose":{"toolCall":{"toolName":"developer__text_editor","extensionName":"developer"}}}}),
        );
        self.step().await?;
        self.emit(
            json!({"sessionUpdate":"tool_call_update","toolCallId":"tc_2","status":"completed",
                   "content":[{"type":"diff","path":"src/scheduler.rs",
                               "oldText":"fn tick() {\n    sleep(1);\n}\n",
                               "newText":"fn tick() {\n    sleep(2);\n    log(\"tick\");\n}\n"}]}),
        );
        Ok(())
    }

    async fn plain_call(&mut self) -> Result<(), Cancelled> {
        self.step().await?;
        self.emit(
            json!({"sessionUpdate":"tool_call","toolCallId":"tc_3",
                   "title":"memory: remember_memory","status":"in_progress",
                   "_meta":{"goose":{"toolCall":{"toolName":"memory__remember_memory","extensionName":"memory"}}}}),
        );
        self.step().await?;
        self.emit(
            json!({"sessionUpdate":"tool_call_update","toolCallId":"tc_3","status":"completed",
                   "content":[{"type":"content","content":{"type":"text",
                               "text":"Remembered: the box is Linux x86_64."}}]}),
        );
        Ok(())
    }

    async fn answer(
        &mut self,
        answer: Answer,
        batch: usize,
        interval: Option<Duration>,
    ) -> Result<(), Cancelled> {
        if self.attachments > 0 {
            let n = self.attachments;
            let plural = if n == 1 { "" } else { "s" };
            self.step().await?;
            self.emit(
                json!({"sessionUpdate":"agent_message_chunk","messageId":"m_1",
                   "content":{"type":"text","text":format!("Got {n} attachment{plural}.\n\n")}}),
            );
        }
        let chunks: Vec<String> = match answer {
            Answer::Paragraphs => (1..=40).map(|i| format!("Line {i}\n\n")).collect(),
            Answer::Slow => (1..=40)
                .map(|i| format!("chunk {i} of a very long streaming answer… "))
                .collect(),
            Answer::Showcase => vec![
                "Here's what I found:\n\n".into(),
                "1. Your server is a **Linux x86_64** box\n".into(),
                "2. Everything looks healthy\n\n".into(),
                "```bash\nuname -a  # the command I ran\n```\n\n".into(),
                "| Check | Result |\n|---|---|\n| Kernel | 6.8.0 |\n| Arch | x86_64 |\n\n".into(),
                "Anything ~~broken~~ else you'd like me to look at?".into(),
            ],
        };
        let mut cadence = interval.map(|period| {
            let mut ticks = tokio::time::interval_at(tokio::time::Instant::now() + period, period);
            ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            ticks
        });
        for (index, chunk) in chunks.into_iter().enumerate() {
            if index % batch == 0 {
                if let Some(ticks) = &mut cadence {
                    tokio::select! {
                        biased;
                        () = self.cancel.notified() => return Err(Cancelled),
                        _ = ticks.tick() => {}
                    }
                } else {
                    self.step().await?;
                }
            }
            self.emit(
                json!({"sessionUpdate":"agent_message_chunk","messageId":"m_1",
                       "content":{"type":"text","text":chunk}}),
            );
        }
        Ok(())
    }

    async fn script(&mut self, pending: &Pending, script: &Script) -> Result<(), Cancelled> {
        self.think().await?;
        for step in &script.steps {
            match *step {
                Step::Shell => self.tool_call(pending).await?,
                Step::Edit => self.edit_call().await?,
                Step::Plain => self.plain_call().await?,
            }
        }
        let (answer, batch, interval) = match script.scenario {
            Scenario::Even => (Answer::Paragraphs, 1, Some(Duration::from_millis(40))),
            Scenario::Burst => (Answer::Paragraphs, 10, Some(Duration::from_millis(400))),
            Scenario::AnswerDelay => {
                self.pause(Duration::from_millis(500)).await?;
                (script.answer, 1, None)
            }
            _ => (script.answer, 1, None),
        };
        self.answer(answer, batch, interval).await
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Shell,
    Edit,
    Plain,
}

#[derive(Clone, Copy)]
enum Answer {
    Showcase,
    Slow,
    Paragraphs,
}

struct Script {
    scenario: Scenario,
    steps: Vec<Step>,
    answer: Answer,
}

impl Script {
    fn from_prompt(user_text: &str) -> Self {
        let text = user_text.to_lowercase();
        let mut steps = Vec::new();
        if !text.contains("notool") {
            steps.push(Step::Shell);
        }
        if text.contains("diff") {
            steps.push(Step::Edit);
        }
        if text.contains("nokind") {
            steps.push(Step::Plain);
        }
        let answer = if text == "slow notool paragraphs" {
            Answer::Paragraphs
        } else if text.contains("slow") {
            Answer::Slow
        } else {
            Answer::Showcase
        };
        Self {
            steps,
            answer,
            scenario: Scenario::Seeded,
        }
    }
}

pub(crate) async fn run_turn(
    request_id: Value,
    params: Value,
    out: Out,
    state: Shared,
    pending: Pending,
    cancel: Arc<Notify>,
    in_flight: InFlight,
) {
    let sid = params
        .get("sessionId")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let prompt: Vec<Value> = params
        .get("prompt")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let user_text = prompt
        .iter()
        .find(|block| block.get("type").and_then(Value::as_str) == Some("text"))
        .and_then(|block| block.get("text"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let attachments = prompt
        .iter()
        .filter(|block| block.get("type").and_then(Value::as_str) != Some("text"))
        .count();

    if !state.lock().unwrap().sessions.contains_key(&sid) {
        let frame = error_frame(&request_id, -32002, &format!("session not found: {sid}"));
        let _ = out.send(Message::Text(frame.to_string().into()));
        return;
    }

    let mut script = Script::from_prompt(&user_text);
    script.scenario = state.lock().unwrap().scenario;
    script.answer = match script.scenario {
        Scenario::Even | Scenario::Burst => Answer::Showcase,
        Scenario::Slow => Answer::Slow,
        _ => script.answer,
    };
    let mut turn = Turn {
        out,
        sid,
        cancel,
        delay: Duration::from_millis(match script.answer {
            Answer::Showcase => 150,
            Answer::Slow => 400,
            Answer::Paragraphs => 800,
        }),
        record: Vec::new(),
        attachments,
    };

    let prompt_record: Vec<Value> = prompt
        .into_iter()
        .map(|content| json!({"sessionUpdate": "user_message_chunk", "content": content}))
        .collect();
    turn.record.extend(prompt_record.iter().cloned());

    let round_key = request_id.to_string();
    in_flight.lock().unwrap().insert(
        round_key.clone(),
        Abandoned {
            sid: turn.sid.clone(),
            user_text: user_text.clone(),
            prompt: prompt_record,
        },
    );

    notify(
        &turn.out,
        "_goose/unstable/session/update",
        &json!({"sessionId": turn.sid, "update": {"sessionUpdate":"usage_update","used":18432,"contextLimit":128_000}}),
    );

    let stop_reason = if turn.script(&pending, &script).await.is_ok() {
        turn.emit(
            json!({"sessionUpdate":"session_info_update","title":auto_title(&user_text),
                   "updatedAt":"2026-08-21T12:00:00Z"}),
        );
        notify(
            &turn.out,
            "_goose/unstable/session/update",
            &json!({"sessionId": turn.sid, "update": {"sessionUpdate":"usage_update","used":21580,"contextLimit":128_000}}),
        );
        "end_turn"
    } else {
        "cancelled"
    };

    in_flight.lock().unwrap().remove(&round_key);

    let Turn {
        out, sid, record, ..
    } = turn;
    finish(
        &out,
        &state,
        &sid,
        &request_id,
        record,
        stop_reason,
        &user_text,
    );
}

fn auto_title(user_text: &str) -> String {
    let words: Vec<&str> = user_text.split_whitespace().take(5).collect();
    if words.is_empty() {
        "New chat".to_string()
    } else {
        words.join(" ")
    }
}

fn finish(
    out: &Out,
    state: &Shared,
    sid: &str,
    request_id: &Value,
    record: Vec<Value>,
    stop_reason: &str,
    user_text: &str,
) {
    {
        let now = stamp(now_epoch()).rfc3339;
        let mut s = state.lock().unwrap();
        if let Some(data) = s.sessions.get_mut(sid) {
            data.conversation.extend(record);
            data.message_count += 2;
            data.snippet = format!("Re: {user_text}");
            data.updated_at = now.clone();
            data.sort_at = now;
            if !data.user_set_name && data.title.is_empty() {
                data.title = auto_title(user_text);
            }
        }
    }
    let frame = json!({"jsonrpc":"2.0","id":request_id,"result":{"stopReason":stop_reason}});
    let _ = out.send(Message::Text(frame.to_string().into()));
}

#[cfg(test)]
mod tests;
