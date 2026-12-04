//! Events the exchange-rate refresh dispatches.

use laravel::event::Event;

use crate::data::RefreshResult;

/// Rates were refreshed.
#[derive(Debug, Clone, Event)]
pub struct ExchangeRatesRefreshed {
    /// What was stored.
    pub result: RefreshResult,
}

/// A refresh failed; the error is returned to the caller too.
#[derive(Debug, Clone, Event)]
pub struct ExchangeRatesRefreshFailed {
    /// The source driver.
    pub source: String,
    /// The error message.
    pub message: String,
}
