use crate::error::{CurrencyMismatch, InvalidAmount, InvalidConfiguration, MoneyError};
use crate::formatting::{Cldr, resolve_locale};
use crate::{Currency, CurrencyRegistry, Money, MoneyConfig};

/// The longest input the parser reads, in bytes.
pub const MAX_LENGTH: usize = 128;

/// Characters read as their plain equivalent before parsing.
const NORMALIZE: [(char, &str); 8] = [
    ('\u{a0}', " "),
    ('\u{202f}', " "),
    ('\u{2009}', " "),
    ('\u{2019}', "'"),
    ('\u{2212}', "-"),
    ('\u{200e}', ""),
    ('\u{200f}', ""),
    ('\u{61c}', ""),
];

/// Symbols several currencies write; they name the default currency only when it writes them.
const SHARED_SYMBOLS: [(&str, &[&str]); 6] = [
    (
        "$",
        &[
            "USD", "ARS", "AUD", "BBD", "BMD", "BND", "BSD", "BZD", "CAD", "CLP", "COP", "CUP", "DOP", "FJD", "GYD",
            "HKD", "JMD", "KYD", "LRD", "MXN", "NAD", "NZD", "SBD", "SGD", "SRD", "TTD", "TWD", "UYU", "XCD",
        ],
    ),
    ("£", &["GBP", "EGP", "FKP", "GIP", "LBP", "SHP", "SSP", "SYP"]),
    ("¥", &["JPY", "CNY"]),
    ("￥", &["JPY", "CNY"]),
    ("kr", &["DKK", "ISK", "NOK", "SEK"]),
    ("kr.", &["DKK", "ISK"]),
];

/// Reads amounts people type: `"1 234,50 €"`, `"$5"`, `"EUR 10"`, `"(12.00)"`.
///
/// - The number uses the locale's separators (`en`: `1,234.50`; `sk`: `1 234,50`; other
///   locales: the configured fallback separators); grouping must be well placed.
/// - A currency code or symbol may come before or after it; without one, the amount is in
///   the expected currency, else the default one. A symbol several currencies share (`$`)
///   names the expected or default currency only when that currency writes it.
/// - A minus sign or accounting parentheses make it negative.
/// - More fraction digits than the currency has are an error, never rounded.
#[derive(Debug, Clone, Default)]
pub struct MoneyParser {
    registry: CurrencyRegistry,
    config: MoneyConfig,
}

impl MoneyParser {
    /// A parser over `registry`, with `config`'s default currency, locale and separators.
    pub fn new(registry: CurrencyRegistry, config: MoneyConfig) -> Self {
        Self { registry, config }
    }

    /// The application's registry and settings (the defaults outside an application).
    pub fn from_config() -> Self {
        Self::new(crate::currencies(), MoneyConfig::current())
    }

    /// Parses `input`; `currency` is the currency it must be in, `locale` the separators'
    /// locale (`None`: `MONEY_LOCALE`, else the current locale).
    pub fn parse(&self, input: &str, currency: Option<&Currency>, locale: Option<&str>) -> Result<Money, MoneyError> {
        if input.len() > MAX_LENGTH {
            return Err(InvalidAmount::TooLong {
                length: input.len(),
                max: MAX_LENGTH,
            }
            .into());
        }
        let locale = resolve_locale(locale, &self.config)?;
        let normalized = normalize(php_trim(input));
        let (Some(first), Some(last)) = (
            normalized.find(|c: char| c.is_ascii_digit()),
            normalized.rfind(|c: char| c.is_ascii_digit()),
        ) else {
            return Err(InvalidAmount::unparsable(input, "no digits"));
        };
        let prefix = php_trim(&normalized[..first]);
        let number = &normalized[first..=last];
        let suffix = php_trim(&normalized[last + 1..]);
        let negative = negative(input, prefix, suffix)?;
        let token = token(input, prefix, suffix)?;
        let detected = if token.is_empty() {
            None
        } else {
            Some(self.currency_for(&token, currency, &locale)?)
        };
        if let (Some(detected), Some(expected)) = (&detected, currency)
            && detected != expected
        {
            return Err(CurrencyMismatch::between(detected, expected));
        }
        let currency = match (detected, currency) {
            (Some(detected), _) => detected,
            (None, Some(expected)) => expected.clone(),
            (None, None) => self.registry.get(&self.config.default_currency)?,
        };
        let decimal = self.decimal(input, number, &locale)?;
        Money::of_major(format!("{}{decimal}", if negative { "-" } else { "" }), currency)
    }

    fn currency_for(&self, token: &str, expected: Option<&Currency>, locale: &str) -> Result<Currency, MoneyError> {
        if is_code_like(token)
            && let Some(currency) = self.registry.find(token)
        {
            return Ok(currency);
        }
        if let Some(expected) = expected
            && (expected.code() == token.to_ascii_uppercase() || writes(expected, token, locale))
        {
            return Ok(expected.clone());
        }
        if expected.is_none() && shared(token).is_some() {
            return match self.registry.find(&self.config.default_currency) {
                Some(default) if writes(&default, token, locale) => Ok(default),
                _ => Err(InvalidAmount::AmbiguousCurrency {
                    symbol: token.to_owned(),
                }
                .into()),
            };
        }
        let mut matches = self
            .registry
            .all()
            .into_iter()
            .filter(|currency| currency.symbol() == Some(token));
        match (matches.next(), matches.next()) {
            (Some(currency), None) => Ok(currency),
            (None, _) => Err(InvalidAmount::unparsable(token, "unknown currency")),
            (Some(_), Some(_)) => Err(InvalidAmount::AmbiguousCurrency {
                symbol: token.to_owned(),
            }
            .into()),
        }
    }

    fn decimal(&self, input: &str, number: &str, locale: &str) -> Result<String, MoneyError> {
        let (decimal_separator, grouping_separator) = match Cldr::of(locale) {
            Some(cldr) => (
                cldr.decimal_separator().to_owned(),
                normalize(cldr.grouping_separator()),
            ),
            None => (
                self.config.decimal_separator.clone(),
                self.config.thousands_separator.clone(),
            ),
        };
        if decimal_separator.is_empty() {
            return Err(InvalidConfiguration::invalid(
                "money.formatting.fallback.decimal_separator",
                "the decimal separator cannot be empty",
            ));
        }
        let mut grouping: Vec<String> = Vec::new();
        for separator in [grouping_separator, " ".to_owned(), "'".to_owned()] {
            if !separator.is_empty() && separator != decimal_separator && !grouping.contains(&separator) {
                grouping.push(separator);
            }
        }
        let pieces: Vec<&str> = number.split(decimal_separator.as_str()).collect();
        if pieces.len() > 2 {
            return Err(InvalidAmount::unparsable(input, "more than one decimal separator"));
        }
        let integer = pieces.first().copied().unwrap_or_default();
        let fraction = pieces.get(1).copied();
        if let Some(fraction) = fraction
            && !all_digits(fraction)
        {
            return Err(InvalidAmount::unparsable(input, "the fraction may only hold digits"));
        }
        let integer = ungroup(input, integer, &grouping, 3, 0)?;
        Ok(match fraction {
            Some(fraction) => format!("{integer}.{fraction}"),
            None => integer,
        })
    }
}

/// Whether `currency` is written `token`: its symbol, its local symbol, or a shared symbol.
fn writes(currency: &Currency, token: &str, locale: &str) -> bool {
    currency.display_symbol() == token
        || local_symbol(currency, locale).as_deref() == Some(token)
        || shared(token).is_some_and(|codes| codes.contains(&currency.code()))
}

/// The locale's symbol for an ISO currency (`en`/`sk` only, like PHP without `ext-intl` elsewhere).
fn local_symbol(currency: &Currency, locale: &str) -> Option<String> {
    if !currency.is_iso() {
        return None;
    }
    let cldr = Cldr::of(locale)?;
    Some(php_trim(&normalize(cldr.symbol(currency.code()))).to_owned())
}

fn shared(token: &str) -> Option<&'static [&'static str]> {
    SHARED_SYMBOLS
        .iter()
        .find(|(symbol, _)| *symbol == token)
        .map(|(_, codes)| *codes)
}

fn negative(input: &str, prefix: &str, suffix: &str) -> Result<bool, MoneyError> {
    let opening = prefix.contains('(');
    let closing = suffix.contains(')');
    if opening != closing || prefix.contains(')') || suffix.contains('(') {
        return Err(InvalidAmount::unparsable(input, "unbalanced parentheses"));
    }
    let signs = format!("{prefix}{suffix}");
    let minus = signs.matches('-').count();
    let plus = signs.matches('+').count();
    if minus > 1 || (minus == 1 && opening) || plus > 1 || (minus == 1 && plus > 0) {
        return Err(InvalidAmount::unparsable(input, "more than one sign"));
    }
    Ok(minus == 1 || opening)
}

fn token(input: &str, prefix: &str, suffix: &str) -> Result<String, MoneyError> {
    let strip = |part: &str| php_trim(&part.replace(['(', ')', '-', '+'], "")).to_owned();
    let (prefix, suffix) = (strip(prefix), strip(suffix));
    if !prefix.is_empty() && !suffix.is_empty() {
        return Err(InvalidAmount::unparsable(input, "a currency on both sides"));
    }
    Ok(format!("{prefix}{suffix}"))
}

fn ungroup(
    input: &str,
    integer: &str,
    grouping: &[String],
    primary: usize,
    secondary: usize,
) -> Result<String, MoneyError> {
    if all_digits(integer) {
        return Ok(integer.to_owned());
    }
    let used: Vec<&String> = grouping
        .iter()
        .filter(|separator| integer.contains(separator.as_str()))
        .collect();
    let [separator] = used.as_slice() else {
        return Err(InvalidAmount::unparsable(input, "unexpected characters in the number"));
    };
    let mut groups: Vec<&str> = integer.split(separator.as_str()).collect();
    let last = groups.pop().unwrap_or_default();
    let secondary = if secondary > 0 { secondary } else { primary };
    let mut valid = last.len() == primary && all_digits(last);
    for (index, group) in groups.iter().enumerate() {
        let size = group.len();
        valid = valid
            && all_digits(group)
            && if index == 0 {
                (1..=secondary).contains(&size)
            } else {
                size == secondary
            };
    }
    if !valid {
        return Err(InvalidAmount::unparsable(input, "misplaced grouping separators"));
    }
    groups.push(last);
    Ok(groups.concat())
}

fn all_digits(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit())
}

/// `[A-Za-z][A-Za-z0-9]{1,9}`.
fn is_code_like(token: &str) -> bool {
    let bytes = token.as_bytes();
    (2..=10).contains(&bytes.len())
        && bytes.first().is_some_and(u8::is_ascii_alphabetic)
        && bytes.iter().all(u8::is_ascii_alphanumeric)
}

fn normalize(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for character in value.chars() {
        match NORMALIZE.iter().find(|(from, _)| *from == character) {
            Some((_, to)) => out.push_str(to),
            None => out.push(character),
        }
    }
    out
}

/// PHP's `trim()`: spaces, tabs, newlines, NUL and vertical tabs only.
fn php_trim(value: &str) -> &str {
    value.trim_matches([' ', '\t', '\n', '\r', '\0', '\u{b}'])
}
