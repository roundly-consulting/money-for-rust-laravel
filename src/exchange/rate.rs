use laravel::time::civil::Date;

use crate::amount::Amount;
use crate::error::{CurrencyMismatch, InvalidExchangeRate, MoneyError};
use crate::{Currency, IntoCurrency, Money, Ratio, RoundingMode, math};

/// An exact exchange rate: one unit of `from` is `rate` units of `to`, on a calendar day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExchangeRate {
    from: Currency,
    to: Currency,
    rate: Ratio,
    date: Date,
    source: String,
}

impl ExchangeRate {
    /// A rate; it must be positive, and a currency only converts to itself at 1.
    pub fn new(
        from: Currency,
        to: Currency,
        rate: Ratio,
        date: Date,
        source: impl Into<String>,
    ) -> Result<Self, MoneyError> {
        if rate.is_zero() || rate.is_negative() {
            return Err(InvalidExchangeRate::NonPositive { rate: rate.to_string() }.into());
        }
        if from == to && rate != Ratio::one() {
            return Err(InvalidExchangeRate::SameCurrency {
                code: from.code().to_owned(),
            }
            .into());
        }
        Ok(Self {
            from,
            to,
            rate,
            date,
            source: source.into(),
        })
    }

    /// A rate from a decimal: `ExchangeRate::from_decimal("EUR", "USD", "1.0854", date, "manual")`.
    pub fn from_decimal(
        from: impl IntoCurrency,
        to: impl IntoCurrency,
        rate: impl Into<Amount>,
        date: Date,
        source: impl Into<String>,
    ) -> Result<Self, MoneyError> {
        Self::new(
            from.into_currency()?,
            to.into_currency()?,
            Ratio::of_decimal(rate)?,
            date,
            source,
        )
    }

    /// The identity rate of a currency.
    pub(crate) fn identity(currency: &Currency, date: Date, source: &str) -> Self {
        Self {
            from: currency.clone(),
            to: currency.clone(),
            rate: Ratio::one(),
            date,
            source: source.to_owned(),
        }
    }

    /// The base currency.
    pub fn from(&self) -> &Currency {
        &self.from
    }

    /// The quote currency.
    pub fn to(&self) -> &Currency {
        &self.to
    }

    /// The exact rate.
    pub fn rate(&self) -> &Ratio {
        &self.rate
    }

    /// The day the rate is for.
    pub fn date(&self) -> Date {
        self.date
    }

    /// Where it came from: `ecb`, `database`, `manual`, `config`, `a+b` for a cross rate.
    pub fn source(&self) -> &str {
        &self.source
    }

    /// The rate the other way round.
    pub fn invert(&self) -> Result<Self, MoneyError> {
        Self::new(
            self.to.clone(),
            self.from.clone(),
            self.rate.invert()?,
            self.date,
            self.source.clone(),
        )
    }

    /// The cross rate `self` then `next` (`EUR→USD` through `USD→JPY` is `EUR→JPY`), dated
    /// the older of the two.
    pub fn through(&self, next: &Self) -> Result<Self, MoneyError> {
        if self.to != next.from {
            return Err(CurrencyMismatch::between(&self.to, &next.from));
        }
        let source = if self.source == next.source {
            self.source.clone()
        } else {
            format!("{}+{}", self.source, next.source)
        };
        Self::new(
            self.from.clone(),
            next.to.clone(),
            self.rate.multiply(&next.rate)?,
            self.date.min(next.date),
            source,
        )
    }

    /// Converts `money` (in the base currency), rounding once.
    pub fn convert(&self, money: &Money, rounding: RoundingMode) -> Result<Money, MoneyError> {
        if money.currency() != &self.from {
            return Err(CurrencyMismatch::between(money.currency(), &self.from));
        }
        let numerator = money.minor_units() * self.rate.numerator() * math::pow10(self.to.exponent());
        let denominator = self.rate.denominator() * math::pow10(self.from.exponent());
        let minor = math::capped(math::divide(&numerator, &denominator, rounding)?, "convert")?;
        Money::of_minor(minor, &self.to)
    }

    /// The rate as a decimal with `scale` fraction digits.
    pub fn decimal(&self, scale: u32, rounding: RoundingMode) -> Result<String, MoneyError> {
        self.rate.to_decimal(scale, rounding)
    }

    /// The exact decimal the rates table stores (at most 40 characters).
    pub(crate) fn storable(&self) -> Result<String, MoneyError> {
        match self.rate.to_exact_decimal(38) {
            Some(decimal) if decimal.len() <= 40 => Ok(decimal),
            _ => Err(InvalidExchangeRate::NotStorable {
                rate: self.rate.to_string(),
            }
            .into()),
        }
    }
}

/// A converted amount with the rate that converted it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conversion {
    /// The amount given.
    pub original: Money,
    /// The amount in the target currency.
    pub converted: Money,
    /// The rate used.
    pub rate: ExchangeRate,
}
