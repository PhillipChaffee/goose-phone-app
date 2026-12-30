use serde_json::{json, Value};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;

pub(crate) type Out = mpsc::UnboundedSender<Message>;

pub(crate) fn notify(out: &Out, method: &str, params: &Value) {
    let frame = json!({"jsonrpc":"2.0","method":method,"params":params});
    let _ = out.send(Message::Text(frame.to_string().into()));
}

pub(crate) fn session_update(out: &Out, sid: &str, update: &Value) {
    notify(
        out,
        "session/update",
        &json!({"sessionId": sid, "update": update}),
    );
}

const fn canned(code: i64) -> &'static str {
    match code {
        -32700 => "Parse error",
        -32600 => "Invalid Request",
        -32601 => "Method not found",
        -32602 => "Invalid params",
        -32002 => "Resource not found",
        _ => "Internal error",
    }
}

pub(crate) fn error_frame(id: &Value, code: i64, reason: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":canned(code),"data":reason}})
}

pub(crate) fn response_frame(id: &Value, result: Result<Value, (i64, String)>) -> Value {
    match result {
        Ok(result) => json!({"jsonrpc":"2.0","id":id,"result":result}),
        Err((code, reason)) => error_frame(id, code, &reason),
    }
}

#[cfg(test)]
mod tests;
