# Where the phone and servers keep your data

## Reconnecting on this phone

Goose and Code each remember a local account for each server. After reopening the app, enter the credential for the selected account in Settings and connect as usual. **Test connection** only tests the Goose form. It leaves both saved selections alone.

- To change accounts at the same address, choose **Use a different account** under the relevant service. Pick **New account** or a numbered account you have used before, enter its credential and connect. The selection takes effect after that service accepts the connection.
- During a live session, changing credentials or returning to a server you left can default to **New account**. Select the previous numbered account explicitly if you are rotating its credential. Editing a server URL clears the credential for that service.
- If the server was rebuilt or now represents a different account, choose **New account** even when the address is unchanged. Neither service can confirm the local selection. After an app restart, using the ordinary reconnect path for a different account could associate saved history with the wrong user.

### What survives a restart

| Data | Who writes it and when | What you see after reopening |
| --- | --- | --- |
| `settings` | The phone saves the connection addresses, working directory and optional certificate fingerprint. | Settings restores these values. Enter the Goose secret or Code password again. |
| `accounts` | The phone records the local account selection after that service accepts the connection. | Reconnecting to that account restores its local records. Scope includes the service, normalized endpoint and applicable certificate pin. |
| `lost_asks.<id>` | The phone journals arriving Goose permission requests for the selected account and records acknowledgement of a loss notice. | An interrupted request can show a notice. Dismissing it grants no permission. |
| `code_cache.<id>` | The phone caches Code transcripts and review marks by account and chat. | Cached history can appear while the chat wakes. The server supplies authoritative history. |
| Goose history | The Goose server persists the session. | Opening the chat replays server history. See [what a disconnected chat can recover](permission-durability.md#what-happens-on-disconnect). |
| Code history | The manager owns the chat record and workspace. The chat's OpenCode server stores its session. | Reopening wakes a sleeping chat and fetches its history. |
| Credentials, drafts and pending files | Credentials and unsent composer contents live in memory. | Re-enter credentials after restarting. Unsent drafts and files do not survive a restart or account switch. |

The permission journal records when a reply is waiting to be written. It never stores the chosen answer. If the app closes mid-write, it can report an unknown outcome after restart. Sending the bytes to the socket does not prove Goose received them. After reconnecting, check the chat before taking another action. A notice cannot approve or retry the request.

The file suffix is a random local identifier. Account keys contain no password, secret or credential hash. The app leaves earlier unassigned `lost_asks` and `code_cache` records intact and does not display them as another account’s data. When it cannot read an account file, the app warns that local recovery is unavailable and keeps the affected connection’s new data in memory. See the [connection and restart tests](refactor/results.md#account-identity).

## Android storage

On a fresh install, Goose keeps its settings and local chat records in
`no_backup/goose-mobile` inside the app’s private storage. Android excludes
that folder from automatic backups. If an older installation already has
a data folder under its home directory, Goose keeps using that folder.
The [emulator check](refactor/mobile-targets.md#android-webview-diagnosis)
confirmed that Android created the folder. A separate WebView crash blocked
verification of saved settings after restart.

## Open questions

Goose replay timing and the precise server-side cleanup sequence depend on
the server version and transport. The Code manager and OpenCode store also
depend on the deployed versions. Check grant persistence, event support and
container restart behavior on the target version before promising recovery.
The loopback mocks cannot establish those properties for a private deployment.

The historical investigation records the versions, mock observations and open
questions about gateway updates, job cleanup, tool side effects, binary attachments
and replayed message timestamps.
[Original storage observations](https://github.com/PhillipChaffee/goose-phone-app/blob/89b9fff4ed351269f0476c2d61e453bb1cedbfe3/docs/where-state-lives.md)
