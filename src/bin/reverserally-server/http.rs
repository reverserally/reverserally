//! One bounded HTTP/1.1 request per connection. Never interpret a second
//! request, chunked data, proxies' forwarding headers or absolute URLs.
use super::Server;
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex, mpsc},
    time::Duration,
};

pub const MAX_BODY: usize = 256 * 1024;
const MAX_HEADERS: usize = 16 * 1024;

pub struct Request {
    pub method: String,
    pub path: String,
    pub token: Option<String>,
    pub if_match: Option<String>,
    pub if_none_match: Option<String>,
    pub body: Vec<u8>,
}
pub struct Response {
    pub status: u16,
    pub mime: &'static str,
    pub bytes: Vec<u8>,
    pub etag: Option<String>,
}
impl Response {
    pub fn json(status: u16, value: Value) -> Self {
        Self {
            status,
            mime: "application/json",
            bytes: value.to_string().into_bytes(),
            etag: None,
        }
    }
    pub fn error(status: u16, message: &str) -> Self {
        Self::json(status, json!({"schema":1,"error":message}))
    }
    pub fn file(mime: &'static str, bytes: Vec<u8>) -> Self {
        Self {
            status: 200,
            mime,
            bytes,
            etag: None,
        }
    }
    fn send(self, mut socket: TcpStream) -> std::io::Result<()> {
        let reason = match self.status {
            200 => "OK",
            202 => "Accepted",
            400 => "Bad Request",
            401 => "Unauthorized",
            403 => "Forbidden",
            404 => "Not Found",
            409 => "Conflict",
            412 => "Precondition Failed",
            413 => "Content Too Large",
            428 => "Precondition Required",
            _ => "Internal Server Error",
        };
        write!(
            socket,
            "HTTP/1.1 {} {reason}\r\n{}Content-Type: {}\r\nContent-Length: {}\r\n\
            Connection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n\
            Cross-Origin-Resource-Policy: same-origin\r\nReferrer-Policy: same-origin\r\n\
            Content-Security-Policy: default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; worker-src 'none'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'; object-src 'none'\r\n\r\n",
            self.status,
            self.etag
                .map(|tag| format!("ETag: {tag}\r\n"))
                .unwrap_or_default(),
            self.mime,
            self.bytes.len()
        )?;
        socket.write_all(&self.bytes)
    }
}

fn read(socket: &TcpStream) -> Result<Result<Request, Response>> {
    let host = socket.local_addr()?.to_string();
    let mut input = BufReader::new(socket);
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let limit = MAX_HEADERS - head.len();
        ensure!(
            input
                .by_ref()
                .take(limit as u64)
                .read_until(b'\n', &mut head)?
                > 0,
            "Invalid headers"
        );
    }
    let mut headers = [httparse::EMPTY_HEADER; 64];
    let mut request = httparse::Request::new(&mut headers);
    ensure!(
        request.parse(&head)? == httparse::Status::Complete(head.len())
            && request.version == Some(1),
        "Expected HTTP/1.1"
    );
    let header = |name: &str| -> Result<Option<&str>> {
        let mut values = request
            .headers
            .iter()
            .filter(|h| h.name.eq_ignore_ascii_case(name));
        let value = values
            .next()
            .map(|h| std::str::from_utf8(h.value))
            .transpose()?;
        ensure!(values.next().is_none(), "Duplicate header");
        Ok(value)
    };
    let method = request.method.context("Missing method")?;
    let path = request.path.context("Missing path")?;
    ensure!(
        path.starts_with('/') && !path.starts_with("//"),
        "Invalid target"
    );
    ensure!(
        header("Transfer-Encoding")?.is_none() && header("Expect")?.is_none(),
        "Unsupported framing"
    );
    let length = header("Content-Length")?.unwrap_or("0");
    ensure!(length.bytes().all(|c| c.is_ascii_digit()), "Invalid length");
    let length: usize = length.parse()?;
    let limit = if method == "PUT"
        && path
            .strip_prefix("/api/v1/storage/")
            .is_some_and(super::storage::valid_name)
    {
        super::storage::MAX_SAVE
    } else {
        MAX_BODY
    };
    if length > limit {
        return Ok(Err(Response::error(413, "Request too large")));
    }
    if matches!(method, "GET" | "DELETE") {
        ensure!(length == 0, "Unexpected body");
    } else {
        ensure!(
            matches!(method, "POST" | "PUT")
                && length > 0
                && header("Content-Type")?.is_some_and(|v| v
                    .split(';')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .eq_ignore_ascii_case("application/json")),
            "Expected JSON"
        );
    }
    let mut body = vec![0; length];
    input.read_exact(&mut body)?;
    // Finish reading a bounded body before rejecting its origin. Closing a
    // socket with unread data can reset the connection and lose the 403.
    let origin = header("Origin")?;
    if header("Host")? != Some(&host)
        || origin.is_some_and(|o| o != format!("http://{host}"))
        || (method != "GET" && origin.is_none())
    {
        return Ok(Err(Response::error(403, "Expected the bridge origin")));
    }
    Ok(Ok(Request {
        method: method.into(),
        path: path.into(),
        if_match: header("If-Match")?.map(str::to_owned),
        if_none_match: header("If-None-Match")?.map(str::to_owned),
        token: header("Authorization")?
            .and_then(|v| v.strip_prefix("Bearer "))
            .map(str::to_owned),
        body,
    }))
}

pub fn serve(listener: TcpListener, server: Server) -> Result<()> {
    // Browsers can open speculative connections. Read them independently,
    // serializing only the API operations that own the game process.
    let server = Arc::new(Mutex::new(server));
    let (send, receive) = mpsc::sync_channel::<TcpStream>(16);
    let receive = Arc::new(Mutex::new(receive));
    for _ in 0..4 {
        let server = server.clone();
        let receive = receive.clone();
        std::thread::spawn(move || {
            loop {
                let Ok(socket) = receive.lock().unwrap().recv() else {
                    break;
                };
                let timeout = Some(Duration::from_secs(5));
                if socket.set_read_timeout(timeout).is_err()
                    || socket.set_write_timeout(timeout).is_err()
                {
                    continue;
                }
                let response = match read(&socket) {
                    Err(_) => Response::error(400, "Invalid HTTP request"),
                    Ok(Err(response)) => response,
                    Ok(Ok(request)) => {
                        server
                            .lock()
                            .unwrap()
                            .route(request)
                            .unwrap_or_else(|error| {
                                eprintln!("Bridge request failed: {error:#}");
                                Response::error(
                                    500,
                                    "Bridge operation failed. See the server console.",
                                )
                            })
                    }
                };
                let _ = response.send(socket);
            }
        });
    }
    for socket in listener.incoming() {
        send.send(socket?)?;
    }
    Ok(())
}
