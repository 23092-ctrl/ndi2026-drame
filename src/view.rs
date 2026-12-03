//! Modèle de vue indépendant du rendu : chaque page est décrite une seule fois,
//! puis rendue en HTML (navigateur) ou en texte 80 colonnes (curl).

use crate::num::Dec;
use crate::prelude::*;

#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub label: String,
    pub href: String,
}

impl Link {
    pub fn new(label: impl Into<String>, href: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            href: href.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub name: String,
    pub label: String,
    pub example: String,
    pub numeric: bool,
}

impl Field {
    pub fn new(name: &str, label: &str, example: &str, numeric: bool) -> Self {
        Self {
            name: name.into(),
            label: label.into(),
            example: example.into(),
            numeric,
        }
    }
}

/// Une commande listée à l'accueil : GET si `data` est vide, sinon POST (`curl -d`).
#[derive(Debug, Clone, PartialEq)]
pub struct Command {
    pub label: String,
    pub path: String,
    pub data: Vec<(String, String)>,
}

impl Command {
    pub fn get(label: &str, path: &str) -> Self {
        Self {
            label: label.into(),
            path: path.into(),
            data: Vec::new(),
        }
    }

    pub fn post(label: &str, path: &str, data: &[(&str, &str)]) -> Self {
        Self {
            data: data
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            ..Self::get(label, path)
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    /// Logo ASCII (généré par `tools/banner.sh`), centré et coloré.
    Banner(Vec<String>),
    /// Lignes courtes consécutives (ex. le propos de l'application en trois lignes).
    Lines(Vec<String>),
    Commands(Vec<Command>),
    /// Formulaire HTML côté navigateur, commande `curl -d` côté terminal.
    Form {
        action: String,
        fields: Vec<Field>,
        submit: String,
    },
    Heading(String),
    Text(String),
    Notice(String),
    List(Vec<String>),
    Links(Vec<Link>),
    KeyValues(Vec<(String, String)>),
    Table {
        headers: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    Bars(Vec<(String, Dec)>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    pub title: String,
    pub nav: Vec<Link>,
    pub blocks: Vec<Block>,
}

impl Page {
    pub fn new(title: impl Into<String>, nav: Vec<Link>) -> Self {
        Self {
            title: title.into(),
            nav,
            blocks: Vec::new(),
        }
    }

    pub fn push(mut self, block: Block) -> Self {
        self.blocks.push(block);
        self
    }
}
