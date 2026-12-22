//! The protocol under load: answers while a tool runs, and cancelled calls.

use std::io::{BufRead, BufReader, Write};
#[cfg(unix)]
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::common::Home;
#[cfg(unix)]
use crate::mcp::path;

/// The longest a raw session waits for a message or for the server to exit.
const WAIT: Duration = Duration::from_secs(60);

/// A raw JSON-RPC session with `formwork mcp`, initialized. Its messages are read on a
/// thread, so that every wait for one is bounded.
struct Session {
    child: Child,
    stdin: Option<ChildStdin>,
    messages: Receiver<Value>,
}

impl Session {
    /// Starts the server on `home` and initializes it; `init` is its `initialize` reply.
    fn start(home: &Home) -> (Session, Value) {
        Self::start_with(home, &[])
    }

    /// [`Session::start`] with the environment variables `vars` set for the server.
    fn start_with(home: &Home, vars: &[(&str, &std::path::Path)]) -> (Session, Value) {
        let mut child = Command::new(env!("CARGO_BIN_EXE_formwork"))
            .arg("mcp")
            .env("FORMWORK_HOME", home.root())
            .envs(vars.iter().copied())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("start formwork mcp");
        let stdin = child.stdin.take();
        let stdout = BufReader::new(child.stdout.take().expect("stdout"));
        let (sender, messages) = mpsc::channel();
        std::thread::spawn(move || {
            for line in stdout.lines() {
                let message = serde_json::from_str(&line.expect("receive")).expect("JSON-RPC");
                if sender.send(message).is_err() {
                    break;
                }
            }
        });
        let mut session = Session {
            child,
            stdin,
            messages,
        };
        session.send(json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": {
                "protocolVersion": "2025-11-25",
                "capabilities": {},
                "clientInfo": { "name": "smoke", "version": "0" }
            }
        }));
        let init = session.receive();
        session.send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        (session, init)
    }

    fn send(&mut self, message: Value) {
        let stdin = self.stdin.as_mut().expect("open");
        writeln!(stdin, "{message}").expect("send");
    }

    /// Sends the request `id` of `method`.
    fn request(&mut self, id: u64, method: &str, params: Value) {
        self.send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
    }

    /// The next message from the server.
    fn receive(&self) -> Value {
        self.messages.recv_timeout(WAIT).expect("a message in time")
    }

    /// Closes the server's stdin and waits for it to exit.
    fn close(mut self) {
        drop(self.stdin.take());
        let deadline = Instant::now() + WAIT;
        while self.child.try_wait().expect("server status").is_none() {
            assert!(Instant::now() < deadline, "the server did not exit");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

/// A session whose test failed leaves no server behind.
impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A raw JSON-RPC session: `initialize`, then `tools/list`.
#[test]
fn the_server_answers_initialize_and_tools_list() {
    let home = Home::new();
    let (mut session, init) = Session::start(&home);
    assert!(
        init["result"]["capabilities"]["tools"].is_object(),
        "{init}"
    );
    session.request(2, "tools/list", json!({}));
    let tools = session.receive();
    assert_eq!(
        tools["result"]["tools"].as_array().map(Vec::len),
        Some(35),
        "{tools}"
    );
    session.close();
}

/// A Markdown file that a tool reads only once the test lets it: a named pipe. The tool
/// waits in its read, as in a long conversion, for as long as the test needs.
#[cfg(unix)]
struct SlowMarkdown {
    path: PathBuf,
    /// Says that the server opened the pipe: the tool runs.
    opened: Receiver<()>,
    /// Lets the tool read the text to its end.
    release: mpsc::Sender<()>,
}

#[cfg(unix)]
impl SlowMarkdown {
    fn new(home: &Home, name: &str, text: &'static str) -> Self {
        let path = home.work().join(name);
        let made = Command::new("mkfifo").arg(&path).status().expect("mkfifo");
        assert!(made.success());
        let (opened_sender, opened) = mpsc::channel();
        let (release, released) = mpsc::channel::<()>();
        let pipe = path.clone();
        // Opening a pipe to write waits until a reader opens it.
        let open = move || std::fs::OpenOptions::new().write(true).open(&pipe);
        std::thread::spawn(move || {
            let mut writer = open().expect("open the pipe");
            let _ = opened_sender.send(());
            let _ = released.recv_timeout(WAIT);
            writer.write_all(text.as_bytes()).expect("write the pipe");
            drop(writer);
            // The conversion opens its input again, to compare it with its outputs: each
            // later open finds a writer, and an empty pipe. The thread ends with the tests.
            while open().is_ok() {}
        });
        SlowMarkdown {
            path,
            opened,
            release,
        }
    }

    /// Waits until the tool reads the pipe.
    fn wait_opened(&self) {
        self.opened
            .recv_timeout(WAIT)
            .expect("the tool opens the file");
    }
}

/// A tool call runs on the blocking pool: `ping` and `resources/read` are answered while a
/// conversion waits for its input, and the conversion then ends normally.
#[cfg(unix)]
#[test]
fn ping_and_resources_are_answered_while_a_tool_runs() {
    let home = Home::new();
    let slow = SlowMarkdown::new(&home, "slow.md", "---\ntitle: Slow\n---\n\nBody.\n");
    let docx = home.work().join("out.docx");
    let (mut session, _) = Session::start(&home);
    session.request(
        2,
        "tools/call",
        json!({ "name": "convert_markdown",
                "arguments": { "path": path(&slow.path), "output": path(&docx) } }),
    );
    slow.wait_opened();

    session.request(3, "ping", json!({}));
    let ping = session.receive();
    assert_eq!(ping["id"], 3, "the ping waited for the tool: {ping}");
    session.request(4, "resources/read", json!({ "uri": "formwork://guide" }));
    let guide = session.receive();
    assert_eq!(guide["id"], 4, "{guide}");
    assert!(
        guide["result"]["contents"][0]["text"].is_string(),
        "{guide}"
    );

    slow.release.send(()).expect("release");
    let converted = session.receive();
    assert_eq!(converted["id"], 2, "{converted}");
    assert_eq!(converted["result"]["isError"], false, "{converted}");
    assert!(docx.is_file());
    session.close();
}

/// `notifications/cancelled` reaches the conversion of the call: the theme PDF compile is
/// stopped, so no PDF is written, while the web page made beside it stays. The
/// server answers the next request at once.
#[cfg(unix)]
#[test]
fn a_cancelled_call_stops_its_conversion() {
    let home = Home::new();
    let slow = SlowMarkdown::new(&home, "slow.md", "---\ntitle: Slow\n---\n\nBody.\n");
    let pdf = home.work().join("out.pdf");
    let (mut session, _) = Session::start(&home);
    session.request(
        2,
        "tools/call",
        json!({ "name": "convert_markdown",
                "arguments": { "path": path(&slow.path), "theme": "paper",
                               "formats": ["html", "pdf"], "output": path(&pdf) } }),
    );
    slow.wait_opened();
    session.send(
        json!({ "jsonrpc": "2.0", "method": "notifications/cancelled",
                         "params": { "requestId": 2, "reason": "test" } }),
    );
    // The cancel is handled before this request, which is answered first.
    session.request(3, "ping", json!({}));
    let ping = session.receive();
    assert_eq!(ping["id"], 3, "{ping}");

    slow.release.send(()).expect("release");
    // The server exits once the cancelled conversion has ended.
    session.close();
    assert!(home.work().join("out.html").is_file(), "the conversion ran");
    assert!(!pdf.exists(), "the theme PDF was not cancelled");
}

/// A cancelled PDF export stops its engine at once: here a slow fake LibreOffice, which
/// starts a process of its own and would run for a minute. Both are killed, no PDF is
/// written, the engine's work folder goes, and the call ends: the server exits right
/// after.
#[cfg(unix)]
#[test]
fn a_cancel_stops_the_pdf_engine_and_the_processes_it_started() {
    use std::os::unix::fs::PermissionsExt;

    let home = Home::new();
    // The server's temp folder, where the engine works and the fake writes its ids.
    let temp = tempfile::tempdir().expect("temp dir");
    let ids = temp.path().join("ids.txt");
    let soffice = temp.path().join("soffice");
    let script = format!(
        "#!/bin/sh\nsleep 60 &\necho \"$$ $!\" > '{}.part'\nmv '{0}.part' '{0}'\nwait\n",
        ids.display()
    );
    std::fs::write(&soffice, script).expect("write the fake soffice");
    std::fs::set_permissions(&soffice, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    let input = home.write("doc.md", "---\ntitle: Slow\n---\n\nBody.\n");
    let pdf = home.work().join("doc.pdf");
    let vars = [("SOFFICE", soffice.as_path()), ("TMPDIR", temp.path())];
    let (mut session, _) = Session::start_with(&home, &vars);
    session.request(
        2,
        "tools/call",
        json!({ "name": "convert_markdown",
                "arguments": { "path": path(&input), "output": path(&pdf),
                               "formats": ["pdf"], "pdf_engine": "libreoffice" } }),
    );
    let deadline = Instant::now() + WAIT;
    while !ids.exists() {
        assert!(Instant::now() < deadline, "the engine did not start");
        std::thread::sleep(Duration::from_millis(20));
    }
    let ids = std::fs::read_to_string(&ids).expect("read the ids");
    let ids: Vec<&str> = ids.split_whitespace().collect();
    assert_eq!(ids.len(), 2, "{ids:?}");

    let cancelled = Instant::now();
    session.send(
        json!({ "jsonrpc": "2.0", "method": "notifications/cancelled",
                         "params": { "requestId": 2, "reason": "test" } }),
    );
    session.request(3, "ping", json!({}));
    assert_eq!(session.receive()["id"], 3);
    // A killed process stays a zombie (`Z`) until it is reaped: a zombie counts as stopped.
    let running = |id: &str| {
        let output = Command::new("ps")
            .args(["-o", "stat=", "-p", id])
            .output()
            .expect("ps");
        let state = String::from_utf8_lossy(&output.stdout).trim().to_string();
        !state.is_empty() && !state.starts_with('Z')
    };
    while ids.iter().any(|id| running(id)) {
        assert!(
            cancelled.elapsed() < Duration::from_secs(20),
            "the engine still runs"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    // The server exits once the cancelled call has ended.
    session.close();
    assert!(
        cancelled.elapsed() < Duration::from_secs(20),
        "the call ran on"
    );
    assert!(!pdf.exists(), "a PDF was written");
    let left: Vec<_> = std::fs::read_dir(temp.path())
        .expect("read the temp folder")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("formwork-pdf-libreoffice-"))
        .collect();
    assert!(left.is_empty(), "the work folder stays: {left:?}");
}
