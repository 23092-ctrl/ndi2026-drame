//! Contrôles calqués sur le barème de « curl-moi ça ».

use ndi::data::Store;
use ndi::handle;
use ndi::http::{serve, Request, Response};
use ndi::pages::{commands, APP_NAME};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::time::Instant;

fn curl(store: &Store, path: &str) -> Response {
    let req = Request::new("GET", path)
        .with_header("Host", "equipe.example.org")
        .with_header("User-Agent", "curl/8.10.1")
        .with_header("Accept", "*/*");
    handle(store, &req)
}

/// Retire les codes couleur (SGR) ; échoue sur tout autre code d'échappement.
fn strip_sgr(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\x1b' {
            out.push(c);
            continue;
        }
        assert_eq!(it.next(), Some('['), "échappement non-CSI");
        let mut end = ' ';
        for d in it.by_ref() {
            if !(d.is_ascii_digit() || d == ';') {
                end = d;
                break;
            }
        }
        assert_eq!(end, 'm', "code autre que couleur dans un écran fixe");
    }
    out
}

#[test]
fn accueil_nom_propos_et_commandes() {
    let r = curl(&Store::demo(), "/");
    assert_eq!(
        r.get_header("content-type"),
        Some("text/plain; charset=utf-8")
    );
    let text = strip_sgr(&r.text());
    assert!(!text.contains('<'), "aucune balise HTML");
    assert!(text.contains(&APP_NAME.to_uppercase()));
    for c in commands() {
        assert!(text.contains(&c.path), "commande absente : {}", c.path);
    }
    assert!(
        text.contains("-d 'name=Exemple'"),
        "commande d'interaction listée"
    );
}

#[test]
fn ecrans_fixes_couleurs_seulement_et_80_colonnes() {
    let store = Store::demo();
    for c in commands()
        .iter()
        .filter(|c| c.data.is_empty() && c.path != "/anim")
    {
        let r = curl(&store, &c.path);
        assert_eq!(r.status, 200, "{}", c.path);
        let text = strip_sgr(&r.text());
        for l in text.lines() {
            assert!(l.chars().count() <= 80, "{} : {l:?}", c.path);
        }
    }
}

#[test]
fn au_moins_trois_ecrans_de_contenu() {
    let store = Store::demo();
    let screens = ["/items", "/items/1", "/stats"];
    for s in screens {
        assert_eq!(curl(&store, s).status, 200);
    }
}

#[test]
fn interaction_visible_des_deux_cotes() {
    let store = Store::demo();
    let post = Request::new("POST", "/items")
        .with_header("Content-Type", "application/x-www-form-urlencoded")
        .with_body("name=Jury&category=Test&value=3");
    assert_eq!(handle(&store, &post).status, 303);
    assert!(curl(&store, "/items").text().contains("Jury"));
    let web = Request::new("GET", "/items").with_header("Accept", "text/html");
    assert!(handle(&store, &web).text().contains("Jury"));
}

#[test]
fn animation_finit_bien_avant_10_secondes() {
    let r = curl(&Store::demo(), "/anim");
    assert!(r.frames.len() >= 10);
    assert!(r.total_delay_ms() < 3000, "{} ms", r.total_delay_ms());
    // Le dernier état reste lisible : barres complètes.
    let last = String::from_utf8_lossy(&r.frames.last().unwrap().1).into_owned();
    assert!(last.contains("15.2") && last.contains('█'));
    let web = Request::new("GET", "/anim").with_header("Accept", "text/html");
    assert!(handle(&Store::demo(), &web).frames.is_empty());
}

#[test]
fn animation_envoyee_progressivement_sur_tcp() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let store = Arc::new(Store::demo());
    std::thread::spawn(move || serve(listener, Arc::new(move |r| handle(&store, r))));
    let mut s = TcpStream::connect(addr).unwrap();
    s.write_all(b"GET /anim HTTP/1.1\r\nHost: x\r\nUser-Agent: curl/8\r\n\r\n")
        .unwrap();
    let t = Instant::now();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    let elapsed = t.elapsed().as_millis();
    assert!(!out.contains("Content-Length"), "flux sans longueur fixe");
    assert!(out.contains("15.2"));
    assert!((1000..5000).contains(&elapsed), "{elapsed} ms");
}

#[test]
fn commandes_copiables_dans_zsh() {
    let text = curl(&Store::demo(), "/?color=0").text();
    assert!(text.contains("curl -sL 'http://equipe.example.org/?color=0'"));
}
