use std::collections::BTreeMap;

use laravel::time::civil::Date;
use num_bigint::BigInt;
use num_traits::{One, Zero};

use crate::exchange::ExchangeRateProvider;
use crate::{Currency, IntoCurrency, Money, MoneyError, RoundingMode, math};

/// Amounts in several currencies, kept apart per currency (zero sums drop out), totalled into
/// one currency on demand, rounding once.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MoneyBag {
    amounts: BTreeMap<String, Money>,
}

impl MoneyBag {
    /// A bag of `monies`.
    pub fn of<'a>(monies: impl IntoIterator<Item = &'a Money>) -> Result<Self, MoneyError> {
        Self::default().add(monies)
    }

    /// The bag plus `monies`.
    pub fn add<'a>(&self, monies: impl IntoIterator<Item = &'a Money>) -> Result<Self, MoneyError> {
        let mut amounts = self.amounts.clone();
        for money in monies {
            let code = money.currency().code().to_owned();
            let sum = match amounts.get(&code) {
                Some(existing) => existing.add(money)?,
                None => money.clone(),
            };
            if sum.is_zero() {
                amounts.remove(&code);
            } else {
                amounts.insert(code, sum);
            }
        }
        Ok(Self { amounts })
    }

    /// The bag minus `monies`.
    pub fn subtract<'a>(&self, monies: impl IntoIterator<Item = &'a Money>) -> Result<Self, MoneyError> {
        let negated: Vec<Money> = monies.into_iter().map(Money::negate).collect();
        self.add(&negated)
    }

    /// The amount in `currency` (zero when there is none).
    pub fn get(&self, currency: impl IntoCurrency) -> Result<Money, MoneyError> {
        let currency = currency.into_currency()?;
        match self.amounts.get(currency.code()) {
            Some(money) if money.currency() == &currency => Ok(money.clone()),
            _ => Money::zero(currency),
        }
    }

    /// The currencies held, sorted by code.
    pub fn currencies(&self) -> Vec<Currency> {
        self.amounts.values().map(|money| money.currency().clone()).collect()
    }

    /// The amounts, sorted by currency code.
    pub fn all(&self) -> Vec<Money> {
        self.amounts.values().cloned().collect()
    }

    /// Whether the bag is empty.
    pub fn is_empty(&self) -> bool {
        self.amounts.is_empty()
    }

    /// Everything in `currency` at the application's rates, summed exactly and rounded once
    /// (`None`: half-even).
    pub async fn total(
        &self,
        currency: impl IntoCurrency,
        on: Option<Date>,
        rounding: Option<RoundingMode>,
    ) -> laravel::Result<Money> {
        let exchange = crate::exchange().await?;
        let provider: &dyn ExchangeRateProvider = &*exchange;
        self.total_with(provider, currency, on, rounding).await
    }

    /// Everything in `currency` at `provider`'s rates.
    pub async fn total_with(
        &self,
        provider: &dyn ExchangeRateProvider,
        currency: impl IntoCurrency,
        on: Option<Date>,
        rounding: Option<RoundingMode>,
    ) -> laravel::Result<Money> {
        let target = currency.into_currency()?;
        let mut numerator = BigInt::zero();
        let mut denominator = BigInt::one();
        for money in self.amounts.values() {
            let (term_numerator, term_denominator) = if money.currency() == &target {
                (money.minor_units().clone(), BigInt::one())
            } else {
                let rate = provider.rate(money.currency(), &target, on).await?;
                (
                    money.minor_units() * rate.rate().numerator() * math::pow10(target.exponent()),
                    rate.rate().denominator() * math::pow10(money.currency().exponent()),
                )
            };
            numerator = &numerator * &term_denominator + term_numerator * &denominator;
            denominator *= term_denominator;
            let gcd = math::gcd(&numerator, &denominator);
            if !gcd.is_zero() && !gcd.is_one() {
                numerator /= &gcd;
                denominator /= &gcd;
            }
        }
        let minor = math::capped(
            math::divide(&numerator, &denominator, rounding.unwrap_or(RoundingMode::HalfEven))?,
            "total",
        )?;
        Ok(Money::of_minor(minor, target)?)
    }
}

/// Money aggregates on any iterator of amounts (the PHP collection macros).
pub trait MoneyIteratorExt<'a>: Iterator<Item = &'a Money> + Sized {
    /// The sum; an empty iterator needs `currency_if_empty`.
    fn sum_money(self, currency_if_empty: Option<&Currency>) -> Result<Money, MoneyError> {
        Money::sum(self, currency_if_empty)
    }

    /// The smallest amount.
    fn min_money(self) -> Result<Money, MoneyError> {
        Money::min(self)
    }

    /// The largest amount.
    fn max_money(self) -> Result<Money, MoneyError> {
        Money::max(self)
    }

    /// The average, rounded once with `rounding` (`None`: `MONEY_ROUNDING`).
    fn avg_money(self, rounding: Option<RoundingMode>) -> Result<Money, MoneyError> {
        Money::average(self, rounding.unwrap_or_else(|| crate::MoneyConfig::current().rounding))
    }
}

impl<'a, I: Iterator<Item = &'a Money>> MoneyIteratorExt<'a> for I {}

impl Money {
    /// This amount in `currency` at the application's latest rate (`MONEY_EXCHANGE_ROUNDING`).
    pub async fn convert_to(&self, currency: impl IntoCurrency, on: Option<Date>) -> laravel::Result<Self> {
        let to = currency.into_currency()?;
        let options = match on {
            Some(on) => crate::data::Convert::new().on(on),
            None => crate::data::Convert::new(),
        };
        crate::exchange().await?.convert(self, &to, options).await
    }
}
