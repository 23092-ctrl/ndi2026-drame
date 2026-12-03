use ndi::data::Store;
use ndi::negotiate::{negotiate, Format};
use ndi::num::Dec;
use ndi::render_text::{column_widths, fit, render, wrap, WIDTH};
use ndi::view::{Block, Page};
use ndi::{pages, render_html};

fn strip_ansi(s: &str) -> String {
    let mut out = String::new();
    let mut esc = false;
    for c in s.chars() {
        match (esc, c) {
            (false, '\x1b') => esc = true,
            (true, 'm') => esc = false,
            (true, _) => {}
            (false, c) => out.push(c),
        }
    }
    out
}

fn assert_fits(text: &str) {
    for line in strip_ansi(text).lines() {
        assert!(
            line.chars().count() <= WIDTH,
            "ligne de {} colonnes : {line:?}",
            line.chars().count()
        );
    }
}

const STATUS: &str =
    "Name:\tapp\nVmSize:\t   12345 kB\nVmHWM:\t    2100 kB\nVmRSS:\t    2048 kB\nThreads:\t1\n";

#[test]
fn memory_page_keeps_only_relevant_fields() {
    let p = pages::memory(Some(STATUS), 2564);
    let txt = render(&p, "http://h", false);
    assert!(txt.contains("Mémoire résidente") && txt.contains("2048 kB"));
    assert!(!txt.contains("Name") && !txt.contains("12345"));
    // Pic de 2100 kB sur une limite de 300 Mo.
    assert!(txt.contains("0.684 %"), "{txt}");
    assert!(txt.contains("2564 octets") && txt.contains("Techniques"));
}

#[test]
fn every_page_fits_in_80_columns_with_and_without_color() {
    let s = Store::demo();
    let all = [
        pages::home(),
        pages::items(&s),
        pages::item(&s, 1).unwrap(),
        pages::stats(&s),
        pages::not_found("/x"),
        pages::memory(Some(STATUS), 2564),
        pages::memory(None, 2564),
        pages::new_item(&["erreur".into()]),
    ];
    for p in &all {
        assert_fits(&render(p, "https://exemple.org", true));
        assert_fits(&render(p, "https://exemple.org", false));
    }
}

#[test]
fn stress_long_content_still_fits() {
    let long = "mot ".repeat(200) + &"x".repeat(300);
    let p = Page::new("t".repeat(120), vec![])
        .push(Block::Text(long.clone()))
        .push(Block::Notice(long.clone()))
        .push(Block::List(vec![long.clone()]))
        .push(Block::KeyValues(vec![("clé".repeat(20), long.clone())]))
        .push(Block::Table {
            headers: vec!["a".into(), "b".into(), "c".into()],
            rows: vec![vec![long.clone(), long.clone(), long]],
        })
        .push(Block::Bars(vec![
            (
                "étiquette très très longue qui déborde".into(),
                Dec(100_000_000_000),
            ),
            ("b".into(), Dec(0)),
        ]));
    assert_fits(&render(
        &p,
        "https://un-domaine-extremement-long.example.org",
        true,
    ));
}

#[test]
fn plain_mode_has_no_escape_codes() {
    let out = render(&pages::stats(&Store::demo()), "http://h", false);
    assert!(!out.contains('\x1b'));
}

#[test]
fn wrap_breaks_on_words_and_splits_long_words() {
    assert_eq!(wrap("un deux trois", 7), vec!["un deux", "trois"]);
    assert_eq!(wrap("abcdefgh", 3), vec!["abc", "def", "gh"]);
    assert!(wrap("   ", 10).is_empty());
}

#[test]
fn fit_truncates_with_ellipsis() {
    assert_eq!(fit("abcdef", 4), "abc…");
    assert_eq!(fit("abc", 4), "abc");
    assert_eq!(fit("abc", 0), "");
}

#[test]
fn column_widths_shrink_widest_first() {
    let w = column_widths(
        &["a".into(), "b".into()],
        &[vec!["x".repeat(100), "yy".into()]],
        40,
    );
    assert_eq!(w.iter().sum::<usize>() + 3 * 2 + 1, 40);
    assert_eq!(w[1], 2);
}

#[test]
fn html_is_escaped() {
    let p = Page::new("<script>", vec![]).push(Block::Text("a & \"b\"".into()));
    let h = render_html::render(&p);
    assert!(h.contains("&lt;script&gt;") && h.contains("a &amp; &quot;b&quot;"));
    assert!(!h.contains("<script>"));
}

#[test]
fn negotiation() {
    assert_eq!(negotiate("*/*", "curl/8.10.1", None), Format::Text);
    assert_eq!(negotiate("*/*", "Wget/1.21", None), Format::Text);
    assert_eq!(
        negotiate("text/html,application/xhtml+xml", "Mozilla/5.0", None),
        Format::Html
    );
    assert_eq!(negotiate("*/*", "Mozilla/5.0", None), Format::Html);
    assert_eq!(negotiate("*/*", "custom-bot", None), Format::Text);
    assert_eq!(negotiate("text/plain", "Mozilla/5.0", None), Format::Text);
    assert_eq!(negotiate("*/*", "curl/8", Some("html")), Format::Html);
    assert_eq!(
        negotiate("text/html", "Mozilla/5.0", Some("text")),
        Format::Text
    );
}

#[test]
fn totals_are_sorted_descending() {
    let t = Store::demo().totals_by_category();
    assert_eq!(t[0].0, "Nord");
    assert!(t.windows(2).all(|w| w[0].1 >= w[1].1));
}
