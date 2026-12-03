//! Pages de l'application, décrites une fois pour les deux rendus.

use crate::data::Store;
use crate::num::{fixed, ratio, Dec};
use crate::prelude::*;
use crate::view::{Block, Command, Field, Link, Page};

fn nav() -> Vec<Link> {
    vec![
        Link::new("Accueil", "/"),
        Link::new("Éléments", "/items"),
        Link::new("Ajouter", "/items/new"),
        Link::new("Statistiques", "/stats"),
        Link::new("Mémoire", "/memoire"),
    ]
}

/// Nom et logo de l'application : `tools/banner.sh "Nom"` régénère le logo.
pub const APP_NAME: &str = "NDI 2026";
pub const BANNER: &[&str] = &[
    "┏┓╻╺┳┓╻   ┏━┓┏━┓┏━┓┏━┓",
    "┃┗┫ ┃┃┃   ┏━┛┃┃┃┏━┛┣━┓",
    "╹ ╹╺┻┛╹   ┗━╸┗━┛┗━╸┗━┛",
];

/// Toutes les commandes disponibles (accueil : palier éliminatoire de curl-moi ça).
pub fn commands() -> Vec<Command> {
    vec![
        Command::get("Liste des éléments", "/items"),
        Command::get("Détail d'un élément", "/items/1"),
        Command::get("Statistiques par catégorie", "/stats"),
        Command::post(
            "Ajouter un élément (visible aussi sur le site web)",
            "/items",
            &[("name", "Exemple"), ("category", "Nord"), ("value", "12,5")],
        ),
        Command::get("Formulaire d'ajout", "/items/new"),
        Command::get("Statistiques animées (2 s)", "/anim"),
        Command::get("Mémoire : mesures en direct et techniques", "/memoire"),
        Command::get(
            "Sans couleurs : ajouter ?color=0 à toute adresse",
            "/?color=0",
        ),
    ]
}

pub fn home() -> Page {
    Page::new(APP_NAME, nav())
        .push(Block::Banner(
            BANNER.iter().map(|l| l.to_string()).collect(),
        ))
        .push(Block::Lines(vec![
            "Le socle de notre application pour la Nuit de l'Info 2026.".into(),
            "Les mêmes données, servies au navigateur et au terminal.".into(),
            "Consultez, ajoutez, comparez : tout se fait aussi avec curl.".into(),
        ]))
        .push(Block::Heading("Commandes".into()))
        .push(Block::Commands(commands()))
}

pub fn items(store: &Store) -> Page {
    let rows = store.with_items(|items| {
        items
            .iter()
            .map(|i| {
                vec![
                    i.id.to_string(),
                    i.name.clone(),
                    i.category.clone(),
                    i.value.tenths(),
                ]
            })
            .collect()
    });
    Page::new("Éléments", nav())
        .push(Block::Table {
            headers: vec![
                "#".into(),
                "Nom".into(),
                "Catégorie".into(),
                "Valeur".into(),
            ],
            rows,
        })
        .push(Block::Notice("Détail d'un élément : /items/<id>".into()))
}

pub fn item(store: &Store, id: u32) -> Option<Page> {
    let i = store.get(id)?;
    Some(Page::new(i.name.clone(), nav()).push(Block::KeyValues(vec![
        ("Identifiant".into(), i.id.to_string()),
        ("Catégorie".into(), i.category),
        ("Valeur".into(), i.value.tenths()),
    ])))
}

pub fn stats(store: &Store) -> Page {
    let totals = store.totals_by_category();
    let sum = Dec(totals.iter().map(|(_, v)| v.0).sum());
    Page::new("Statistiques", nav())
        .push(Block::KeyValues(vec![
            ("Éléments".into(), store.len().to_string()),
            ("Total".into(), sum.tenths()),
        ]))
        .push(Block::Heading("Total par catégorie".into()))
        .push(Block::Bars(totals))
}

/// Empreinte mémoire du serveur, lue dans /proc/self/status (Linux).
/// Limite fixée par le défi « Prends tes ailes ! ».
pub const LIMIT_KB: u64 = 300 * 1024;

#[cfg(feature = "std")]
const RUNTIME: [&str; 2] = [
    "Zéro dépendance : serveur HTTP écrit avec la seule bibliothèque standard Rust.",
    "Un thread par connexion avec une pile de 128 Ko, 64 connexions simultanées au plus.",
];
#[cfg(not(feature = "std"))]
const RUNTIME: [&str; 2] = [
    "Ni bibliothèque standard ni libc : appels système Linux directs, binaire de 38 Ko.",
    "Un processus par connexion (fork), 64 au plus : sa mémoire est rendue entière au système à la fin de la requête.",
];

/// Techniques de sobriété mémoire, présentées au jury.
pub const TECHNIQUES: &[&str] = &[
    RUNTIME[0],
    RUNTIME[1],
    "Pas de ramasse-miettes ni de runtime asynchrone : la mémoire est libérée dès la fin de chaque requête.",
    "Requêtes bornées (en-têtes 8 Ko, corps 16 Ko) et délai de 5 s : un client ne peut pas gonfler la mémoire.",
    "Lecture des données sous verrou, sans copie de la collection à chaque requête.",
    "HTML rendu par le serveur : zéro JavaScript, une seule requête par page, CSS de 2 Ko intégrée.",
    "Aucune police, image ou bibliothèque externe à télécharger, décoder ou garder en mémoire.",
    "En-tête Content-Security-Policy : le navigateur a l'interdiction de charger le moindre script ou la moindre ressource externe.",
    "Animations en CSS pur, désactivées si l'utilisateur préfère réduire les mouvements.",
];

/// Empreinte mémoire du serveur (lue dans /proc/self/status sous Linux) et poids de page.
pub fn memory(status: Option<&str>, page_bytes: usize) -> Page {
    let mut page = Page::new("Mémoire : Prends tes ailes", nav());
    match status {
        None => {
            page = page.push(Block::Notice(
                "Mesure disponible uniquement sous Linux.".into(),
            ))
        }
        Some(status) => {
            let field = |key: &str| {
                status
                    .lines()
                    .find_map(|l| l.strip_prefix(key)?.strip_prefix(':'))
                    .map(|v| v.trim().to_string())
            };
            let kb = |v: &Option<String>| {
                v.as_deref()
                    .and_then(|v| v.split_whitespace().next()?.parse::<u64>().ok())
            };
            let (rss, peak) = (field("VmRSS"), field("VmHWM"));
            let mut kv = vec![];
            for (label, v) in [
                ("Mémoire résidente", &rss),
                ("Pic de mémoire résidente", &peak),
                ("Threads actifs", &field("Threads")),
            ] {
                if let Some(v) = v {
                    kv.push((label.to_string(), v.clone()));
                }
            }
            if let Some(p) = kb(&peak) {
                kv.push((
                    "Part de la limite (300 Mo)".into(),
                    // Millièmes de pour cent.
                    format!("{} %", fixed(ratio(p * 100_000, LIMIT_KB), 3)),
                ));
            }
            page = page.push(Block::KeyValues(kv));
        }
    }
    page.push(Block::KeyValues(vec![
        (
            "Page d'accueil (HTML+CSS)".into(),
            format!("{page_bytes} octets"),
        ),
        ("Requêtes par page".into(), "1".into()),
        ("JavaScript".into(), "aucun".into()),
    ]))
    .push(Block::Heading("Techniques".into()))
    .push(Block::List(
        TECHNIQUES.iter().map(|t| t.to_string()).collect(),
    ))
}

/// Formulaire d'ajout ; `errors` vient d'un envoi refusé.
pub fn new_item(errors: &[String]) -> Page {
    let mut page = Page::new("Ajouter un élément", nav());
    if !errors.is_empty() {
        page = page
            .push(Block::Notice("Envoi refusé, à corriger :".into()))
            .push(Block::List(errors.to_vec()));
    }
    page.push(Block::Form {
        action: "/items".into(),
        fields: vec![
            Field::new("name", "Nom", "Exemple", false),
            Field::new("category", "Catégorie", "Nord", false),
            Field::new("value", "Valeur", "12,5", true),
        ],
        submit: "Enregistrer".into(),
    })
}

pub fn not_found(path: &str) -> Page {
    Page::new("Page introuvable", nav()).push(Block::Notice(format!("Rien à l'adresse {path}.")))
}
