use std::net::{Ipv4Addr, TcpListener};
use std::process::exit;
use std::sync::Arc;

/// Les panics arrêtent le processus sans message (image minimale) :
/// les erreurs de démarrage sont donc affichées explicitement.
fn fail(what: &str, e: std::io::Error) -> ! {
    eprintln!("erreur : {what} : {e}");
    exit(1)
}

/// Remplace celle de musl, qui appelle `snprintf` et embarque tout `printf` (9 Ko) :
/// le serveur ne nomme jamais ses threads (défi dRAMe).
#[cfg(target_env = "musl")]
#[no_mangle]
extern "C" fn pthread_setname_np(_thread: usize, _name: *const u8) -> i32 {
    0
}

fn main() {
    // Port numérique : `bind` sur une adresse déjà analysée n'embarque pas le résolveur DNS de musl.
    let port = match std::env::var("PORT") {
        Ok(p) => p
            .parse()
            .unwrap_or_else(|_| fail("PORT", std::io::ErrorKind::InvalidInput.into())),
        Err(_) => 8080u16,
    };
    let addr = format!("0.0.0.0:{port}");
    let listener =
        TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).unwrap_or_else(|e| fail(&addr, e));
    // DATA_FILE=/data/items.tsv pour conserver les ajouts (volume Docker) ; sinon en mémoire.
    let store = match std::env::var_os("DATA_FILE") {
        Some(f) => ndi::data::Store::open(f.into()).unwrap_or_else(|e| fail("DATA_FILE", e)),
        None => ndi::data::Store::demo(),
    };
    println!("écoute sur http://{addr}");
    let store = Arc::new(store);
    ndi::http::serve(listener, Arc::new(move |req| ndi::handle(&store, req)));
}
