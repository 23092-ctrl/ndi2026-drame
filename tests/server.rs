//! Le serveur HTTP sur de vraies connexions TCP.

use ndi::data::Store;
use ndi::http::{decode, form, parse, serve, MAX_BODY};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;

fn start() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let store = Arc::new(Store::demo());
    std::thread::spawn(move || serve(listener, Arc::new(move |r| ndi::handle(&store, r))));
    addr
}

fn raw(addr: &str, request: &[u8]) -> String {
    let mut s = TcpStream::connect(addr).unwrap();
    s.write_all(request).unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    out
}

#[test]
fn get_head_post_over_tcp() {
    let addr = start();
    let r = raw(
        &addr,
        b"GET /items?color=0 HTTP/1.1\r\nHost: x\r\nUser-Agent: curl/8\r\n\r\n",
    );
    assert!(r.starts_with("HTTP/1.1 200 OK\r\n"));
    assert!(r.contains("Connection: close") && r.contains("Alpha"));
    let body = r.split("\r\n\r\n").nth(1).unwrap();
    let len: usize = r
        .lines()
        .find_map(|l| l.strip_prefix("Content-Length: "))
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(len, body.len());

    let h = raw(&addr, b"HEAD / HTTP/1.1\r\nHost: x\r\n\r\n");
    assert!(h.starts_with("HTTP/1.1 200") && h.ends_with("\r\n\r\n"));

    let p = raw(
        &addr,
        b"POST /items HTTP/1.1\r\nHost: x\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: 29\r\n\r\nname=Tcp&category=Sud&value=2",
    );
    assert!(p.starts_with("HTTP/1.1 303") && p.contains("Location: /items/6"));
}

#[test]
fn malformed_and_oversized_requests() {
    let addr = start();
    assert!(raw(&addr, b"n'importe quoi\r\n\r\n").starts_with("HTTP/1.1 400"));
    let big = format!(
        "POST /items HTTP/1.1\r\nContent-Length: {}\r\n\r\n",
        MAX_BODY + 1
    );
    assert!(raw(&addr, big.as_bytes()).starts_with("HTTP/1.1 413"));
    let huge_header = format!("GET / HTTP/1.1\r\nX: {}\r\n\r\n", "a".repeat(9000));
    assert!(raw(&addr, huge_header.as_bytes()).starts_with("HTTP/1.1 431"));
}

#[test]
fn parse_reads_headers_and_body() {
    let mut input: &[u8] =
        b"POST /a?b=1 HTTP/1.1\r\nContent-Length: 3\r\nX-Test:  v \r\n\r\nabcEXTRA";
    let r = parse(&mut input).unwrap();
    assert_eq!(
        (r.method.as_str(), r.path.as_str(), r.query.as_str()),
        ("POST", "/a", "b=1")
    );
    assert_eq!(r.header("x-test"), "v");
    assert_eq!(r.body, b"abc");
    let mut short: &[u8] = b"POST / HTTP/1.1\r\nContent-Length: 10\r\n\r\nabc";
    assert_eq!(parse(&mut short).unwrap_err(), 400);
}

#[test]
fn url_decoding() {
    assert_eq!(decode("a+b%20c%C3%A9"), "a b cé");
    assert_eq!(decode("100%"), "100%");
    assert_eq!(decode("%zz%4"), "%zz%4");
    assert_eq!(
        form("a=1&b=&c&=x"),
        vec![
            ("a".into(), "1".into()),
            ("b".into(), "".into()),
            ("c".into(), "".into()),
            ("".into(), "x".into())
        ]
    );
}
