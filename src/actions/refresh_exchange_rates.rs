use laravel::time::civil::date;

use super::StoreExchangeRates;
use crate::data::{self, RefreshResult};
use crate::events::{ExchangeRatesRefreshFailed, ExchangeRatesRefreshed};
use crate::exchange::{EcbExchangeRateProvider, dates};
use crate::{EcbFeed, ExchangeConfig, ExchangeManager};

/// Fetches rates from a source and stores them, dispatching `ExchangeRatesRefreshed` (or
/// `ExchangeRatesRefreshFailed`, then returning the error).
#[derive(Debug, Clone)]
pub struct RefreshExchangeRates {
    exchange: ExchangeManager,
    store: StoreExchangeRates,
    config: ExchangeConfig,
}

impl RefreshExchangeRates {
    /// The action, resolving sources through `exchange`.
    pub fn new(exchange: ExchangeManager, config: ExchangeConfig) -> Self {
        Self {
            exchange,
            store: StoreExchangeRates::new(config.clone()),
            config,
        }
    }

    /// What was stored.
    pub async fn execute(&self, input: data::RefreshExchangeRates) -> laravel::Result<RefreshResult> {
        match self.refresh(&input).await {
            Ok(result) => {
                ExchangeRatesRefreshed { result: result.clone() }.dispatch().await?;
                Ok(result)
            }
            Err(error) => {
                ExchangeRatesRefreshFailed {
                    source: input.source.clone(),
                    message: error.to_string(),
                }
                .dispatch()
                .await?;
                Err(error)
            }
        }
    }

    async fn refresh(&self, input: &data::RefreshExchangeRates) -> laravel::Result<RefreshResult> {
        let source = self.exchange.source(&input.source, input.feed)?;
        let to = match input.to {
            Some(to) => to,
            None => dates::today_in(&self.config.timezone)?,
        };
        let from = input.from.unwrap_or_else(|| match input.feed {
            EcbFeed::Daily => dates::days_before(to, 7),
            EcbFeed::Recent => dates::days_before(to, EcbExchangeRateProvider::RECENT_DAYS),
            EcbFeed::History => date(1999, 1, 4),
        });
        let fetched = source.fetch(from, to).await?;
        let stored = self.store.execute(fetched.rates).await?;
        Ok(RefreshResult {
            source: source.name().to_owned(),
            skipped_unknown_currency: fetched.skipped_unknown_currencies,
            ..stored
        })
    }
}
