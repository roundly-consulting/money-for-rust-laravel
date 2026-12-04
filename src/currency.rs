use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use num_bigint::BigInt;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::error::{InvalidConfiguration, InvalidCurrency, MoneyError};
use crate::math;

/// The largest exponent an ISO currency may have.
pub const MAX_ISO_EXPONENT: u32 = 4;

/// The largest exponent a custom currency may have.
pub const MAX_CUSTOM_EXPONENT: u32 = 18;

/// A currency: its code, the exponent (minor-unit digits), name, symbol and ISO numeric code.
///
/// Two currencies are equal when their code **and** exponent match, so an amount can never be
/// read with the wrong number of decimals. ISO currencies are constants in [`iso`](crate::iso)
/// (`iso::EUR`); custom ones come from [`Currency::custom`]. Cloning is cheap.
///
/// It serializes as its code (`"EUR"`), and deserializes through the registry.
#[derive(Clone)]
pub struct Currency(Repr);

#[derive(Clone)]
enum Repr {
    Iso(&'static IsoRow),
    Custom(Arc<CustomCurrency>),
}

/// One row of the bundled ISO 4217 table.
#[doc(hidden)]
#[derive(Debug)]
pub struct IsoRow {
    pub code: &'static str,
    pub numeric: u16,
    pub exponent: u32,
    pub name: &'static str,
    pub symbol: Option<&'static str>,
}

#[derive(Debug)]
struct CustomCurrency {
    code: String,
    exponent: u32,
    name: String,
    symbol: Option<String>,
}

impl Currency {
    #[doc(hidden)]
    pub const fn iso_row(row: &'static IsoRow) -> Self {
        Self(Repr::Iso(row))
    }

    /// The registered currency with `code` (case-insensitive): an ISO currency, or a custom one
    /// registered on the [`CurrencyRegistry`](crate::CurrencyRegistry).
    ///
    /// Outside a running application only the ISO table is available.
    pub fn of(code: &str) -> Result<Self, MoneyError> {
        crate::currencies().get(code)
    }

    /// A custom (non-ISO) currency: a code of 2–10 characters (an upper-case letter, then
    /// upper-case letters or digits; lower case is upper-cased), an exponent of 0–18, and an
    /// optional name (the code when `None`) and symbol (1–8 characters).
    ///
    /// ```
    /// use money_for_rust_laravel::Currency;
    ///
    /// let points = Currency::custom("PTS", 0, Some("Loyalty points"), Some("pts"))?;
    /// assert_eq!(points.display_symbol(), "pts");
    /// # Ok::<(), money_for_rust_laravel::MoneyError>(())
    /// ```
    pub fn custom(code: &str, exponent: u32, name: Option<&str>, symbol: Option<&str>) -> Result<Self, MoneyError> {
        let code = normalize_code(code);
        if !is_custom_code(&code) {
            return Err(InvalidCurrency::Code { code, iso: false }.into());
        }
        if exponent > MAX_CUSTOM_EXPONENT {
            return Err(InvalidCurrency::Exponent {
                code,
                exponent: i64::from(exponent),
                max: MAX_CUSTOM_EXPONENT,
            }
            .into());
        }
        let name = name.map_or_else(|| code.clone(), |name| name.trim_matches(PHP_TRIM).to_owned());
        if name.is_empty() {
            return Err(InvalidCurrency::Name { code }.into());
        }
        if let Some(symbol) = symbol
            && (symbol.is_empty() || symbol.chars().count() > 8)
        {
            return Err(InvalidCurrency::Symbol {
                code,
                symbol: symbol.to_owned(),
            }
            .into());
        }
        Ok(Self(Repr::Custom(Arc::new(CustomCurrency {
            code,
            exponent,
            name,
            symbol: symbol.map(str::to_owned),
        }))))
    }

    /// The code: `EUR`, `PTS`.
    pub fn code(&self) -> &str {
        match &self.0 {
            Repr::Iso(row) => row.code,
            Repr::Custom(custom) => &custom.code,
        }
    }

    /// The number of minor-unit digits: 2 for EUR, 0 for JPY, 3 for BHD.
    pub fn exponent(&self) -> u32 {
        match &self.0 {
            Repr::Iso(row) => row.exponent,
            Repr::Custom(custom) => custom.exponent,
        }
    }

    /// The name: `Euro`.
    pub fn name(&self) -> &str {
        match &self.0 {
            Repr::Iso(row) => row.name,
            Repr::Custom(custom) => &custom.name,
        }
    }

    /// The symbol, when the currency has one: `€`; `None` where CLDR `en` writes the code.
    pub fn symbol(&self) -> Option<&str> {
        match &self.0 {
            Repr::Iso(row) => row.symbol,
            Repr::Custom(custom) => custom.symbol.as_deref(),
        }
    }

    /// The ISO numeric code (`978` for EUR); `None` for custom currencies.
    pub fn numeric_code(&self) -> Option<u16> {
        match &self.0 {
            Repr::Iso(row) => Some(row.numeric),
            Repr::Custom(_) => None,
        }
    }

    /// Whether this is an ISO 4217 currency.
    pub fn is_iso(&self) -> bool {
        matches!(self.0, Repr::Iso(_))
    }

    /// The symbol, or the code when there is none.
    pub fn display_symbol(&self) -> &str {
        self.symbol().unwrap_or_else(|| self.code())
    }

    /// The numeric code zero-padded to three digits (`"008"`); `None` for custom currencies.
    pub fn numeric_code_string(&self) -> Option<String> {
        self.numeric_code().map(|numeric| format!("{numeric:03}"))
    }

    /// Minor units per major unit: `10^exponent`.
    pub fn minor_per_major(&self) -> BigInt {
        math::pow10(self.exponent())
    }

    /// The largest major amount a `decimal(precision, 0)` money column holds in this currency
    /// (`precision` 19–65): `9999999999999999999999999999999999.99` for EUR at 36.
    pub fn max_major_amount(&self, precision: u32) -> Result<String, MoneyError> {
        if !(19..=65).contains(&precision) {
            return Err(InvalidConfiguration::Precision {
                precision: i64::from(precision),
            }
            .into());
        }
        let nines = BigInt::parse_bytes("9".repeat(precision as usize).as_bytes(), 10).unwrap_or_default();
        Ok(math::to_decimal(&nines, self.exponent(), false))
    }
}

/// `[A-Z][A-Z0-9]{1,9}`.
pub(crate) fn is_custom_code(code: &str) -> bool {
    let bytes = code.as_bytes();
    (2..=10).contains(&bytes.len())
        && bytes[0].is_ascii_uppercase()
        && bytes[1..]
            .iter()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
}

impl PartialEq for Currency {
    fn eq(&self, other: &Self) -> bool {
        self.code() == other.code() && self.exponent() == other.exponent()
    }
}

impl Eq for Currency {}

impl Hash for Currency {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.code().hash(state);
        self.exponent().hash(state);
    }
}

impl fmt::Debug for Currency {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Currency")
            .field("code", &self.code())
            .field("exponent", &self.exponent())
            .field("iso", &self.is_iso())
            .finish()
    }
}

impl fmt::Display for Currency {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.code())
    }
}

impl Serialize for Currency {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.code())
    }
}

impl<'de> Deserialize<'de> for Currency {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let code = String::deserialize(deserializer)?;
        Self::of(&code).map_err(serde::de::Error::custom)
    }
}

/// Anything that names a currency: a [`Currency`], or a code looked up in the registry.
pub trait IntoCurrency {
    /// The currency.
    fn into_currency(self) -> Result<Currency, MoneyError>;
}

impl IntoCurrency for Currency {
    fn into_currency(self) -> Result<Currency, MoneyError> {
        Ok(self)
    }
}

impl IntoCurrency for &Currency {
    fn into_currency(self) -> Result<Currency, MoneyError> {
        Ok(self.clone())
    }
}

impl IntoCurrency for &str {
    fn into_currency(self) -> Result<Currency, MoneyError> {
        Currency::of(self)
    }
}

impl IntoCurrency for String {
    fn into_currency(self) -> Result<Currency, MoneyError> {
        Currency::of(&self)
    }
}

impl IntoCurrency for &String {
    fn into_currency(self) -> Result<Currency, MoneyError> {
        Currency::of(self)
    }
}

/// The characters PHP's `trim()` strips: ASCII whitespace and NUL, nothing else.
pub(crate) const PHP_TRIM: &[char] = &[' ', '\t', '\n', '\r', '\0', '\u{b}'];

/// A currency code as PHP's `strtoupper(trim($code))` normalises it: only ASCII whitespace is
/// trimmed and only ASCII letters change case, so `ſek` never becomes `SEK`.
pub(crate) fn normalize_code(code: &str) -> String {
    code.trim_matches(PHP_TRIM).to_ascii_uppercase()
}
