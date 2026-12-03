//! Pages, rendus et routes. Sans la fonctionnalité `std`, la bibliothèque n'utilise
//! que `core` et `alloc` : l'image dRAMe fournit son propre runtime (`tiny/`).
#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

/// Types d'`alloc` utilisés partout (déjà dans le prélude avec std).
#[allow(unused_imports)]
mod prelude {
    pub use crate::join;
    pub use alloc::borrow::ToOwned;
    pub use alloc::string::{String, ToString};
    pub use alloc::vec::Vec;
    pub use alloc::{format, vec};
}

/// `parts.join(sep)` sans la version générique de la bibliothèque (800 octets de binaire).
pub fn join<S: AsRef<str>>(parts: &[S], sep: &str) -> String {
    let mut out = String::new();
    for (i, p) in parts.iter().enumerate() {
        if i > 0 {
            out.push_str(sep);
        }
        out.push_str(p.as_ref());
    }
    out
}

pub mod data;
pub mod http;
pub mod negotiate;
pub mod num;
pub mod pages;
pub mod render_html;
pub mod render_text;
pub mod view;

use data::{items_json, NewItem, Store};
use http::{form, Request, Response};
use negotiate::{negotiate, Format};
use num::Dec;
use prelude::*;
use view::Page;

const JSON: &str = "application/json";

/// URL publique vue par le client (derrière un proxy : X-Forwarded-Proto).
fn base_url(req: &Request) -> String {
    let host = match req.header("host") {
        "" => "localhost",
        h => h,
    };
    let proto = match req.header("x-forwarded-proto") {
        "" => "http",
        p => p,
    };
    format!("{proto}://{host}")
}

fn render(status: u16, page: &Page, req: &Request) -> Response {
    let fmt = negotiate(
        req.header("accept"),
        req.header("user-agent"),
        req.param("format").as_deref(),
    );
    let res = match fmt {
        Format::Text => {
            let color = req.param("color").as_deref() != Some("0");
            let body = render_text::render(page, &base_url(req), color);
            Response::new(status, "text/plain; charset=utf-8", body)
        }
        // CSP : le navigateur ne peut charger ni script ni ressource externe
        // (garantie mémoire « Prends tes ailes », et sécurité).
        Format::Html => Response::new(
            status,
            "text/html; charset=utf-8",
            render_html::render(page),
        )
        .header(
            "Content-Security-Policy",
            "default-src 'none'; style-src 'unsafe-inline'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'",
        ),
    };
    // Les caches/CDN doivent distinguer navigateur et terminal.
    res.header("Vary", "Accept, User-Agent")
}

/// Navigateur et `curl -L` suivent la redirection 303 vers l'élément créé.
fn create_item(store: &Store, req: &Request) -> Response {
    let ctype = req.header("content-type");
    if !ctype.is_empty() && !ctype.starts_with("application/x-www-form-urlencoded") {
        return Response::new(415, "text/plain", "Formulaire urlencoded attendu\n");
    }
    let input = NewItem::from_form(form(&String::from_utf8_lossy(&req.body)));
    match store.add(&input) {
        Ok(item) => {
            // Conserve ?color=0 / ?format=… après la redirection.
            let query = if req.query.is_empty() {
                String::new()
            } else {
                format!("?{}", req.query)
            };
            Response::redirect(&format!("/items/{}{query}", item.id))
        }
        Err(errors) => render(422, &pages::new_item(&errors), req),
    }
}

/// Les barres de `/stats` se remplissent en 16 images (≈ 1,8 s, bien sous la limite de 10 s).
/// L'écran final reste celui des statistiques ; le navigateur reçoit la page normale
/// (barres animées en CSS).
fn animation(store: &Store, req: &Request) -> Response {
    let fmt = negotiate(
        req.header("accept"),
        req.header("user-agent"),
        req.param("format").as_deref(),
    );
    if fmt == Format::Html {
        return render(200, &pages::stats(store), req);
    }
    const STEPS: usize = 16;
    let totals = store.totals_by_category();
    let mut head = render_text::header(&Page::new("Statistiques animées", Vec::new()), true);
    head.push(String::new());
    let head = join(&head, "\n") + "\n";
    let frame = |k: usize| -> String {
        let scaled: Vec<(String, Dec)> = totals
            .iter()
            .map(|(c, v)| (c.clone(), v.scale(k as u64, STEPS as u64)))
            .collect();
        render_text::bar_lines(&scaled, true)
            .iter()
            .map(|l| format!("{l}\x1b[K\n"))
            .collect()
    };
    let up = format!("\x1b[{}A", totals.len());
    let mut res = Response::new(
        200,
        "text/plain; charset=utf-8",
        format!("{head}{}", frame(0)),
    );
    res.frames = (1..=STEPS)
        .map(|k| (110, format!("{up}{}", frame(k)).into_bytes()))
        .collect();
    res.header("Vary", "Accept, User-Agent")
}

/// Lit /proc/self/status (Linux) pour la page `/memoire`.
#[cfg(feature = "std")]
pub fn proc_status() -> Option<String> {
    std::fs::read_to_string("/proc/self/status").ok()
}

#[cfg(feature = "std")]
pub fn handle(store: &Store, req: &Request) -> Response {
    handle_with(store, req, proc_status)
}

/// Routes ; `status` fournit le contenu de /proc/self/status.
pub fn handle_with(store: &Store, req: &Request, status: fn() -> Option<String>) -> Response {
    let get = matches!(req.method.as_str(), "GET" | "HEAD");
    let segments: Vec<&str> = req.path.trim_matches('/').split('/').collect();
    match (get, req.method.as_str(), &segments[..]) {
        (true, _, [""]) => render(200, &pages::home(), req),
        (true, _, ["items"]) => render(200, &pages::items(store), req),
        (_, "POST", ["items"]) => create_item(store, req),
        (true, _, ["items", "new"]) => render(200, &pages::new_item(&[]), req),
        (true, _, ["items", id]) => match id.parse().ok().and_then(|id| pages::item(store, id)) {
            Some(p) => render(200, &p, req),
            None => render(404, &pages::not_found(&req.path), req),
        },
        (true, _, ["stats"]) => render(200, &pages::stats(store), req),
        (true, _, ["anim"]) => animation(store, req),
        (true, _, ["memoire"]) => {
            let status = status();
            let page_bytes = render_html::render(&pages::home()).len();
            render(200, &pages::memory(status.as_deref(), page_bytes), req)
        }
        (true, _, ["api", "items"]) => Response::new(200, JSON, store.with_items(items_json)),
        (true, _, ["api", "items", id]) => match id.parse().ok().and_then(|id| store.get(id)) {
            Some(i) => Response::new(200, JSON, i.to_json()),
            None => Response::new(404, JSON, "{\"error\":\"introuvable\"}"),
        },
        (true, _, ["healthz"]) => Response::new(200, "text/plain", "ok"),
        (true, _, _) => render(404, &pages::not_found(&req.path), req),
        _ => Response::new(405, "text/plain", "Méthode non autorisée\n")
            .header("Allow", "GET, HEAD, POST"),
    }
}
