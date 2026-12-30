#!/usr/bin/env bash
set -uo pipefail

BASE="${1:-https://ai-brain.tail5ac550.ts.net:3284}"
: "${GOOSE_SERVER__SECRET_KEY:?not set — run this in your own shell, where the profile exports it from the Keychain}"
export GOOSE_SERVER__SECRET_KEY

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
BIN="$HERE/target/debug/examples/perm_loss"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/side-effect.XXXXXX")"
echo "== work dir: $WORK"

if [ ! -x "$BIN" ]; then
	echo "== building the harness"
	(cd "$HERE" && cargo build -q -p goose-acp-client --example perm_loss) || exit 1
fi

run() { "$BIN" "$BASE" - "$@"; }

run_case() {
	local shape="$1" log="$WORK/$1.log"
	local path_nonce content_nonce probe
	path_nonce="$(openssl rand -hex 6)"
	content_nonce="probe-$(openssl rand -hex 8)"
	probe="/tmp/perm-loss-probe-$path_nonce.txt"

	echo
	echo "=============================================================="
	echo "== CASE: $shape"
	echo "== probe file:    $probe"
	echo "== probe content: $content_nonce   (never said to the readback)"
	echo "=============================================================="

	run sideeffect "$path_nonce" "$content_nonce" "$shape" >"$log" 2>&1 &
	local wrapper=$!

	local pid="" sid=""
	for _ in $(seq 1 120); do
		if grep -q "PARKED" "$log" 2>/dev/null; then
			pid="$(grep -m1 -o 'PARKED pid=[0-9]*' "$log" | cut -d= -f2)"
			sid="$(grep -m1 -o 'PARKED .*session=.*' "$log" | sed 's/.*session=//')"
			break
		fi
		if grep -q "PROMPT RESOLVED" "$log" 2>/dev/null; then
			echo "!! the turn finished without a second ask. Either the model made only"
			echo "!! one tool call, or the server is not in 'approve' mode. Last lines:"
			tail -8 "$log"
			kill "$wrapper" 2>/dev/null
			return 1
		fi
		sleep 2
	done

	if [ -z "$pid" ]; then
		echo "!! no parked ask within 240s. Last lines:"
		tail -10 "$log"
		kill "$wrapper" 2>/dev/null
		return 1
	fi

	echo "-- SETUP VERDICT (from the live stream, before anything died):"
	grep -E 'ASK:|ANSWERING|WRITE COMPLETED|SETUP |SHAPE OBSERVED' "$log" | sed 's/^/     /'
	echo "-- session=$sid client pid=$pid"

	echo "-- freezing the client with kill -STOP (this is the phone going away)"
	kill -STOP "$pid" 2>/dev/null
	echo "-- waiting 75s"
	sleep 75
	kill -CONT "$pid" 2>/dev/null
	sleep 1
	kill -9 "$pid" 2>/dev/null
	kill -9 "$wrapper" 2>/dev/null

	echo
	echo "-- OBSERVATION 1: the transcript. Does it admit the write happened? --"
	local replay="$WORK/$shape.replay"
	run inspect "$sid" >"$replay" 2>&1
	tail -60 "$replay"
	echo
	local tool_lines write_lines
	tool_lines="$(grep -cE '^REPLAY ToolCall' "$replay")"
	write_lines="$(grep -E '^REPLAY ToolCall' "$replay" | grep -c "$path_nonce")"
	echo "   TRANSCRIPT: $tool_lines replayed tool-call update(s), $write_lines naming the probe."
	grep -E '^REPLAY ToolCall' "$replay" | sed 's/^/     /'
	local in_transcript=no
	if [ "$write_lines" -gt 0 ]; then in_transcript=yes; fi
	if [ "$tool_lines" -gt 0 ] && [ "$write_lines" -eq 0 ]; then
		echo "   !! tool calls were replayed but none names the probe. Read the lines"
		echo "   !! above by hand before believing the verdict: perm_loss's inspect"
		echo "   !! truncates each update at 160 chars, so a long title can hide the"
		echo "   !! path (crates/goose-acp-client/examples/perm_loss.rs, fn short)."
	fi

	echo
	echo "-- OBSERVATION 2: the server's disk. Did the write happen? --"
	local disk="$WORK/$shape.disk"
	local -a probe_check
	read -r -a probe_check <<< "${PROBE_CHECK_CMD:-}"
	if (( ${#probe_check[@]} )); then
		"${probe_check[@]}" "$probe" >"$disk" 2>&1
		echo "   (via PROBE_CHECK_CMD)"
	else
		echo "   (no PROBE_CHECK_CMD set — using a separate readback session)"
		run readback "$probe" >"$disk" 2>&1
	fi
	tail -25 "$disk"
	echo
	local on_disk=no
	if grep -q "$content_nonce" "$disk"; then on_disk=yes; fi
	echo "   DISK: file present with the right contents? $on_disk"

	echo
	echo "-- WHAT THIS CASE MEANS --"
	case "$on_disk/$in_transcript" in
	yes/no)
		echo "   PREDICTED-WORST. The work is on disk and the session denies it."
		echo "   docs/permission-durability.md section 3 stands as written."
		;;
	yes/yes)
		echo "   SOFTER. The finished round WAS flushed; only the in-flight round"
		echo "   is lost. Section 3's severity claim needs rewriting: the user"
		echo "   loses the pending ask, not the record of completed work."
		;;
	no/no)
		echo "   NO ORPHAN. The write never ran, so there is nothing to be"
		echo "   orphaned. Check the SETUP VERDICT above before concluding: if it"
		echo "   said DEGRADED or INVALID this is a setup failure, not a result."
		echo "   If it said SETUP OK, section 3's fear is unfounded for this shape."
		;;
	no/yes)
		echo "   FIFTH WORLD. The transcript claims the write and the file is not"
		echo "   there. Check the DISK output first — a readback that never showed"
		echo "   the content nonce proves nothing, so re-check with PROBE_CHECK_CMD"
		echo "   before believing this. If it holds, write it up on its own;"
		echo "   nothing in section 7.6 predicted it."
		;;
	*) echo "   unclassified: on_disk=$on_disk in_transcript=$in_transcript" ;;
	esac
	echo
	echo "   session under test (keep it, it is the evidence): $sid"
	echo "   probe to clean up on the server later: rm -f $probe"
}

run_case sequential
run_case batched

echo
echo "== done. Logs, replays and disk checks in $WORK"
echo "== Read the SETUP VERDICT of each case first. A case whose write never"
echo "== completed measures nothing about side effects; it just re-runs the"
echo "== experiment that is already answered."
