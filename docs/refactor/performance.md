# Repeatable mobile workload checks

## Loopback fixture controller

Run from the repository root on an isolated development machine. Use Python 3.11 or later and the checked-in lockfile.

```sh
cargo build --locked -p mock-goose-server -p mock-opencode-server
cargo test --locked -p mock-goose-server --test workload
cargo test --locked -p mock-opencode-server --test workload
python3 -m unittest discover -s scripts/tests -p test_performance_fixtures.py
python3 scripts/performance-fixtures.py serve --manifest tests/fixtures/performance/v1.json
```

For optimized mocks build with `--release` and pass `--bin-dir target/release` to the controller. Keep build mode constant within each comparison. The controller binds 127.0.0.1 on port 4385. A reset launches fresh mock children on 3285 and 4399 and the Goose recovery proxy on 4386. Stop the controller with Ctrl-C. Leave any unrelated process on a busy port alone.

Send JSON POST requests with Content-Type application/json. For each reset use a new UUID, even for discarded warm-ups. Reject a response unless version, invocation, scenario, readiness, counts, byte length and digest match [the manifest](../../tests/fixtures/performance/v1.json). A retained same-chat reopen stays within the current invocation.

```sh
id=$(python3 -c 'import uuid; print(uuid.uuid4())')
curl -fsS --json "{\"version\":1,\"scenario\":\"recovery\",\"invocation\":\"$id\"}" http://127.0.0.1:4385/reset
curl -fsS --json "{\"invocation\":\"$id\",\"action\":\"silent\"}" http://127.0.0.1:4385/transport
curl -fsS --json "{\"invocation\":\"$id\",\"action\":\"restore\"}" http://127.0.0.1:4385/transport
```

Recovery uses the proxy throughout. `silent` stalls forwarding in both directions. `close` drops connections. `restore` resumes forwarding to the same Goose process. Neither operation restarts the service. Reset before switching scenarios. The unauthenticated controller is only for local synthetic traffic.

## Fixture definitions

The v1 digest covers ordered UTF-8 payload bytes without extra separators. The generator in [performance-fixtures.py](../../scripts/performance-fixtures.py) checks the manifest at startup. Each mock acknowledges its invocation before readiness. Protocol tests verify the payload separately.

- `seeded`, `recovery`, `answer-delay` and `load-delay` hash the seeded user text, tool title and last answer. The delay controls add 500 ms before the answer or before successful load acknowledgement, respectively.
- `history-50`, `history-200` and `history-600` count each completed tool card once between user Markdown and a fenced answer.
- `even` and `burst` hash the same 40 answer chunks. The first emits one every 40 ms and the second emits ten every 400 ms. `slow` retains 40 original slow chunks at 400 ms each.
- `code-diff` hashes the added contents in filename order across 100 files of 20 lines each.

The defaults failed the larger history and patch expectations with three visible items and two files respectively. Reusing mutated children retained a sent prompt. A stale binary with only a listening banner also incorrectly reported readiness. Negative timing controls detected changed thinking cadence and blocked concurrent requests. Keep these checks separate from app measurements. No signed reference, performance verdict or optimization follows from producer tests alone.
