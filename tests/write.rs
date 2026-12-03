use ndi::data::{json_str, NewItem, Store};
use ndi::handle;
use ndi::http::{Request, Response};
use ndi::num::Dec;
use ndi::{pages, render_text};

fn input(name: &str, category: &str, value: &str) -> NewItem {
    NewItem {
        name: name.into(),
        category: category.into(),
        value: value.into(),
    }
}

fn post(store: &Store, target: &str, body: &str) -> Response {
    let req = Request::new("POST", target)
        .with_header("Host", "demo.test")
        .with_header("User-Agent", "curl/8.10.1")
        .with_header("Content-Type", "application/x-www-form-urlencoded")
        .with_body(body);
    handle(store, &req)
}

#[test]
fn validation_accepts_french_decimal_and_normalises_spaces() {
    assert_eq!(
        input("  Zulu\t le\nretour ", "Sud", "12,5").validate(),
        Ok(("Zulu le retour".into(), "Sud".into(), Dec(1250)))
    );
}

#[test]
fn validation_reports_every_error() {
    let errs = input("", &"x".repeat(61), "-3").validate().unwrap_err();
    assert_eq!(errs.len(), 3);
    for bad in ["abc", "NaN", "inf", ""] {
        assert!(input("a", "b", bad).validate().is_err(), "{bad}");
    }
}

#[test]
fn add_assigns_next_id() {
    let s = Store::demo();
    let it = s.add(&input("Zulu", "Sud", "1")).unwrap();
    assert_eq!(it.id, 6);
    assert_eq!(s.len(), 6);
}

#[test]
fn persistence_round_trip() {
    let file = std::env::temp_dir().join(format!("ndi-test-{}.tsv", std::process::id()));
    let _ = std::fs::remove_file(&file);
    let s = Store::open(file.clone()).unwrap();
    assert_eq!(s.len(), 5, "fichier absent : données de démo");
    s.add(&input("Zulu\ttab", "Sud", "4,2")).unwrap();
    let reopened = Store::open(file.clone()).unwrap();
    let it = reopened.get(6).unwrap();
    assert_eq!((it.name.as_str(), it.value), ("Zulu tab", Dec(420)));
    std::fs::write(&file, "pas\tun\tfichier valide\n").unwrap();
    assert!(Store::open(file.clone()).is_err());
    std::fs::remove_file(&file).unwrap();
}

#[test]
fn json_strings_are_escaped() {
    assert_eq!(json_str("a\"b\\c\nd\u{1}"), r#""a\"b\\c\nd\u0001""#);
}

#[test]
fn form_page_fits_80_columns_and_shows_curl_command() {
    let p = pages::new_item(&["Nom : obligatoire".into()]);
    let txt = render_text::render(&p, "https://un-domaine-assez-long.example.org", false);
    assert!(txt.contains("--data-urlencode 'value=12,5'"));
    assert!(txt.lines().all(|l| l.chars().count() <= render_text::WIDTH));
}

#[test]
fn post_valid_redirects_to_new_item() {
    let store = Store::demo();
    let r = post(
        &store,
        "/items",
        "name=R%C3%A9cif+Sud&category=Sud&value=3%2C5",
    );
    assert_eq!(r.status, 303);
    assert_eq!(r.get_header("location"), Some("/items/6"));
    let it = store.get(6).unwrap();
    assert_eq!((it.name.as_str(), it.value), ("Récif Sud", Dec(350)));
}

#[test]
fn redirect_keeps_render_options() {
    let r = post(
        &Store::demo(),
        "/items?color=0",
        "name=Zulu&category=Sud&value=1",
    );
    assert_eq!(r.get_header("location"), Some("/items/6?color=0"));
}

#[test]
fn post_invalid_shows_errors_in_text() {
    let r = post(&Store::demo(), "/items", "name=&value=x");
    assert_eq!(r.status, 422);
    assert!(r.text().contains("Envoi refusé") && r.text().contains("Nom : obligatoire"));
}

#[test]
fn post_rejects_other_content_types() {
    let req = Request::new("POST", "/items")
        .with_header("Content-Type", "application/json")
        .with_body("{}");
    assert_eq!(handle(&Store::demo(), &req).status, 415);
}
