//! Choix du rendu selon le client : un navigateur reçoit du HTML, curl du texte.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Html,
    Text,
}

const TEXT_CLIENTS: [&str; 5] = ["curl/", "wget/", "httpie/", "xh/", "powershell"];

/// `?format=text|html` force le rendu ; sinon Accept puis User-Agent décident.
pub fn negotiate(accept: &str, user_agent: &str, forced: Option<&str>) -> Format {
    match forced {
        Some("text") => return Format::Text,
        Some("html") => return Format::Html,
        _ => {}
    }
    let accept = accept.to_ascii_lowercase();
    if accept.contains("text/html") {
        return Format::Html;
    }
    let ua = user_agent.to_ascii_lowercase();
    if TEXT_CLIENTS.iter().any(|c| ua.contains(c)) || accept.contains("text/plain") {
        return Format::Text;
    }
    // Client inconnu sans préférence HTML : le texte est lisible partout.
    if ua.contains("mozilla") {
        Format::Html
    } else {
        Format::Text
    }
}
