//! ExtendScript's `Socket`: clients, and servers for the programs of this
//! computer. What is read and written, and when, as in AE 26.2.1.
use std::collections::{BTreeMap, BTreeSet};
use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, Ipv6Addr, Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use bae_script::RunScope;
use serde_json::{Value, json};

use super::Result;

/// Open at once, all scripts together.
const MOST: usize = 64;
/// A connection to this computer that is accepted or refused is so at once.
const CONNECT_NOW: Duration = Duration::from_millis(20);
/// The longest `Socket.timeout`: an answer that is worked out may take minutes.
const LONGEST: u64 = 3_600_000;
/// How much one `read` or `readln` takes in: somebody who never stops sending does not fill the
/// memory. What came until then goes to the script, the rest to its next call.
const AT_ONCE: usize = if cfg!(test) { 1 << 20 } else { 256 << 20 };
/// How long a call waits before it looks whether its client was closed: on
/// Windows closing one does not wake the thread that waits on it.
const LOOK: Duration = Duration::from_millis(100);

#[derive(Clone, Default)]
pub(super) struct Clients(Arc<Mutex<Table>>);

#[derive(Default)]
struct Table {
    next: u64,
    open: BTreeMap<u64, Arc<Client>>,
    /// The ports scripts listen on.
    servers: BTreeMap<u64, (u64, TcpListener)>,
    /// The scopes that close their clients when they end.
    scopes: BTreeSet<u64>,
}

struct Client {
    scope: u64,
    /// Once connected.
    stream: OnceLock<TcpStream>,
    io: Mutex<Buffers>,
    closed: AtomicBool,
}

#[derive(Default)]
struct Buffers {
    /// Received and not read by the script: a line that has no end yet.
    input: Vec<u8>,
    /// Written by the script and not sent.
    output: Vec<u8>,
    ended: bool,
}

/// How long an operation may take.
#[derive(Clone, Copy)]
enum Wait {
    /// Not at all: what is not done is left for a later call.
    No,
    Until(Instant),
}

impl Wait {
    fn is_over(self) -> bool {
        match self {
            Wait::No => true,
            Wait::Until(until) => Instant::now() >= until,
        }
    }
}

/// `Socket.encoding`: which bytes are which characters.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Encoding {
    /// A character is a byte. The only one that keeps `\r`: with the others a
    /// script sees and sends lines that end in `\n`.
    Binary,
    /// As [`Encoding::Binary`], for Western European text.
    Latin,
    Ascii,
    Utf8,
    /// Low byte first.
    Utf16,
    #[cfg(any(windows, target_os = "macos"))]
    Page(u32),
}

impl Encoding {
    fn of(args: &Value) -> Self {
        let name = args["encoding"].as_str().unwrap_or("ASCII");
        match name.to_ascii_uppercase().as_str() {
            "BINARY" => Self::Binary,
            "ASCII" | "US-ASCII" => Self::Ascii,
            "UTF-8" | "UTF8" => Self::Utf8,
            "UTF-16" | "UTF16" | "UTF-16LE" | "UCS-2" => Self::Utf16,
            "ISO-8859-1" | "LATIN1" | "WINDOWS-1252" | "CP1252" => Self::Latin,
            #[cfg(any(windows, target_os = "macos"))]
            name => bae_platform::code_page::named(name).map_or(Self::Utf8, Self::Page),
            #[cfg(not(any(windows, target_os = "macos")))]
            _ => Self::Utf8,
        }
    }

    /// The first character of `bytes` and how many it takes. `None`: the rest
    /// of it is still to come (`ended`: is not).
    fn next(self, bytes: &[u8], ended: bool) -> Option<(usize, char)> {
        const NONE: char = char::REPLACEMENT_CHARACTER;
        let first = *bytes.first()?;
        let missing = |n: usize| ended.then_some((n.min(bytes.len()), NONE));
        match self {
            Self::Binary | Self::Latin => Some((1, first.into())),
            Self::Ascii if first.is_ascii() => Some((1, first.into())),
            Self::Ascii => Some((1, NONE)),
            Self::Utf8 => {
                let head = &bytes[..bytes.len().min(4)];
                let (whole, wrong) = match std::str::from_utf8(head) {
                    Ok(text) => (text, None),
                    Err(e) => {
                        let text = std::str::from_utf8(&head[..e.valid_up_to()]);
                        (text.unwrap_or_default(), Some(e.error_len()))
                    }
                };
                match (whole.chars().next(), wrong) {
                    (Some(c), _) => Some((c.len_utf8(), c)),
                    (None, Some(Some(n))) => Some((n, NONE)),
                    (None, _) => missing(head.len()),
                }
            }
            Self::Utf16 => {
                let unit =
                    |at: usize| Some(u16::from_le_bytes([*bytes.get(at)?, *bytes.get(at + 1)?]));
                let Some(high) = unit(0) else {
                    return missing(2);
                };
                if !(0xD800..0xDC00).contains(&high) {
                    return Some((2, char::from_u32(high.into()).unwrap_or(NONE)));
                }
                let Some(low) = unit(2) else {
                    return missing(4);
                };
                match char::decode_utf16([high, low]).next() {
                    Some(Ok(c)) => Some((4, c)),
                    _ => Some((2, NONE)),
                }
            }
            #[cfg(any(windows, target_os = "macos"))]
            Self::Page(page) => {
                if first.is_ascii() {
                    return Some((1, first.into()));
                }
                // Chinese, Japanese and Korean: two bytes are a character.
                // (Windows makes something of the first alone; a Mac does not.)
                let two = matches!(page, 932 | 936 | 949 | 950);
                let sizes = if cfg!(windows) {
                    1 + usize::from(two)..=1 + usize::from(two)
                } else {
                    1..=2
                };
                for n in sizes {
                    let Some(one) = bytes.get(..n) else {
                        return missing(n);
                    };
                    let text = bae_platform::code_page::decode(page, one);
                    if let Some(c) = text.ok().and_then(|text| text.chars().next()) {
                        return Some((n, c));
                    }
                }
                Some((1, NONE))
            }
        }
    }

    fn bytes(self, text: &str) -> Vec<u8> {
        if self == Self::Binary {
            return text.encode_utf16().map(|c| c as u8).collect();
        }
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let up_to = |last: u32| {
            let byte = |c: char| if u32::from(c) <= last { c as u8 } else { b'?' };
            text.chars().map(byte).collect()
        };
        match self {
            Self::Binary | Self::Utf8 => text.into_bytes(),
            Self::Ascii => up_to(0x7f),
            Self::Latin => up_to(0xff),
            Self::Utf16 => text.encode_utf16().flat_map(u16::to_le_bytes).collect(),
            #[cfg(any(windows, target_os = "macos"))]
            Self::Page(page) => {
                bae_platform::code_page::encode(page, &text).unwrap_or_else(|_| up_to(0x7f))
            }
        }
    }
}

/// Where `address` (`name:port`) may be. `None`: it has to be asked for.
fn known(address: &str) -> Option<Vec<SocketAddr>> {
    if let Ok(one) = address.parse() {
        return Some(vec![one]);
    }
    let (name, port) = address.rsplit_once(':')?;
    let port: u16 = port.parse().ok()?;
    let here = [
        (Ipv4Addr::LOCALHOST, port).into(),
        (Ipv6Addr::LOCALHOST, port).into(),
    ];
    name.eq_ignore_ascii_case("localhost")
        .then(|| here.to_vec())
}

fn text(error: std::io::Error) -> String {
    error.to_string()
}

fn is_timeout(error: &std::io::Error) -> bool {
    matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut)
}

impl Clients {
    /// Runs `op`. With `args.now` it does not wait: `{"waits": true}` (and a new
    /// client's `id`) says that the same call without `now`, on another thread,
    /// has to. `scope`: the script; its clients are closed when it ends.
    pub fn call(&self, scope: Option<&RunScope>, op: &str, args: &Value) -> Result<Value> {
        let millis = args["timeout"].as_u64().ok_or("invalid timeout")?;
        let timeout = Duration::from_millis(millis.clamp(1, LONGEST));
        let now = args["now"] == true;
        let wait = match now {
            true => Wait::No,
            false => Wait::Until(Instant::now() + timeout),
        };
        match op {
            "socketOpen" => return self.open(scope, args, wait),
            "socketListen" => return self.listen(scope.ok_or("no script")?, args),
            _ => {}
        }
        let id = args["id"].as_u64().ok_or("missing socket")?;
        match op {
            "socketClose" => return Ok(self.close(id).into()),
            "socketPoll" => return self.poll(id),
            _ => {}
        }
        let client = self.client(id).ok_or("socket is closed")?;
        let done = if op == "socketWrite" {
            // (Without a text: what an earlier call left to send.)
            let text = args["text"].as_str().unwrap_or_default();
            let data = Encoding::of(args).bytes(text);
            let sent = args["sent"].as_u64().unwrap_or(data.len() as u64);
            match client.write(&data, wait)? {
                true => Some(sent.into()),
                false => return Ok(json!({"waits": true, "sent": sent})),
            }
        } else {
            client.read(args, wait)?
        };
        Ok(done.unwrap_or_else(|| json!({"waits": true})))
    }

    fn client(&self, id: u64) -> Option<Arc<Client>> {
        self.0.lock().unwrap().open.get(&id).cloned()
    }

    /// Connects a new client, or the one `args.id` that is still to be.
    fn open(&self, scope: Option<&RunScope>, args: &Value, wait: Wait) -> Result<Value> {
        let address = args["address"].as_str().ok_or("missing address")?;
        let cannot = || format!("Cannot connect to {address}");
        let id = match args["id"].as_u64() {
            Some(id) => id,
            None => self.add(scope.ok_or("no script")?, None)?,
        };
        let client = self.client(id).ok_or("socket is closed")?;
        let waits = || json!({"waits": true, "id": id});
        let places = match (known(address), wait) {
            (Some(places), _) => places,
            // The name server is far away.
            (None, Wait::No) => return Ok(waits()),
            (None, _) => address.to_socket_addrs().into_iter().flatten().collect(),
        };
        for place in places {
            let time = match wait {
                Wait::No => CONNECT_NOW,
                Wait::Until(until) => until.saturating_duration_since(Instant::now()),
            };
            if time.is_zero() || client.is_closed() {
                break;
            }
            match TcpStream::connect_timeout(&place, time) {
                Ok(stream) => {
                    let host = stream.peer_addr().unwrap_or(place).to_string();
                    let _ = client.stream.set(stream);
                    return Ok(json!({"id": id, "host": host}));
                }
                Err(error) if matches!(wait, Wait::No) && is_timeout(&error) => return Ok(waits()),
                Err(_) => {}
            }
        }
        self.close(id);
        Err(cannot())
    }

    /// Listens on a port of this computer, for its own programs only.
    fn listen(&self, scope: &RunScope, args: &Value) -> Result<Value> {
        let port = args["port"]
            .as_u64()
            .and_then(|port| u16::try_from(port).ok());
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port.ok_or("I/O error")?));
        let listener = listener.map_err(|_| "I/O error")?;
        listener.set_nonblocking(true).map_err(text)?;
        let host = listener.local_addr().map_err(text)?.to_string();
        Ok(json!({"id": self.add(scope, Some(listener))?, "host": host}))
    }

    /// The next program that came to the server `id`; null: none.
    fn poll(&self, id: u64) -> Result<Value> {
        let mut table = self.0.lock().unwrap();
        let (scope, listener) = table.servers.get(&id).ok_or("socket is closed")?;
        let (scope, (stream, peer)) = match listener.accept() {
            Ok(came) => (*scope, came),
            Err(e) if is_timeout(&e) => return Ok(Value::Null),
            Err(e) => return Err(text(e)),
        };
        table.next += 1;
        let id = table.next;
        table
            .open
            .insert(id, Arc::new(Client::new(scope, Some(stream))));
        Ok(json!({"id": id, "host": peer.to_string()}))
    }

    fn add(&self, scope: &RunScope, server: Option<TcpListener>) -> Result<u64> {
        let mut table = self.0.lock().unwrap();
        if table.open.len() + table.servers.len() >= MOST {
            return Err("too many open sockets".into());
        }
        table.next += 1;
        let id = table.next;
        let scope_id = scope.id();
        match server {
            Some(listener) => drop(table.servers.insert(id, (scope_id, listener))),
            None => drop(table.open.insert(id, Arc::new(Client::new(scope_id, None)))),
        }
        if table.scopes.insert(scope_id) {
            let clients = Arc::downgrade(&self.0);
            scope.on_end(move || {
                if let Some(clients) = clients.upgrade() {
                    Clients(clients).end(scope_id);
                }
            });
        }
        Ok(id)
    }

    fn close(&self, id: u64) -> bool {
        let mut table = self.0.lock().unwrap();
        let client = table.open.remove(&id);
        table.servers.remove(&id).is_some() || client.is_some_and(|client| client.shut_down())
    }

    fn end(&self, scope: u64) {
        let mut table = self.0.lock().unwrap();
        table.scopes.remove(&scope);
        table.servers.retain(|_, (of, _)| *of != scope);
        table.open.retain(|_, client| {
            let stays = client.scope != scope;
            if !stays {
                client.shut_down();
            }
            stays
        });
    }
}

impl Client {
    fn new(scope: u64, stream: Option<TcpStream>) -> Self {
        Client {
            scope,
            stream: stream.map(OnceLock::from).unwrap_or_default(),
            io: Mutex::default(),
            closed: AtomicBool::new(false),
        }
    }

    /// Also ends a call that waits on another thread.
    fn shut_down(&self) -> bool {
        self.closed.store(true, Ordering::Release);
        self.stream
            .get()
            .is_some_and(|stream| stream.shutdown(Shutdown::Both).is_ok())
    }

    fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }

    fn stream(&self) -> Result<&TcpStream> {
        self.stream
            .get()
            .ok_or_else(|| "socket is closed".to_owned())
    }

    /// Receives what there is; with a `wait` until some comes, but [`LOOK`] at
    /// most.
    fn receive(mut stream: &TcpStream, chunk: &mut [u8], wait: Wait) -> std::io::Result<usize> {
        stream.set_nonblocking(matches!(wait, Wait::No))?;
        if let Wait::Until(until) = wait {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(ErrorKind::TimedOut.into());
            }
            stream.set_read_timeout(Some(left.min(LOOK)))?;
            // A receive that times out may lose bytes on Windows, a look not.
            stream.peek(&mut [0])?;
        }
        stream.read(chunk)
    }

    /// Whether everything is sent.
    fn write(&self, data: &[u8], wait: Wait) -> Result<bool> {
        let mut stream = self.stream()?;
        let mut io = self.io.lock().unwrap();
        io.output.extend_from_slice(data);
        // Without waiting: how much of a send that times out was sent is not
        // known on Windows.
        stream.set_nonblocking(true).map_err(text)?;
        while !io.output.is_empty() {
            match stream.write(&io.output) {
                Ok(n) => drop(io.output.drain(..n)),
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) if is_timeout(&e) && matches!(wait, Wait::No) => return Ok(false),
                Err(e) if is_timeout(&e) && !wait.is_over() && !self.is_closed() => {
                    std::thread::sleep(Duration::from_millis(1));
                }
                Err(e) => {
                    io.output.clear();
                    return Err(text(e));
                }
            }
        }
        Ok(true)
    }

    /// `Socket.read` and `readln`, as in AE: `limit` characters, or without one
    /// what there is; a `line` without its end. In place of an empty line come
    /// its end and what there is after it: a script that reads an answer by
    /// lines has the body with the line that ends the header. When the time is
    /// up, what has come by then (`late`). `None`: it would have to wait.
    fn read(&self, args: &Value, wait: Wait) -> Result<Option<Value>> {
        let encoding = Encoding::of(args);
        let line = args["line"] == true;
        let limit = args["limit"].as_f64().filter(|_| !line);
        let most = limit.map_or(usize::MAX, |n| n.max(0.0) as usize);
        let stream = self.stream()?;
        let mut io = self.io.lock().unwrap();
        let mut chunk = vec![0; 64 << 10];
        let (mut text, mut count, mut at) = (String::new(), 0, 0);
        let (mut done, mut late) = (false, false);
        while !done {
            while count < most
                && let Some((n, c)) = encoding.next(&io.input[at..], io.ended)
            {
                at += n;
                if c == '\r' && (line || encoding != Encoding::Binary) {
                    continue;
                }
                if line && c == '\n' && count > 0 && !text.starts_with('\n') {
                    done = true;
                    break;
                }
                text.push(c);
                count += 1;
            }
            done |= count >= most || io.ended || at >= AT_ONCE;
            done |= count > 0
                && if line {
                    text.starts_with('\n')
                } else {
                    limit.is_none()
                };
            // Everything is read: whether that was the end shows at once.
            let look = done && at == io.input.len() && !io.ended;
            if done && !look {
                break;
            }
            match Self::receive(stream, &mut chunk, if look { Wait::No } else { wait }) {
                Ok(0) => io.ended = true,
                Ok(n) => io.input.extend_from_slice(&chunk[..n]),
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) if is_timeout(&e) && !self.is_closed() => {
                    if !look && matches!(wait, Wait::No) {
                        return Ok(None);
                    }
                    late = !look && wait.is_over();
                    done |= late;
                }
                // Closed here, or broken off by the other side.
                Err(_) => io.ended = true,
            }
        }
        io.input.drain(..at);
        let eof = io.ended && io.input.is_empty();
        let late = late && (line || limit.is_some());
        Ok(Some(json!({"text": text, "eof": eof, "late": late})))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    struct Script {
        clients: Clients,
        scope: RunScope,
        listener: TcpListener,
        args: Value,
    }

    impl Script {
        fn new() -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap().to_string();
            Script {
                clients: Clients::default(),
                scope: RunScope::default(),
                listener,
                args: json!({"address": address, "timeout": 2000, "encoding": "UTF-8"}),
            }
        }

        fn call(&self, op: &str, more: Value) -> Result<Value> {
            let mut args = self.args.clone();
            for (key, value) in more.as_object().unwrap() {
                args[key] = value.clone();
            }
            self.clients.call(Some(&self.scope), op, &args)
        }

        /// Connects; the script's calls are to this client from now on.
        fn connect(&mut self) -> TcpStream {
            self.args["id"] = Value::Null;
            let opened = self.call("socketOpen", json!({})).unwrap();
            assert_eq!(opened["host"], self.args["address"]);
            self.args["id"] = opened["id"].clone();
            self.listener.accept().unwrap().0
        }

        fn open(&self) -> usize {
            self.clients.0.lock().unwrap().open.len()
        }
    }

    #[test]
    fn local_client_keeps_bytes_after_a_line_and_closes() {
        let mut script = Script::new();
        let mut peer = script.connect();
        peer.write_all(b"ok\r\n\x80\xff").unwrap();
        let read = |more| script.call("socketRead", more);
        assert_eq!(read(json!({"line": true})).unwrap()["text"], "ok");
        let bytes = read(json!({"encoding": "BINARY"})).unwrap();
        assert_eq!(bytes["text"], "\u{0080}ÿ");
        assert_eq!(
            script.call("socketWrite", json!({"text": "test"})).unwrap(),
            4
        );
        let mut bytes = [0; 4];
        peer.read_exact(&mut bytes).unwrap();
        assert_eq!(&bytes, b"test");
        assert_eq!(script.call("socketClose", json!({})).unwrap(), true);
        assert!(read(json!({})).is_err());
    }

    /// What the bytes of each encoding are, and which lines go over the wire
    /// (AE 26.2.1; `\r` only as it is with `BINARY`).
    #[test]
    fn text_and_bytes_are_as_in_ae() {
        let bytes =
            |encoding: &str, text: &str| Encoding::of(&json!({"encoding": encoding})).bytes(text);
        let text = "a\r\nb\nc\rdü你";
        assert_eq!(bytes("UTF-8", text), "a\nb\nc\ndü你".as_bytes());
        assert_eq!(bytes("BINARY", text), b"a\r\nb\nc\rd\xfc\x60");
        assert_eq!(bytes("ASCII", text), b"a\nb\nc\nd??");
        assert_eq!(bytes("windows-1252", text), b"a\nb\nc\nd\xfc?");
        assert_eq!(bytes("UTF-16", "aü你"), b"a\0\xfc\0\x60\x4f");
        let read = |encoding: &str, bytes: &[u8]| {
            let encoding = Encoding::of(&json!({"encoding": encoding}));
            let (mut at, mut text) = (0, String::new());
            while let Some((n, c)) = encoding.next(&bytes[at..], true) {
                at += n;
                text.push(c);
            }
            text
        };
        assert_eq!(
            read("UTF-8", b"\xc3\xbc\xffa\xe4\xbd"),
            "ü\u{fffd}a\u{fffd}"
        );
        assert_eq!(read("ASCII", b"g\xc3\xbc"), "g\u{fffd}\u{fffd}");
        assert_eq!(read("BINARY", b"g\xc3\xbc"), "gÃ¼");
        assert_eq!(read("UTF-16", b"a\0\x60\x4f\x3d\xd8\x00\xde"), "a你😀");
        // Half of a character is waited for.
        let half = |encoding: &str, bytes: &[u8]| {
            Encoding::of(&json!({"encoding": encoding})).next(bytes, false)
        };
        assert_eq!(half("UTF-8", b"\xe4\xbd"), None);
        assert_eq!(half("UTF-16", b"\x3d\xd8"), None);
    }

    /// A program of this computer comes to a script's server.
    #[test]
    fn a_script_listens_and_answers() {
        let mut script = Script::new();
        let served = script.call("socketListen", json!({"port": 0})).unwrap();
        let server = json!({"id": served["id"]});
        assert_eq!(
            script.call("socketPoll", server.clone()).unwrap(),
            Value::Null
        );
        let address = served["host"].as_str().unwrap();
        assert!(address.starts_with("127.0.0.1:"));
        let mut peer = TcpStream::connect(address).unwrap();
        peer.write_all(b"GET /\r\n\r\n").unwrap();
        let came = loop {
            match script.call("socketPoll", server.clone()).unwrap() {
                Value::Null => std::thread::sleep(Duration::from_millis(1)),
                came => break came,
            }
        };
        assert_eq!(came["host"], peer.local_addr().unwrap().to_string());
        script.args["id"] = came["id"].clone();
        assert_eq!(
            script.call("socketRead", json!({"line": true})).unwrap()["text"],
            "GET /"
        );
        script.call("socketWrite", json!({"text": "here"})).unwrap();
        script.call("socketClose", json!({})).unwrap();
        let mut answer = String::new();
        peer.read_to_string(&mut answer).unwrap();
        assert_eq!(answer, "here");
        // The port is free again when the script ends.
        script.scope = RunScope::default();
        assert!(script.call("socketPoll", server).is_err());
        assert!(TcpStream::connect(address).is_err());
    }

    /// Names are looked for, and an address nobody answers at says so as AE does.
    #[test]
    fn where_nothing_is_cannot_be_connected_to() {
        let script = Script::new();
        let open = |address: &str| {
            let there = json!({"address": address, "id": null, "timeout": 1000});
            script.call("socketOpen", there).map(|_| ())
        };
        let port = script.listener.local_addr().unwrap().port();
        assert_eq!(open(&format!("localhost:{port}")), Ok(()));
        for nowhere in ["127.0.0.1:1", "nobody.invalid:80", "localhost", "", "a:b"] {
            assert_eq!(open(nowhere), Err(format!("Cannot connect to {nowhere}")));
        }
        assert_eq!(script.open(), 1);
        // What has to be asked for is asked on another thread.
        let far = json!({"address": "nobody.invalid:80", "id": null, "now": true});
        assert_eq!(script.call("socketOpen", far).unwrap()["waits"], true);
    }

    /// What has come when the time is up is given; half of a character is not
    /// lost, and an empty line comes with what follows.
    #[test]
    fn what_came_before_a_timeout_is_given() {
        let mut script = Script::new();
        let mut peer = script.connect();
        let read = |more| script.call("socketRead", more).unwrap();
        let answer = |text: &str, late: bool| json!({"text": text, "eof": false, "late": late});
        peer.write_all("status: 准备".as_bytes()).unwrap();
        let line = |timeout: u64| read(json!({"line": true, "timeout": timeout}));
        assert_eq!(line(60), answer("status: 准备", true));
        peer.write_all("好了\r\nnext \u{7f8e}".as_bytes()).unwrap();
        assert_eq!(line(2000), answer("好了", false));
        assert_eq!(read(json!({"limit": 5})), answer("next ", false));
        peer.write_all(b"\xe6\x9c").unwrap();
        assert_eq!(
            read(json!({"limit": 2, "timeout": 60})),
            answer("\u{7f8e}", true)
        );
        assert_eq!(read(json!({"timeout": 60})), answer("", false));
        peer.write_all(b"\xaf").unwrap();
        assert_eq!(read(json!({"limit": 1})), answer("\u{672f}", false));
        peer.write_all(b"\r\nthe body\nof it").unwrap();
        assert_eq!(line(2000), answer("\nthe body\nof it", false));
        peer.write_all(b"last").unwrap();
        drop(peer);
        let last = json!({"text": "last", "eof": true, "late": false});
        assert_eq!(read(json!({"limit": 99})), last);
        assert_eq!(read(json!({}))["eof"], true);
    }

    /// Who never ends a line, or never stops, does not fill the memory: a script gets it in parts.
    #[test]
    fn one_read_takes_so_much_and_no_more() {
        let mut script = Script::new();
        let mut peer = script.connect();
        let sent = 3 * AT_ONCE + 5;
        let sending = std::thread::spawn(move || peer.write_all(&vec![b'x'; sent]));
        let mut parts = Vec::new();
        loop {
            let ask = json!({"line": true, "timeout": 5000});
            let got = script.call("socketRead", ask).unwrap();
            parts.push(got["text"].as_str().unwrap().len());
            if got["eof"] == true {
                break;
            }
        }
        sending.join().unwrap().unwrap();
        assert_eq!(parts.iter().sum::<usize>(), sent);
        assert!(
            parts.iter().all(|n| *n <= AT_ONCE + (64 << 10)),
            "{parts:?}"
        );
    }

    /// `now` never waits; another thread then does. What was left to send is
    /// sent once.
    #[test]
    fn a_call_that_would_wait_says_so() {
        let mut script = Script::new();
        let mut peer = script.connect();
        let now = |op, more| script.call(op, more).unwrap();
        let waits = json!({"waits": true});
        assert_eq!(now("socketRead", json!({"now": true})), waits);
        assert_eq!(now("socketRead", json!({"now": true, "line": true})), waits);
        std::thread::scope(|scope| {
            let waiting = scope.spawn(|| now("socketRead", json!({"line": true})));
            std::thread::sleep(Duration::from_millis(50));
            assert!(!waiting.is_finished());
            peer.write_all(b"hello\n").unwrap();
            assert_eq!(waiting.join().unwrap()["text"], "hello");
        });
        // More than the system takes: Windows takes the first ten million
        // bytes whole, and no more until some are read.
        let mut large = "0123456789".repeat(1 << 20);
        let write = json!({"now": true, "text": large});
        let mut times = 1;
        while now("socketWrite", write.clone())["waits"] != true {
            times += 1;
            assert!(times < 10, "all of it was taken");
        }
        large = large.repeat(times);
        std::thread::scope(|scope| {
            let sending = scope.spawn(|| now("socketWrite", json!({"sent": 7})));
            let mut got = vec![0; large.len()];
            peer.read_exact(&mut got).unwrap();
            assert_eq!(sending.join().unwrap(), 7);
            assert_eq!(got, large.as_bytes());
        });
    }

    /// What a script leaves open is closed when it ends, also while a call
    /// waits; other scripts' clients stay.
    #[test]
    fn a_scripts_clients_end_with_it() {
        let mut script = Script::new();
        let mut peers: Vec<_> = (0..MOST - 1).map(|_| script.connect()).collect();
        let other = RunScope::default();
        let stays = json!({"address": script.args["address"], "timeout": 2000});
        script
            .clients
            .call(Some(&other), "socketOpen", &stays)
            .unwrap();
        let full = script.call("socketOpen", json!({"id": null}));
        assert_eq!(full.unwrap_err(), "too many open sockets");
        let (clients, args) = (script.clients.clone(), script.args.clone());
        let waiting = std::thread::spawn(move || clients.call(None, "socketRead", &args));
        std::thread::sleep(Duration::from_millis(50));
        script.scope = RunScope::default();
        assert_eq!(waiting.join().unwrap().unwrap()["eof"], true);
        assert_eq!(script.open(), 1);
        assert_eq!(peers[0].read(&mut [0; 4]).unwrap(), 0, "the peer hears it");
        script.connect();
        drop(other);
        assert_eq!(script.open(), 1);
    }
}
