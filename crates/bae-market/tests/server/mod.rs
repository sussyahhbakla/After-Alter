//! A server on this computer, for the system's curl to ask.

use std::collections::HashMap;
use std::io::{BufRead as _, BufReader, Write as _};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

#[allow(dead_code)] // (Each of the tests is a program of its own and uses a part.)
#[derive(Clone, Debug)]
pub enum Page {
    File(Vec<u8>),
    /// It is somewhere else.
    Moved(String),
    /// Nobody says how large it is, as GitHub does not of the zips it makes.
    Unmeasured(Vec<u8>),
    /// Nothing but this.
    Says(&'static str),
}

#[derive(Clone)]
pub struct Server {
    pub url: String,
    pub files: Arc<Mutex<HashMap<String, Page>>>,
    /// What was asked for, in order.
    pub asked: Arc<Mutex<Vec<String>>>,
}

#[allow(dead_code)]
impl Server {
    pub fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let this = Server {
            url: format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port()),
            files: Arc::default(),
            asked: Arc::default(),
        };
        let (files, asked) = (this.files.clone(), this.asked.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut first = String::new();
                let mut lines = BufReader::new(&stream);
                let _ = lines.read_line(&mut first);
                let mut line = String::new();
                while lines.read_line(&mut line).is_ok_and(|n| n > 2) {
                    line.clear();
                }
                let mut words = first.split(' ');
                let only_head = words.next() == Some("HEAD");
                let name = words.next().unwrap_or("/").trim_start_matches('/');
                asked.lock().unwrap().push(name.to_owned());
                let page = files.lock().unwrap().get(name).cloned();
                let (head, body) = match page {
                    Some(Page::File(body)) => {
                        (format!("200 OK\r\nContent-Length: {}", body.len()), body)
                    }
                    Some(Page::Unmeasured(body)) => ("200 OK".to_owned(), body),
                    Some(Page::Moved(to)) => (
                        format!("302 Found\r\nContent-Length: 0\r\nLocation: {to}"),
                        Vec::new(),
                    ),
                    Some(Page::Says(status)) => {
                        (format!("{status}\r\nContent-Length: 0"), Vec::new())
                    }
                    None => ("404 Not Found\r\nContent-Length: 0".to_owned(), Vec::new()),
                };
                let head = format!("HTTP/1.1 {head}\r\nConnection: close\r\n\r\n");
                let _ = (&stream).write_all(head.as_bytes());
                if !only_head {
                    let _ = (&stream).write_all(&body);
                }
            }
        });
        this
    }

    pub fn put(&self, name: &str, body: impl Into<Vec<u8>>) {
        self.set(name, Page::File(body.into()));
    }

    pub fn set(&self, name: &str, page: Page) {
        self.files.lock().unwrap().insert(name.to_owned(), page);
    }

    /// `to` is a page of this server, too.
    pub fn moves(&self, name: &str, to: &str) {
        self.set(name, Page::Moved(format!("{}/{to}", self.url)));
    }
}
