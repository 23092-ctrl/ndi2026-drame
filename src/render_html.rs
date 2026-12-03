//! Rendu navigateur : HTML serveur, CSS embarquée, zéro requête tierce.

use crate::view::{Block, Page};

const CSS: &str = include_str!("../assets/style.css");

pub fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&#39;"),
            _ => o.push(c),
        }
    }
    o
}

pub fn render(page: &Page) -> String {
    let mut h = String::new();
    h.push_str("<!doctype html><html lang=\"fr\"><head><meta charset=\"utf-8\">");
    h.push_str("<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">");
    h.push_str(&format!(
        "<title>{}</title><style>{CSS}</style></head><body>",
        esc(&page.title)
    ));
    h.push_str("<header><nav>");
    for l in &page.nav {
        h.push_str(&format!(
            "<a href=\"{}\">{}</a>",
            esc(&l.href),
            esc(&l.label)
        ));
    }
    h.push_str(&format!(
        "</nav><h1>{}</h1></header><main>",
        esc(&page.title)
    ));
    for b in &page.blocks {
        match b {
            Block::Banner(lines) => h.push_str(&format!(
                "<pre class=\"banner\" aria-hidden=\"true\">{}</pre>",
                esc(&lines.join("\n"))
            )),
            Block::Lines(lines) => {
                let parts: Vec<String> = lines.iter().map(|l| esc(l)).collect();
                h.push_str(&format!("<p class=\"lead\">{}</p>", parts.join("<br>")));
            }
            Block::Commands(cmds) => {
                h.push_str("<ul class=\"links\">");
                for c in cmds {
                    if c.data.is_empty() {
                        h.push_str(&format!(
                            "<li><a href=\"{}\">{}</a> <code>{}</code></li>",
                            esc(&c.path),
                            esc(&c.label),
                            esc(&c.path)
                        ));
                    } else {
                        let d: Vec<String> = c
                            .data
                            .iter()
                            .map(|(k, v)| format!("-d '{k}={v}'"))
                            .collect();
                        h.push_str(&format!(
                            "<li>{} <code>curl {} {}</code></li>",
                            esc(&c.label),
                            esc(&d.join(" ")),
                            esc(&c.path)
                        ));
                    }
                }
                h.push_str("</ul>");
            }
            Block::Heading(t) => h.push_str(&format!("<h2>{}</h2>", esc(t))),
            Block::Text(t) => h.push_str(&format!("<p>{}</p>", esc(t))),
            Block::Notice(t) => h.push_str(&format!("<p class=\"notice\">{}</p>", esc(t))),
            Block::List(items) => {
                h.push_str("<ul>");
                for i in items {
                    h.push_str(&format!("<li>{}</li>", esc(i)));
                }
                h.push_str("</ul>");
            }
            Block::Links(links) => {
                h.push_str("<ul class=\"links\">");
                for l in links {
                    h.push_str(&format!(
                        "<li><a href=\"{}\">{}</a></li>",
                        esc(&l.href),
                        esc(&l.label)
                    ));
                }
                h.push_str("</ul>");
            }
            Block::KeyValues(kv) => {
                h.push_str("<dl>");
                for (k, v) in kv {
                    h.push_str(&format!("<dt>{}</dt><dd>{}</dd>", esc(k), esc(v)));
                }
                h.push_str("</dl>");
            }
            Block::Table { headers, rows } => {
                h.push_str("<div class=\"scroll\"><table><thead><tr>");
                for c in headers {
                    h.push_str(&format!("<th scope=\"col\">{}</th>", esc(c)));
                }
                h.push_str("</tr></thead><tbody>");
                for r in rows {
                    h.push_str("<tr>");
                    for c in r {
                        h.push_str(&format!("<td>{}</td>", esc(c)));
                    }
                    h.push_str("</tr>");
                }
                h.push_str("</tbody></table></div>");
            }
            Block::Form {
                action,
                fields,
                submit,
            } => {
                h.push_str(&format!(
                    "<form method=\"post\" action=\"{}\">",
                    esc(action)
                ));
                for f in fields {
                    let mode = if f.numeric {
                        " inputmode=\"decimal\""
                    } else {
                        ""
                    };
                    h.push_str(&format!(
                        "<label>{}<input name=\"{}\" placeholder=\"{}\" required maxlength=\"60\"{mode}></label>",
                        esc(&f.label),
                        esc(&f.name),
                        esc(&f.example)
                    ));
                }
                h.push_str(&format!("<button>{}</button></form>", esc(submit)));
            }
            Block::Bars(items) => {
                let max = items.iter().map(|(_, v)| *v).fold(0.0_f64, f64::max);
                h.push_str("<ul class=\"bars\">");
                for (l, v) in items {
                    let pct = if max > 0.0 { v / max * 100.0 } else { 0.0 };
                    h.push_str(&format!(
                        "<li><span>{}</span><span class=\"bar\" style=\"width:{pct:.1}%\"></span><b>{v:.1}</b></li>",
                        esc(l)
                    ));
                }
                h.push_str("</ul>");
            }
        }
    }
    h.push_str("</main><footer>Aussi disponible dans votre terminal : <code>curl -sL</code> sur cette adresse.</footer></body></html>");
    h
}
