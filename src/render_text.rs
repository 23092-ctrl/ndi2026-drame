//! Rendu terminal : texte brut, jamais plus de 80 colonnes, couleurs ANSI optionnelles.

use crate::view::{Block, Command, Page};

pub const WIDTH: usize = 80;

fn len(s: &str) -> usize {
    s.chars().count()
}

fn paint(s: &str, code: &str, color: bool) -> String {
    if color {
        format!("\x1b[{code}m{s}\x1b[0m")
    } else {
        s.to_string()
    }
}

/// Tronque à `w` caractères, avec « … » si nécessaire.
pub fn fit(s: &str, w: usize) -> String {
    if len(s) <= w {
        return s.to_string();
    }
    if w == 0 {
        return String::new();
    }
    let mut out: String = s.chars().take(w - 1).collect();
    out.push('…');
    out
}

fn pad(s: &str, w: usize) -> String {
    let s = fit(s, w);
    let n = w - len(&s);
    format!("{s}{}", " ".repeat(n))
}

/// Retour à la ligne par mots ; un mot plus long que `w` est coupé.
pub fn wrap(text: &str, w: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        let mut word: String = word.to_string();
        while len(&word) > w {
            if !cur.is_empty() {
                lines.push(std::mem::take(&mut cur));
            }
            let head: String = word.chars().take(w).collect();
            word = word.chars().skip(w).collect();
            lines.push(head);
        }
        if cur.is_empty() {
            cur = word;
        } else if len(&cur) + 1 + len(&word) <= w {
            cur.push(' ');
            cur.push_str(&word);
        } else {
            lines.push(std::mem::replace(&mut cur, word));
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

/// Largeurs de colonnes réduites (la plus large d'abord) jusqu'à tenir dans `max`.
pub fn column_widths(headers: &[String], rows: &[Vec<String>], max: usize) -> Vec<usize> {
    let n = headers.len();
    let mut w: Vec<usize> = (0..n)
        .map(|i| {
            rows.iter()
                .filter_map(|r| r.get(i))
                .map(|c| len(c))
                .chain(std::iter::once(len(&headers[i])))
                .max()
                .unwrap_or(1)
                .max(1)
        })
        .collect();
    // Bordures : "│ " + " │ " entre colonnes + " │"
    let frame = 3 * n + 1;
    while w.iter().sum::<usize>() + frame > max {
        let (i, &m) = w.iter().enumerate().max_by_key(|(_, v)| **v).unwrap();
        if m <= 3 {
            break;
        }
        w[i] -= 1;
    }
    w
}

fn table(headers: &[String], rows: &[Vec<String>], color: bool, out: &mut Vec<String>) {
    let w = column_widths(headers, rows, WIDTH);
    let rule = |l: &str, m: &str, r: &str| {
        let parts: Vec<String> = w.iter().map(|n| "─".repeat(n + 2)).collect();
        format!("{l}{}{r}", parts.join(m))
    };
    let line = |cells: &[String], bold: bool| {
        let parts: Vec<String> = w
            .iter()
            .enumerate()
            .map(|(i, n)| {
                let c = pad(cells.get(i).map(String::as_str).unwrap_or(""), *n);
                if bold {
                    paint(&c, "1", color)
                } else {
                    c
                }
            })
            .collect();
        format!("│ {} │", parts.join(" │ "))
    };
    out.push(rule("┌", "┬", "┐"));
    out.push(line(headers, true));
    out.push(rule("├", "┼", "┤"));
    for r in rows {
        out.push(line(r, false));
    }
    out.push(rule("└", "┴", "┘"));
}

fn bars(items: &[(String, f64)], color: bool, out: &mut Vec<String>) {
    let max = items.iter().map(|(_, v)| *v).fold(0.0_f64, f64::max);
    let label_w = items.iter().map(|(l, _)| len(l)).max().unwrap_or(0).min(24);
    let vals: Vec<String> = items.iter().map(|(_, v)| format!("{v:.1}")).collect();
    let val_w = vals.iter().map(|v| len(v)).max().unwrap_or(0);
    let bar_w = WIDTH.saturating_sub(label_w + val_w + 2);
    for ((label, v), val) in items.iter().zip(&vals) {
        let n = if max > 0.0 {
            ((v / max) * bar_w as f64).round() as usize
        } else {
            0
        };
        let bar = format!("{}{}", "█".repeat(n), " ".repeat(bar_w - n));
        out.push(format!(
            "{} {} {val:>val_w$}",
            pad(label, label_w),
            paint(&bar, "36", color)
        ));
    }
}

/// Commande curl prête à copier ; coupée avec ` \` si elle dépasse la largeur.
pub fn curl_command(base: &str, c: &Command, width: usize) -> Vec<String> {
    let mut url = format!("{base}{}", c.path);
    // `?` et `&` sont interprétés par zsh/bash : l'adresse doit être entre guillemets.
    if url.contains(['?', '&']) {
        url = format!("'{url}'");
    }
    let data: Vec<String> = c
        .data
        .iter()
        .map(|(k, v)| format!("-d '{k}={v}'"))
        .collect();
    let one = std::iter::once("curl -sL".to_string())
        .chain(data.iter().cloned())
        .chain(std::iter::once(url.clone()))
        .collect::<Vec<_>>()
        .join(" ");
    if len(&one) <= width {
        return vec![one];
    }
    let mut lines = vec![format!("curl -sL {url}")];
    for d in data {
        let last = lines.last_mut().unwrap();
        last.push_str(" \\");
        lines.push(format!("  {d}"));
    }
    lines.iter().map(|l| fit(l, width)).collect()
}

/// Barres seules (réutilisées par l'animation).
pub fn bar_lines(items: &[(String, f64)], color: bool) -> Vec<String> {
    let mut out = Vec::new();
    bars(items, color, &mut out);
    out
}

const GRADIENT: [&str; 4] = ["1;36", "1;34", "1;35", "1;34"];

/// Bandeau de titre et ligne de navigation.
pub fn header(page: &Page, color: bool) -> Vec<String> {
    let mut out = Vec::new();
    out.push("═".repeat(WIDTH));
    let title = fit(&page.title.to_uppercase(), WIDTH);
    let left = (WIDTH - len(&title)) / 2;
    out.push(format!(
        "{}{}",
        " ".repeat(left),
        paint(&title, "1;36", color)
    ));
    out.push("═".repeat(WIDTH));
    if !page.nav.is_empty() {
        let nav: Vec<String> = page
            .nav
            .iter()
            .map(|l| format!("{} {}", l.label, l.href))
            .collect();
        for l in wrap(&nav.join("  ·  "), WIDTH) {
            out.push(paint(&l, "2", color));
        }
    }
    out
}

pub fn render(page: &Page, base: &str, color: bool) -> String {
    let mut out = header(page, color);
    for b in &page.blocks {
        out.push(String::new());
        match b {
            Block::Banner(lines) => {
                let w = lines.iter().map(|l| len(l)).max().unwrap_or(0).min(WIDTH);
                let left = " ".repeat((WIDTH - w) / 2);
                for (i, l) in lines.iter().enumerate() {
                    let l = fit(l, WIDTH);
                    out.push(format!("{left}{}", paint(&l, GRADIENT[i % 4], color)));
                }
            }
            Block::Lines(lines) => {
                for l in lines {
                    out.extend(wrap(l, WIDTH));
                }
            }
            Block::Commands(cmds) => {
                for c in cmds {
                    let tag = if c.data.is_empty() { "→" } else { "✎" };
                    out.push(format!(
                        "{tag} {}",
                        paint(&fit(&c.label, WIDTH - 2), "1", color)
                    ));
                    for l in curl_command(base, c, WIDTH - 4) {
                        out.push(format!("    {}", paint(&l, "32", color)));
                    }
                }
            }
            Block::Heading(h) => {
                let h = fit(h, WIDTH);
                out.push(paint(&h, "1;33", color));
                out.push("─".repeat(len(&h)));
            }
            Block::Text(t) => out.extend(wrap(t, WIDTH)),
            Block::Notice(t) => {
                for l in wrap(t, WIDTH - 2) {
                    out.push(format!("{} {}", paint("▌", "33", color), l));
                }
            }
            Block::List(items) => {
                for it in items {
                    for (i, l) in wrap(it, WIDTH - 2).into_iter().enumerate() {
                        out.push(format!("{} {l}", if i == 0 { "•" } else { " " }));
                    }
                }
            }
            Block::Links(links) => {
                for l in links {
                    let cmd = fit(&format!("curl -sL {base}{}", l.href), WIDTH - 4);
                    out.push(format!("→ {}", fit(&l.label, WIDTH - 2)));
                    out.push(format!("    {}", paint(&cmd, "32", color)));
                }
            }
            Block::KeyValues(kv) => {
                let kw = kv.iter().map(|(k, _)| len(k)).max().unwrap_or(0).min(30);
                for (k, v) in kv {
                    let lines = wrap(v, WIDTH - kw - 3);
                    for (i, l) in lines.iter().enumerate() {
                        let key = if i == 0 { pad(k, kw) } else { " ".repeat(kw) };
                        out.push(format!("{} : {l}", paint(&key, "1", color)));
                    }
                }
            }
            Block::Table { headers, rows } => table(headers, rows, color, &mut out),
            Block::Bars(items) => bars(items, color, &mut out),
            Block::Form {
                action,
                fields,
                submit,
            } => {
                out.push(paint(&fit(submit, WIDTH), "1", color));
                let kw = fields.iter().map(|f| len(&f.name)).max().unwrap_or(0);
                for f in fields {
                    let kind = if f.numeric { " (nombre)" } else { "" };
                    out.push(fit(
                        &format!("  {} : {}{kind}", pad(&f.name, kw), f.label),
                        WIDTH,
                    ));
                }
                out.push(String::new());
                let mut cmd = vec![format!("curl -sL {base}{action} \\")];
                for (i, f) in fields.iter().enumerate() {
                    let end = if i + 1 < fields.len() { " \\" } else { "" };
                    cmd.push(format!(
                        "  --data-urlencode '{}={}'{end}",
                        f.name, f.example
                    ));
                }
                for l in cmd {
                    out.push(paint(&fit(&l, WIDTH), "32", color));
                }
            }
        }
    }
    out.push(String::new());
    out.push(paint(
        &fit(
            &format!("Version web : ouvrez {base}/ dans un navigateur"),
            WIDTH,
        ),
        "2",
        color,
    ));
    out.push(String::new());
    out.join("\n")
}
