use laravel::time::civil::{Date, date};

use crate::ExchangeConfig;
use crate::data;
use crate::exchange::RateCacheGeneration;
use crate::models::CurrencyRate;

/// The earliest cutoff bound: every supported database stores `0001-01-01`, while a date far in
/// the past (a huge `--keep-days`) is out of range on PostgreSQL. No exchange rate predates it.
const EARLIEST: Date = date(1, 1, 1);

/// Deletes (or, pretending, counts) rates effective before a day; manual rows stay unless
/// included.
#[derive(Debug, Clone)]
pub struct PruneExchangeRates {
    config: ExchangeConfig,
}

impl PruneExchangeRates {
    /// The action, bumping `config`'s cache generation after a delete.
    pub fn new(config: ExchangeConfig) -> Self {
        Self { config }
    }

    /// The rows deleted (or that would be).
    pub async fn execute(&self, input: data::PruneExchangeRates) -> laravel::Result<u64> {
        let mut condition = CurrencyRate::effective_date.lt(input.before.max(EARLIEST));
        if !input.include_manual {
            condition &= CurrencyRate::source.ne("manual");
        }
        let query = CurrencyRate::query().filter(condition);
        if input.pretend {
            return query.count().await;
        }
        let deleted = query.delete().await?;
        if deleted > 0
            && let Some(generation) = RateCacheGeneration::configured(&self.config)
        {
            generation.bump_after_write().await?;
        }
        Ok(deleted)
    }
}
