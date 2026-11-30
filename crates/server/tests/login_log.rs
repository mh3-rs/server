//! What the operator reads in the log when a console logs in (mh3-rs/server#88): the Nintendo login's lines, at `INFO`.
//! An empty log must mean the console never reached the server, so a login that did must leave a line. The test runs
//! the real `mh3sp` binary: a thread-local subscriber in the test's own process lost events when other tests ran in
//! parallel (the server's CLAUDE.md), and the binary is also the filter the image uses (`info,sqlx=warn`).

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

/// The recorded Dolphin login of the first console run (2026-10-11): its `macadr` is `0017abb33b2b`, its `csnum`
/// `LEH791464317`, its `userid` `0000000000002`, its `gamecd` `RMHP`.
const RECORDED: &str = "action=bG9naW4%2A&gsbrcd=&userid=MDAwMDAwMDAwMDAwMg%2A%2A&ingamesn=&sdkver=MDAxMDAw&\
    gamecd=Uk1IUA%2A%2A&makercd=MDg%2A&unitcd=MQ%2A%2A&macadr=MDAxN2FiYjMzYjJi&lang=MDE%2A&\
    devtime=MjYxMDA5MTk1MjQ5&csnum=TEVINzkxNDY0MzE3&cfc=Mjc5MDQ5MTU3ODg5NTg5OQ%2A%2A&region=MDI%2A";

const WAIT: Duration = Duration::from_secs(10);

/// The server, killed when the test ends, passed or failed.
struct Server {
    child: Child,
    lines: Receiver<String>,
    seen: Vec<String>,
    nas: u16,
    _dir: tempfile::TempDir,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A port nobody listens on: bound, then released (a small race, accepted).
fn free_port() -> u16 {
    let tcp = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = tcp.local_addr().unwrap().port();
    drop(tcp);
    port
}

impl Server {
    fn start() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let nas = free_port();
        // Port 0 is refused by the configuration: each role gets a port found free beforehand.
        let config = format!(
            "opn_port = {}\nlmp_port = {}\nfmp_port = {}\npublic_port = {}\nnas_port = {nas}\n\
             qr_port = {}\nnatneg_port = {}\ndomain = \"mh3.example.org\"\nexternal_address = \"192.0.2.1\"\n\
             secret = \"test secret\"\ntls_dir = \"{dir}/tls\"\ndatabase_url = \"sqlite://{dir}/mh3sp.db\"\n",
            free_port(),
            free_port(),
            free_port(),
            free_port(),
            free_port(),
            free_port(),
            dir = dir.path().display()
        );
        std::fs::write(dir.path().join("mh3sp.toml"), config).unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_mh3sp"))
            .current_dir(dir.path())
            // The image's own filter, whatever the developer's shell sets.
            .env_remove("RUST_LOG")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let (send, lines) = channel();
        let out: Box<dyn Read + Send> = Box::new(child.stdout.take().unwrap());
        let err: Box<dyn Read + Send> = Box::new(child.stderr.take().unwrap());
        for stream in [out, err] {
            let send = send.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(stream).lines().map_while(Result::ok) {
                    if send.send(line).is_err() {
                        break;
                    }
                }
            });
        }
        let mut server = Self {
            child,
            lines,
            seen: Vec::new(),
            nas,
            _dir: dir,
        };
        server.expect("listening role=nas");
        server
    }

    /// Waits for a line that holds `text`, and returns it. Every line read goes to `seen`.
    fn expect(&mut self, text: &str) -> String {
        let deadline = Instant::now() + WAIT;
        loop {
            match self
                .lines
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            {
                Ok(line) => {
                    self.seen.push(line.clone());
                    if line.contains(text) {
                        return line;
                    }
                }
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {
                    panic!("no line with {text:?} within {WAIT:?}: {:#?}", self.seen)
                }
            }
        }
    }

    /// Posts a form to `/ac`, as the game does, and returns the HTTP status.
    fn post(&self, body: &str) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", self.nas)).unwrap();
        write!(
            s,
            "POST /ac HTTP/1.0\r\nHost: naswii.nintendowifi.net\r\n\
             Content-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        out.split_whitespace().nth(1).unwrap_or_default().to_owned()
    }
}

/// The form `mh3sp check` posts: a `login` with nothing else (`check.rs`).
fn login_without_gamecd() -> String {
    wire::nas::encode(&[("action", b"login")])
        .trim_end()
        .replace('*', "%2A")
}

/// The form the game posts for `login`, with the disc's `gamecd` as given.
fn login_with(gamecd: &str) -> String {
    wire::nas::encode(&[("action", b"login"), ("gamecd", gamecd.as_bytes())])
        .trim_end()
        .replace('*', "%2A")
}

/// A login that reached the server leaves its action and its disc at `INFO`; the line carries nothing that names the
/// console (the MAC, the serial, the NAS user id), because logs are anonymous.
#[test]
fn a_login_is_logged_and_the_line_is_anonymous() {
    let mut server = Server::start();
    // `mh3sp check`'s own login has no `gamecd`: it must not look like a console (an empty log means none came).
    assert_eq!(server.post(&login_without_gamecd()), "200");
    assert_eq!(server.post(RECORDED), "200");
    let line = server.expect("action=\"login\"");
    assert!(
        line.contains("INFO") && line.contains("gamecd=\"RMHP\""),
        "the first line is the console's, not the check's: {line}"
    );
    for secret in ["0017abb33b2b", "LEH791464317", "0000000000002"] {
        assert!(
            server.seen.iter().all(|l| !l.contains(secret)),
            "{secret} in the log: {:#?}",
            server.seen
        );
    }
}

/// A client's `gamecd` is its own text: a line break in it must not start a line of the log, and a long one is cut.
#[test]
fn a_client_cannot_forge_a_log_line() {
    let mut server = Server::start();
    let long = "x".repeat(100);
    assert_eq!(
        server.post(&login_with(&format!("RMHP\nINFO forged {long}"))),
        "200"
    );
    let line = server.expect("action=\"login\"");
    assert!(
        line.contains("RMHP\\nINFO forged"),
        "the line break is escaped: {line}"
    );
    // 17 bytes of text come first: 15 `x` fit in the 32, the closing quote follows the last one.
    assert!(
        line.contains(&format!("{}\"", "x".repeat(15))) && !line.contains(&"x".repeat(16)),
        "cut to 32 bytes: {line}"
    );
    // Every line of the log starts with its own timestamp: none starts with the forged text.
    assert!(
        server.seen.iter().all(|l| !l.starts_with("INFO forged")),
        "{:#?}",
        server.seen
    );
}

/// A `gamecd` is quoted in the line: text that looks like another field stays inside its quotes, so counting lines by
/// `action=` can't be misled.
#[test]
fn a_gamecd_cannot_pass_for_another_field() {
    let mut server = Server::start();
    assert_eq!(server.post(&login_with("RMHP action=acctcreate")), "200");
    let line = server.expect("action=\"login\"");
    assert!(
        line.contains("gamecd=\"RMHP action=acctcreate\""),
        "inside its quotes: {line}"
    );
}
