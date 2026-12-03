//! Données du domaine. Démo neutre : à remplacer par le sujet national.

use crate::num::Dec;
use crate::prelude::*;
#[cfg(feature = "std")]
use std::io::{Error, ErrorKind};
#[cfg(feature = "std")]
use std::path::PathBuf;

// Avec std (serveur à threads, Vercel) : verrou partagé. Sans std (image dRAMe) :
// un processus par requête, donc une simple cellule suffit.
#[cfg(feature = "std")]
type Lock<T> = std::sync::RwLock<T>;
#[cfg(not(feature = "std"))]
type Lock<T> = core::cell::RefCell<T>;

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub id: u32,
    pub name: String,
    pub category: String,
    pub value: Dec,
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
    format!("[{}]", join(&parts, ","))
}

/// Sauvegarde : une ligne par élément, champs séparés par des tabulations.
/// Les textes ne contiennent jamais de tabulation ni de retour à la ligne (`validate`).
pub fn to_tsv(items: &[Item]) -> String {
    items
        .iter()
        .map(|i| format!("{}\t{}\t{}\t{}\n", i.id, i.name, i.category, i.value))
        .collect()
}

/// En cas d'erreur, renvoie le numéro de la ligne invalide.
pub fn from_tsv(s: &str) -> Result<Vec<Item>, usize> {
    let mut items = Vec::new();
    for (n, l) in s.lines().enumerate().filter(|(_, l)| !l.is_empty()) {
        let mut f = l.split('\t');
        let item = (|| {
            let item = Item {
                id: f.next()?.parse().ok()?,
                name: f.next()?.into(),
                category: f.next()?.into(),
                value: Dec::parse(f.next()?)?,
            };
            f.next().is_none().then_some(item)
        })();
        items.push(item.ok_or(n + 1)?);
    }
    Ok(items)
}

/// Données de démonstration, au format du fichier de sauvegarde.
pub const DEMO_TSV: &str =
    "1\tAlpha\tNord\t12\n2\tBravo\tSud\t7.5\n3\tCharlie\tNord\t3.2\n4\tDelta\tEst\t9.8\n5\tEcho\tOuest\t5.1\n";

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
    pub fn validate(&self) -> Result<(String, String, Dec), Vec<String>> {
        let mut errors = Vec::new();
        // Espaces de contrôle (tabulation, retour ligne) remplacés : texte sur une ligne.
        let clean = |s: &str| join(&s.split_whitespace().collect::<Vec<_>>(), " ");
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
        let value = Dec::parse(&self.value).unwrap_or_else(|| {
            errors.push("Valeur : nombre positif attendu (ex. 12,5).".into());
            Dec(0)
        });
        if errors.is_empty() {
            Ok((name, category, value))
        } else {
            Err(errors)
        }
    }
}

pub struct Store {
    items: Lock<Vec<Item>>,
    #[cfg(feature = "std")]
    file: Option<PathBuf>,
}

impl Store {
    pub fn new(items: Vec<Item>) -> Self {
        Self {
            items: Lock::new(items),
            #[cfg(feature = "std")]
            file: None,
        }
    }

    #[cfg(feature = "std")]
    fn read(&self) -> std::sync::RwLockReadGuard<'_, Vec<Item>> {
        self.items.read().unwrap()
    }
    #[cfg(feature = "std")]
    fn write(&self) -> std::sync::RwLockWriteGuard<'_, Vec<Item>> {
        self.items.write().unwrap()
    }
    #[cfg(not(feature = "std"))]
    fn read(&self) -> core::cell::Ref<'_, Vec<Item>> {
        self.items.borrow()
    }
    #[cfg(not(feature = "std"))]
    fn write(&self) -> core::cell::RefMut<'_, Vec<Item>> {
        self.items.borrow_mut()
    }

    #[cfg(feature = "std")]
    /// Charge le fichier TSV s'il existe (sinon la démo) et y enregistre chaque ajout.
    pub fn open(file: PathBuf) -> Result<Self, Error> {
        let items = match std::fs::read(&file) {
            Ok(bytes) => from_tsv(&String::from_utf8_lossy(&bytes))
                .map_err(|n| Error::new(ErrorKind::InvalidData, format!("ligne {n} invalide")))?,
            Err(e) if e.kind() == ErrorKind::NotFound => Self::demo().items.into_inner().unwrap(),
            Err(e) => return Err(e),
        };
        Ok(Self {
            items: Lock::new(items),
            file: Some(file),
        })
    }

    /// Valide, ajoute puis enregistre (écriture atomique : fichier temporaire + renommage).
    pub fn add(&self, input: &NewItem) -> Result<Item, Vec<String>> {
        let (name, category, value) = input.validate()?;
        let mut items = self.write();
        let id = items.iter().map(|i| i.id).max().unwrap_or(0) + 1;
        let item = Item {
            id,
            name,
            category,
            value,
        };
        items.push(item.clone());
        #[cfg(feature = "std")]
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
        Self::new(from_tsv(DEMO_TSV).unwrap_or_default())
    }

    /// Accès en lecture sans copie de la collection (défi mémoire).
    pub fn with_items<R>(&self, f: impl FnOnce(&[Item]) -> R) -> R {
        f(&self.read())
    }

    pub fn len(&self) -> usize {
        self.read().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn get(&self, id: u32) -> Option<Item> {
        self.read().iter().find(|i| i.id == id).cloned()
    }

    /// Somme des valeurs par catégorie, triée par ordre décroissant.
    pub fn totals_by_category(&self) -> Vec<(String, Dec)> {
        let mut acc: Vec<(String, Dec)> = Vec::new();
        for it in self.read().iter() {
            match acc.iter_mut().find(|(c, _)| *c == it.category) {
                Some((_, v)) => v.0 += it.value.0,
                None => acc.push((it.category.clone(), it.value)),
            }
        }
        // Tri par insertion, stable : quelques catégories seulement, et bien plus
        // court en binaire que le tri de la bibliothèque (défi dRAMe).
        for i in 1..acc.len() {
            let mut j = i;
            while j > 0 && acc[j - 1].1 < acc[j].1 {
                acc.swap(j - 1, j);
                j -= 1;
            }
        }
        acc
    }
}
