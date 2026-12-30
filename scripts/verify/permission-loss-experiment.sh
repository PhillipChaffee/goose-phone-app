#!/usr/bin/env bash
set -uo pipefail

BASE="${1:-https://ai-brain.tail5ac550.ts.net:3284}"
: "${GOOSE_SERVER__SECRET_KEY:?not set — run this in your own shell, where the profile exports it from the Keychain}"

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
BIN="$HERE/target/debug/examples/perm_loss"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/perm-loss.XXXXXX")"
echo "== work dir: $WORK"

if [ ! -x "$BIN" ]; then
	echo "== building the harness"
	(cd "$HERE" && cargo build -q -p goose-acp-client --example perm_loss) || exit 1
fi

run_case() {
	local signal="$1" label="$2" log="$WORK/$2.log"
	echo
	echo "=============================================================="
	echo "== CASE: $label  (kill -$signal)"
	echo "=============================================================="

	"$BIN" "$BASE" "$GOOSE_SERVER__SECRET_KEY" ask >"$log" 2>&1 &
	local wrapper=$!

	local pid="" sid=""
	for _ in $(seq 1 90); do
		if grep -q "PARKED" "$log" 2>/dev/null; then
			pid="$(grep -m1 -o 'PARKED pid=[0-9]*' "$log" | cut -d= -f2)"
			sid="$(grep -m1 -o 'PARKED .*session=.*' "$log" | sed 's/.*session=//')"
			break
		fi
		if grep -q "PROMPT RESOLVED" "$log" 2>/dev/null; then
			echo "!! the turn finished without ever asking. Server mode may be 'auto',"
			echo "!! or the model chose not to call a tool. Last lines:"
			tail -5 "$log"
			kill "$wrapper" 2>/dev/null
			return 1
		fi
		sleep 2
	done

	if [ -z "$pid" ]; then
		echo "!! no permission ask within 180s. Last lines:"
		tail -8 "$log"
		kill "$wrapper" 2>/dev/null
		return 1
	fi

	echo "-- ask received; session=$sid client pid=$pid"
	echo "-- freezing the client with kill -$signal (this is the phone going away)"
	kill -"$signal" "$pid" 2>/dev/null

	echo "-- waiting 75s for the server to notice, or not"
	sleep 75

	if [ "$signal" = "STOP" ]; then
		kill -CONT "$pid" 2>/dev/null
		sleep 1
		kill -9 "$pid" 2>/dev/null
	fi
	kill -9 "$wrapper" 2>/dev/null

	echo
	echo "-- RECONNECTING and replaying the transcript --"
	"$BIN" "$BASE" "$GOOSE_SERVER__SECRET_KEY" inspect "$sid" 2>&1 | tail -60

	echo
	echo "-- WHAT TO LOOK FOR --"
	echo "   'declined' / status Failed on the tool  -> account 1 (goose answered for you)"
	echo "   the tool call MISSING from the replay   -> account 2 (the round was discarded)"
	echo "   the tool call present and still pending -> account 3 (server never noticed)"
	echo "   MEASURED on goose 1.46.0: account 2, both cases. Expect four REPLAY"
	echo "   lines only (user message, usage_update, UsageUpdate,"
	echo "   AvailableCommandsUpdate). Anything else means the server changed."
	echo "   session id for cleanup: $sid"
}

run_case STOP suspended
run_case KILL closed

echo
echo "== done. Logs in $WORK"
