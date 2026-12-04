//! Queued work.

use laravel::cache;
use laravel::container::Inject;
use laravel::queue::{Queueable, job};
use laravel::time::ToSpan;

use crate::data;
use crate::exchange::dates;
use crate::{EcbFeed, ExchangeApi, MoneyError};

/// How long a queued refresh keeps its source and feed from being queued again, in seconds.
const UNIQUE_FOR: i64 = 600;

/// Refreshes exchange rates on a worker. Scalars only, like the PHP twin; at most one per
/// source and feed is queued at a time (released when it has run).
#[derive(Debug, Clone, PartialEq, Eq, Queueable)]
pub struct RefreshExchangeRates {
    /// The source driver.
    pub source: String,
    /// `daily`, `recent` or `history`.
    pub feed: String,
    /// The first day, `Y-m-d`.
    pub from: Option<String>,
    /// The last day, `Y-m-d`.
    pub to: Option<String>,
}

impl RefreshExchangeRates {
    fn unique_key(&self) -> String {
        format!("money:exchange:refresh:{}:{}", self.source, self.feed)
    }

    /// Queues `input` unless the same source and feed is already queued.
    pub(crate) async fn queue(input: data::RefreshExchangeRates) -> laravel::Result<()> {
        let job = Self {
            source: input.source,
            feed: input.feed.as_str().to_owned(),
            from: input.from.map(dates::format),
            to: input.to.map(dates::format),
        };
        let key = job.unique_key();
        if cache::add(&key, true, UNIQUE_FOR.seconds()).await?
            && let Err(error) = job.dispatch().await
        {
            // Nothing was queued, so nothing will release the lock: a retry must not wait it out.
            cache::forget(&key).await?;
            return Err(error);
        }
        Ok(())
    }

    fn input(&self) -> Result<data::RefreshExchangeRates, MoneyError> {
        let invalid = |key: &str, value: &str| {
            crate::error::InvalidConfiguration::invalid(key, format!("[{value}] is not valid"))
        };
        let feed: EcbFeed = self.feed.parse().map_err(|_| invalid("feed", &self.feed))?;
        let date = |value: &Option<String>| match value {
            Some(text) => dates::parse(text).map(Some).ok_or_else(|| invalid("date", text)),
            None => Ok(None),
        };
        Ok(data::RefreshExchangeRates {
            source: self.source.clone(),
            feed,
            from: date(&self.from)?,
            to: date(&self.to)?,
        })
    }
}

#[job(name = "money.refresh-exchange-rates")]
impl RefreshExchangeRates {
    // The contract, not the manager: a swapped-in fake sees the refresh, as `Exchange::fake()`
    // does in PHP, where the job's action receives the faked manager.
    async fn handle(self, exchange: Inject<dyn ExchangeApi>) -> laravel::Result<()> {
        let result = match self.input() {
            Ok(input) => exchange.refresh(input).await.map(|_| ()),
            Err(error) => Err(error.into()),
        };
        cache::forget(&self.unique_key()).await?;
        result
    }
}
