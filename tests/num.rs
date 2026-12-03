use ndi::num::{fixed, ratio, Dec};

#[test]
fn analyse_les_ecritures_francaises_et_anglaises() {
    for (s, c) in [
        ("12", 1200),
        ("12,5", 1250),
        ("12.50", 1250),
        (" ,5 ", 50),
        ("3,14", 314),
        ("0,125", 13),
        ("0,124", 12),
        ("999999999999,99", 99_999_999_999_999),
    ] {
        assert_eq!(Dec::parse(s), Some(Dec(c)), "{s}");
    }
    for s in [
        "",
        ",",
        "-3",
        "+3",
        "1e3",
        "inf",
        "NaN",
        "1,2,3",
        "1 2",
        "1000000000000",
    ] {
        assert_eq!(Dec::parse(s), None, "{s:?}");
    }
}

#[test]
fn affiche_sans_flottant() {
    assert_eq!(Dec(1200).to_string(), "12");
    assert_eq!(Dec(1250).to_string(), "12.5");
    assert_eq!(Dec(314).to_string(), "3.14");
    assert_eq!(Dec(1200).tenths(), "12.0");
    assert_eq!(Dec(314).tenths(), "3.1");
    assert_eq!(Dec(315).tenths(), "3.2");
    assert_eq!(Dec(1520).scale(8, 16), Dec(760));
    assert_eq!(fixed(1234, 3), "1.234");
    assert_eq!(fixed(5, 1), "0.5");
    assert_eq!(ratio(7, 0), 0);
    assert_eq!(
        Dec::parse(&Dec(99_999_999_999_999).to_string()),
        Some(Dec(99_999_999_999_999))
    );
}
