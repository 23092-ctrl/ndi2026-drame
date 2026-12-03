//! Nombres décimaux positifs à deux décimales, stockés en centièmes.
//!
//! Remplace `f64` : sans flottants, le binaire n'embarque ni les tables d'analyse
//! ni le formatage des flottants (environ 15 Ko, défi dRAMe), et les sommes sont exactes.

use crate::prelude::*;
use core::fmt;

/// Valeur en centièmes : `Dec(1250)` vaut 12,5.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Dec(pub u64);

/// Partie entière limitée à 12 chiffres : aucun dépassement possible dans les calculs.
const MAX_INT_DIGITS: usize = 12;

impl Dec {
    pub fn from_int(n: u64) -> Self {
        Dec(n * 100)
    }

    /// Accepte « 12 », « 12,5 », « 12.50 », « ,5 ». Au-delà de deux décimales,
    /// arrondit au centième le plus proche.
    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim();
        let (int, frac) = match s.find([',', '.']) {
            Some(i) => (&s[..i], &s[i + 1..]),
            None => (s, ""),
        };
        let digits = |p: &str| p.bytes().all(|b| b.is_ascii_digit());
        if int.is_empty() && frac.is_empty()
            || int.len() > MAX_INT_DIGITS
            || !digits(int)
            || !digits(frac)
        {
            return None;
        }
        let num = |p: &str| p.bytes().fold(0u64, |n, b| n * 10 + u64::from(b - b'0'));
        let mut f = frac.bytes().chain(core::iter::repeat(b'0'));
        let (d1, d2, d3) = (f.next()?, f.next()?, f.next()?);
        let cents = u64::from(d1 - b'0') * 10 + u64::from(d2 - b'0');
        let round = u64::from(d3 >= b'5');
        Some(Dec(num(int) * 100 + cents + round))
    }

    /// `self × num / den`, arrondi au centième.
    pub fn scale(self, num: u64, den: u64) -> Self {
        Dec(ratio(self.0 * num, den))
    }

    /// Affichage à une décimale (« 12.5 »), arrondi.
    pub fn tenths(self) -> String {
        fixed(ratio(self.0, 10), 1)
    }
}

/// Valeur exacte, sans zéros inutiles : « 12 », « 12.5 », « 3.14 ».
impl fmt::Display for Dec {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let (i, c) = (self.0 / 100, self.0 % 100);
        match (c, c % 10) {
            (0, _) => write!(f, "{i}"),
            (_, 0) => write!(f, "{i}.{}", c / 10),
            _ => write!(f, "{i}.{c:02}"),
        }
    }
}

/// `a / b` arrondi à l'entier le plus proche ; 0 si `b` vaut 0.
pub fn ratio(a: u64, b: u64) -> u64 {
    (a + b / 2).checked_div(b).unwrap_or(0)
}

/// Entier en unités de 10^-`places`, écrit avec `places` décimales : `fixed(1234, 3)` → « 1.234 ».
pub fn fixed(n: u64, places: u32) -> String {
    let p = 10u64.pow(places);
    format!("{}.{:0w$}", n / p, n % p, w = places as usize)
}
