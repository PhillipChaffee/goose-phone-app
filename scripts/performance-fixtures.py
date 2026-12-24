#!/usr/bin/env python3
"""Resettable loopback workloads for the mobile measurement harness."""

import argparse
import asyncio
import hashlib
import json
import os
import re
import runpy
import socket
import sys
import tempfile
from contextlib import asynccontextmanager
from copy import deepcopy
from functools import cache
from pathlib import Path
from uuid import UUID

HOST = "127.0.0.1"
IDENTITY = ("case", "scenario", "metric")
HISTORIES = ("history-50", "history-200", "history-600")
CADENCES = ("even", "burst", "slow")
IMAGES = runpy.run_path(str(Path(__file__).with_name("performance-images.py")))
fixture_json = IMAGES["fixture_json"]


@cache
def attachment_metadata():
    return IMAGES["generate"]()


def simulator_intervals():
    """Ordinary XCTest observations only. Launch modes are alternative outcomes."""
    def seconds(phase, fields):
        return {f"{phase}.{field}": "s" for field in fields}

    replay = ("question", "completed-tool", "answer", "ready")
    stream = ("local-echo", "first-answer", "completion")
    history = (*replay, "complete")
    return {
        "CoreMeasurements/testLaunchAndConnect": {
            mode: seconds(f"launch-{mode}", ("settings", "connect", "resume"))
            for mode in ("first-install", "process-relaunch")
        },
        "CoreMeasurements/testReplayAndWarmOpen": {
            "seeded": seconds("server-load", replay) | seconds("retained-reopen", replay),
            **{mode: seconds("server-load", history) | seconds("retained-reopen", history)
               for mode in HISTORIES},
        },
        "CoreMeasurements/testStreamAndStop": {
            "seeded": seconds("stream", stream) | seconds("stop", ("recovery",)),
            **{mode: seconds("stream", stream) for mode in CADENCES},
        },
        "WorkloadTests/testRecovery": {
            "resume": seconds("recovery-resume", ("ready", "probe")),
            "close": seconds("recovery-close", ("first-retry", "ready", "probe")),
            "silent": seconds("recovery-silent", ("first-retry", "ready", "probe")),
        },
        "WorkloadTests/testAttachments": {
            "image": seconds("picker-image", (f"cycle-{i}" for i in range(1, 11))),
            "tray": seconds("picker-tray", (f"file-{i}" for i in range(1, 7))),
        },
        "WorkloadTests/testCode": {
            "code-diff": seconds("code", ("cold-content", "cold-ready", "cached", "fresh", "ready",
                                          "echo", "first-answer", "complete", "diff"))
        },
    }


def phone_observations():
    """Additional physical observations, without assumed measurement resolution."""
    recovery = {"requests": "count", "reconnects": "count", "duplicate-actions": "count"}
    window = {"duration": "s", "energy": "J", "wakeups": "count",
              "requests": "count", "reconnects": "count"}
    return {
        "CoreMeasurements/testLaunchAndConnect": {
            mode: {"os.launch": "s"} for mode in ("first-install", "process-relaunch")
        },
        "CoreMeasurements/testStreamAndStop": {
            "seeded": {"scroll.duration": "s", "scroll.hitch-time": "s", "scroll.hitches": "count",
                       "scroll.worst-stall": "s", "draft.longest-pause": "s"},
        },
        "WorkloadTests/testAttachments": {
            "image": {f"{process}.{field}": unit
                      for process in ("app", "webcontent")
                      for field, unit in (("before", "bytes"), ("peak", "bytes"),
                                          ("settled", "bytes"), ("idle", "s"))},
        },
        "WorkloadTests/testRecovery": {
            **{mode: recovery.copy() for mode in ("resume", "close", "silent")},
            **{mode: window.copy() for mode in ("idle-window", "stream-window")},
        },
    }


def duplicated_action(case, scenario, values):
    count = values.get("duplicate-actions", 0)
    return (case == "WorkloadTests/testRecovery" and scenario in ("resume", "close", "silent")
            and type(count) is int and count > 0)


def check_phone_observations(readings):
    """Validate physical fields only when the calibrated inventory requests them."""
    windows = {}
    inventory = phone_observations()
    for (case, scenario), iteration, values, units in readings:
        fields = inventory.get(case, {}).get(scenario, {})
        if not fields.keys() & values.keys():
            continue
        for name, unit in fields.items():
            if units.get(name) != unit:
                raise ValueError("missing or mislabelled phone observation")
            if unit in ("count", "bytes") and type(values[name]) is not int:
                raise ValueError("expected whole counts and bytes")
        if "scroll.duration" in fields:
            duration = values["scroll.duration"]
            hitch = values["scroll.hitch-time"]
            if (duration <= 0 or hitch > duration or values["scroll.worst-stall"] > duration
                    or bool(hitch) != bool(values["scroll.hitches"])):
                raise ValueError("inconsistent scroll observations")
        if "app.peak" in fields:
            for process in ("app", "webcontent"):
                if values[f"{process}.peak"] < max(values[f"{process}.before"], values[f"{process}.settled"]):
                    raise ValueError("inconsistent process footprint")
        if "energy" in fields:
            windows.setdefault(iteration, {})[scenario] = values["duration"]
    for pair in windows.values():
        if (set(pair) != {"idle-window", "stream-window"} or pair["idle-window"] <= 0
                or pair["idle-window"] != pair["stream-window"]):
            raise ValueError("expected equal positive idle and streaming windows")


def scenarios():
    seeded = "What files are in my project?shell: lsYour project contains **Cargo.toml**, a `src/` directory, and a README."
    stream = "".join(f"Line {i}\n\n" for i in range(1, 41))
    slow = "".join(f"chunk {i} of a very long streaming answer… " for i in range(1, 41))
    patch = "".join(f"File {i} line {j}\n" for i in range(1, 101) for j in range(1, 21))
    result = {}

    def add(name, text, **counts):
        payload = text.encode()
        result[name] = dict.fromkeys(("items", "chunks", "interval_ms", "batch", "files",
                                      "changed_lines", "answer_delay_ms", "load_delay_ms"), 0)
        result[name].update(counts, digest=hashlib.sha256(payload).hexdigest(), bytes=len(payload))

    for name in ("seeded", "recovery", "answer-delay", "load-delay"):
        add(name, seeded, items=3, answer_delay_ms=500 if name == "answer-delay" else 0,
            load_delay_ms=500 if name == "load-delay" else 0)
    for size in (50, 200, 600):
        history = "".join((f"```text\nAnswer {i}\n```", f"**Question {i}**", f"Tool {i}")[i % 3]
                          for i in range(1, size + 1))
        add(f"history-{size}", history, items=size)
    add("even", stream, chunks=40, interval_ms=40, batch=1)
    add("burst", stream, chunks=40, interval_ms=400, batch=10)
    add("slow", slow, chunks=40, interval_ms=400, batch=1)
    add("code-diff", patch, files=100, changed_lines=2000)
    return {"version": 1, "scenarios": result, "attachments": deepcopy(attachment_metadata()),
            "simulator_intervals": simulator_intervals(), "phone_observations": phone_observations()}


def key(row):
    return tuple(row[name] for name in IDENTITY)


def number(value):
    return type(value) in (float, int) and 0 <= value <= sys.float_info.max


def metric_index(metrics):
    specs = {}
    for metric in metrics:
        if not isinstance(metric, dict) or any(
            not isinstance(metric.get(field), str) or not metric[field].strip()
            for field in (*IDENTITY, "unit")
        ):
            raise ValueError("incomplete metric definition")
        if metric.get("direction") not in ("lower", "higher") or not number(metric.get("resolution")):
            raise ValueError("invalid direction or resolution")
        if key(metric) in specs:
            raise ValueError("duplicate metric definition")
        specs[key(metric)] = metric
    return specs


def validate(manifest):
    fixture = scenarios()
    if not isinstance(manifest, dict) or not IMAGES["matches_fixture"](
        {k: v for k, v in manifest.items() if k != "metrics"}, fixture
    ):
        raise ValueError("invalid fixture version, counts or digest")
    if "metrics" not in manifest:
        return
    if not isinstance(manifest["metrics"], list):
        raise ValueError("manifest requires a metrics array")
    actual = {k: spec["unit"] for k, spec in metric_index(manifest["metrics"]).items()}
    # A retained launch can be either mode. Every selected mode needs both
    # the XCTest intervals and the independent OS observation.
    launch = "CoreMeasurements/testLaunchAndConnect"
    modes = {scenario for case, scenario, _ in actual if case == launch}
    expected = {
        (case, scenario, name): unit
        for inventory in ("simulator_intervals", "phone_observations")
        for case, variants in fixture[inventory].items()
        for scenario, fields in variants.items()
        if case != launch or scenario in modes
        for name, unit in fields.items()
    }
    if not modes or actual != expected:
        raise ValueError("calibrated metrics do not match fixture scenarios, fields or units")


def calibrated_metrics(manifest):
    if not isinstance(manifest, dict) or not isinstance(manifest.get("metrics"), list):
        raise ValueError("manifest requires a metrics array")
    # Standalone metric lists support independent comparisons and injected tests.
    if manifest.keys() != {"metrics"}:
        validate(manifest)
    return manifest["metrics"]


async def launch_mock(children, binary, port, overrides, profile=None, expected=None):
    env = {k: v for k, v in os.environ.items() if not k.startswith("MOCK_")}
    env.update(overrides)
    if profile is not None:
        env["MOCK_WORKLOAD"] = str(profile)
    child = await asyncio.create_subprocess_exec(
        binary, str(port), env=env,
        stdin=asyncio.subprocess.PIPE, stdout=asyncio.subprocess.PIPE,
        stderr=asyncio.subprocess.DEVNULL)
    children.append(child)
    line = await asyncio.wait_for(child.stdout.readline(), 5)
    match = re.search(rb"listening on http://127\.0\.0\.1:(\d+) ", line)
    if not match:
        raise OSError("mock failed to bind")
    if profile is not None:
        receipt = await asyncio.wait_for(child.stdout.readline(), 2)
        try:
            confirmed = fixture_json(receipt)
        except ValueError as error:
            raise OSError("missing workload acknowledgement") from error
        if not IMAGES["matches_fixture"](confirmed, expected):
            raise OSError("unexpected workload acknowledgement")
    bound = int(match[1])
    if port and port != bound:
        raise OSError("mock bound an unexpected port")
    _, writer = await asyncio.wait_for(asyncio.open_connection(HOST, bound), 2)
    writer.close()
    await writer.wait_closed()
    return bound


async def stop_mocks(children):
    for child in children:
        child.stdin.close()
        try:
            await asyncio.wait_for(child.wait(), 2)
        except asyncio.TimeoutError:
            child.kill()
            await child.wait()
    children.clear()


def functional_cases():
    """Return fresh settings so per-trial observer paths never reach another run."""
    return {
        "MobileTests/testKeyboardAndFollow": {"goose": {}, "code": {}},
        "MobileTests/testDrawerAndRefresh": {"goose": {"MOCK_FAIL_SESSION_REFRESH_ONCE": "1"}},
        "MobileTests/testResumeDuringApproval": {"goose": {"MOCK_DIE_ON_CLOSE": "abort"}},
        "MobileTests/testPickerCancellation": {"goose": {}},
        "GooseTests/testConnectSendReplayAndSwipe": {"goose": {}},
        "IndependentBackendTests/testGooseWithUnreachableCode": {"goose": {}},
        "IndependentBackendTests/testCodeWithoutGoose": {"code": {}},
        "IndependentBackendTests/testCodeWithFileWithoutGoose": {"code": {}},
        "IndependentBackendTests/testCodeWithUnreachableGoose": {"code": {}},
    }


def functional_mocks(case):
    cases = functional_cases()
    if case not in cases:
        raise ValueError("unknown functional test")
    return cases[case]


@asynccontextmanager
async def functional_trial(case, bin_dir, run_dir, ports=(3285, 4399)):
    mocks = functional_mocks(case)
    run_dir.mkdir(mode=0o700)
    if "goose" in mocks:
        mocks["goose"]["MOCK_PILOT_LOG"] = str(run_dir / "events.jsonl")
    children = []
    servers = {}
    try:
        for name, binary, port in (("goose", "mock-goose-server", ports[0]),
                                   ("code", "mock-opencode-server", ports[1])):
            if name in mocks:
                servers[name] = await launch_mock(children, bin_dir / binary, port, mocks[name])
            else:
                with socket.socket() as probe:
                    probe.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
                    probe.bind((HOST, port))
        yield servers
    finally:
        await stop_mocks(children)


class ProxyClient(asyncio.StreamReaderProtocol):
    """End stalled transfers even when unread bytes precede the client's FIN."""

    def __init__(self, controller):
        self.controller = controller
        self.transfer = None
        # Keep FIN observable through the largest synthetic request. asyncio
        # pauses reads at twice this limit. The 8 MB tray expands under base64.
        super().__init__(asyncio.StreamReader(limit=8 * 1024 * 1024), self.connected)

    def connected(self, reader, writer):
        self.transfer = asyncio.create_task(self.controller.bridge(reader, writer))

    def eof_received(self):
        if self.transfer and not self.controller.forward.is_set():
            self.transfer.cancel()
        return super().eof_received()

    def connection_lost(self, exc):
        if exc and self.transfer:
            self.transfer.cancel()
        super().connection_lost(exc)


class Controller:
    def __init__(self, manifest, bin_dir, ports=(3285, 4399, 4386), *, load_timings=None):
        data = fixture_json(manifest.read_bytes())
        validate(data)
        self.load_timings = load_timings
        self.load_attempt = 0
        if load_timings is not None:
            load_timings.mkdir(mode=0o700)
        self.profiles = data["scenarios"]
        self.bin_dir = bin_dir
        self.ports = ports
        self.children = []
        self.used = set()
        self.invocation = None
        self.listener = None
        self.connections = set()
        self.lock = asyncio.Lock()
        self.temp = tempfile.TemporaryDirectory()
        self.events = Path(self.temp.name) / "requests.jsonl"
        self.forward = asyncio.Event()
        self.closed = False
        self.reset_observations()

    def reset_observations(self):
        self.recovery = False
        self.before_loss = None
        self.before_restore = None
        self.proxy_attempts = 0
        self.loss_started = None
        self.first_retry_ms = None

    async def shutdown(self):
        self.invocation = None
        self.closed = True
        if self.listener:
            self.listener.close()
        # Python 3.12 waits for active clients as well as the listening socket.
        await self.disconnect()
        if self.listener:
            await self.listener.wait_closed()
            self.listener = None
        await stop_mocks(self.children)

    async def stop(self):
        async with self.lock:
            await self.shutdown()
            self.temp.cleanup()

    async def reset(self, version, scenario, invocation):
        if (type(version) is not int or version != 1 or scenario not in self.profiles
                or not isinstance(invocation, str) or not invocation.strip()):
            raise ValueError("unknown or reused workload")
        # Match the collector's UUID identity while preserving receipt spelling.
        try:
            identity = UUID(invocation)
        except ValueError:
            identity = invocation  # Opaque labels used by synthetic controls.
        if identity in self.used:
            raise ValueError("unknown or reused workload")
        params = dict(version=version, scenario=scenario, invocation=invocation)
        await self.shutdown()
        profile = Path(self.temp.name) / "profile.json"
        profile.write_text(json.dumps(params))
        try:
            env = {}
            if self.load_timings is None:
                self.events.write_text("")
            else:
                self.load_attempt += 1
                trace = self.load_timings / f"load-{self.load_attempt}.jsonl"
                env["MOCK_LOAD_TIMINGS"] = str(trace)
                self.events = self.load_timings / f"requests-{self.load_attempt}.jsonl"
                self.events.touch(exist_ok=False)
            env["MOCK_PILOT_LOG"] = str(self.events)
            self.goose = await launch_mock(
                self.children, self.bin_dir / "mock-goose-server", self.ports[0], env, profile, params)
            if self.load_timings is not None and not trace.is_file():
                raise OSError("mock did not create load timings")
            self.code = await launch_mock(
                self.children, self.bin_dir / "mock-opencode-server", self.ports[1], {}, profile, params)
            self.closed = False
            self.reset_observations()
            self.recovery = scenario == "recovery"
            self.forward.set()
            self.listener = await self.start_proxy(self.ports[2])
            self.proxy = self.listener.sockets[0].getsockname()[1]
            receipt = params | self.profiles[scenario] | {"ready": True}
            if self.load_timings is not None:
                # A launch warm-up can finish without issuing any load requests.
                path = self.load_timings / f"reset-{self.load_attempt}.json"
                with path.open("x", encoding="utf-8") as output:
                    json.dump(receipt, output, sort_keys=True)
                    output.write("\n")
        except (OSError, asyncio.TimeoutError):
            await self.shutdown()
            raise
        self.invocation = invocation
        self.used.add(identity)
        return receipt

    async def start_proxy(self, port):
        return await asyncio.get_running_loop().create_server(lambda: ProxyClient(self), HOST, port)

    async def disconnect(self):
        tasks = list(self.connections)
        for task in tasks:
            task.cancel()
        await asyncio.gather(*tasks, return_exceptions=True)

    async def bridge(self, reader, writer):
        async def wait_for_restore():
            # A second silent request can arrive before a woken pump runs.
            while not self.forward.is_set():
                await self.forward.wait()

        async def copy(source, destination):
            try:
                while chunk := await source.read(65536):
                    await wait_for_restore()
                    destination.write(chunk)
                    await destination.drain()
            except OSError:
                pass
            # An upstream timeout must not turn silent loss into explicit loss.
            # Client disconnects still release the bridge during silence.
            if destination is writer:
                await wait_for_restore()

        task = asyncio.current_task()
        self.proxy_attempts += 1
        if self.loss_started is not None and self.first_retry_ms is None:
            self.first_retry_ms = (asyncio.get_running_loop().time() - self.loss_started) * 1000
        self.connections.add(task)
        upstream = None
        pumps = []
        try:
            if self.closed:
                return
            try:
                remote, upstream = await asyncio.open_connection(HOST, self.goose)
            except OSError:
                await wait_for_restore()
                return
            pumps = [asyncio.create_task(copy(reader, upstream)),
                     asyncio.create_task(copy(remote, writer))]
            await asyncio.wait(pumps, return_when=asyncio.FIRST_COMPLETED)
        finally:
            for pump in pumps:
                pump.cancel()
            if upstream:
                upstream.close()
            writer.close()
            try:
                await asyncio.gather(*pumps, return_exceptions=True)
            finally:
                self.connections.discard(task)

    async def transport(self, invocation, action):
        if not self.invocation or invocation != self.invocation:
            raise ValueError("stale invocation")
        if action in ("silent", "close"):
            if self.recovery:
                self.before_loss = self.session_requests()
                self.before_restore = None
            self.loss_started = asyncio.get_running_loop().time()
            self.first_retry_ms = None
        if action == "close":
            self.closed = True
            await self.disconnect()
        elif action == "silent":
            self.closed = False
            self.forward.clear()
        elif action == "restore":
            if self.recovery and self.loss_started is not None:
                self.before_restore = self.session_requests()
            self.loss_started = None
            self.closed = False
            self.forward.set()
        else:
            raise ValueError("unknown transport action")
        return {"invocation": invocation, "action": action}

    def session_requests(self):
        events = (fixture_json(line) for line in self.events.read_text().splitlines())
        return [(event["method"], event.get("sessionId")) for event in events
                if event["method"] in ("session/load", "session/prompt")]

    def recovery_requests_match(self, requests):
        if not requests:
            return False
        method, session = requests[0]
        if method != "session/load" or not isinstance(session, str) or not session:
            return False
        load = ("session/load", session)
        probe = ("session/prompt", session)
        if self.before_loss is None:
            return requests in ([load, probe], [load, load, probe])
        return (self.first_retry_ms is not None and self.before_loss == self.before_restore == [load]
                and requests == [load, load, probe])

    def counts(self, invocation):
        if not self.invocation or invocation != self.invocation:
            raise ValueError("stale invocation")
        requests = self.session_requests()
        methods = [method for method, _ in requests]
        result = {"invocation": invocation, "proxy_attempts": self.proxy_attempts,
                  "first_retry_ms": self.first_retry_ms, "loads": methods.count("session/load"),
                  "prompts": methods.count("session/prompt")}
        if self.recovery:
            result["recovery_requests_match"] = self.recovery_requests_match(requests)
        return result

    async def handle(self, reader, writer):
        status, result = 400, {"error": "invalid control request"}
        try:
            head = await asyncio.wait_for(reader.readuntil(b"\r\n\r\n"), 3)
            route = head.split(b"\r\n", 1)[0]
            size = re.search(rb"(?im)^Content-Length:\s*(\d+)\r$", head)
            if not size or int(size[1]) > 4096 or not re.search(
                    rb"(?im)^Content-Type: *application/json(?:;[^\r]*)?\r$", head):
                raise ValueError
            body = fixture_json(await asyncio.wait_for(reader.readexactly(int(size[1])), 3))
            async with self.lock:
                if route == b"POST /reset HTTP/1.1":
                    result = await self.reset(**body)
                elif route == b"POST /counts HTTP/1.1":
                    result = self.counts(**body)
                elif route == b"POST /transport HTTP/1.1":
                    result = await self.transport(**body)
                else:
                    raise ValueError
                status = 200
        except (TypeError, ValueError, asyncio.IncompleteReadError, asyncio.LimitOverrunError):
            pass
        except (OSError, asyncio.TimeoutError):
            status, result = 503, {"error": "fixture unavailable"}
        payload = json.dumps(result).encode()
        reason = {200: "OK", 400: "Bad Request", 503: "Service Unavailable"}[status]
        writer.write((f"HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\n"
                      f"Content-Length: {len(payload)}\r\nConnection: close\r\n\r\n").encode() + payload)
        try:
            await writer.drain()
        finally:
            writer.close()

    async def serve(self, port):
        return await asyncio.start_server(self.handle, HOST, port, limit=8192)


async def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    serve = commands.add_parser("serve")
    serve.add_argument("--manifest", type=Path, required=True)
    serve.add_argument("--load-timings", type=Path, help="new directory for reset receipts, requests and load queue timings")
    functional = commands.add_parser("functional")
    functional.add_argument("--case", required=True)
    functional.add_argument("--run-dir", type=Path, required=True)
    functional.add_argument("--goose-port", type=int)
    functional.add_argument("--code-port", type=int)
    for command in (serve, functional):
        command.add_argument("--bin-dir", type=Path, default=Path("target/debug"))
    args = parser.parse_args()
    if args.command == "functional":
        mocks = functional_mocks(args.case)
        ports = []
        for name, override, default in (("goose", args.goose_port, 3285), ("code", args.code_port, 4399)):
            if override is not None and (name not in mocks or not 0 <= override <= 65535):
                parser.error(f"unexpected {name} port for this trial")
            ports.append(default if override is None else override)
        async with functional_trial(args.case, args.bin_dir, args.run_dir, ports) as servers:
            print(json.dumps({"case": args.case, "servers": servers}), flush=True)
            await asyncio.Event().wait()
        return
    controller = Controller(args.manifest, args.bin_dir, load_timings=args.load_timings)
    try:
        async with await controller.serve(4385) as server:
            print("Synthetic workload controller ready on 127.0.0.1:4385", flush=True)
            await server.serve_forever()
    finally:
        await controller.stop()


if __name__ == "__main__":
    try:
        asyncio.run(main())
    except KeyboardInterrupt:
        pass
