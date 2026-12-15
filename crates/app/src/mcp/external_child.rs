//! The child process of an external MCP server (#3812): a bounded reader
//! thread, a writer thread, and a shutdown that always ends.
//! Provenance: the stdio transport and its shutdown order in the public MCP
//! specification, revision 2025-06-18; our own code over `std::process`.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TrySendError};
use std::time::{Duration, Instant};

use serde_json::Value;

/// How often the shutdown looks at the child.
const POLL: Duration = Duration::from_millis(15);
/// How long a killed child may take to be collected.
const REAP: Duration = Duration::from_secs(2);
/// Messages that wait between the reader thread and the caller. A full
/// queue stops the reader, so a server that floods holds no more than this.
const QUEUE: usize = 4;
/// Messages that wait for the writer thread: CamCraft's own, which are
/// small. A server that never reads fills it, and the session ends.
const SEND_QUEUE: usize = 256;
/// The only variables of CamCraft's environment that each child gets, with
/// those that its entry names. The environment can hold CamCraft's own
/// provider keys (`ai::secret`), an SSH agent socket or a session cookie,
/// and no list of secret names is complete: so the list names what passes.
/// The program, its home, its user, its language, its temporary folder and
/// the display; on Windows also the system folder and the Windows names of
/// the same things.
const PASSED_NAMES: &[&str] = &[
    "PATH", "HOME", "USER", "LANG", "TMPDIR", "DISPLAY", "WAYLAND_DISPLAY", "XDG_RUNTIME_DIR",
    "SystemRoot", "PATHEXT", "USERPROFILE", "USERNAME", "TEMP", "TMP",
];

/// A running server. Dropping it stops the child.
pub(super) struct ServerProcess {
    child: Child,
    input: Option<SyncSender<String>>,
    output: Option<Receiver<Result<Value, String>>>,
    grace: Duration,
}

impl ServerProcess {
    /// Start `command` with `args` as they are: no shell reads them. The
    /// child gets only the variables of `PASSED_NAMES` and `pass_env`.
    pub(super) fn spawn(
        command: &str,
        args: &[String],
        pass_env: &[String],
        max_line: usize,
        grace: Duration,
    ) -> Result<Self, String> {
        let mut builder = Command::new(command);
        builder.args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        builder.env_clear();
        for (name, value) in std::env::vars_os() {
            let text = name.to_string_lossy();
            let same = |passed: &str| if cfg!(windows) { passed.eq_ignore_ascii_case(&text) } else { passed == text };
            if PASSED_NAMES.iter().copied().chain(pass_env.iter().map(String::as_str)).any(same) {
                builder.env(&name, value);
            }
        }
        let mut child = builder.spawn().map_err(|e| format!("not started: {e}"))?;
        let (stdin, stdout) = (child.stdin.take(), child.stdout.take());
        // From here each early return drops `process`, which stops the child.
        let mut process = Self { child, input: None, output: None, grace };
        let (Some(mut stdin), Some(stdout)) = (stdin, stdout) else {
            return Err("not started: the child has no pipes".into());
        };
        let (input, lines) = mpsc::sync_channel::<String>(SEND_QUEUE);
        thread("mcp-external-write", move || {
            for line in lines {
                if stdin.write_all(line.as_bytes()).and_then(|()| stdin.flush()).is_err() {
                    break;
                }
            }
        })?;
        process.input = Some(input);
        let (messages, output) = mpsc::sync_channel(QUEUE);
        thread("mcp-external-read", move || {
            let mut reader = BufReader::new(stdout);
            loop {
                let message = read_message(&mut reader, max_line);
                let last = message.is_err();
                if messages.send(message).is_err() || last {
                    break;
                }
            }
        })?;
        process.output = Some(output);
        Ok(process)
    }

    /// Queue one message. Never blocks: a child that reads nothing fills
    /// the queue, and that is an error.
    pub(super) fn send(&self, message: &Value) -> Result<(), String> {
        let sent = self.input.as_ref().map(|input| input.try_send(format!("{message}\n")));
        match sent {
            Some(Ok(())) => Ok(()),
            Some(Err(TrySendError::Full(_))) => Err("the server does not read its input".into()),
            Some(Err(TrySendError::Disconnected(_))) | None => Err("the server closed its input".into()),
        }
    }

    /// The next message, `None` when none came in `wait`. An error is the
    /// end of the session.
    pub(super) fn receive(&self, wait: Duration) -> Result<Option<Value>, String> {
        match self.output.as_ref().map(|output| output.recv_timeout(wait)) {
            Some(Ok(message)) => message.map(Some),
            Some(Err(RecvTimeoutError::Timeout)) => Ok(None),
            Some(Err(RecvTimeoutError::Disconnected)) | None => Err("the server closed its output".into()),
        }
    }

    /// Whether the child ended in `limit`. A child that cannot be asked
    /// counts as running.
    fn ended(&mut self, limit: Duration) -> bool {
        let started = Instant::now();
        loop {
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                return true;
            }
            if started.elapsed() >= limit {
                return false;
            }
            std::thread::sleep(POLL);
        }
    }
}

impl Drop for ServerProcess {
    /// Close its input, give it the grace time, then kill and collect it.
    /// The pipe threads are not joined: a grandchild can hold a pipe open.
    fn drop(&mut self) {
        self.input = None;
        self.output = None;
        if self.ended(self.grace) {
            return;
        }
        if let Err(e) = self.child.kill() {
            tracing::warn!("mcp: an external server was not stopped: {e}");
        }
        if !self.ended(REAP) {
            tracing::warn!("mcp: an external server did not end after it was stopped");
        }
    }
}

fn thread(name: &str, run: impl FnOnce() + Send + 'static) -> Result<(), String> {
    let spawned = std::thread::Builder::new().name(name.to_owned()).spawn(run);
    spawned.map(drop).map_err(|e| format!("not started: {e}"))
}

/// One JSON object line. No more than `max_line` bytes are held.
fn read_message(reader: &mut impl BufRead, max_line: usize) -> Result<Value, String> {
    loop {
        let mut line = Vec::new();
        let limit = (max_line as u64).saturating_add(1);
        reader.by_ref().take(limit).read_until(b'\n', &mut line).map_err(|e| format!("reading the server failed: {e}"))?;
        if line.last() != Some(&b'\n') {
            return Err(if line.len() > max_line {
                format!("the server sent a line longer than {max_line} bytes")
            } else {
                "the server closed its output".into()
            });
        }
        if line.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        return match serde_json::from_slice(&line) {
            Ok(message @ Value::Object(_)) => Ok(message),
            _ => Err("the server sent a line that is not a JSON-RPC message".into()),
        };
    }
}
