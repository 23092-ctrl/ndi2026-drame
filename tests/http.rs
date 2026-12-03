use ndi::data::Store;
use ndi::handle;
use ndi::http::{Request, Response};

const BROWSER: (&str, &str) = (
    "Mozilla/5.0 (X11; Linux x86_64)",
    "text/html,application/xhtml+xml,*/*;q=0.8",
);
const CURL: (&str, &str) = ("curl/8.10.1", "*/*");

fn call(path: &str, client: (&str, &str)) -> Response {
    let req = Request::new("GET", path)
        .with_header("Host", "demo.test")
        .with_header("User-Agent", client.0)
        .with_header("Accept", client.1);
    handle(&Store::demo(), &req)
}

#[test]
fn curl_gets_plain_text_browser_gets_html() {
    for path in [
        "/",
        "/items",
        "/items/2",
        "/items/new",
        "/stats",
        "/memoire",
    ] {
        let r = call(path, CURL);
        assert_eq!(r.status, 200, "{path}");
        assert_eq!(
            r.get_header("content-type"),
            Some("text/plain; charset=utf-8")
        );
        assert!(r.get_header("vary").unwrap().contains("User-Agent"));
        assert!(!r.text().contains("<html"), "{path}");

        let r = call(path, BROWSER);
        assert_eq!(r.status, 200);
        assert_eq!(
            r.get_header("content-type"),
            Some("text/html; charset=utf-8")
        );
        assert!(r.text().starts_with("<!doctype html>"));
    }
}

#[test]
fn same_data_in_both_renderings() {
    let (text, html) = (call("/items", CURL).text(), call("/items", BROWSER).text());
    for name in ["Alpha", "Bravo", "Charlie", "Delta", "Echo"] {
        assert!(text.contains(name) && html.contains(name), "{name}");
    }
}

#[test]
fn text_links_use_public_host_and_proto() {
    assert!(call("/", CURL)
        .text()
        .contains("curl -sL http://demo.test/items"));
    let req = Request::new("GET", "/")
        .with_header("Host", "site.fr")
        .with_header("X-Forwarded-Proto", "https")
        .with_header("User-Agent", "curl/8");
    assert!(handle(&Store::demo(), &req)
        .text()
        .contains("https://site.fr/items"));
}

#[test]
fn forced_format_and_color_switch() {
    assert!(call("/?format=html", CURL)
        .text()
        .starts_with("<!doctype html>"));
    assert!(call("/?format=text", BROWSER)
        .get_header("content-type")
        .unwrap()
        .starts_with("text/plain"));
    assert!(call("/", CURL).text().contains('\x1b'));
    assert!(!call("/?color=0", CURL).text().contains('\x1b'));
}

#[test]
fn unknown_pages_are_404_in_both_formats() {
    assert_eq!(call("/nope", CURL).status, 404);
    assert_eq!(call("/items/999", BROWSER).status, 404);
    assert_eq!(call("/items/abc", CURL).status, 404);
    assert_eq!(call("/a/b/c/d", CURL).status, 404);
}

#[test]
fn api_returns_json() {
    let r = call("/api/items/1", CURL);
    assert_eq!(r.status, 200);
    assert_eq!(r.get_header("content-type"), Some("application/json"));
    assert_eq!(
        r.text(),
        r#"{"id":1,"name":"Alpha","category":"Nord","value":12}"#
    );
    let all = call("/api/items", CURL).text();
    assert!(all.starts_with("[{") && all.ends_with("}]") && all.matches("\"id\"").count() == 5);
    assert_eq!(call("/api/items/42", CURL).status, 404);
}

#[test]
fn other_methods_are_405() {
    let r = handle(&Store::demo(), &Request::new("DELETE", "/items/1"));
    assert_eq!(r.status, 405);
    assert!(r.get_header("allow").is_some());
}

#[test]
fn health() {
    let r = call("/healthz", CURL);
    assert_eq!((r.status, r.text().as_str()), (200, "ok"));
}

#[test]
fn html_forbids_scripts_and_external_resources() {
    let csp = call("/", BROWSER)
        .get_header("content-security-policy")
        .unwrap()
        .to_string();
    assert!(csp.starts_with("default-src 'none'"));
    assert!(!csp.contains("script-src"));
    assert!(call("/", CURL)
        .get_header("content-security-policy")
        .is_none());
}
