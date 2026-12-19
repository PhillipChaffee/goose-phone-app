# Private Goose compatibility

**Unrun.** This refactor session excludes private traffic and signed-device actions. The [local comparison](mock-compatibility.md) and installed mock pilot provide separate evidence. Neither establishes compatibility with the private deployment.

Use this procedure only in an authorized private verification session. Follow [iPhone setup](../iphone-setup.md) with Code blank, a test-only Goose endpoint, a dedicated working directory and non-personal chats. Check the endpoint and account before opening history. Keep credentials, addresses, session IDs, paths, chat content, screenshots and raw logs out of Git.

| ID | Procedure | Evidence required | Result |
| --- | --- | --- | --- |
| LIVE-01 | Connect, authenticate, initialize ACP, list user sessions and open a known test chat. Send nothing. | The expected history loads and the connection stays usable. Record whether a fresh load was observed. | Unrun. No private connection. |
| LIVE-02 | Only with explicit model usage approval, send one short tool-free prompt in a new test chat. Observe streaming. Reopen the same chat while warm, then terminate the app, reconnect and explicitly select it again. | Count warm and relaunched loads separately using sanitized server observations where available. Verify one send and one complete exchange after relaunch. Mark replay unverified if a fresh server load cannot be established. | Unrun. No model usage. |
| LIVE-03 | Background the app or change network, then resume and reconnect to the same test session. Do not resend. | Check the original exchange appears once and no second prompt was submitted. Record connection and replay evidence separately. | Unrun. No private reconnect. |

For each trial record the full app revision, OS, route class, server, provider and model versions where applicable, synthetic prompt label, observed counts, completion time and outcome. Distinguish failed attempts from retries. Use only mocks for fault injection, destructive operations and repeated submissions.
