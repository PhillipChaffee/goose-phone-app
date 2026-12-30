# Goose tool permissions on the phone

## What happens on disconnect

When Goose asks to run a tool, the phone shows the choices offered for that
request. Only the live request on the current connection can receive an answer.
Opening another screen keeps a pending decision available. Goose and Code keep
separate permission queues.

The phone records a Goose request as soon as it arrives. If the connection
drops before the phone can finish answering, an interruption notice survives
the app restart for the selected local account. If the write had started, the
server outcome can be unknown. Reconnect and check the chat before taking
further action. Dismissing the notice records that you saw it. It sends
nothing to the server. See [local storage and recovery](where-state-lives.md).

## Choosing a Goose approval mode

In a Goose chat, the mode chip shows the mode reported for that session. Open
the chip to see the choices and descriptions the server supplied. Goose decides
when a tool requires permission. An accepted change takes effect for your next
message. It cannot decide a request already waiting on screen.

The phone sends `session/set_config_option` for the open session. It displays
the value confirmed by the reply or by a current configuration update from
Goose. A refusal shows an error. If the outcome is uncertain, the chat marks
the change unconfirmed. Changing chats while a reply is in flight must never
apply the old chat’s answer to the new one.

The [composer tests](../src/views/chat/tests/composer.rs) check labels for both
named choices and raw server values. The historical measurement below exercised Goose 1.46.0. The client selected `approve` and received a permission
request. That run verified this setting on that server version. The server
chooses which calls require approval under `smart_approve`.

## 0. What was measured

A historical run connected to Goose 1.46.0 over ACP WebSocket, selected the
`approve` mode, and received a request to run a harmless command. The tool
request was left unanswered. In separate trials, the client process was killed,
or suspended for 75 seconds and then killed before inspection. A fresh client
loaded the same session. The user prompt and generated title survived.
The interrupted round’s tool call, decision and answer were absent.
The 75 seconds describe the experiment’s wait. Server timeout remains unknown.

The [permission-loss harness](../crates/goose-acp-client/examples/perm_loss.rs)
contains the original observation modes. For local checks, use the loopback
Goose mock with `MOCK_DIE_ON_CLOSE=abort`. Its interrupted round reproduces the
observed replay. Verify that a live decision reaches the intended request once,
a dismissed loss notice grants nothing, and a late response on an old connection
cannot affect its replacement.

The [permission-loss](../scripts/verify/permission-loss-experiment.sh) and
[side-effect](../scripts/verify/side-effect-experiment.sh) experiments default
to a private service and require separate approval. Both can incur provider
charges. The second also writes files on the server.

## 3. What can be lost

A completed tool may have changed server state even when an interrupted round has no tool record in the replay. The original permission trial never executed the tool. An independent observation is needed to establish whether the change survived.

## Remaining questions

The replay cannot establish whether server teardown aborted the handler or the
handler’s cancellation response was discarded. It also cannot establish when
a silent client loses its round, whether completed tool side effects survive a
later interruption, how another server version handles disconnect, or which
mobile background transitions occur early enough for a graceful close. A
durable server-side request would need both persisted state and an answerable
resumed turn. The proposed host-side [keeper](push-notifications.md) is separate
from the phone’s interruption notice.

The historical report retains the replay transcript, experiment design,
upstream proposals and limits of the evidence.
[Original permission-loss measurements](https://github.com/PhillipChaffee/goose-phone-app/blob/89b9fff4ed351269f0476c2d61e453bb1cedbfe3/docs/permission-durability.md)

For references from the retained diagnostic programs, the original report
contains [§7.4, when the round ends](https://github.com/PhillipChaffee/goose-phone-app/blob/89b9fff4ed351269f0476c2d61e453bb1cedbfe3/docs/permission-durability.md#7-what-is-still-open-and-how-to-check)
and [§7.6, independent observation of completed work](https://github.com/PhillipChaffee/goose-phone-app/blob/89b9fff4ed351269f0476c2d61e453bb1cedbfe3/docs/permission-durability.md#7-what-is-still-open-and-how-to-check).
