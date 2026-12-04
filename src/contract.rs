use laravel::time::civil::Date;
use package_toolkit_for_rust_laravel::async_trait;

use crate::data::{self, RefreshResult};
use crate::exchange::{Conversion, ExchangeRate, ExchangeRateProvider};
use crate::{Currency, Money, Ratio};

/// Everything the exchange layer offers an application (the PHP `Exchange` facade): rate
/// lookups and conversions through the configured driver, and the rates table.
#[async_trait]
pub trait ExchangeApi: ExchangeRateProvider + Send + Sync {
    /// Converts `money` into `to`.
    async fn convert(&self, money: &Money, to: &Currency, options: data::Convert) -> laravel::Result<Money>;

    /// Converts `money` into `to`, returning the rate used too.
    async fn convert_with_rate(
        &self,
        money: &Money,
        to: &Currency,
        options: data::Convert,
    ) -> laravel::Result<Conversion>;

    /// Fetches rates from a source into the rates table now.
    async fn refresh(&self, input: data::RefreshExchangeRates) -> laravel::Result<RefreshResult>;

    /// Queues a refresh; a refresh of the same source and feed already queued (in the last ten
    /// minutes) isn't queued twice.
    async fn refresh_later(&self, input: data::RefreshExchangeRates) -> laravel::Result<()>;

    /// Stores rates in the rates table.
    async fn store(&self, rates: Vec<ExchangeRate>) -> laravel::Result<RefreshResult>;

    /// Stores a `manual` rate, which no refresh overwrites; `on` defaults to today in the
    /// exchange timezone.
    async fn manual(
        &self,
        from: &Currency,
        to: &Currency,
        rate: Ratio,
        on: Option<Date>,
    ) -> laravel::Result<RefreshResult>;

    /// Deletes old rates; returns how many rows went (or would go).
    async fn prune(&self, input: data::PruneExchangeRates) -> laravel::Result<u64>;
}
