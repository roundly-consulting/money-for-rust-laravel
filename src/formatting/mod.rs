//! Formatting: the locale formatter (hand-written CLDR rules for `en` and `sk`, pinned by PHP
//! `NumberFormatter` goldens) and the pattern-based decimal formatter.

mod symbols;

use icu_properties::CodePointMapData;
use icu_properties::props::{GeneralCategory, GeneralCategoryGroup};

use crate::error::{InvalidConfiguration, MoneyError};
use crate::{CurrencyDisplay, FormatterDriver, Money, MoneyConfig, RoundingMode, math, money};

/// How [`Money::format_with`] renders an amount.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatOptions {
    /// Symbol, code or no currency.
    pub display: CurrencyDisplay,
    /// The fraction digits; `None` is the currency's exponent.
    pub fraction_digits: Option<u32>,
    /// Drops an all-zero fraction (`10.00` → `10`, `10.50` stays).
    pub trim_trailing_zeros: bool,
    /// Groups thousands.
    pub grouping: bool,
    /// How dropped digits round; `None` is `MONEY_ROUNDING`.
    pub rounding: Option<RoundingMode>,
}

impl Default for FormatOptions {
    fn default() -> Self {
        Self::new()
    }
}

impl FormatOptions {
    /// The defaults: symbol, the currency's digits, grouping on.
    pub fn new() -> Self {
        Self {
            display: CurrencyDisplay::Symbol,
            fraction_digits: None,
            trim_trailing_zeros: false,
            grouping: true,
            rounding: None,
        }
    }

    /// The defaults, showing the code: `EUR 10.50`.
    pub fn code() -> Self {
        Self::new().display(CurrencyDisplay::Code)
    }

    /// The defaults, without a currency: `10.50`.
    pub fn none() -> Self {
        Self::new().display(CurrencyDisplay::None)
    }

    /// The defaults, dropping an all-zero fraction: `€10`.
    pub fn whole() -> Self {
        Self::new().trim_trailing_zeros(true)
    }

    /// With another currency display.
    #[must_use]
    pub fn display(mut self, display: CurrencyDisplay) -> Self {
        self.display = display;
        self
    }

    /// With exactly `digits` fraction digits (0–36).
    #[must_use]
    pub fn fraction_digits(mut self, digits: u32) -> Self {
        self.fraction_digits = Some(digits);
        self
    }

    /// Dropping an all-zero fraction, or not.
    #[must_use]
    pub fn trim_trailing_zeros(mut self, trim: bool) -> Self {
        self.trim_trailing_zeros = trim;
        self
    }

    /// Grouping thousands, or not.
    #[must_use]
    pub fn grouping(mut self, grouping: bool) -> Self {
        self.grouping = grouping;
        self
    }

    /// Rounding dropped digits with `rounding`.
    #[must_use]
    pub fn rounding(mut self, rounding: RoundingMode) -> Self {
        self.rounding = Some(rounding);
        self
    }
}

/// Renders an amount for people.
pub trait MoneyFormatter: Send + Sync {
    /// `money` in `locale` (`None`: `MONEY_LOCALE`, else the current locale) with `options`
    /// (`None`: the configured display).
    fn format(
        &self,
        money: &Money,
        locale: Option<&str>,
        options: Option<&FormatOptions>,
    ) -> Result<String, MoneyError>;
}

/// The locale formatter: CLDR patterns, symbols, grouping and currency spacing for `en`
/// (`en_US`) and `sk` (`sk_SK`), digit-exact at any size.
///
/// Other locales render like the PHP twin without `ext-intl`: through the
/// [`DecimalMoneyFormatter`].
#[derive(Debug, Clone, Default)]
pub struct LocaleMoneyFormatter {
    config: MoneyConfig,
}

/// The pattern formatter: `money.formatting.fallback` (`{sign}{amount} {code}`).
#[derive(Debug, Clone, Default)]
pub struct DecimalMoneyFormatter {
    config: MoneyConfig,
}

impl LocaleMoneyFormatter {
    /// The formatter with `config`'s defaults and fallback.
    pub fn new(config: MoneyConfig) -> Self {
        Self { config }
    }
}

impl DecimalMoneyFormatter {
    /// The formatter with `config`'s pattern and separators.
    pub fn new(config: MoneyConfig) -> Self {
        Self { config }
    }
}

/// The shipped CLDR locales.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Cldr {
    En,
    Sk,
}

impl Cldr {
    /// `en`, `en_US`/`en-US`, `sk`, `sk_SK`/`sk-SK` (any case); `None` for any other locale.
    pub(crate) fn of(locale: &str) -> Option<Self> {
        let normalized = locale.replace('-', "_").to_ascii_lowercase();
        match normalized.as_str() {
            "en" | "en_us" => Some(Self::En),
            "sk" | "sk_sk" => Some(Self::Sk),
            _ => None,
        }
    }

    pub(crate) fn decimal_separator(self) -> &'static str {
        match self {
            Self::En => ".",
            Self::Sk => ",",
        }
    }

    pub(crate) fn grouping_separator(self) -> &'static str {
        match self {
            Self::En => ",",
            Self::Sk => "\u{a0}",
        }
    }

    /// The locale's symbol for an ISO currency.
    pub(crate) fn symbol(self, code: &str) -> &str {
        let table: &[(&str, &str)] = match self {
            Self::En => &symbols::EN,
            Self::Sk => &symbols::SK,
        };
        table
            .binary_search_by(|(candidate, _)| (*candidate).cmp(code))
            .ok()
            .and_then(|index| table.get(index))
            .map_or(code, |(_, symbol)| *symbol)
    }
}

impl MoneyFormatter for LocaleMoneyFormatter {
    fn format(
        &self,
        money: &Money,
        locale: Option<&str>,
        options: Option<&FormatOptions>,
    ) -> Result<String, MoneyError> {
        let locale = resolve_locale(locale, &self.config)?;
        let Some(cldr) = Cldr::of(&locale) else {
            return DecimalMoneyFormatter::new(self.config.clone()).format(money, Some(&locale), options);
        };
        let options = options
            .copied()
            .unwrap_or_else(|| FormatOptions::new().display(self.config.display));
        let decimal = amount_digits(money, &options, &self.config)?;
        let (negative, integer, fraction) = split(&decimal);
        let mut number = if options.grouping {
            group(integer, cldr.grouping_separator(), 3, 0)
        } else {
            integer.to_owned()
        };
        if let Some(fraction) = fraction {
            number.push_str(cldr.decimal_separator());
            number.push_str(fraction);
        }
        let sign = if negative { "-" } else { "" };
        let currency = money.currency();
        let symbol = match options.display {
            CurrencyDisplay::None => return Ok(format!("{sign}{number}")),
            CurrencyDisplay::Code => currency.code(),
            CurrencyDisplay::Symbol if currency.is_iso() => cldr.symbol(currency.code()),
            CurrencyDisplay::Symbol => currency.display_symbol(),
        };
        Ok(match cldr {
            // `¤#,##0.00`, with CLDR's currency spacing: a symbol ending in anything but a
            // symbol or separator is kept apart from the digits by a no-break space.
            Cldr::En => {
                let spacing = symbol.chars().last().is_some_and(needs_spacing);
                format!("{sign}{symbol}{}{number}", if spacing { "\u{a0}" } else { "" })
            }
            // `#,##0.00 ¤`: the pattern already separates the symbol.
            Cldr::Sk => format!("{sign}{number}\u{a0}{symbol}"),
        })
    }
}

impl MoneyFormatter for DecimalMoneyFormatter {
    fn format(
        &self,
        money: &Money,
        locale: Option<&str>,
        options: Option<&FormatOptions>,
    ) -> Result<String, MoneyError> {
        resolve_locale(locale, &self.config)?;
        let options = options
            .copied()
            .unwrap_or_else(|| FormatOptions::new().display(self.config.display));
        let decimal = amount_digits(money, &options, &self.config)?;
        let (negative, integer, fraction) = split(&decimal);
        let mut amount = if options.grouping {
            group(integer, &self.config.thousands_separator, 3, 0)
        } else {
            integer.to_owned()
        };
        if let Some(fraction) = fraction {
            amount.push_str(&self.config.decimal_separator);
            amount.push_str(fraction);
        }
        let currency = money.currency();
        let (code, symbol) = match options.display {
            CurrencyDisplay::Symbol => (currency.code(), currency.display_symbol()),
            CurrencyDisplay::Code => (currency.code(), currency.code()),
            CurrencyDisplay::None => ("", ""),
        };
        let rendered = replace_placeholders(
            &self.config.fallback_pattern,
            &[
                ("{sign}", if negative { "-" } else { "" }),
                ("{amount}", &amount),
                ("{code}", code),
                ("{symbol}", symbol),
            ],
        );
        Ok(rendered.trim_matches(PHP_TRIM).to_owned())
    }
}

/// The characters PHP's `trim()` strips.
const PHP_TRIM: &[char] = &[' ', '\t', '\n', '\r', '\0', '\u{b}'];

/// `strtr` with several pairs: one left-to-right pass, longest match first.
fn replace_placeholders(pattern: &str, pairs: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(pattern.len() + 16);
    let mut rest = pattern;
    'outer: while !rest.is_empty() {
        for (from, to) in pairs {
            if let Some(after) = rest.strip_prefix(from) {
                out.push_str(to);
                rest = after;
                continue 'outer;
            }
        }
        let mut chars = rest.chars();
        if let Some(character) = chars.next() {
            out.push(character);
        }
        rest = chars.as_str();
    }
    out
}

/// Whether CLDR's currency spacing separates a symbol ending in `last` from the digits:
/// `[[:^S:]&[:^Z:]]`.
fn needs_spacing(last: char) -> bool {
    let category = CodePointMapData::<GeneralCategory>::new().get(last);
    !GeneralCategoryGroup::Symbol.contains(category) && !GeneralCategoryGroup::Separator.contains(category)
}

/// The locale to format in: the argument, else `MONEY_LOCALE`, else the current locale;
/// refused unless it looks like a locale (`Locales::resolve`).
pub(crate) fn resolve_locale(locale: Option<&str>, config: &MoneyConfig) -> Result<String, MoneyError> {
    let locale = match locale {
        Some(locale) => locale.to_owned(),
        None => config
            .locale
            .clone()
            .filter(|locale| !locale.trim().is_empty())
            .unwrap_or_else(package_toolkit_for_rust_laravel::locale::current),
    };
    if !is_locale(&locale) {
        return Err(InvalidConfiguration::Locale { locale }.into());
    }
    Ok(locale)
}

/// `[A-Za-z]{2,3}([_-][A-Za-z0-9]{2,8})*`.
fn is_locale(locale: &str) -> bool {
    let mut parts = locale.split(['_', '-']);
    let language = parts.next().unwrap_or_default();
    (2..=3).contains(&language.len())
        && language.bytes().all(|byte| byte.is_ascii_alphabetic())
        && parts.all(|part| (2..=8).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_alphanumeric()))
}

/// The amount at the options' digits, rounded once (`AmountDigits::resolve`).
pub(crate) fn amount_digits(
    money: &Money,
    options: &FormatOptions,
    config: &MoneyConfig,
) -> Result<String, MoneyError> {
    let digits = options
        .fraction_digits
        .unwrap_or_else(|| money.currency().exponent())
        .min(math::MAX_SCALE);
    let rounding = options.rounding.unwrap_or(config.rounding);
    let scaled = money::rescale(money.minor_units(), money.currency().exponent(), digits, rounding)?;
    let decimal = math::to_decimal(&scaled, digits, false);
    if options.trim_trailing_zeros && digits > 0 {
        let zeros = format!(".{}", "0".repeat(digits as usize));
        if let Some(trimmed) = decimal.strip_suffix(&zeros) {
            return Ok(trimmed.to_owned());
        }
    }
    Ok(decimal)
}

/// `-1234.50` → `(true, "1234", Some("50"))`.
fn split(decimal: &str) -> (bool, &str, Option<&str>) {
    let (negative, unsigned) = match decimal.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, decimal),
    };
    match unsigned.split_once('.') {
        Some((integer, fraction)) => (negative, integer, Some(fraction)),
        None => (negative, unsigned, None),
    }
}

/// Groups `digits` from the right (`AmountDigits::group`).
pub(crate) fn group(digits: &str, separator: &str, primary: usize, secondary: usize) -> String {
    if primary < 1 || digits.len() <= primary {
        return digits.to_owned();
    }
    let secondary = if secondary > 0 { secondary } else { primary };
    let (mut rest, last) = digits.split_at(digits.len() - primary);
    let mut groups = vec![last];
    while rest.len() > secondary {
        let (head, tail) = rest.split_at(rest.len() - secondary);
        groups.push(tail);
        rest = head;
    }
    groups.push(rest);
    groups.reverse();
    groups.join(separator)
}

/// The formatter `MONEY_FORMATTER` selects.
pub fn formatter(config: &MoneyConfig) -> Box<dyn MoneyFormatter> {
    match config.formatter {
        FormatterDriver::Auto | FormatterDriver::Intl => Box::new(LocaleMoneyFormatter::new(config.clone())),
        FormatterDriver::Decimal => Box::new(DecimalMoneyFormatter::new(config.clone())),
    }
}

impl Money {
    /// The amount for people, in the configured locale: `€10.50`, `10,50 €`.
    pub fn format(&self) -> Result<String, MoneyError> {
        self.format_with(None, None)
    }

    /// The amount in `locale`: `"en"`, `"sk"`.
    pub fn format_in(&self, locale: &str) -> Result<String, MoneyError> {
        self.format_with(Some(locale), None)
    }

    /// The amount in `locale` (`None`: configured) with `options` (`None`: configured display).
    pub fn format_with(&self, locale: Option<&str>, options: Option<&FormatOptions>) -> Result<String, MoneyError> {
        let config = MoneyConfig::current();
        formatter(&config).format(self, locale, options)
    }
}
