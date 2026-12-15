//! Exchange rates: exact rates, providers (config, database, ECB, chain, caching) and
//! conversion.

pub(crate) mod cache;
pub(crate) mod dates;
mod ecb_xml;
mod providers;
mod rate;

pub(crate) use cache::RateCacheGeneration;
pub use providers::{
    ArrayExchangeRateProvider, CachingExchangeRateProvider, ChainExchangeRateProvider, DatabaseExchangeRateProvider,
    EcbExchangeRateProvider, ExchangeRateProvider, ExchangeRateSource, FetchedRates,
};
pub use rate::{Conversion, ExchangeRate};

use laravel::time::civil::Date;

use crate::{Currency, Money, RoundingMode};

/// Converts `money` into `to` with `provider` (`Converter`): the identity for the same
/// currency, else the provider's rate, rounded once with `rounding`.
pub async fn convert_with(
    provider: &dyn ExchangeRateProvider,
    money: &Money,
    to: &Currency,
    on: Option<Date>,
    rounding: RoundingMode,
) -> laravel::Result<Conversion> {
    if money.currency() == to {
        let date = on.unwrap_or_else(|| dates::now().to_zoned_datetime(laravel::time::tz::TimeZone::UTC).date());
        return Ok(Conversion {
            original: money.clone(),
            converted: money.clone(),
            rate: ExchangeRate::identity(to, date, "identity"),
        });
    }
    let rate = provider.rate(money.currency(), to, on).await?;
    Ok(Conversion {
        original: money.clone(),
        converted: rate.convert(money, rounding)?,
        rate,
    })
}

/// Parses a strict `Y-m-d` date, as the commands' `--date`, `--from` and `--to` options do.
pub fn parse_date(value: &str) -> Option<Date> {
    dates::parse(value)
}
