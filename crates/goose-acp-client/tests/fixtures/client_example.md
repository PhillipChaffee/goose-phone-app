```no_run
# async fn demo() -> Result<(), goose_acp_client::AcpError> {
use goose_acp_client::{AcpClient, ConnectConfig, ContentBlock};

let cfg = ConnectConfig {
    base_url: "https://goose-box.tailnet.ts.net".into(),
    secret: "my-secret".into(),
    fingerprint: None,
};
let (client, mut events, info) = AcpClient::connect(&cfg).await?;
println!("connected to {} {}", info.agent_name, info.agent_version);
let session = client.session_new("/home/me").await?;
let stop = client
    .prompt(&session.session_id, &[ContentBlock::text("Hello goose!")])
    .await?;
# let _ = (stop, events.recv().await);
# Ok(())
# }
```
