//! Serveur HTTP/1.1 minimal, bibliothèque standard uniquement (défis dRAMe et mémoire).
//! Une requête par connexion (`Connection: close`), un thread à petite pile par
//! connexion, nombre de connexions simultanées borné.

use crate::prelude::*;
#[cfg(feature = "std")]
use std::io::{self, BufRead, BufReader, Read, Write};
#[cfg(feature = "std")]
use std::net::{TcpListener, TcpStream};
#[cfg(feature = "std")]
use std::sync::atomic::{AtomicUsize, Ordering};
#[cfg(feature = "std")]
use std::sync::Arc;
#[cfg(feature = "std")]
use std::thread;
#[cfg(feature = "std")]
use std::time::Duration;

pub const MAX_BODY: usize = 16 * 1024;
pub const MAX_HEAD: usize = 8 * 1024;
pub const MAX_CONNECTIONS: usize = 64;
pub const TIMEOUT_SECS: u64 = 5;
#[cfg(feature = "std")]
const TIMEOUT: Duration = Duration::from_secs(TIMEOUT_SECS);

#[derive(Debug, Clone, Default)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub query: String,
    /// Noms en minuscules.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Request {
    pub fn new(method: &str, target: &str) -> Self {
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        Self {
            method: method.to_string(),
            path: path.to_string(),
            query: query.to_string(),
            ..Self::default()
        }
    }

    pub fn with_header(mut self, name: &str, value: &str) -> Self {
        self.headers
            .push((name.to_ascii_lowercase(), value.to_string()));
        self
    }

    pub fn with_body(mut self, body: impl Into<Vec<u8>>) -> Self {
        self.body = body.into();
        self
    }

    pub fn header(&self, name: &str) -> &str {
        self.headers
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
            .unwrap_or("")
    }

    pub fn param(&self, key: &str) -> Option<String> {
        form(&self.query)
            .into_iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v)
    }
}

#[derive(Debug, Clone)]
pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    /// Envoi progressif (animation) : (pause en ms, octets) après `body`.
    pub frames: Vec<(u64, Vec<u8>)>,
}

impl Response {
    pub fn new(status: u16, content_type: &str, body: impl Into<Vec<u8>>) -> Self {
        Self {
            status,
            headers: vec![("Content-Type".into(), content_type.into())],
            body: body.into(),
            frames: Vec::new(),
        }
    }

    pub fn redirect(location: &str) -> Self {
        Self::new(303, "text/plain; charset=utf-8", "").header("Location", location)
    }

    pub fn header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }

    pub fn get_header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    pub fn total_delay_ms(&self) -> u64 {
        self.frames.iter().map(|(d, _)| d).sum()
    }
}

pub fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        303 => "See Other",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        415 => "Unsupported Media Type",
        422 => "Unprocessable Content",
        431 => "Request Header Fields Too Large",
        503 => "Service Unavailable",
        507 => "Insufficient Storage",
        _ => "Internal Server Error",
    }
}

/// Décodage `application/x-www-form-urlencoded` (aussi pour la query string).
pub fn form(s: &str) -> Vec<(String, String)> {
    s.split('&')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (k, v) = p.split_once('=').unwrap_or((p, ""));
            (decode(k), decode(v))
        })
        .collect()
}

pub fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => match (hex(b[i + 1]), hex(b[i + 2])) {
                (Some(h), Some(l)) => {
                    out.push((h * 16 + l) as u8);
                    i += 2;
                }
                _ => out.push(b'%'),
            },
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Analyse la ligne de requête et les en-têtes (sans la ligne vide finale) ;
/// en cas d'erreur, renvoie le code HTTP à répondre.
pub fn parse_head(head: &str) -> Result<Request, u16> {
    let mut lines = head.split('\n').map(|l| l.trim_end_matches('\r'));
    let mut parts = lines.next().unwrap_or("").split_whitespace();
    let (Some(method), Some(target), Some(_version)) = (parts.next(), parts.next(), parts.next())
    else {
        return Err(400);
    };
    let mut req = Request::new(method, target);
    for l in lines.filter(|l| !l.is_empty()) {
        let (k, v) = l.split_once(':').ok_or(400u16)?;
        req = req.with_header(k.trim(), v.trim());
    }
    Ok(req)
}

/// Longueur annoncée du corps, bornée par `MAX_BODY`.
pub fn body_length(req: &Request) -> Result<usize, u16> {
    let len: usize = match req.header("content-length") {
        "" => 0,
        v => v.parse().map_err(|_| 400u16)?,
    };
    if len > MAX_BODY {
        return Err(413);
    }
    Ok(len)
}

/// Ligne de statut et en-têtes de la réponse.
pub fn head(res: &Response) -> String {
    let mut h = format!("HTTP/1.1 {} {}\r\n", res.status, reason(res.status));
    for (k, v) in &res.headers {
        h.push_str(&format!("{k}: {v}\r\n"));
    }
    // Sans Content-Length, la fin du flux est signalée par la fermeture de la connexion.
    if res.frames.is_empty() {
        h.push_str(&format!("Content-Length: {}\r\n", res.body.len()));
    }
    h.push_str("Connection: close\r\n\r\n");
    h
}

/// Lit une requête ; en cas d'erreur, renvoie le code HTTP à répondre.
#[cfg(feature = "std")]
pub fn parse(stream: &mut impl Read) -> Result<Request, u16> {
    let mut r = BufReader::new(stream.take((MAX_HEAD + MAX_BODY) as u64));
    let mut line = String::new();
    let mut head = 0;
    let mut next = |r: &mut BufReader<_>, line: &mut String| -> Result<(), u16> {
        line.clear();
        let n = r.read_line(line).map_err(|_| 400u16)?;
        head += n;
        if head > MAX_HEAD {
            return Err(431);
        }
        Ok(())
    };
    next(&mut r, &mut line)?;
    let mut parts = line.split_whitespace();
    let (Some(method), Some(target), Some(_version)) = (parts.next(), parts.next(), parts.next())
    else {
        return Err(400);
    };
    let mut req = Request::new(method, target);
    loop {
        next(&mut r, &mut line)?;
        let l = line.trim_end();
        if l.is_empty() {
            break;
        }
        let (k, v) = l.split_once(':').ok_or(400u16)?;
        req = req.with_header(k.trim(), v.trim());
    }
    let len = body_length(&req)?;
    let mut body = vec![0; len];
    r.read_exact(&mut body).map_err(|_| 400u16)?;
    req.body = body;
    Ok(req)
}

#[cfg(feature = "std")]
pub fn write(out: &mut impl Write, res: &Response, head_only: bool) -> io::Result<()> {
    out.write_all(head(res).as_bytes())?;
    if head_only {
        return out.flush();
    }
    out.write_all(&res.body)?;
    for (delay, frame) in &res.frames {
        out.flush()?;
        thread::sleep(Duration::from_millis(*delay));
        out.write_all(frame)?;
    }
    out.flush()
}

#[cfg(feature = "std")]
type Handler = Arc<dyn Fn(&Request) -> Response + Send + Sync>;

#[cfg(feature = "std")]
fn connection(mut s: TcpStream, handler: &Handler, busy: bool) {
    let _ = s.set_read_timeout(Some(TIMEOUT));
    let _ = s.set_write_timeout(Some(TIMEOUT));
    let (res, head_only) = match parse(&mut s) {
        Ok(_) if busy => (Response::new(503, "text/plain", "Serveur occupé\n"), false),
        Ok(req) => (handler(&req), req.method == "HEAD"),
        Err(code) => (Response::new(code, "text/plain", reason(code)), false),
    };
    let _ = write(&mut s, &res, head_only);
}

#[cfg(feature = "std")]
pub fn serve(listener: TcpListener, handler: Handler) {
    let active = Arc::new(AtomicUsize::new(0));
    for stream in listener.incoming().flatten() {
        let busy = active.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS;
        let (handler, counter) = (handler.clone(), active.clone());
        let spawned = thread::Builder::new()
            .stack_size(128 * 1024)
            .spawn(move || {
                connection(stream, &handler, busy);
                counter.fetch_sub(1, Ordering::SeqCst);
            });
        if spawned.is_err() {
            active.fetch_sub(1, Ordering::SeqCst);
        }
    }
}
