//! Données du domaine. Démo neutre : à remplacer par le sujet national.

use std::io::{Error, ErrorKind};
use std::path::PathBuf;
use std::sync::RwLock;

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub id: u32,
    pub name: String,
    pub category: String,
    pub value: f64,
}

impl Item {
    pub fn to_json(&self) -> String {
        format!(
            "{{\"id\":{},\"name\":{},\"category\":{},\"value\":{}}}",
            self.id,
            json_str(&self.name),
            json_str(&self.category),
            self.value
        )
    }
}

pub fn json_str(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

pub fn items_json(items: &[Item]) -> String {
    let parts: Vec<String> = items.iter().map(Item::to_json).collect();
    format!("[{}]", parts.join(","))
}

/// Sauvegarde : une ligne par élément, champs séparés par des tabulations.
/// Les textes ne contiennent jamais de tabulation ni de retour à la ligne (`validate`).
fn to_tsv(items: &[Item]) -> String {
    items
        .iter()
        .map(|i| format!("{}\t{}\t{}\t{}\n", i.id, i.name, i.category, i.value))
        .collect()
}

fn from_tsv(s: &str) -> Result<Vec<Item>, Error> {
    let bad = |n: usize| Error::new(ErrorKind::InvalidData, format!("ligne {n} invalide"));
    s.lines()
        .enumerate()
        .filter(|(_, l)| !l.is_empty())
        .map(|(n, l)| {
            let f: Vec<&str> = l.split('\t').collect();
            match f[..] {
                [id, name, category, value] => Ok(Item {
                    id: id.parse().map_err(|_| bad(n + 1))?,
                    name: name.into(),
                    category: category.into(),
                    value: value.parse().map_err(|_| bad(n + 1))?,
                }),
                _ => Err(bad(n + 1)),
            }
        })
        .collect()
}

/// Saisie brute d'un formulaire ou d'un `curl -d`, validée par `Store::add`.
#[derive(Debug, Default)]
pub struct NewItem {
    pub name: String,
    pub category: String,
    pub value: String,
}

impl NewItem {
    pub fn from_form(pairs: Vec<(String, String)>) -> Self {
        let mut it = Self::default();
        for (k, v) in pairs {
            match k.as_str() {
                "name" => it.name = v,
                "category" => it.category = v,
                "value" => it.value = v,
                _ => {}
            }
        }
        it
    }
}

pub const MAX_TEXT: usize = 60;

impl NewItem {
    pub fn validate(&self) -> Result<(String, String, f64), Vec<String>> {
        let mut errors = Vec::new();
        // Espaces de contrôle (tabulation, retour ligne) remplacés : texte sur une ligne.
        let clean = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
        let (name, category) = (clean(&self.name), clean(&self.category));
        if name.is_empty() || name.chars().count() > MAX_TEXT {
            errors.push(format!("Nom : obligatoire, {MAX_TEXT} caractères au plus."));
        }
        if category.is_empty() || category.chars().count() > MAX_TEXT {
            errors.push(format!(
                "Catégorie : obligatoire, {MAX_TEXT} caractères au plus."
            ));
        }
        // Accepte la virgule décimale française.
        let value = self.value.trim().replace(',', ".").parse::<f64>();
        let value = match value {
            Ok(v) if v.is_finite() && v >= 0.0 => v,
            _ => {
                errors.push("Valeur : nombre positif attendu (ex. 12,5).".into());
                0.0
            }
        };
        if errors.is_empty() {
            Ok((name, category, value))
        } else {
            Err(errors)
        }
    }
}

pub struct Store {
    items: RwLock<Vec<Item>>,
    file: Option<PathBuf>,
}

impl Store {
    pub fn new(items: Vec<Item>) -> Self {
        Self {
            items: RwLock::new(items),
            file: None,
        }
    }

    /// Charge le fichier TSV s'il existe (sinon la démo) et y enregistre chaque ajout.
    pub fn open(file: PathBuf) -> Result<Self, Error> {
        let items = match std::fs::read(&file) {
            Ok(bytes) => from_tsv(&String::from_utf8_lossy(&bytes))?,
            Err(e) if e.kind() == ErrorKind::NotFound => Self::demo().items.into_inner().unwrap(),
            Err(e) => return Err(e),
        };
        Ok(Self {
            items: RwLock::new(items),
            file: Some(file),
        })
    }

    /// Valide, ajoute puis enregistre (écriture atomique : fichier temporaire + renommage).
    pub fn add(&self, input: &NewItem) -> Result<Item, Vec<String>> {
        let (name, category, value) = input.validate()?;
        let mut items = self.items.write().unwrap();
        let id = items.iter().map(|i| i.id).max().unwrap_or(0) + 1;
        let item = Item {
            id,
            name,
            category,
            value,
        };
        items.push(item.clone());
        if let Some(file) = &self.file {
            let tmp = file.with_extension("tmp");
            let saved =
                std::fs::write(&tmp, to_tsv(&items)).and_then(|_| std::fs::rename(&tmp, file));
            if let Err(e) = saved {
                items.pop();
                return Err(vec![format!("Enregistrement impossible : {e}")]);
            }
        }
        Ok(item)
    }

    pub fn demo() -> Self {
        let seed = [
            ("Alpha", "Nord", 12.0),
            ("Bravo", "Sud", 7.5),
            ("Charlie", "Nord", 3.2),
            ("Delta", "Est", 9.8),
            ("Echo", "Ouest", 5.1),
        ];
        Self::new(
            seed.iter()
                .enumerate()
                .map(|(i, (n, c, v))| Item {
                    id: i as u32 + 1,
                    name: n.to_string(),
                    category: c.to_string(),
                    value: *v,
                })
                .collect(),
        )
    }

    /// Accès en lecture sans copie de la collection (défi mémoire).
    pub fn with_items<R>(&self, f: impl FnOnce(&[Item]) -> R) -> R {
        f(&self.items.read().unwrap())
    }

    pub fn len(&self) -> usize {
        self.items.read().unwrap().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn get(&self, id: u32) -> Option<Item> {
        self.items
            .read()
            .unwrap()
            .iter()
            .find(|i| i.id == id)
            .cloned()
    }

    /// Somme des valeurs par catégorie, triée par ordre décroissant.
    pub fn totals_by_category(&self) -> Vec<(String, f64)> {
        let mut acc: Vec<(String, f64)> = Vec::new();
        for it in self.items.read().unwrap().iter() {
            match acc.iter_mut().find(|(c, _)| *c == it.category) {
                Some((_, v)) => *v += it.value,
                None => acc.push((it.category.clone(), it.value)),
            }
        }
        acc.sort_by(|a, b| b.1.total_cmp(&a.1));
        acc
    }
}
