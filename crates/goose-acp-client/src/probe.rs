//! Pre-flight reachability / auth check, mirroring what goose Desktop does:
//! `GET /status` (unauthenticated) proves the server is up, and `GET /acp`
//! with the secret returning HTTP 406 (Not Acceptable) proves the secret is
//! valid — 406 is only reachable after auth passes.

use std::time::Duration;

use crate::client::normalize_base_url;

/// What a pre-flight check concluded about a server: whether a WebSocket
/// connection to it would succeed, and if it would not, why not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProbeOutcome {
    /// Server reachable and (if a secret was given) the secret was accepted.
    Ok,
    /// Server reachable but the secret was rejected (401/403).
    AuthFailed,
    /// Configuration, transport, trust or unexpected HTTP response failure.
    Unreachable(String),
}

/// Compatibility entry point for servers using default trust.
///
/// `true` cannot identify a certificate, so it returns
/// [`ProbeOutcome::Unreachable`] without connecting. Use
/// [`probe_with_fingerprint`] to verify a specific certificate.
pub async fn probe(base_url: &str, secret: &str, pinned: bool) -> ProbeOutcome {
    if pinned {
        return ProbeOutcome::Unreachable("a pinned probe requires fingerprint bytes".into());
    }
    probe_with_fingerprint(base_url, secret, None).await
}

/// Check server health and authentication without following redirects.
///
/// A SHA-256 fingerprint requires TLS and replaces chain and hostname
/// verification, exactly as for [`crate::AcpClient::connect`]. Without a
/// fingerprint, HTTPS uses Mozilla roots. Plain HTTP sends the secret in clear.
/// Connection attempts have a 10 s limit. Both requests share 15 s overall.
pub async fn probe_with_fingerprint(
    base_url: &str,
    secret: &str,
    expected_fingerprint: Option<[u8; 32]>,
) -> ProbeOutcome {
    let base = match normalize_base_url(base_url) {
        Ok(b) => b,
        Err(e) => return ProbeOutcome::Unreachable(e.to_string()),
    };

    if let Err(error) = crate::client::validate_transport(&base, expected_fingerprint) {
        return ProbeOutcome::Unreachable(error.to_string());
    }
    let builder = reqwest::Client::builder()
        .use_preconfigured_tls(crate::tls::client_config(expected_fingerprint))
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(10));
    let client = match builder.build() {
        Ok(c) => c,
        Err(e) => return ProbeOutcome::Unreachable(e.to_string()),
    };

    // reqwest's timeout starts over for every request.
    tokio::time::timeout(
        Duration::from_secs(15),
        check_server(&client, &base, secret),
    )
    .await
    .unwrap_or_else(|_| ProbeOutcome::Unreachable("connection test timed out".into()))
}

async fn check_server(client: &reqwest::Client, base: &str, secret: &str) -> ProbeOutcome {
    match client.get(format!("{base}/status")).send().await {
        Ok(resp) if resp.status().is_success() => {}
        Ok(resp) => {
            return ProbeOutcome::Unreachable(format!(
                "GET /status returned HTTP {}",
                resp.status().as_u16()
            ))
        }
        Err(e) => return transport_error(&e),
    }

    let mut req = client.get(format!("{base}/acp"));
    if !secret.is_empty() {
        req = req.header("X-Secret-Key", secret);
    }
    match req.send().await {
        Ok(resp) => match resp.status().as_u16() {
            // 406 is the documented auth-success signal: a plain GET /acp
            // only reaches content negotiation after the secret is accepted.
            406 => ProbeOutcome::Ok,
            401 | 403 => ProbeOutcome::AuthFailed,
            status => ProbeOutcome::Unreachable(format!(
                "GET /acp returned HTTP {status}, expected 406 — is this a goose server?"
            )),
        },
        Err(e) => transport_error(&e),
    }
}

// reqwest's display text omits the TLS cause. Only surface the verifier's
// diagnostic, since arbitrary nested errors can include request data.
fn transport_error(error: &reqwest::Error) -> ProbeOutcome {
    let mut cause = std::error::Error::source(error);
    while let Some(err) = cause {
        if let Some(rustls::Error::General(message)) = err.downcast_ref::<rustls::Error>() {
            if message.starts_with("server certificate fingerprint mismatch") {
                return ProbeOutcome::Unreachable(message.clone());
            }
        }
        cause = match err
            .downcast_ref::<std::io::Error>()
            .and_then(std::io::Error::get_ref)
        {
            Some(inner) => Some(inner),
            None => err.source(),
        };
    }
    ProbeOutcome::Unreachable(error.to_string())
}

#[cfg(test)]
#[expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test assertions: a failing unwrap or a wrong-variant panic is the failing check"
)]
mod tests;
