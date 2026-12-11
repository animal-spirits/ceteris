//! The read-only API of a workbench (`ceteris serve`, specs/p3/PLAN.md F4): newline-delimited
//! JSON-RPC over a loopback TCP socket, a token file with a read scope, and tables as Arrow IPC
//! streams. A request is one line `{"id":1,"token":"...","method":"...","params":{...}}`; the
//! reply is one line `{"id":1,"result":...}` or `{"id":1,"error":{"code":C,"message":M}}`. A
//! `table.read` result carries `bytes`, and that many raw bytes of the IPC stream follow the
//! reply line. The server never touches a world, so reads cannot change a state hash.
//! A connection has five seconds to send a request with a valid token. Until then, request
//! lines are limited to 64 KiB (including the newline).
//! `tick.subscribe` turns a connection into a stream of `{"event":"tick","tick":N}` lines, one per
//! tick the owner of the server announces with `Server::publish`; the connection takes no
//! further requests. The CLI's `serve` runs no world, so it announces nothing yet (tracked in
//! #201).

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::commands::REGISTRY;
use crate::outputs::TABLES;
use crate::scenario::Scenario;

const NOT_FOUND: i64 = -32601;
const BAD_PARAMS: i64 = -32602;
const DENIED: i64 = -32001;
const READ_SCOPE: i64 = -32002;
const NO_TABLE: i64 = -32003;
const AUTH_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_UNAUTHENTICATED_LINE: u64 = 64 * 1024;
/// How often a waiting subscriber checks whether its client has gone.
const SUBSCRIBER_POLL: Duration = Duration::from_millis(500);

// Recompute the remaining budget for each socket operation: a fixed read timeout would
// restart after every successful read, even if a client has yet to finish a single line.
struct Connection {
    socket: TcpStream,
    auth_deadline: Option<Instant>,
}

impl Connection {
    fn remaining(&self) -> io::Result<Option<Duration>> {
        self.auth_deadline
            .map(|deadline| {
                let remaining = deadline.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    return Err(io::ErrorKind::TimedOut.into());
                }
                Ok(remaining)
            })
            .transpose()
    }

    /// Whether the client has closed its end. A subscribed connection takes no further
    /// requests, so anything it sends is read and dropped.
    fn closed(&mut self) -> io::Result<bool> {
        self.socket.set_nonblocking(true)?;
        let mut scratch = [0u8; 512];
        let closed = match self.socket.read(&mut scratch) {
            Ok(0) => Ok(true),
            Ok(_) => Ok(false),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => Ok(false),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => Ok(false),
            Err(e) => Err(e),
        };
        self.socket.set_nonblocking(false)?;
        closed
    }

    fn authenticated(&mut self) -> io::Result<()> {
        if self.auth_deadline.take().is_some() {
            self.socket.set_read_timeout(None)?;
            self.socket.set_write_timeout(None)?;
        }
        Ok(())
    }
}

impl Read for Connection {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if let Some(remaining) = self.remaining()? {
            self.socket.set_read_timeout(Some(remaining))?;
        }
        self.socket.read(buf)
    }
}

impl Write for Connection {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if let Some(remaining) = self.remaining()? {
            self.socket.set_write_timeout(Some(remaining))?;
        }
        self.socket.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.socket.flush()
    }
}

/// Binds `addr`, which must be a loopback address.
pub fn bind(addr: SocketAddr) -> io::Result<TcpListener> {
    if !addr.ip().is_loopback() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("{addr} is not a loopback address"),
        ));
    }
    TcpListener::bind(addr)
}

pub struct Server {
    pub token: String,
    pub scenario: Scenario,
    /// Where the `.arrow` tables of the verbs' `--out` live.
    pub tables: PathBuf,
    ticks: (Mutex<Option<u64>>, Condvar),
}

enum Reply {
    Result(Value),
    Table(Vec<u8>),
    Error(i64, String),
}

impl Server {
    pub fn new(token: String, scenario: Scenario, tables: PathBuf) -> Self {
        Server {
            token,
            scenario,
            tables,
            ticks: (Mutex::new(None), Condvar::new()),
        }
    }

    /// Announces that `tick` is complete to every subscriber.
    pub fn publish(&self, tick: u64) {
        *self.ticks.0.lock().unwrap() = Some(tick);
        self.ticks.1.notify_all();
    }

    /// Writes each announced tick above `seen` to `out` until the write fails or the client
    /// closes the connection; between ticks the wait wakes every `SUBSCRIBER_POLL` to check.
    fn stream_ticks(&self, out: &mut Connection, mut seen: Option<u64>) -> io::Result<()> {
        loop {
            {
                let mut now = self.ticks.0.lock().unwrap();
                while *now == seen {
                    let (guard, wait) = self.ticks.1.wait_timeout(now, SUBSCRIBER_POLL).unwrap();
                    now = guard;
                    if wait.timed_out() && *now == seen {
                        drop(now);
                        if out.closed()? {
                            return Ok(());
                        }
                        now = self.ticks.0.lock().unwrap();
                    }
                }
                seen = *now;
            }
            // Written without the lock, so a slow client does not hold up `publish`.
            writeln!(out, "{}", json!({"event": "tick", "tick": seen}))?;
            out.flush()?;
        }
    }

    fn call(&self, method: &str, params: &Value) -> Reply {
        match method {
            "api.schema" => Reply::Result(json!(
                TABLES
                    .iter()
                    .map(|(t, cols)| json!({
                        "table": t,
                        "columns": cols.iter().map(|(c, k)| json!([c, format!("{k:?}")])).collect::<Vec<_>>(),
                    }))
                    .collect::<Vec<_>>()
            )),
            "command.list" => Reply::Result(json!(
                REGISTRY
                    .iter()
                    .map(|c| json!({"name": c.name, "usage": c.usage, "summary": c.summary, "built": c.built}))
                    .collect::<Vec<_>>()
            )),
            "scenario.branches" => Reply::Result(json!(
                self.scenario.branches.iter().map(|b| &b.id).collect::<Vec<_>>()
            )),
            "table.read" => {
                let Some(name) = params["name"].as_str() else {
                    return Reply::Error(BAD_PARAMS, "table.read wants params.name".into());
                };
                if !TABLES.iter().any(|(t, _)| *t == name) {
                    return Reply::Error(BAD_PARAMS, format!("unknown table '{name}'"));
                }
                match std::fs::read(self.tables.join(format!("{name}.arrow"))) {
                    Ok(bytes) => Reply::Table(bytes),
                    Err(_) => Reply::Error(NO_TABLE, format!("table '{name}' has not been written")),
                }
            }
            m if REGISTRY.iter().any(|c| c.name == m) => {
                Reply::Error(READ_SCOPE, format!("'{m}' needs a write scope"))
            }
            m => Reply::Error(NOT_FOUND, format!("no method '{m}'")),
        }
    }

    fn reply(&self, req: &Value) -> (Value, Option<Vec<u8>>) {
        let id = &req["id"];
        let Some(method) = req["method"].as_str() else {
            return (error(id, BAD_PARAMS, "missing method"), None);
        };
        match self.call(method, &req["params"]) {
            Reply::Result(v) => (json!({"id": id, "result": v}), None),
            Reply::Table(b) => (json!({"id": id, "result": {"bytes": b.len()}}), Some(b)),
            Reply::Error(c, m) => (error(id, c, &m), None),
        }
    }

    /// Answers the requests of one connection until it closes.
    pub fn serve(&self, stream: TcpStream) -> io::Result<()> {
        self.serve_until(stream, Instant::now() + AUTH_TIMEOUT)
    }

    fn serve_until(&self, socket: TcpStream, auth_deadline: Instant) -> io::Result<()> {
        let mut reader = BufReader::new(Connection {
            socket,
            auth_deadline: Some(auth_deadline),
        });
        let mut line = String::new();
        loop {
            line.clear();
            if reader.get_ref().auth_deadline.is_some() {
                let n = reader
                    .by_ref()
                    .take(MAX_UNAUTHENTICATED_LINE)
                    .read_line(&mut line)?;
                // A line without a newline is a request ended by EOF, unless it hit the cap.
                if n == 0 || (n as u64 == MAX_UNAUTHENTICATED_LINE && !line.ends_with('\n')) {
                    return Ok(());
                }
                // Processing already buffered input must also respect the deadline.
                reader.get_ref().remaining()?;
            } else if reader.read_line(&mut line)? == 0 {
                return Ok(());
            }

            let out = reader.get_mut();
            let (reply, bytes) = match serde_json::from_str::<Value>(&line) {
                Err(_) => (error(&Value::Null, BAD_PARAMS, "not JSON"), None),
                Ok(req) if req["token"].as_str() != Some(self.token.as_str()) => {
                    (error(&req["id"], DENIED, "bad token"), None)
                }
                Ok(req) => {
                    out.remaining()?;
                    out.authenticated()?;
                    if req["method"].as_str() == Some("tick.subscribe") {
                        let seen = *self.ticks.0.lock().unwrap();
                        writeln!(out, "{}", json!({"id": req["id"], "result": "subscribed"}))?;
                        return self.stream_ticks(out, seen);
                    }
                    self.reply(&req)
                }
            };
            writeln!(out, "{reply}")?;
            if let Some(b) = bytes {
                out.write_all(&b)?;
            }
            out.flush()?;
        }
    }
}

fn error(id: &Value, code: i64, message: &str) -> Value {
    json!({"id": id, "error": {"code": code, "message": message}})
}

#[cfg(test)]
mod tests {
    use std::io::Read;
    use std::sync::Arc;
    use std::thread;

    use super::*;

    fn scenario() -> Scenario {
        Scenario::parse(
            "format = 1\npack_hash = \"abc\"\nengine = \"test+1\"\nseeds = [1]\n\n[[branch]]\nid = \"main\"\n",
        )
        .unwrap()
    }

    fn start(dir: &std::path::Path) -> (SocketAddr, Arc<Server>) {
        let listener = bind("127.0.0.1:0".parse().unwrap()).unwrap();
        let addr = listener.local_addr().unwrap();
        let server = Arc::new(Server::new("secret".into(), scenario(), dir.to_path_buf()));
        let s = Arc::clone(&server);
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let s = Arc::clone(&s);
                thread::spawn(move || s.serve(stream));
            }
        });
        (addr, server)
    }

    fn ask(addr: SocketAddr, request: &str) -> (Value, Vec<u8>) {
        let mut stream = TcpStream::connect(addr).unwrap();
        writeln!(stream, "{request}").unwrap();
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let reply: Value = serde_json::from_str(&line).unwrap();
        let n = reply["result"]["bytes"].as_u64().unwrap_or(0) as usize;
        let mut raw = vec![0; n];
        reader.read_exact(&mut raw).unwrap();
        (reply, raw)
    }

    #[test]
    fn subscribers_get_each_published_tick() {
        let dir = tempfile::tempdir().unwrap();
        let (addr, server) = start(dir.path());
        let mut stream = TcpStream::connect(addr).unwrap();
        writeln!(
            stream,
            r#"{{"id":1,"token":"secret","method":"tick.subscribe"}}"#
        )
        .unwrap();
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        assert!(line.contains("subscribed"));
        for t in [3u64, 4] {
            server.publish(t);
            line.clear();
            reader.read_line(&mut line).unwrap();
            assert_eq!(serde_json::from_str::<Value>(&line).unwrap()["tick"], t);
        }
    }

    #[test]
    fn a_subscriber_that_disconnects_ends_its_handler_without_a_tick() {
        let listener = bind("127.0.0.1:0".parse().unwrap()).unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (socket, _) = listener.accept().unwrap();
        let server = Arc::new(Server::new("secret".into(), scenario(), PathBuf::new()));
        let s = Arc::clone(&server);
        let (done, finished) = std::sync::mpsc::channel();
        thread::spawn(move || {
            let r = s.serve(socket);
            done.send(r.is_ok()).unwrap();
        });
        writeln!(
            client,
            r#"{{"id":1,"token":"secret","method":"tick.subscribe"}}"#
        )
        .unwrap();
        let mut reader = BufReader::new(client);
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        assert!(line.contains("subscribed"));
        drop(reader);
        assert!(
            finished
                .recv_timeout(SUBSCRIBER_POLL * 10)
                .expect("the handler ends once its client has gone")
        );
    }

    #[test]
    fn non_loopback_bind_is_refused() {
        let e = bind("0.0.0.0:0".parse().unwrap()).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::PermissionDenied);
    }

    #[test]
    fn invalid_token_and_partial_request_do_not_extend_deadline() {
        let listener = bind("127.0.0.1:0".parse().unwrap()).unwrap();
        let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let (socket, _) = listener.accept().unwrap();
        let worker = thread::spawn(move || {
            Server::new("secret".into(), scenario(), PathBuf::new())
                .serve_until(socket, Instant::now() + Duration::from_secs(1))
        });
        let mut client = BufReader::new(client);
        writeln!(client.get_mut(), r#"{{"id":1,"token":"wrong"}}"#).unwrap();
        let mut line = String::new();
        client.read_line(&mut line).unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&line).unwrap()["error"]["code"],
            DENIED
        );
        client.get_mut().write_all(b"{").unwrap();
        assert_eq!(client.read_line(&mut line).unwrap(), 0);
        assert!(matches!(
            worker.join().unwrap().unwrap_err().kind(),
            io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
        ));
    }

    #[test]
    fn oversized_line_is_closed_without_a_reply() {
        let dir = tempfile::tempdir().unwrap();
        let (addr, _) = start(dir.path());
        let mut client = TcpStream::connect(addr).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let line = vec![b' '; MAX_UNAUTHENTICATED_LINE as usize];
        client.write_all(&line).unwrap();
        assert_eq!(client.read(&mut [0]).unwrap(), 0);
    }

    #[test]
    fn request_ended_by_eof_without_newline_gets_a_reply() {
        let dir = tempfile::tempdir().unwrap();
        let (addr, _) = start(dir.path());
        let mut stream = TcpStream::connect(addr).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        stream
            .write_all(br#"{"id":1,"token":"secret","method":"scenario.branches"}"#)
            .unwrap();
        stream.shutdown(std::net::Shutdown::Write).unwrap();
        let mut line = String::new();
        BufReader::new(stream).read_line(&mut line).unwrap();
        let reply: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(reply["result"], json!(["main"]));
    }

    #[test]
    fn token_and_scope_are_enforced() {
        let dir = tempfile::tempdir().unwrap();
        let (addr, _) = start(dir.path());
        let (r, _) = ask(addr, r#"{"id":1,"token":"nope","method":"api.schema"}"#);
        assert_eq!(r["error"]["code"], DENIED);
        let (r, _) = ask(addr, r#"{"id":2,"token":"secret","method":"edit"}"#);
        assert_eq!(r["error"]["code"], READ_SCOPE);
        let (r, _) = ask(addr, r#"{"id":3,"token":"secret","method":"nothing"}"#);
        assert_eq!(r["error"]["code"], NOT_FOUND);
        let (r, _) = ask(
            addr,
            r#"{"id":4,"token":"secret","method":"scenario.branches"}"#,
        );
        assert_eq!(r["result"], json!(["main"]));
        let (r, _) = ask(addr, r#"{"id":5,"token":"secret","method":"api.schema"}"#);
        assert_eq!(r["result"].as_array().unwrap().len(), TABLES.len());
    }

    #[test]
    fn serve_reads_leave_tables_unchanged() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("effects.arrow");
        std::fs::write(&file, b"arrow-bytes").unwrap();
        let (addr, _) = start(dir.path());
        let req = r#"{"id":1,"token":"secret","method":"table.read","params":{"name":"effects"}}"#;
        let (r, raw) = ask(addr, req);
        assert_eq!(r["result"]["bytes"], 11);
        assert_eq!(raw, b"arrow-bytes");
        assert_eq!(std::fs::read(&file).unwrap(), b"arrow-bytes");
        let (r, _) = ask(
            addr,
            r#"{"id":2,"token":"secret","method":"table.read","params":{"name":"outcomes"}}"#,
        );
        assert_eq!(r["error"]["code"], NO_TABLE);
        let (r, _) = ask(
            addr,
            r#"{"id":3,"token":"secret","method":"table.read","params":{"name":"../x"}}"#,
        );
        assert_eq!(r["error"]["code"], BAD_PARAMS);
    }
}
