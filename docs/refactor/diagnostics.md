# Mobile development diagnostics

## Connecting a test build

Start the [loopback mocks](../../README.md#try-both-backends-with-local-mocks).
Set the Goose endpoint and working directory independently from the Code
endpoint. The standard Android emulator reaches the host at `10.0.2.2`;
the iOS Simulator uses `127.0.0.1`. The [project guide](../../AGENTS.md)
lists the debug seed variables. Use synthetic credentials. The compiler embeds
these defaults in debug builds, including the optimized fast profile.

On a fresh install, debug seeds prefill Settings. On a later launch, saved
addresses and working directory take precedence. Check the values shown in
Settings before connecting. The saved file omits credentials. To inspect a
synthetic saved-settings fixture, pass the path and the desired fields to
`scripts/read-saved-settings.py`. The reader can print `server_url`,
`code_server_url` and `working_dir`. Checking a certificate pin is part of
the connection itself.

## What each probe observes

| Probe | Observation |
| --- | --- |
| Goose protocol smoke | Connects and exercises the Goose protocol. Its optional modes send a prompt, change a session setting or observe disconnect detection. A supplied fingerprint applies to its TLS connections. |
| Code protocol smoke | Exercises manager and chat lifecycle, replies to a synthetic permission request, checks streamed output and diff, and deletes the disposable chat. Use the isolated Code test stack. |
| Code SSE probe | Observes ordered, timestamped events from a specified chat. The protocol smoke reports an end-to-end outcome. The SSE probe preserves event arrival detail. |
| [Goose permission interruption](../../scripts/verify/permission-loss-experiment.sh) | Compares an interrupted permission request with the session history after reconnecting. The [permission guide](../permission-durability.md) records the measured server version and its limitations. |
| [Goose side-effect experiment](../../scripts/verify/side-effect-experiment.sh) | Compares persisted history with an independent observation of whether a tool completed. Its questions and prior measurement status are recorded in the permission guide. |

Keep raw transcripts and events local. Use disposable mocks and synthetic
sessions for routine checks. Both permission experiments default to a private
service and need separate approval. They can start real sessions and incur
provider charges. The side-effect experiment also writes files on the server.

For an approved experiment, `PROBE_CHECK_CMD` accepts a command and
space-separated arguments. The script appends the probe path as a single
argument. With no command it opens a separate readback session.
