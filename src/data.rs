//! Inputs and outputs of the exchange-rate actions (the PHP DTOs).

use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};

use crate::EcbFeed;

/// What [`RefreshExchangeRates`](crate::actions::RefreshExchangeRates) fetches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefreshExchangeRates {
    /// The source driver (`ecb` or an extension).
    pub source: String,
    /// The ECB feed.
    pub feed: EcbFeed,
    /// The first day; `None` is a week (daily), 90 days (recent) or 1999-01-04 (history) back.
    pub from: Option<Date>,
    /// The last day; `None` is today in the exchange timezone.
    pub to: Option<Date>,
}

impl Default for RefreshExchangeRates {
    fn default() -> Self {
        Self::new("ecb")
    }
}

impl RefreshExchangeRates {
    /// A daily refresh from `source`.
    pub fn new(source: impl Into<String>) -> Self {
        Self {
            source: source.into(),
            feed: EcbFeed::Daily,
            from: None,
            to: None,
        }
    }

    /// With another feed.
    #[must_use]
    pub fn feed(mut self, feed: EcbFeed) -> Self {
        self.feed = feed;
        self
    }

    /// From `date`.
    #[must_use]
    pub fn from(mut self, date: Date) -> Self {
        self.from = Some(date);
        self
    }

    /// To `date`.
    #[must_use]
    pub fn to(mut self, date: Date) -> Self {
        self.to = Some(date);
        self
    }
}

/// What [`PruneExchangeRates`](crate::actions::PruneExchangeRates) deletes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PruneExchangeRates {
    /// Rows effective before this day go.
    pub before: Date,
    /// Whether manual rows go too.
    pub include_manual: bool,
    /// Only count them.
    pub pretend: bool,
}

impl PruneExchangeRates {
    /// Deletes non-manual rows before `before`.
    pub fn new(before: Date) -> Self {
        Self {
            before,
            include_manual: false,
            pretend: false,
        }
    }

    /// Also deletes manual rows.
    #[must_use]
    pub fn include_manual(mut self, include: bool) -> Self {
        self.include_manual = include;
        self
    }

    /// Only counts.
    #[must_use]
    pub fn pretend(mut self, pretend: bool) -> Self {
        self.pretend = pretend;
        self
    }
}

/// The outcome of a refresh or a store.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefreshResult {
    /// The source name.
    pub source: String,
    /// Rows written.
    pub stored: usize,
    /// Fetched rows not written because a manual row holds the pair and day.
    pub skipped_manual: usize,
    /// Fetched rows for currencies the registry doesn't know.
    pub skipped_unknown_currency: usize,
    /// The newest day written.
    pub latest_date: Option<Date>,
}

/// How [`ExchangeApi::convert`](crate::ExchangeApi::convert) converts.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Convert {
    /// The rate's day; `None` is the latest.
    pub on: Option<Date>,
    /// How the result rounds; `None` is `MONEY_EXCHANGE_ROUNDING`.
    pub rounding: Option<crate::RoundingMode>,
    /// The driver; `None` is `MONEY_EXCHANGE_DRIVER`.
    pub driver: Option<String>,
}

impl Convert {
    /// The latest rate, the configured rounding and driver.
    pub fn new() -> Self {
        Self::default()
    }

    /// At the rate of `date`.
    #[must_use]
    pub fn on(mut self, date: Date) -> Self {
        self.on = Some(date);
        self
    }

    /// Rounding with `rounding`.
    #[must_use]
    pub fn rounding(mut self, rounding: crate::RoundingMode) -> Self {
        self.rounding = Some(rounding);
        self
    }

    /// Through the `driver` provider.
    #[must_use]
    pub fn driver(mut self, driver: impl Into<String>) -> Self {
        self.driver = Some(driver.into());
        self
    }
}
