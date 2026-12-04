//! CLDR currency symbols for the shipped locales, generated from PHP `NumberFormatter` (ICU 79.1).
//! Only symbols that differ from the ISO code are listed. Pinned against
//! `tests/goldens/contract/locale-data.json`; never edit by hand.

/// `en` symbols that differ from the code, sorted by code.
pub(super) static EN: [(&str, &str); 22] = [
    ("AUD", "A$"),
    ("BRL", "R$"),
    ("CAD", "CA$"),
    ("CNY", "CN\u{a5}"),
    ("EUR", "\u{20ac}"),
    ("GBP", "\u{a3}"),
    ("HKD", "HK$"),
    ("ILS", "\u{20aa}"),
    ("INR", "\u{20b9}"),
    ("JPY", "\u{a5}"),
    ("KRW", "\u{20a9}"),
    ("MXN", "MX$"),
    ("NZD", "NZ$"),
    ("PHP", "\u{20b1}"),
    ("TWD", "NT$"),
    ("USD", "$"),
    ("VND", "\u{20ab}"),
    ("XAF", "FCFA"),
    ("XCD", "EC$"),
    ("XCG", "Cg."),
    ("XOF", "F\u{202f}CFA"),
    ("XPF", "CFPF"),
];

/// `sk` symbols that differ from the code, sorted by code.
pub(super) static SK: [(&str, &str); 8] = [
    ("EUR", "\u{20ac}"),
    ("ILS", "NIS"),
    ("MXN", "MX$"),
    ("XAF", "FCFA"),
    ("XCD", "EC$"),
    ("XCG", "Cg"),
    ("XOF", "F\u{202f}CFA"),
    ("XPF", "CFPF"),
];
