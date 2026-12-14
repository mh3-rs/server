# mh3sp server

@../docs/CLAUDE.md

The server (`core`). Plans: the `Roadmap` board of the `mh3-rs` organization on Gitea; lasting decisions (ADRs) and the
data model: the wiki of `mh3-rs/docs`.

## Rules

- The schema is the migrations in `migrations/` (its reasoning: the wiki's `Project`), forward only: the image is public,
  so a schema change is a new `NNNN_*.sql`, never an edit of one that was released. `0001_schema.sql` is never touched,
  a comment included: `sqlx::migrate!` checks the checksum of a migration a database already applied, so an existing
  database would refuse to start (a test pins its hash: `crates/server/tests/migration.rs`, which also upgrades a
  database written by the published server). After changing a query or the schema, `scripts/sqlx-prepare.sh`; it
  needs the `sqlite3` command line tool.
- A worktree where `scripts/ci.sh --woodpecker` ran keeps root-owned files in `target/ci` (the pipeline runs in Docker):
  `git worktree remove` can't delete it, so remove such a worktree with `sudo`.
- On the shared server the whole test run is timing-sensitive: under a heavy load (`uptime`) unrelated tests fail
  once and pass alone. Run `RUST_TEST_THREADS=4 scripts/ci.sh`, and rerun a failing test by name before
  suspecting the code.
- A scripted test that expects a frame or a notice waits for it (`expect`, `delivered`: seconds), and a fixed window
  (`drain`, `mail`: 200 ms) is only for "nothing arrives": on a loaded host a late frame fails the first kind, and
  `a_database_failure_keeps_the_player` and `messages_wait_for_their_recipient` did until that was fixed. The tests
  that go through the commands' socket (`mh3sp announce`, `stop`) are Linux only.
- The world checks itself in the tests: the `invariants` feature (on for `testkit` only, never in the image) runs
  `World::check()` whenever the world's lock is released, and `Running::violations()` is what a test asserts on. A change
  to the world's types (`Layer`, `Member`, `Circle`, `City`) updates `World::check` in the same step, and a test that
  breaks one invariant by hand needs `Place.at`, which is `pub(crate)` for that.
- A check on data that a message can write (a NAT negotiation's sockets, a world field) is designed by listing every
  writer of that data, not only its reader: the report check of `natneg.rs` was bypassable through an INIT that
  wrote the same sockets, and only the review saw it.
- A test must not prove that something happened by reading the log through a thread-local subscriber (`Log`): it lost
  every event in 5 of 8 runs when other tests ran in parallel. Observe the effect (a task of the test's own on
  `Running::tasks()`, a frame, the world) and keep the log for what can't be seen otherwise.
  What can only be seen in the log (the Nintendo login's `INFO` line) is tested by running the real binary:
  `crates/server/tests/login_log.rs` writes a `mh3sp.toml` in a temp dir with every port free (the config refuses port
  0), removes `RUST_LOG`, reads the child's output on a thread and kills it on drop.
- A new log line on a path `mh3sp check` also takes (the login on port 80, the healthcheck frames) is checked against
  it: the check's own traffic is not a console's, and a line it provoked on every cron run would make an empty log
  impossible (found by the review of mh3-rs/server#88: the check's bare `login` has no `gamecd`, a console's always has).
  A client's text in a log line goes through `?` after a cut (`nas.rs`'s `shown`): quoted and escaped, never `%`.
- `mh3sp check <domain>` is for a machine outside the server's network: from inside, a split-horizon DNS or the
  router's loopback gives answers a console would never see (the homelab resolves `pband.ch` to `192.168.1.50`).
- `mh3sp check` gets a real answer from each game port (the healthcheck: `wire::healthcheck` for the PAT roles, NatNeg
  records `0x70`/`0x71` for UDP 27901; the glossary's Healthcheck and Check, the wiki's Protocol notes), so a bare
  connect that closes stays a `WARN` and only our own check leaves none. The PAT healthcheck is read in the 250 ms
  pause before the server's first frame (`net.rs`): a change to that pause or to what is read in it keeps the test that
  a frame sent in the pause leaves it at 250 ms.
- Code the server and `testkit` both need (the Wii's TLS client, ids, records) goes in `wire`: `testkit` has `server` as a
  dev-dependency only, and `server::tls` is private.
- The tests that look a domain up run a DNS server of their own on loopback port 53 (`dns` in
  `crates/testkit/tests/server.rs`, Linux only; binding it unprivileged needs `ip_unprivileged_port_start=0`, which
  Docker sets). Never on `127.0.0.11`: in a Docker container it is the embedded resolver, which answers "no such name"
  before the test's server sees the query (the tests use `127.0.1.N`). A test with such a server asserts it was asked,
  so a lookup that never reached it can't pass for one that failed.
- A limit set around a library's call (the lookup's 8 s in `address.rs`) is set after reading the library's own timeouts:
  hickory's recursor asks one nameserver at a time and gives each 5 s, which made the first limit, 3 s, fail the whole
  lookup whenever the first nameserver tried was dead.
- The tests' `config()` sets the line checks an hour apart, so no frame of a test is ever a `ReqLineCheck`; a test of the
  line check shortens `line_check_every` and `line_check_silence` (`quick_line_checks` in `crates/testkit/tests/server.rs`),
  and `expect` there answers a line check and goes on, as a console does.
- A test of `testkit` run on its own, outside `scripts/ci.sh`, needs `CONTENT_DIR` (the script clones MH3SP at `f53b06c`
  into `target/mh3sp-f53b06c`, and exports it): without it the content tests panic at `config()`. Pass the test's flags
  before `--` (`cargo test -p testkit --test server --locked -- <name>`): after it, they reach the test binary.
- `hex` is a regular dependency (`patch.rs`): a game id or a block shown in a log goes through `hex::encode`, not a helper.
