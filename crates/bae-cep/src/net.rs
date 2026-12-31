//! TCP, socket files (Mac) and named pipes (Windows) for CEP's Node bridge. One socket table per Node-enabled
//! WebView. Its workers hold weak references so closing the panel closes
//! its endpoints, including when the page never calls destroy().
use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::net::{IpAddr, Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
#[cfg(unix)]
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak, mpsc};
use std::time::Duration;

use serde_json::{Value, json};

use crate::fs::{base64_decode, base64_encode};

pub struct Network {
    sockets: Mutex<HashMap<u64, Endpoint>>,
    emit: Box<dyn Fn(Value) + Send + Sync>,
}

enum Endpoint {
    Server(Listener),
    Socket(Arc<dyn Wire>, mpsc::SyncSender<()>),
}

impl Drop for Endpoint {
    fn drop(&mut self) {
        if let Endpoint::Socket(socket, _) = self {
            // Also unblock the worker reading the other handle.
            socket.close();
        }
    }
}

/// A connection, whatever it goes over.
trait Wire: Send + Sync {
    fn read(&self, into: &mut [u8]) -> io::Result<usize>;
    fn write_all(&self, bytes: &[u8]) -> io::Result<()>;
    /// Nothing more is written.
    fn end(self: Arc<Self>) -> io::Result<()>;
    fn close(&self);
    fn no_delay(&self, _: bool) -> io::Result<()> {
        Ok(())
    }
}

impl Wire for TcpStream {
    fn read(&self, into: &mut [u8]) -> io::Result<usize> {
        (&mut &*self).read(into)
    }
    fn write_all(&self, bytes: &[u8]) -> io::Result<()> {
        (&mut &*self).write_all(bytes)
    }
    fn end(self: Arc<Self>) -> io::Result<()> {
        self.shutdown(Shutdown::Write)
    }
    fn close(&self) {
        let _ = self.shutdown(Shutdown::Both);
    }
    fn no_delay(&self, on: bool) -> io::Result<()> {
        self.set_nodelay(on)
    }
}

#[cfg(unix)]
impl Wire for UnixStream {
    fn read(&self, into: &mut [u8]) -> io::Result<usize> {
        (&mut &*self).read(into)
    }
    fn write_all(&self, bytes: &[u8]) -> io::Result<()> {
        (&mut &*self).write_all(bytes)
    }
    fn end(self: Arc<Self>) -> io::Result<()> {
        self.shutdown(Shutdown::Write)
    }
    fn close(&self) {
        let _ = self.shutdown(Shutdown::Both);
    }
}

#[cfg(windows)]
impl Wire for crate::pipes::Pipe {
    fn read(&self, into: &mut [u8]) -> io::Result<usize> {
        self.read(into)
    }
    fn write_all(&self, bytes: &[u8]) -> io::Result<()> {
        self.write_all(bytes)
    }
    fn end(self: Arc<Self>) -> io::Result<()> {
        // (That waits until the other end has read everything.)
        std::thread::Builder::new()
            .spawn(move || (*self).end())
            .map(drop)
    }
    fn close(&self) {
        self.stop();
    }
}

/// Where others connect to.
enum Listener {
    Tcp(TcpListener),
    /// The file is this one's: it goes with it (Node).
    #[cfg(unix)]
    File(UnixListener, std::path::PathBuf),
    #[cfg(windows)]
    Pipe(crate::pipes::Listener),
}

impl Listener {
    /// Who has connected, and its two ends; `WouldBlock` while nobody has.
    fn accept(&self) -> io::Result<(Arc<dyn Wire>, Value, Value)> {
        match self {
            Listener::Tcp(listener) => tcp_ends(listener.accept()?.0),
            #[cfg(unix)]
            Listener::File(listener, _) => file_ends(listener.accept()?.0),
            #[cfg(windows)]
            Listener::Pipe(listener) => Ok((Arc::new(listener.accept()?), json!({}), json!({}))),
        }
    }
}

#[cfg(unix)]
impl Drop for Listener {
    fn drop(&mut self) {
        if let Listener::File(_, path) = self {
            let _ = std::fs::remove_file(path);
        }
    }
}

fn tcp_ends(stream: TcpStream) -> io::Result<(Arc<dyn Wire>, Value, Value)> {
    let local = address(stream.local_addr()?);
    let peer = address(stream.peer_addr()?);
    // Winsock inherits the nonblocking listener mode on accept().
    // A worker must wait for a byte or FIN, not report WSAEWOULDBLOCK.
    stream.set_nonblocking(false)?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;
    Ok((Arc::new(stream), local, peer))
}

/// (Node says nothing about the ends of these.)
#[cfg(unix)]
fn file_ends(stream: UnixStream) -> io::Result<(Arc<dyn Wire>, Value, Value)> {
    stream.set_nonblocking(false)?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;
    Ok((Arc::new(stream), json!({}), json!({})))
}

fn address(addr: SocketAddr) -> Value {
    json!({"address":addr.ip(), "port":addr.port(), "family":if addr.is_ipv4() {"IPv4"} else {"IPv6"}})
}

fn error(code: &str) -> Value {
    json!({"err":code})
}

fn io_error(e: io::Error) -> Value {
    use io::ErrorKind::*;
    error(match e.kind() {
        AddrInUse => "EADDRINUSE",
        AddrNotAvailable => "EADDRNOTAVAIL",
        NotFound => "ENOENT",
        PermissionDenied => "EACCES",
        ConnectionRefused => "ECONNREFUSED",
        ConnectionReset => "ECONNRESET",
        TimedOut | WouldBlock => "ETIMEDOUT",
        BrokenPipe => "EPIPE",
        OutOfMemory => "ENOBUFS",
        _ => "EIO",
    })
}

impl Network {
    pub fn new(emit: impl Fn(Value) + Send + Sync + 'static) -> Arc<Self> {
        Arc::new(Self {
            sockets: Mutex::default(),
            emit: Box::new(emit),
        })
    }

    fn insert(&self, endpoint: Endpoint) -> io::Result<u64> {
        // A socket can own a blocking worker. Bound the number per view.
        let mut sockets = self.sockets.lock().unwrap();
        if sockets.len() >= 64 {
            return Err(io::ErrorKind::OutOfMemory.into());
        }
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        sockets.insert(id, endpoint);
        Ok(id)
    }

    fn socket(
        self: &Arc<Self>,
        (stream, local, peer): (Arc<dyn Wire>, Value, Value),
    ) -> io::Result<Value> {
        let (next, requests) = mpsc::sync_channel(1);
        let id = self.insert(Endpoint::Socket(stream.clone(), next))?;
        let weak = Arc::downgrade(self);
        std::thread::spawn(move || read(weak, id, stream, requests));
        Ok(json!({"id":id,"local":local,"peer":peer}))
    }

    /// `net.connect(path)`, `server.listen(path)`: a socket file, on Windows a named pipe of this
    /// computer.
    fn at_path(self: &Arc<Self>, op: &str, path: &str) -> io::Result<Value> {
        #[cfg(unix)]
        return if op == "connect" {
            self.socket(file_ends(UnixStream::connect(path)?)?)
        } else {
            let listener = UnixListener::bind(path)?;
            listener.set_nonblocking(true)?;
            self.serve(Listener::File(listener, path.into()), json!(path))
        };
        #[cfg(windows)]
        return if !crate::pipes::is_name(path) {
            // (Windows' answer to a path that is no pipe.)
            Err(io::ErrorKind::PermissionDenied.into())
        } else if op == "connect" {
            let pipe = crate::pipes::Pipe::connect(path)?;
            self.socket((Arc::new(pipe), json!({}), json!({})))
        } else {
            let listener = crate::pipes::Listener::bind(path)?;
            self.serve(Listener::Pipe(listener), json!(path))
        };
    }

    /// Called on the custom protocol worker, never on the UI thread.
    pub fn call(self: &Arc<Self>, op: &str, args: &Value) -> Value {
        if op == "lookup" {
            let Some(host) = args["host"].as_str() else {
                return error("EINVAL");
            };
            let Ok(addrs) = (host, 0).to_socket_addrs() else {
                return error("ENOTFOUND");
            };
            let addresses: Vec<_> = addrs
                .map(|a| json!({"address":a.ip(),"family":if a.is_ipv4(){4}else{6}}))
                .collect();
            return json!({"data":addresses});
        }
        if matches!(op, "listen" | "connect")
            && let Some(path) = args["path"].as_str()
        {
            return self.at_path(op, path).unwrap_or_else(io_error);
        }
        if matches!(op, "listen" | "connect") {
            let Some(port) = args["port"].as_u64().and_then(|n| u16::try_from(n).ok()) else {
                return error("ERR_SOCKET_BAD_PORT");
            };
            // What is asked for, as with Node. A server without an address is this
            // computer's own (Node's is everybody's, which nearly none means).
            let places: Vec<SocketAddr> = match args["host"].as_str() {
                None | Some("localhost" | "") => vec![SocketAddr::from(([127, 0, 0, 1], port))],
                Some(host) => match host.parse::<IpAddr>() {
                    Ok(ip) => vec![SocketAddr::new(ip, port)],
                    Err(_) => (host, port)
                        .to_socket_addrs()
                        .into_iter()
                        .flatten()
                        .collect(),
                },
            };
            let mut said = error("ENOTFOUND");
            for place in places {
                let done = match op {
                    "connect" => TcpStream::connect_timeout(&place, Duration::from_secs(5))
                        .and_then(|stream| self.socket(tcp_ends(stream)?)),
                    _ => self.listen(place),
                };
                match done {
                    Ok(done) => return done,
                    Err(e) => said = io_error(e),
                }
            }
            return said;
        }
        if op == "reset" {
            self.sockets.lock().unwrap().clear();
            return json!({});
        }
        let Some(id) = args["id"].as_u64() else {
            return error("EINVAL");
        };
        if op == "close" {
            self.sockets.lock().unwrap().remove(&id);
            return json!({});
        }
        let stream = match self.sockets.lock().unwrap().get(&id) {
            Some(Endpoint::Socket(_, next)) if op == "read" => {
                return match next.try_send(()) {
                    Ok(()) => json!({}),
                    Err(mpsc::TrySendError::Full(_)) => error("EALREADY"),
                    Err(mpsc::TrySendError::Disconnected(_)) => error("ERR_SOCKET_CLOSED"),
                };
            }
            Some(Endpoint::Socket(s, _)) => s.clone(),
            _ => return error("ERR_SOCKET_CLOSED"),
        };
        let result = match op {
            "write" => {
                let Some(bytes) = args["data"].as_str().and_then(base64_decode) else {
                    return error("EINVAL");
                };
                stream.write_all(&bytes)
            }
            "end" => stream.end(),
            "noDelay" => stream.no_delay(args["value"] == true),
            _ => return error("ERR_METHOD_NOT_IMPLEMENTED"),
        };
        match result {
            Ok(()) => json!({}),
            Err(e) => io_error(e),
        }
    }

    fn listen(self: &Arc<Self>, addr: SocketAddr) -> io::Result<Value> {
        let listener = TcpListener::bind(addr)?;
        let local = address(listener.local_addr()?);
        listener.set_nonblocking(true)?;
        self.serve(Listener::Tcp(listener), local)
    }

    fn serve(self: &Arc<Self>, listener: Listener, local: Value) -> io::Result<Value> {
        let id = self.insert(Endpoint::Server(listener))?;
        let weak = Arc::downgrade(self);
        std::thread::spawn(move || {
            loop {
                let Some(net) = weak.upgrade() else { break };
                let result = match net.sockets.lock().unwrap().get(&id) {
                    Some(Endpoint::Server(listener)) => listener.accept(),
                    _ => break,
                };
                match result {
                    Ok(ends) => match net.socket(ends) {
                        Ok(socket) => (net.emit)(json!({"id":id,"socket":socket})),
                        Err(e) => (net.emit)(json!({"id":id,"error":io_error(e)})),
                    },
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                        drop(net);
                        std::thread::sleep(Duration::from_millis(40));
                    }
                    Err(e) => {
                        (net.emit)(json!({"id":id,"error":io_error(e)}));
                        break;
                    }
                }
            }
        });
        Ok(json!({"id":id,"local":local}))
    }
}

fn read(weak: Weak<Network>, id: u64, stream: Arc<dyn Wire>, requests: mpsc::Receiver<()>) {
    // Only deliver another chunk when the page has consumed the last
    // one. A suspended WebView cannot fill the host outbox indefinitely.
    let mut buf = [0; 16384];
    while requests.recv().is_ok() {
        let result = loop {
            match stream.read(&mut buf) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                result => break result,
            }
        };
        let Some(net) = weak.upgrade() else { break };
        if !net.sockets.lock().unwrap().contains_key(&id) {
            break;
        }
        match result {
            Ok(0) => {
                (net.emit)(json!({"id":id,"end":true}));
                break;
            }
            Ok(n) => (net.emit)(json!({"id":id,"data":base64_encode(&buf[..n])})),
            Err(e) => {
                (net.emit)(json!({"id":id,"error":io_error(e)}));
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `net` on a socket file or a named pipe: both ways at once, who is not there, whose name
    /// is taken, and that nothing is left behind.
    #[test]
    fn bytes_go_over_a_path_as_over_tcp() {
        let (tx, rx) = std::sync::mpsc::channel();
        let net = Network::new(move |event| tx.send(event).unwrap());
        let receive = || rx.recv_timeout(Duration::from_secs(5)).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = if cfg!(windows) {
            format!("\\\\.\\pipe\\bae-net-test-{}", std::process::id())
        } else {
            dir.path().join("s").to_str().unwrap().to_owned()
        };
        let place = json!({ "path": path });
        assert_eq!(net.call("connect", &place)["err"], "ENOENT");
        // (By a thread that ends, as those of a page's requests do.)
        let server = std::thread::scope(|scope| {
            let listens = scope.spawn(|| net.call("listen", &place));
            listens.join().unwrap()
        });
        assert_eq!(server["local"], path, "{server}");
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(net.call("listen", &place)["err"], "EADDRINUSE");
        for round in 0..2 {
            let client = net.call("connect", &place);
            assert!(client["id"].is_number(), "{round}: {client}");
            // The client waits for something to read while it writes, and neither waits until the
            // server has heard of it.
            assert_eq!(net.call("read", &client), json!({}));
            let send = |from: &Value, bytes: &[u8]| {
                let data = json!({"id": from["id"], "data": base64_encode(bytes)});
                assert_eq!(net.call("write", &data), json!({}));
            };
            send(&client, &[1, 0, 255]);
            let connection = receive();
            assert_eq!(connection["id"], server["id"], "{connection}");
            let other = connection["socket"].clone();
            assert_eq!(net.call("read", &other), json!({}));
            let there = receive();
            assert_eq!(there["id"], other["id"]);
            assert_eq!(
                base64_decode(there["data"].as_str().unwrap()).unwrap(),
                [1, 0, 255]
            );
            send(&other, b"back");
            let back = receive();
            assert_eq!(back["id"], client["id"]);
            assert_eq!(
                base64_decode(back["data"].as_str().unwrap()).unwrap(),
                b"back"
            );
            // One end goes, the other one hears of it.
            assert_eq!(net.call("read", &other), json!({}));
            net.call("close", &client);
            let gone = receive();
            assert_eq!(
                (&gone["id"], &gone["end"]),
                (&other["id"], &json!(true)),
                "{gone}"
            );
            net.call("close", &other);
        }
        net.call("close", &server);
        // (Its thread sees that a moment later.)
        let left = (0..50).all(|_| {
            std::thread::sleep(Duration::from_millis(20));
            net.call("connect", &place)["err"] != "ENOENT"
        });
        assert!(!left, "the name is still there");
        if cfg!(windows) {
            let elsewhere = json!({"path": "\\\\server\\pipe\\name"});
            assert_eq!(net.call("connect", &elsewhere)["err"], "EACCES");
        }
    }

    #[test]
    fn only_the_owning_page_can_exchange_local_bytes() {
        let (tx, rx) = std::sync::mpsc::channel();
        let net = Network::new(move |event| tx.send(event).unwrap());
        let receive = || rx.recv_timeout(Duration::from_secs(5)).unwrap();
        let open = net.call("listen", &json!({"port":0,"host":"0.0.0.0"}));
        assert_eq!(open["local"]["address"], "0.0.0.0");
        net.call("close", &open);
        let nowhere = json!({"port":80,"host":"nobody.invalid"});
        assert_eq!(net.call("connect", &nowhere)["err"], "ENOTFOUND");
        let server = net.call("listen", &json!({"port":0}));
        assert_eq!(server["local"]["address"], "127.0.0.1");
        let client = net.call("connect", &json!({"port":server["local"]["port"]}));
        let connection = receive();
        assert_eq!(connection["id"], server["id"]);
        let socket = &connection["socket"];
        assert_eq!(
            Network::new(|_| {}).call("read", socket)["err"],
            "ERR_SOCKET_CLOSED"
        );
        assert_eq!(net.call("read", socket), json!({}));
        let bytes = base64_encode(&[0, 255, 42]);
        assert_eq!(
            net.call("write", &json!({"id":client["id"],"data":bytes})),
            json!({})
        );
        let mut received = Vec::new();
        while received.len() < 3 {
            received.extend(base64_decode(receive()["data"].as_str().unwrap()).unwrap());
            assert_eq!(net.call("read", socket), json!({}));
        }
        assert_eq!(received, [0, 255, 42]);
        assert_eq!(net.call("end", &client), json!({}));
        let event = receive();
        assert_eq!(event["end"], true, "{event}");
        net.call("reset", &Value::Null);
        assert!(net.sockets.lock().unwrap().is_empty());
        // Its port is free again. (The system may take a moment to say so, or lend
        // it to a test that runs next to this one.)
        let again = || net.call("listen", &json!({"port":server["local"]["port"]}));
        let free = (0..50).any(|_| {
            let listens = again()["id"].is_number();
            if !listens {
                std::thread::sleep(Duration::from_millis(100));
            }
            listens
        });
        assert!(free, "{}", again());
    }
}
