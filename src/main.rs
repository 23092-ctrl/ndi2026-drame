use std::net::TcpListener;
use std::process::exit;
use std::sync::Arc;

/// Les panics arrêtent le processus sans message (image minimale) :
/// les erreurs de démarrage sont donc affichées explicitement.
fn fail(what: &str, e: std::io::Error) -> ! {
    eprintln!("erreur : {what} : {e}");
    exit(1)
}

fn main() {
    let port = std::env::var("PORT").unwrap_or_else(|_| "8080".into());
    let addr = format!("0.0.0.0:{port}");
    let listener = TcpListener::bind(&addr).unwrap_or_else(|e| fail(&addr, e));
    // DATA_FILE=/data/items.tsv pour conserver les ajouts (volume Docker) ; sinon en mémoire.
    let store = match std::env::var_os("DATA_FILE") {
        Some(f) => ndi::data::Store::open(f.into()).unwrap_or_else(|e| fail("DATA_FILE", e)),
        None => ndi::data::Store::demo(),
    };
    println!("écoute sur http://{addr}");
    let store = Arc::new(store);
    ndi::http::serve(listener, Arc::new(move |req| ndi::handle(&store, req)));
}
