use serde::Serialize;

use crate::{Money, MoneyError};

/// The API shape of an amount: `{minor, decimal, currency, exponent, formatted}`, formatted in
/// the configured locale.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MoneyResource {
    /// Minor units, as a string.
    pub minor: String,
    /// The major decimal.
    pub decimal: String,
    /// The currency code.
    pub currency: String,
    /// The currency's decimals.
    pub exponent: u32,
    /// The amount for people.
    pub formatted: String,
}

impl MoneyResource {
    /// The resource of `money`.
    pub fn new(money: &Money) -> Result<Self, MoneyError> {
        Ok(Self {
            minor: money.minor(),
            decimal: money.to_decimal(),
            currency: money.currency().code().to_owned(),
            exponent: money.currency().exponent(),
            formatted: money.format()?,
        })
    }

    /// The resource of an optional amount (`null` stays `null`).
    pub fn from_option(money: Option<&Money>) -> Result<Option<Self>, MoneyError> {
        money.map(Self::new).transpose()
    }
}
