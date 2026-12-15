use std::cmp::Ordering;
use std::fmt;

use num_bigint::BigInt;
use num_integer::Integer;
use num_traits::{Signed, Zero};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::amount::{Amount, Factor, Minor};
use crate::currency::IntoCurrency;
use crate::error::{CurrencyMismatch, InvalidAllocation, InvalidAmount, MoneyError};
use crate::math::{self, Decimal};
use crate::{Currency, Percentage, Ratio, RoundingMode};

/// An exact amount of money: an integer number of minor units (cents) in a [`Currency`].
///
/// Amounts hold up to 65 significant digits, every lossy operation rounds exactly once with
/// an explicit [`RoundingMode`] (half away from zero unless you pass another), and amounts in
/// different currencies never mix: combining them is a [`MoneyError::CurrencyMismatch`].
///
/// ```
/// use money_for_rust_laravel::{Money, RoundingMode, iso};
///
/// let price = Money::of_major("19.99", iso::EUR)?;
/// let total = price.multiply(3, RoundingMode::HalfAwayFromZero)?.add(&Money::of_minor(500, iso::EUR)?)?;
///
/// assert_eq!(total.to_string(), "64.97 EUR");
/// assert_eq!(total.minor(), "6497");
/// # Ok::<(), money_for_rust_laravel::MoneyError>(())
/// ```
///
/// It serializes as `{"minor": "6497", "decimal": "64.97", "currency": "EUR"}` (`minor` is a
/// string, exact at any size).
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Money {
    minor: BigInt,
    currency: Currency,
}

impl Money {
    /// The most significant digits of minor units an amount may have.
    pub const MAX_DIGITS: usize = math::MAX_DIGITS;

    /// The most parts [`split`](Self::split) makes.
    pub const MAX_SPLIT: usize = 10_000;

    /// `minor` minor units of `currency`: `Money::of_minor(1050, iso::EUR)` is 10.50 EUR.
    pub fn of_minor(minor: impl Into<Minor>, currency: impl IntoCurrency) -> Result<Self, MoneyError> {
        let currency = currency.into_currency()?;
        Ok(Self {
            minor: minor.into().integer()?,
            currency,
        })
    }

    /// A major (decimal) amount: `Money::of_major("10.50", iso::EUR)`. More fraction digits
    /// than the currency has are an error; [`of_major_rounded`](Self::of_major_rounded) rounds.
    pub fn of_major(amount: impl Into<Amount>, currency: impl IntoCurrency) -> Result<Self, MoneyError> {
        Self::major(&amount.into(), currency.into_currency()?, None)
    }

    /// A major amount, rounded to the currency's exponent with `rounding`.
    pub fn of_major_rounded(
        amount: impl Into<Amount>,
        currency: impl IntoCurrency,
        rounding: RoundingMode,
    ) -> Result<Self, MoneyError> {
        Self::major(&amount.into(), currency.into_currency()?, Some(rounding))
    }

    fn major(amount: &Amount, currency: Currency, rounding: Option<RoundingMode>) -> Result<Self, MoneyError> {
        let minor = amount.decimal()?.to_scaled(currency.exponent(), rounding)?;
        Ok(Self {
            minor: math::capped(minor, "ofMajor")?,
            currency,
        })
    }

    /// An integer `value` at `scale` decimal places (`Money::of_scaled(1234567, 3, iso::EUR)` is
    /// 1234.567 EUR, which needs rounding); `rounding` is required when precision is lost.
    pub fn of_scaled(
        value: impl Into<Minor>,
        scale: u32,
        currency: impl IntoCurrency,
        rounding: Option<RoundingMode>,
    ) -> Result<Self, MoneyError> {
        let currency = currency.into_currency()?;
        let value = value.into().integer()?;
        let scale = math::check_scale(i64::from(scale))?;
        let exponent = currency.exponent();
        if scale > exponent && rounding.is_none() {
            let (_, remainder) = value.div_rem(&math::pow10(scale - exponent));
            if !remainder.is_zero() {
                return Err(MoneyError::rounding_necessary(
                    math::to_decimal(&value, scale, false),
                    exponent,
                ));
            }
        }
        let minor = rescale(&value, scale, exponent, rounding.unwrap_or_default())?;
        Ok(Self { minor, currency })
    }

    /// Zero in `currency`.
    pub fn zero(currency: impl IntoCurrency) -> Result<Self, MoneyError> {
        Ok(Self {
            minor: BigInt::zero(),
            currency: currency.into_currency()?,
        })
    }

    /// Parses localized input (`"1 234,50 €"`, `"$5"`, `"(12.00)"`): see
    /// [`MoneyParser`](crate::MoneyParser). The locale defaults to the configured one.
    pub fn parse(input: &str, currency: Option<&Currency>, locale: Option<&str>) -> Result<Self, MoneyError> {
        crate::MoneyParser::from_config().parse(input, currency, locale)
    }

    pub(crate) fn with(&self, minor: BigInt) -> Self {
        Self {
            minor,
            currency: self.currency.clone(),
        }
    }

    // ── accessors ───────────────────────────────────────────────────────────

    /// The minor units as canonical text: `"1050"`, `"-5"`.
    pub fn minor(&self) -> String {
        self.minor.to_string()
    }

    /// The minor units.
    pub fn minor_units(&self) -> &BigInt {
        &self.minor
    }

    /// The minor units as `i64`; fails beyond its range.
    pub fn minor_i64(&self) -> Result<i64, MoneyError> {
        math::to_i64(&self.minor)
    }

    /// Whether the minor units fit `i64`.
    pub fn fits_i64(&self) -> bool {
        i64::try_from(&self.minor).is_ok()
    }

    /// The number of significant digits of the minor units.
    pub fn digits(&self) -> usize {
        math::digits(&self.minor)
    }

    /// The currency.
    pub fn currency(&self) -> &Currency {
        &self.currency
    }

    /// The major amount with every exponent digit: `"10.50"`.
    pub fn to_decimal(&self) -> String {
        math::to_decimal(&self.minor, self.currency.exponent(), false)
    }

    /// The major amount without trailing fraction zeros: `"10.5"`, `"10"`.
    pub fn to_decimal_trimmed(&self) -> String {
        math::to_decimal(&self.minor, self.currency.exponent(), true)
    }

    /// The amount as an integer at `scale` decimal places, rounded when the scale is coarser.
    pub fn to_scaled(&self, scale: u32, rounding: RoundingMode) -> Result<BigInt, MoneyError> {
        let scale = math::check_scale(i64::from(scale))?;
        rescale(&self.minor, self.currency.exponent(), scale, rounding)
    }

    // ── arithmetic ──────────────────────────────────────────────────────────

    /// `self + other`.
    pub fn add(&self, other: &Self) -> Result<Self, MoneyError> {
        self.add_all([other])
    }

    /// `self + others…`.
    pub fn add_all<'a>(&self, others: impl IntoIterator<Item = &'a Self>) -> Result<Self, MoneyError> {
        let mut minor = self.minor.clone();
        for other in others {
            self.assert_same_currency(other)?;
            minor += &other.minor;
        }
        Ok(self.with(math::capped(minor, "add")?))
    }

    /// `self − other`.
    pub fn subtract(&self, other: &Self) -> Result<Self, MoneyError> {
        self.subtract_all([other])
    }

    /// `self − others…`.
    pub fn subtract_all<'a>(&self, others: impl IntoIterator<Item = &'a Self>) -> Result<Self, MoneyError> {
        let mut minor = self.minor.clone();
        for other in others {
            self.assert_same_currency(other)?;
            minor -= &other.minor;
        }
        Ok(self.with(math::capped(minor, "subtract")?))
    }

    /// `self × factor` (an integer, a decimal string or a [`Ratio`]), rounded once.
    pub fn multiply(&self, factor: impl Into<Factor>, rounding: RoundingMode) -> Result<Self, MoneyError> {
        let (numerator, denominator) = factor.into().fraction()?;
        Ok(self.with(scale(&self.minor, &numerator, &denominator, rounding, "multiply")?))
    }

    /// `self ÷ divisor`, rounded once.
    pub fn divide(&self, divisor: impl Into<Factor>, rounding: RoundingMode) -> Result<Self, MoneyError> {
        let (numerator, denominator) = divisor.into().fraction()?;
        if numerator.is_zero() {
            return Err(MoneyError::DivisionByZero);
        }
        Ok(self.with(scale(&self.minor, &denominator, &numerator, rounding, "divide")?))
    }

    /// `percent` % of the amount (`"8.5"`, `19` or a [`Percentage`]), rounded once.
    pub fn percentage(&self, percent: impl Into<PercentArg>, rounding: RoundingMode) -> Result<Self, MoneyError> {
        let percent = percent.into().resolve()?;
        let decimal = percent.decimal();
        // minor × P / (100 × 10^scale): the decimal percent as one fraction.
        Ok(self.with(scale(
            &self.minor,
            &decimal.unscaled,
            &math::pow10(2 + decimal.scale),
            rounding,
            "percentage",
        )?))
    }

    /// The nearest multiple of `increment` minor units (`5` rounds CHF to 0.05).
    pub fn round_to(&self, increment: impl Into<Minor>, rounding: RoundingMode) -> Result<Self, MoneyError> {
        let increment = increment.into().integer()?;
        if !increment.is_positive() {
            return Err(InvalidAmount::Increment {
                increment: increment.to_string(),
            }
            .into());
        }
        let units = math::divide(&self.minor, &increment, rounding)?;
        Ok(self.with(math::capped(units * increment, "roundTo")?))
    }

    /// `−self`.
    #[must_use]
    pub fn negate(&self) -> Self {
        self.with(-&self.minor)
    }

    /// `|self|`.
    #[must_use]
    pub fn abs(&self) -> Self {
        self.with(self.minor.abs())
    }

    /// Splits the amount by `ratios` (integers or decimal strings) with the largest-remainder
    /// method: the parts always sum to the amount, leftover units go to the largest remainders
    /// (the earlier part on a tie), and a negative amount splits like its magnitude.
    pub fn allocate<I>(&self, ratios: I) -> Result<Vec<Self>, MoneyError>
    where
        I: IntoIterator,
        I::Item: Into<Amount>,
    {
        let weights = weights(ratios)?;
        let total: BigInt = weights.iter().sum();
        if total.is_zero() {
            return Err(InvalidAllocation::ZeroTotal.into());
        }
        let magnitude = self.minor.abs();
        let mut shares = Vec::with_capacity(weights.len());
        let mut remainders = Vec::with_capacity(weights.len());
        let mut allocated = BigInt::zero();
        for weight in &weights {
            let (share, remainder) = (&magnitude * weight).div_rem(&total);
            allocated += &share;
            shares.push(share);
            remainders.push(remainder);
        }
        let leftover = usize::try_from(&(&magnitude - &allocated)).unwrap_or(0);
        let mut order: Vec<usize> = (0..weights.len()).collect();
        order.sort_by(|a, b| remainders[*b].cmp(&remainders[*a]).then(a.cmp(b)));
        for index in order.into_iter().take(leftover) {
            shares[index] += 1u8;
        }
        let negative = self.minor.is_negative();
        Ok(shares
            .into_iter()
            .map(|share| self.with(if negative { -share } else { share }))
            .collect())
    }

    /// Splits the amount into `parts` (1–10 000) as equal as possible; earlier parts get the
    /// leftover units.
    pub fn split(&self, parts: usize) -> Result<Vec<Self>, MoneyError> {
        if !(1..=Self::MAX_SPLIT).contains(&parts) {
            return Err(InvalidAllocation::Parts {
                parts: i64::try_from(parts).unwrap_or(i64::MAX),
                max: Self::MAX_SPLIT,
            }
            .into());
        }
        self.allocate(std::iter::repeat_n(1, parts))
    }

    /// `self / other` as an exact ratio.
    pub fn ratio_to(&self, other: &Self) -> Result<Ratio, MoneyError> {
        self.assert_same_currency(other)?;
        if other.minor.is_zero() {
            return Err(MoneyError::DivisionByZero);
        }
        Ratio::from_integers(self.minor.clone(), other.minor.clone())
    }

    // ── comparison ──────────────────────────────────────────────────────────

    /// Whether both amounts are in the same currency.
    pub fn is_same_currency(&self, other: &Self) -> bool {
        self.currency == other.currency
    }

    /// Compares two amounts in the same currency.
    pub fn compare(&self, other: &Self) -> Result<Ordering, MoneyError> {
        self.assert_same_currency(other)?;
        Ok(self.minor.cmp(&other.minor))
    }

    /// `self > other`.
    pub fn is_greater_than(&self, other: &Self) -> Result<bool, MoneyError> {
        Ok(self.compare(other)?.is_gt())
    }

    /// `self ≥ other`.
    pub fn is_greater_than_or_equal_to(&self, other: &Self) -> Result<bool, MoneyError> {
        Ok(self.compare(other)?.is_ge())
    }

    /// `self < other`.
    pub fn is_less_than(&self, other: &Self) -> Result<bool, MoneyError> {
        Ok(self.compare(other)?.is_lt())
    }

    /// `self ≤ other`.
    pub fn is_less_than_or_equal_to(&self, other: &Self) -> Result<bool, MoneyError> {
        Ok(self.compare(other)?.is_le())
    }

    /// Whether this is zero.
    pub fn is_zero(&self) -> bool {
        self.minor.is_zero()
    }

    /// Whether this is above zero.
    pub fn is_positive(&self) -> bool {
        self.minor.is_positive()
    }

    /// Whether this is below zero.
    pub fn is_negative(&self) -> bool {
        self.minor.is_negative()
    }

    // ── aggregates ──────────────────────────────────────────────────────────

    /// The sum; an empty input is zero in `currency_if_empty`, or an error without one.
    pub fn sum<'a>(
        monies: impl IntoIterator<Item = &'a Self>,
        currency_if_empty: Option<&Currency>,
    ) -> Result<Self, MoneyError> {
        let mut total: Option<Self> = None;
        for money in monies {
            total = Some(match total {
                None => money.clone(),
                Some(total) => total.add(money)?,
            });
        }
        match (total, currency_if_empty) {
            (Some(total), _) => Ok(total),
            (None, Some(currency)) => Self::zero(currency),
            (None, None) => Err(MoneyError::EmptyMoneyCollection { operation: "sum" }),
        }
    }

    /// The smallest amount (the first on a tie).
    pub fn min<'a>(monies: impl IntoIterator<Item = &'a Self>) -> Result<Self, MoneyError> {
        Self::extreme(monies, "min", Ordering::Less)
    }

    /// The largest amount (the first on a tie).
    pub fn max<'a>(monies: impl IntoIterator<Item = &'a Self>) -> Result<Self, MoneyError> {
        Self::extreme(monies, "max", Ordering::Greater)
    }

    fn extreme<'a>(
        monies: impl IntoIterator<Item = &'a Self>,
        operation: &'static str,
        wanted: Ordering,
    ) -> Result<Self, MoneyError> {
        let mut best: Option<&Self> = None;
        for money in monies {
            best = Some(match best {
                Some(best) if money.compare(best)? != wanted => best,
                _ => money,
            });
        }
        best.cloned().ok_or(MoneyError::EmptyMoneyCollection { operation })
    }

    /// The average, rounded once.
    pub fn average<'a>(monies: impl IntoIterator<Item = &'a Self>, rounding: RoundingMode) -> Result<Self, MoneyError> {
        let mut total: Option<Self> = None;
        let mut count = 0usize;
        for money in monies {
            total = Some(match total {
                None => money.clone(),
                Some(total) => total.add(money)?,
            });
            count += 1;
        }
        total
            .ok_or(MoneyError::EmptyMoneyCollection { operation: "average" })?
            .divide(count, rounding)
    }

    fn assert_same_currency(&self, other: &Self) -> Result<(), MoneyError> {
        if self.currency == other.currency {
            Ok(())
        } else {
            Err(CurrencyMismatch::between(&self.currency, &other.currency))
        }
    }

    /// The wire shape: `{"minor": "1050", "decimal": "10.50", "currency": "EUR"}`.
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "minor": self.minor(),
            "decimal": self.to_decimal(),
            "currency": self.currency.code(),
        })
    }

    /// Reads the wire shape back: `minor` and/or `decimal` (both must agree) and `currency`.
    /// `minor` may be a string or an integer; a float is refused, `decimal` must be a string.
    pub fn from_json(value: &serde_json::Value) -> Result<Self, MoneyError> {
        let currency = match value.get("currency") {
            Some(serde_json::Value::String(code)) => Currency::of(code)?,
            _ => return Err(InvalidAmount::MissingKey { key: "currency" }.into()),
        };
        let minor = match value.get("minor") {
            None | Some(serde_json::Value::Null) => None,
            Some(serde_json::Value::String(text)) => Some(Self::of_minor(text.as_str(), &currency)?),
            Some(serde_json::Value::Number(number)) => {
                let text = number.to_string();
                // PHP decodes anything beyond an i64 (a float, or an integer above PHP_INT_MAX)
                // to a float, which it refuses.
                if !number.is_i64() {
                    return Err(InvalidAmount::Float {
                        reason: "a JSON number above PHP_INT_MAX decoded to a float".to_owned(),
                    }
                    .into());
                }
                Some(Self::of_minor(text.as_str(), &currency)?)
            }
            Some(other) => {
                return Err(InvalidAmount::NotInteger {
                    value: json_type(other).to_owned(),
                }
                .into());
            }
        };
        let decimal = match value.get("decimal") {
            None | Some(serde_json::Value::Null) => None,
            Some(serde_json::Value::String(text)) => Some((text.clone(), Self::of_major(text.as_str(), &currency)?)),
            Some(other) => {
                return Err(InvalidAmount::NotDecimal {
                    value: json_type(other).to_owned(),
                }
                .into());
            }
        };
        match (minor, decimal) {
            (Some(minor), Some((text, decimal))) if minor != decimal => Err(InvalidAmount::Inconsistent {
                minor: minor.minor(),
                decimal: text,
            }
            .into()),
            (Some(minor), _) => Ok(minor),
            (None, Some((_, decimal))) => Ok(decimal),
            (None, None) => Err(InvalidAmount::MissingKey { key: "minor" }.into()),
        }
    }
}

/// PHP's `get_debug_type` for a JSON value.
fn json_type(value: &serde_json::Value) -> &'static str {
    match value {
        serde_json::Value::Null => "null",
        serde_json::Value::Bool(_) => "bool",
        serde_json::Value::Number(number) if number.is_f64() => "float",
        serde_json::Value::Number(_) => "int",
        serde_json::Value::String(_) => "string",
        serde_json::Value::Array(_) | serde_json::Value::Object(_) => "array",
    }
}

/// A percentage argument: a [`Percentage`] or a decimal.
#[derive(Debug, Clone)]
pub struct PercentArg(PercentRepr);

#[derive(Debug, Clone)]
enum PercentRepr {
    Percentage(Percentage),
    Amount(Amount),
}

impl PercentArg {
    pub(crate) fn resolve(self) -> Result<Percentage, MoneyError> {
        match self.0 {
            PercentRepr::Percentage(percentage) => Ok(percentage),
            PercentRepr::Amount(amount) => Percentage::of(amount),
        }
    }
}

impl From<Percentage> for PercentArg {
    fn from(value: Percentage) -> Self {
        Self(PercentRepr::Percentage(value))
    }
}

impl From<&Percentage> for PercentArg {
    fn from(value: &Percentage) -> Self {
        Self(PercentRepr::Percentage(value.clone()))
    }
}

macro_rules! percent_from {
    ($($type:ty),*) => {$(
        impl From<$type> for PercentArg {
            fn from(value: $type) -> Self {
                Self(PercentRepr::Amount(Amount::from(value)))
            }
        }
    )*};
}

percent_from!(i32, i64, u32, u64, &str, String, &String);

/// `minor` rescaled from one scale to another (`MinorUnits::rescale`).
pub(crate) fn rescale(minor: &BigInt, from: u32, to: u32, rounding: RoundingMode) -> Result<BigInt, MoneyError> {
    if to >= from {
        return math::capped(minor * math::pow10(to - from), "rescale");
    }
    math::divide(minor, &math::pow10(from - to), rounding)
}

/// `minor × numerator / denominator`, rounded once and capped.
fn scale(
    minor: &BigInt,
    numerator: &BigInt,
    denominator: &BigInt,
    rounding: RoundingMode,
    operation: &'static str,
) -> Result<BigInt, MoneyError> {
    math::capped(math::divide(&(minor * numerator), denominator, rounding)?, operation)
}

/// Allocation ratios as integers at their common scale.
fn weights<I>(ratios: I) -> Result<Vec<BigInt>, MoneyError>
where
    I: IntoIterator,
    I::Item: Into<Amount>,
{
    let decimals = ratios
        .into_iter()
        .map(|ratio| ratio.into().decimal())
        .collect::<Result<Vec<Decimal>, _>>()?;
    let Some(scale) = decimals.iter().map(|decimal| decimal.scale).max() else {
        return Err(InvalidAllocation::EmptyRatios.into());
    };
    decimals
        .iter()
        .map(|decimal| {
            if decimal.unscaled.is_negative() {
                return Err(InvalidAllocation::NegativeRatio {
                    ratio: decimal.to_canonical(),
                }
                .into());
            }
            decimal.to_scaled(scale, None)
        })
        .collect()
}

impl fmt::Debug for Money {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Money({self})")
    }
}

impl fmt::Display for Money {
    /// `"-0.50 EUR"`.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} {}", self.to_decimal(), self.currency.code())
    }
}

impl Serialize for Money {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.to_json().serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Money {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        Self::from_json(&value).map_err(D::Error::custom)
    }
}
