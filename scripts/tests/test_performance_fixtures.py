import asyncio
import base64
import importlib.util
import json
import os
import signal
import sys
import socket
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location("fixtures", ROOT / "scripts/performance-fixtures.py")
fixtures = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(fixtures)
MANIFEST = ROOT / "tests/fixtures/performance/v1.json"


def check_listener(test, listener):
    # A connection accepted by this socket proves the original owner survived.
    listener.settimeout(1)
    with socket.create_connection(listener.getsockname(), timeout=1) as client:
        peer, address = listener.accept()
        with peer:
            test.assertEqual(address, client.getsockname())


async def request(port, path, data=None):
    reader, writer = await asyncio.open_connection("127.0.0.1", port)
    try:
        if isinstance(data, bytes):
            body = data
        else:
            body = json.dumps(data).encode() if data is not None else b""
        auth = base64.b64encode(b"opencode:mock-code-secret").decode()
        writer.write((f"{'POST' if body else 'GET'} {path} HTTP/1.1\r\nHost: localhost\r\n"
                      f"Authorization: Basic {auth}\r\nContent-Type: application/json\r\n"
                      f"Content-Length: {len(body)}\r\nConnection: close\r\n\r\n").encode() + body)
        await writer.drain()
        head = await asyncio.wait_for(reader.readuntil(b"\r\n\r\n"), 5)
        length = next(int(line.split(b":")[1]) for line in head.lower().splitlines()
                      if line.startswith(b"content-length:"))
        payload = await asyncio.wait_for(reader.readexactly(length), 5)
        return int(head.split()[1]), json.loads(payload)
    finally:
        writer.close()
        await writer.wait_closed()


class AttachmentManifestTests(unittest.TestCase):
    def test_manifest_numbers_require_exact_integer_types(self):
        for path, value in ((("version",), True), (("scenarios", "even", "batch"), True),
                            (("scenarios", "seeded", "chunks"), False),
                            (("attachments", "tray", "files", 0, "bytes"), 3999999.0)):
            manifest = fixtures.scenarios()
            parent = manifest
            for part in path[:-1]:
                parent = parent[part]
            parent[path[-1]] = value
            with self.subTest(path=path), self.assertRaises(ValueError):
                fixtures.validate(manifest)

    def test_controller_rejects_duplicate_nested_keys_even_if_last_is_valid(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "manifest.json"
            path.write_text(MANIFEST.read_text().replace('"items":', '"items": 999, "items":', 1))
            with self.assertRaises(ValueError):
                controller = fixtures.Controller(path, ROOT / "target/debug")
                controller.temp.cleanup()

    def test_mutation_cannot_change_the_validation_reference(self):
        manifest = fixtures.scenarios()
        manifest["attachments"]["image"]["digest"] = "0" * 64
        with self.assertRaises(ValueError):
            fixtures.validate(manifest)

    def test_reject_changed_image_or_tray(self):
        for key in ("image", "tray"):
            with self.subTest(key=key):
                manifest = json.loads(MANIFEST.read_text())
                manifest["attachments"][key]["digest"] = "0" * 64
                with self.assertRaises(ValueError):
                    fixtures.validate(manifest)


class FunctionalTrialTests(unittest.IsolatedAsyncioTestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)

    def trial(self, name, case="IndependentBackendTests/testCodeWithoutGoose", ports=(0, 0)):
        return fixtures.functional_trial(case, ROOT / "target/debug", self.root / name, ports)

    async def test_standalone_methods_start_with_fresh_stores(self):
        path = "/chat/goose-phone-app-7b13de/session/ses_7b13de/"
        async with self.trial("first") as servers:
            self.assertEqual(set(servers), {"code"})
            status, _ = await request(servers["code"], path + "prompt_async",
                                      {"parts": [{"type": "text", "text": "functional marker"}]})
            self.assertEqual(status, 200)
            self.assertIn("functional marker", json.dumps(await request(servers["code"], path + "message")))
        with self.assertRaises(OSError):
            await asyncio.open_connection(fixtures.HOST, servers["code"])
        async with self.trial("next", "MobileTests/testKeyboardAndFollow") as servers:
            self.assertEqual(set(servers), {"goose", "code"})
            status, messages = await request(servers["code"], path + "message")
            self.assertEqual(status, 200)
            self.assertTrue(messages)
            self.assertNotIn("functional marker", json.dumps(messages))
            self.assertEqual((self.root / "next/events.jsonl").read_bytes(), b"")
        with self.assertRaises(FileExistsError):
            async with self.trial("next"):
                self.fail("reused evidence directory")

    async def test_cli_can_start_fresh_upstreams_for_independent_observers(self):
        trial = await asyncio.create_subprocess_exec(
            sys.executable, "-B", str(ROOT / "scripts/performance-fixtures.py"), "functional",
            "--case", "MobileTests/testKeyboardAndFollow", "--run-dir", str(self.root / "cli"),
            "--bin-dir", str(ROOT / "target/debug"), "--goose-port", "0", "--code-port", "0",
            env=os.environ | {"MOCK_FIXTURES": "empty", "MOCK_WORKLOAD": "unavailable"},
            stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.PIPE)
        try:
            line = await asyncio.wait_for(trial.stdout.readline(), 10)
            self.assertTrue(line, "missing functional readiness report")
            servers = json.loads(line)["servers"]
            self.assertEqual(set(servers), {"goose", "code"})
            status, chats = await request(
                servers["code"], "/chat/goose-phone-app-7b13de/session/ses_7b13de/message")
            self.assertEqual(status, 200)
            self.assertTrue(chats)
            trial.send_signal(signal.SIGINT)
            self.assertEqual(await asyncio.wait_for(trial.wait(), 5), 0)
            for port in servers.values():
                with self.assertRaises(OSError):
                    await asyncio.open_connection(fixtures.HOST, port)
        finally:
            if trial.returncode is None:
                trial.kill()
                await trial.wait()

    async def test_busy_absent_peer_invalidates_trial_without_stopping_it(self):
        with socket.socket() as other:
            other.bind((fixtures.HOST, 0))
            other.listen()
            with self.assertRaises(OSError):
                async with self.trial("busy", ports=(other.getsockname()[1], 0)):
                    self.fail("Goose was supposed to be unreachable")
            check_listener(self, other)


class WorkloadTests(unittest.IsolatedAsyncioTestCase):
    async def asyncSetUp(self):
        self.fixture = fixtures.Controller(MANIFEST, ROOT / "target/debug", ports=(0, 0, 0))
        self.addAsyncCleanup(self.fixture.stop)
        self.server = await self.fixture.serve(0)
        self.addCleanup(self.server.close)
        self.port = self.server.sockets[0].getsockname()[1]

    async def reset(self, invocation, **options):
        data = dict(version=1, scenario="seeded", invocation=invocation)
        status, result = await request(self.port, "/reset", data | options)
        self.assertEqual(status, 200, result)
        self.assertTrue(result["ready"])
        return result

    async def test_load_timings_are_opt_in_and_separate_per_reset(self):
        with tempfile.TemporaryDirectory() as parent:
            folder = Path(parent) / "timings"
            controller = fixtures.Controller(MANIFEST, ROOT / "target/debug", ports=(0, 0, 0),
                                             load_timings=folder)
            try:
                original = "A0B1C2D3-1234-4567-89AB-0123456789AB"
                warmup = await controller.reset(1, "seeded", original)
                self.assertEqual(warmup["invocation"], original)
                first, = folder.glob("load-*.jsonl")
                self.assertEqual(first.read_bytes(), b"")
                event = b'{"method":"session/list","sessionId":null}\n'
                with controller.events.open("ab") as log:
                    log.write(event)
                retained = await controller.reset(1, "load-delay", "second")
                self.assertEqual(len(list(folder.glob("load-*.jsonl"))), 2)
                self.assertEqual(controller.events.read_bytes(), b"")
                with self.assertRaises(FileExistsError):
                    fixtures.Controller(MANIFEST, ROOT / "target/debug", load_timings=folder)
            finally:
                await controller.stop()
            self.assertTrue(first.exists())
            # Launch warm-ups may leave both the request and load logs empty.
            self.assertEqual(json.loads((folder / "reset-1.json").read_bytes()), warmup)
            self.assertEqual(json.loads((folder / "reset-2.json").read_bytes()), retained)
            self.assertEqual((folder / "requests-1.jsonl").read_bytes(), event)
            self.assertEqual((folder / "requests-2.jsonl").read_bytes(), b"")

    async def test_failed_start_preserves_trace_without_blocking_next_reset(self):
        with tempfile.TemporaryDirectory() as parent, socket.socket() as busy:
            busy.bind((fixtures.HOST, 0))
            busy.listen()
            folder = Path(parent) / "timings"
            controller = fixtures.Controller(MANIFEST, ROOT / "target/debug",
                                             ports=(0, busy.getsockname()[1], 0), load_timings=folder)
            try:
                with self.assertRaises(OSError):
                    await controller.reset(1, "seeded", "blocked")
                self.assertFalse((folder / "reset-1.json").exists())
                controller.ports = (0, 0, 0)
                receipt = await controller.reset(1, "seeded", "next")
                self.assertEqual(json.loads((folder / "reset-2.json").read_bytes()), receipt)
                self.assertEqual(len(list(folder.glob("load-*.jsonl"))), 2)
            finally:
                await controller.stop()

    async def test_reset_receipt_collision_preserves_original_and_stops_mocks(self):
        with tempfile.TemporaryDirectory() as parent:
            folder = Path(parent) / "timings"
            controller = fixtures.Controller(MANIFEST, ROOT / "target/debug", ports=(0, 0, 0),
                                             load_timings=folder)
            try:
                previous = folder / "reset-1.json"
                previous.write_bytes(b"retained")
                with self.assertRaises(FileExistsError):
                    await controller.reset(1, "seeded", "blocked")
                self.assertEqual(previous.read_bytes(), b"retained")
                self.assertIsNone(controller.invocation)
                self.assertNotIn("blocked", controller.used)
                self.assertFalse(controller.children)
                self.assertIsNone(controller.listener)
            finally:
                await controller.stop()

    async def test_reset_isolates_each_invocation(self):
        first = await self.reset("first")
        path = "/chat/goose-phone-app-7b13de/session/ses_7b13de/"

        async def history():
            status, messages = await request(self.fixture.code, path + "message")
            self.assertEqual(status, 200)
            return messages

        original = await history()
        status, _ = await request(self.fixture.code, path + "prompt_async",
                                  {"parts": [{"type": "text", "text": "reset marker"}]})
        self.assertEqual(status, 200)
        self.assertIn("reset marker", json.dumps(await history()))
        second = await self.reset("second")
        self.assertEqual(first["digest"], second["digest"])
        self.assertNotEqual(first["invocation"], second["invocation"])
        restored = await history()
        self.assertEqual(len(restored), len(original))
        self.assertNotIn("reset marker", json.dumps(restored))
        for bad in ({"version": 2}, {"scenario": "unknown"}, {"invocation": "first"}):
            data = dict(version=1, scenario="seeded", invocation="third") | bad
            self.assertEqual((await request(self.port, "/reset", data))[0], 400)
        self.assertEqual((await request(self.port, "/transport",
                                       {"invocation": "first", "action": "close"}))[0], 400)
        self.assertEqual(await history(), restored)

    async def test_equivalent_reset_uuid_cannot_replace_the_current_run(self):
        original = "A0B1C2D3-1234-4567-89AB-0123456789AB"
        self.assertEqual((await self.reset(original))["invocation"], original)
        current = "B0B1C2D3-1234-4567-89AB-0123456789AB"
        await self.reset(current)
        with self.fixture.events.open("a") as log:
            print(json.dumps({"method": "session/load", "sessionId": "synthetic"}), file=log)
        for alias in (original.lower(), original.replace("-", ""), "{" + original + "}"):
            with self.subTest(alias=alias):
                data = dict(version=1, scenario="load-delay", invocation=alias)
                self.assertEqual((await request(self.port, "/reset", data))[0], 400)
                status, counts = await request(self.port, "/counts", {"invocation": current})
                self.assertEqual(status, 200)
                self.assertEqual(counts["loads"], 1)

    async def test_ambiguous_reset_cannot_replace_an_active_invocation(self):
        await self.reset("original")
        body = b'{"version":1,"scenario":"even","scenario":"seeded","invocation":"other"}'
        status, _ = await request(self.port, "/reset", body)
        self.assertEqual(status, 400)
        self.assertEqual(self.fixture.invocation, "original")

    async def test_duplicate_event_key_cannot_hide_a_prompt(self):
        await self.reset("observed")
        self.fixture.events.write_text('{"method":"session/prompt","method":"session/list"}\n')
        status, result = await request(self.port, "/counts", {"invocation": "observed"})
        self.assertNotEqual(status, 200)
        self.assertNotIn("prompts", result)

    async def test_replay_counts_belong_to_one_invocation(self):
        await self.reset("cold")
        with self.fixture.events.open("a") as log:
            for method in ("session/list", "session/load", "session/load", "session/prompt"):
                print(json.dumps({"method": method, "sessionId": "synthetic"}), file=log)

        async def counts(invocation):
            return await request(self.port, "/counts", {"invocation": invocation})

        empty = dict(proxy_attempts=0, first_retry_ms=None, loads=0, prompts=0)
        self.assertEqual(await counts("cold"), (200, dict(empty, invocation="cold", loads=2, prompts=1)))
        await self.reset("next")
        self.assertEqual((await counts("cold"))[0], 400)
        self.assertEqual(await counts("next"), (200, dict(empty, invocation="next")))

    async def test_healthy_resume_probe_must_reach_the_original_chat(self):
        await self.reset("resume", scenario="recovery")
        load = {"method": "session/load", "sessionId": "original"}
        probe = {"method": "session/prompt", "sessionId": "original"}
        for events, expected in [
            ([load, probe], True), ([load, load, probe], True),
            ([load, probe | {"sessionId": "other"}], False),
            ([load, load | {"sessionId": "other"}, probe], False),
            ([load, probe, probe], False), ([load], False),
        ]:
            with self.subTest(events=events):
                self.fixture.events.write_text("".join(json.dumps(event) + "\n" for event in events))
                counts = self.fixture.counts("resume")
                self.assertIs(counts["recovery_requests_match"], expected)

    async def test_recovery_requires_a_fresh_reload_and_probe_in_the_original_chat(self):
        await self.reset("probe", scenario="recovery")
        load = {"method": "session/load", "sessionId": "original"}
        prompt = {"method": "session/prompt", "sessionId": "original"}

        def log(*events):
            with self.fixture.events.open("a") as stream:
                for event in events:
                    print(json.dumps(event), file=stream)

        async def matches():
            status, counts = await request(self.port, "/counts", {"invocation": "probe"})
            self.assertEqual(status, 200)
            self.assertNotIn("original", json.dumps(counts))
            return counts["recovery_requests_match"]

        log(load)
        await self.fixture.transport("probe", "close")
        reader, writer = await asyncio.open_connection(fixtures.HOST, self.fixture.proxy)
        self.addCleanup(writer.close)
        self.assertEqual(await asyncio.wait_for(reader.read(), 2), b"")
        await self.fixture.transport("probe", "restore")
        self.assertFalse(await matches())
        for events in ((prompt,), (prompt, load), (load | {"sessionId": "other"}, prompt),
                       (load, prompt | {"sessionId": None}), (load, prompt, prompt)):
            with self.subTest(events=events):
                self.fixture.events.write_text("")
                log(load, *events)
                self.assertFalse(await matches())
        self.fixture.events.write_text("")
        log(load, {"method": "session/list"}, load, prompt)
        self.assertTrue(await matches())

    async def test_counts_before_restore_cannot_prove_recovery(self):
        await self.reset("stale", scenario="recovery")
        with self.fixture.events.open("a") as stream:
            for method in ("session/load", "session/load", "session/prompt"):
                print(json.dumps({"method": method, "sessionId": "old"}), file=stream)
        await self.fixture.transport("stale", "silent")
        _, writer = await asyncio.open_connection(fixtures.HOST, self.fixture.proxy)
        self.addCleanup(writer.close)
        await request(self.port, "/transport", {"invocation": "stale", "action": "restore"})
        counts = self.fixture.counts("stale")
        self.assertEqual((counts["loads"], counts["prompts"]), (2, 1))
        self.assertIsNotNone(counts["first_retry_ms"])
        self.assertFalse(counts["recovery_requests_match"])

    async def test_recovery_attempts_are_scoped_to_the_loss_and_invocation(self):
        async def counts(invocation="loss"):
            status, data = await request(self.port, "/counts", {"invocation": invocation})
            self.assertEqual(status, 200)
            return data["proxy_attempts"], data["first_retry_ms"]

        async def connect():
            reader, writer = await asyncio.open_connection("127.0.0.1", self.fixture.proxy)
            self.addCleanup(writer.close)
            return reader

        await self.reset("loss", scenario="recovery")
        initial = await connect()
        self.assertEqual(await counts(), (1, None))
        await self.fixture.transport("loss", "close")
        self.assertEqual(await asyncio.wait_for(initial.read(), 2), b"")
        self.assertEqual(await counts(), (1, None))
        refused = await connect()
        self.assertEqual(await asyncio.wait_for(refused.read(), 2), b"")
        attempts, delay = await counts()
        self.assertEqual(attempts, 2)
        self.assertGreaterEqual(delay, 0)
        await self.fixture.transport("loss", "restore")
        await connect()
        self.assertEqual(await counts(), (3, delay))
        await self.fixture.transport("loss", "silent")
        self.assertEqual(await counts(), (3, None))
        await connect()
        attempts, delay = await counts()
        self.assertEqual(attempts, 4)
        self.assertGreaterEqual(delay, 0)
        await self.reset("fresh", scenario="recovery")
        self.assertEqual(await counts("fresh"), (0, None))

    async def test_busy_port_keeps_unrelated_listener(self):
        with socket.socket() as other:
            other.bind(("127.0.0.1", 0))
            other.listen()
            self.fixture.ports = (0, other.getsockname()[1], 0)
            status, _ = await request(self.port, "/reset",
                                      dict(version=1, scenario="seeded", invocation="busy"))
            self.assertEqual(status, 503)
            check_listener(self, other)
            self.assertFalse(self.fixture.children)

    async def connect_silent_proxy(self):
        self.fixture.invocation = "loss"
        await self.fixture.transport("loss", "silent")
        proxy = await self.fixture.start_proxy(0)
        self.fixture.listener = proxy
        reader, writer = await asyncio.open_connection(fixtures.HOST, proxy.sockets[0].getsockname()[1])
        self.addCleanup(writer.close)
        return reader, writer

    async def silent_connection(self):
        accepted = asyncio.get_running_loop().create_future()

        def accept(reader, writer):
            self.upstream_reader = reader
            accepted.set_result(writer)

        server = await asyncio.start_server(accept, fixtures.HOST, 0)
        self.addCleanup(server.close)
        self.fixture.goose = server.sockets[0].getsockname()[1]
        reader, writer = await self.connect_silent_proxy()
        upstream = await asyncio.wait_for(accepted, 1)
        self.addCleanup(upstream.close)
        return reader, writer, upstream

    async def test_silent_hides_upstream_eof_until_restore(self):
        reader, _, upstream = await self.silent_connection()
        upstream.close()
        await upstream.wait_closed()
        with self.assertRaises(asyncio.TimeoutError):
            await asyncio.wait_for(reader.read(1), 0.1)
        await self.fixture.transport("loss", "restore")
        self.assertEqual(await asyncio.wait_for(reader.read(1), 1), b"")

    async def test_silent_hides_refused_upstream_until_restore(self):
        # A bound port without a listener need not refuse promptly. Only the
        # upstream dial fails here, so the proxy still delivers real TCP EOF.
        refused = asyncio.Event()
        connect = asyncio.open_connection
        self.fixture.goose = 0

        async def dial(host, port):
            if (host, port) == (fixtures.HOST, self.fixture.goose):
                refused.set()
                raise ConnectionRefusedError
            return await connect(host, port)

        with patch.object(asyncio, "open_connection", dial):
            reader, _ = await self.connect_silent_proxy()
            await asyncio.wait_for(refused.wait(), 1)
            with self.assertRaises(asyncio.TimeoutError):
                await asyncio.wait_for(reader.read(1), 0.1)
            await self.fixture.transport("loss", "restore")
            self.assertEqual(await asyncio.wait_for(reader.read(1), 1), b"")
            self.assertFalse(self.fixture.connections)

    async def test_close_interrupts_silence(self):
        reader, _, upstream = await self.silent_connection()
        upstream.write(b"held")
        await self.fixture.transport("loss", "close")
        self.assertEqual(await asyncio.wait_for(reader.read(), 1), b"")
        self.assertFalse(self.fixture.connections)

    async def test_reset_interrupts_silence(self):
        reader, _, _ = await self.silent_connection()
        await asyncio.wait_for(self.fixture.reset(1, "recovery", "next"), 3)
        self.assertEqual(await asyncio.wait_for(reader.read(1), 1), b"")
        self.assertFalse(self.fixture.connections)

    async def test_client_disconnect_ends_silent_bridge(self):
        _, writer, _ = await self.silent_connection()
        writer.write(b"abandoned" * 40000)
        await writer.drain()
        writer.close()
        await writer.wait_closed()
        transfers = asyncio.gather(*self.fixture.connections, return_exceptions=True)
        await asyncio.wait_for(transfers, 1)
        await self.fixture.transport("loss", "restore")
        self.assertEqual(await asyncio.wait_for(self.upstream_reader.read(), 1), b"")
        self.assertFalse(self.fixture.connections)

    async def test_silence_restore_and_close(self):
        await self.reset("network", scenario="recovery")

        async def control(action):
            result = await request(self.port, "/transport", {"invocation": "network", "action": action})
            self.assertEqual(result[0], 200, result)

        reader, writer = await asyncio.open_connection("127.0.0.1", self.fixture.proxy)
        self.addCleanup(writer.close)
        await control("silent")
        writer.write(b"GET /health HTTP/1.1\r\nHost: localhost\r\n\r\n")
        await writer.drain()
        with self.assertRaises(asyncio.TimeoutError):
            await asyncio.wait_for(reader.read(1), 0.2)
        await control("restore")
        self.assertIn(b"200 OK", await asyncio.wait_for(reader.readline(), 2))
        reader, writer = await asyncio.open_connection("127.0.0.1", self.fixture.proxy)
        self.addCleanup(writer.close)
        pids = [child.pid for child in self.fixture.children]
        await control("close")
        self.assertEqual(await asyncio.wait_for(reader.read(), 2), b"")
        await control("restore")
        reader, writer = await asyncio.open_connection("127.0.0.1", self.fixture.proxy)
        self.addCleanup(writer.close)
        writer.write(b"GET /health HTTP/1.1\r\nHost: localhost\r\n\r\n")
        await writer.drain()
        self.assertIn(b"200 OK", await asyncio.wait_for(reader.readline(), 2))
        self.assertEqual(pids, [child.pid for child in self.fixture.children])
        self.assertTrue(all(p.returncode is None for p in self.fixture.children))

    async def test_each_mock_must_acknowledge_the_original_reset_exactly(self):
        launch = asyncio.create_subprocess_exec
        for binary in ("mock-goose-server", "mock-opencode-server"):
            for fault in ("boolean", "float", "duplicate", "changed-profile"):
                with self.subTest(binary=binary, fault=fault):
                    async def altered(path, *args, **kwargs):
                        if path.name != binary:
                            return await launch(path, *args, **kwargs)
                        profile = Path(kwargs["env"]["MOCK_WORKLOAD"])
                        if fault == "changed-profile":
                            data = json.loads(profile.read_bytes())
                            data["scenario"] = "even"
                            profile.write_text(json.dumps(data))
                        child = await launch(path, *args, **kwargs)
                        if fault != "changed-profile":
                            original = child.stdout.readline

                            async def read():
                                line = await original()
                                if not line.startswith(b"{"):
                                    return line
                                data = json.loads(line)
                                if fault == "duplicate":
                                    return b'{"version":2,' + line[1:]
                                data["version"] = True if fault == "boolean" else 1.0
                                return json.dumps(data).encode()

                            child.stdout.readline = read
                        return child

                    invocation = f"{binary}-{fault}"
                    with patch.object(asyncio, "create_subprocess_exec", altered):
                        status, _ = await request(self.port, "/reset",
                                                  dict(version=1, scenario="seeded", invocation=invocation))
                    self.assertEqual(status, 503)
                    self.assertFalse(self.fixture.children)
                    self.assertIsNone(self.fixture.invocation)
                    self.assertNotIn(invocation, self.fixture.used)

    async def test_stale_binary_cannot_claim_readiness(self):
        with tempfile.TemporaryDirectory() as directory:
            self.fixture.bin_dir = Path(directory)
            for binary in ("mock-goose-server", "mock-opencode-server"):
                path = self.fixture.bin_dir / binary
                path.write_text("""#!/usr/bin/env python3
import socket
import sys
with socket.socket() as listener:
    listener.bind(('127.0.0.1', 0))
    listener.listen()
    print(f'listening on http://127.0.0.1:{listener.getsockname()[1]} (old)', flush=True)
    sys.stdin.read()
""")
                path.chmod(0o700)
            status, _ = await request(self.port, "/reset",
                                      dict(version=1, scenario="history-600", invocation="stale"))
            self.assertEqual(status, 503)
            self.assertFalse(self.fixture.children)

    def test_changed_digest_is_rejected(self):
        manifest = json.loads(MANIFEST.read_text())
        manifest["scenarios"]["history-50"]["digest"] = "0" * 64
        with self.assertRaises(ValueError):
            fixtures.validate(manifest)
