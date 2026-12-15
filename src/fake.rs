use std::sync::Mutex;

use laravel::time::civil::Date;
use package_toolkit_for_rust_laravel::async_trait;

use crate::data::{self, RefreshResult};
use crate::exchange::{ArrayExchangeRateProvider, Conversion, ExchangeRate, ExchangeRateProvider, convert_with, dates};
use crate::{Currency, EcbFeed, ExchangeApi, ExchangeConfig, ExchangeManager, Money, MoneyError, Ratio};

/// A test double for the exchange API: static rates (source `fake`), and every lookup,
/// refresh, queued refresh, store and prune recorded instead of touching the network or the
/// rates table.
///
/// ```ignore
/// let fake = Arc::new(ExchangeFake::new([("EUR/USD", "1.10")])?);
/// app.swap_as(fake.clone() as Arc<dyn ExchangeApi>);
/// // … run the code under test …
/// fake.assert_rate_requested("EUR", "USD");
/// ```
#[derive(Debug)]
pub struct ExchangeFake {
    rates: ArrayExchangeRateProvider,
    requested: Mutex<Vec<String>>,
    refreshed: Mutex<Vec<data::RefreshExchangeRates>>,
    queued: Mutex<Vec<data::RefreshExchangeRates>>,
    stored: Mutex<Vec<ExchangeRate>>,
    pruned: Mutex<Vec<data::PruneExchangeRates>>,
}

impl ExchangeFake {
    /// A fake with `rates` (`"EUR/USD" => "1.10"`), crossing through the configured pivot.
    pub fn new<K: AsRef<str>, V: AsRef<str>>(rates: impl IntoIterator<Item = (K, V)>) -> Result<Self, MoneyError> {
        Self::with_pivot(rates, ExchangeConfig::current().pivot.as_deref())
    }

    /// A fake with `rates`, crossing through `pivot` (`None`: no cross rates).
    pub fn with_pivot<K: AsRef<str>, V: AsRef<str>>(
        rates: impl IntoIterator<Item = (K, V)>,
        pivot: Option<&str>,
    ) -> Result<Self, MoneyError> {
        Ok(Self {
            rates: ArrayExchangeRateProvider::new(rates, pivot, "fake")?,
            requested: Mutex::default(),
            refreshed: Mutex::default(),
            queued: Mutex::default(),
            stored: Mutex::default(),
            pruned: Mutex::default(),
        })
    }

    /// The pairs looked up so far (`EUR/USD`).
    pub fn requested(&self) -> Vec<String> {
        read(&self.requested)
    }

    /// The refreshes run.
    pub fn refreshed(&self) -> Vec<data::RefreshExchangeRates> {
        read(&self.refreshed)
    }

    /// The refreshes queued.
    pub fn queued(&self) -> Vec<data::RefreshExchangeRates> {
        read(&self.queued)
    }

    /// The rates stored.
    pub fn stored(&self) -> Vec<ExchangeRate> {
        read(&self.stored)
    }

    /// The prunes run.
    pub fn pruned(&self) -> Vec<data::PruneExchangeRates> {
        read(&self.pruned)
    }

    /// Asserts the pair was looked up.
    ///
    /// # Panics
    ///
    /// When it wasn't.
    #[track_caller]
    pub fn assert_rate_requested(&self, from: &str, to: &str) {
        let pair = format!("{}/{}", from.to_ascii_uppercase(), to.to_ascii_uppercase());
        let requested = self.requested();
        assert!(
            requested.contains(&pair),
            "The exchange rate [{pair}] was not requested."
        );
    }

    /// Asserts nothing was looked up.
    ///
    /// # Panics
    ///
    /// When something was.
    #[track_caller]
    pub fn assert_nothing_requested(&self) {
        let requested = self.requested();
        assert!(
            requested.is_empty(),
            "Exchange rates were requested: {}",
            requested.join(", ")
        );
    }

    /// Asserts a refresh ran (from `source`, with `feed`, when given).
    ///
    /// # Panics
    ///
    /// When none matches.
    #[track_caller]
    pub fn assert_refreshed(&self, source: Option<&str>, feed: Option<EcbFeed>) {
        let matched = matching(&self.refreshed(), source, feed);
        assert!(matched, "{}", refresh_message("refreshed", source, feed));
    }

    /// Asserts no refresh ran.
    ///
    /// # Panics
    ///
    /// When one did.
    #[track_caller]
    pub fn assert_nothing_refreshed(&self) {
        let count = self.refreshed().len();
        assert!(count == 0, "{count} exchange-rate refresh(es) ran.");
    }

    /// Asserts a refresh was queued (from `source`, with `feed`, when given).
    ///
    /// # Panics
    ///
    /// When none matches.
    #[track_caller]
    pub fn assert_refresh_queued(&self, source: Option<&str>, feed: Option<EcbFeed>) {
        let matched = matching(&self.queued(), source, feed);
        assert!(matched, "{}", refresh_message("queued", source, feed));
    }

    /// Asserts no refresh was queued.
    ///
    /// # Panics
    ///
    /// When one was.
    #[track_caller]
    pub fn assert_nothing_queued(&self) {
        let count = self.queued().len();
        assert!(count == 0, "{count} exchange-rate refresh(es) were queued.");
    }

    /// Asserts a rate for the pair was stored (at `rate`, from `source`, when given).
    ///
    /// # Panics
    ///
    /// When none matches, or `rate` isn't a decimal.
    #[track_caller]
    pub fn assert_stored(&self, from: &str, to: &str, rate: Option<&str>, source: Option<&str>) {
        let (from, to) = (from.to_ascii_uppercase(), to.to_ascii_uppercase());
        let expected = rate.map(|rate| Ratio::of_decimal(rate).unwrap_or_else(|error| panic!("{error}")));
        let matched = self.stored().iter().any(|stored| {
            stored.from().code() == from
                && stored.to().code() == to
                && expected.as_ref().is_none_or(|expected| stored.rate() == expected)
                && source.is_none_or(|source| stored.source() == source)
        });
        assert!(
            matched,
            "No exchange rate [{from}/{to}] matching the expectation was stored."
        );
    }

    /// Asserts nothing was stored.
    ///
    /// # Panics
    ///
    /// When something was.
    #[track_caller]
    pub fn assert_nothing_stored(&self) {
        let count = self.stored().len();
        assert!(count == 0, "{count} exchange rate(s) were stored.");
    }

    /// Asserts a prune ran (before `before`, when given).
    ///
    /// # Panics
    ///
    /// When none matches.
    #[track_caller]
    pub fn assert_pruned(&self, before: Option<Date>) {
        let matched = self
            .pruned()
            .iter()
            .any(|prune| before.is_none_or(|before| prune.before == before));
        match before {
            None => assert!(matched, "Exchange rates were not pruned."),
            Some(before) => assert!(matched, "Exchange rates were not pruned before [{before}]."),
        }
    }

    /// Asserts no prune ran.
    ///
    /// # Panics
    ///
    /// When one did.
    #[track_caller]
    pub fn assert_nothing_pruned(&self) {
        let count = self.pruned().len();
        assert!(count == 0, "{count} exchange-rate prune(s) ran.");
    }
}

fn read<T: Clone>(items: &Mutex<Vec<T>>) -> Vec<T> {
    items.lock().map_or_else(|_| Vec::new(), |items| items.clone())
}

fn push<T>(items: &Mutex<Vec<T>>, item: T) {
    if let Ok(mut items) = items.lock() {
        items.push(item);
    }
}

fn matching(calls: &[data::RefreshExchangeRates], source: Option<&str>, feed: Option<EcbFeed>) -> bool {
    calls
        .iter()
        .any(|call| source.is_none_or(|source| call.source == source) && feed.is_none_or(|feed| call.feed == feed))
}

fn refresh_message(verb: &str, source: Option<&str>, feed: Option<EcbFeed>) -> String {
    let source = source.map_or_else(String::new, |source| format!(" from [{source}]"));
    let feed = feed.map_or_else(String::new, |feed| format!(" with the [{}] feed", feed.as_str()));
    format!("No exchange-rate refresh was {verb}{source}{feed}.")
}

#[async_trait]
impl ExchangeRateProvider for ExchangeFake {
    async fn rate(&self, from: &Currency, to: &Currency, on: Option<Date>) -> laravel::Result<ExchangeRate> {
        push(&self.requested, format!("{}/{}", from.code(), to.code()));
        self.rates.lookup(from, to, on)
    }
}

#[async_trait]
impl ExchangeApi for ExchangeFake {
    async fn convert(&self, money: &Money, to: &Currency, options: data::Convert) -> laravel::Result<Money> {
        Ok(self.convert_with_rate(money, to, options).await?.converted)
    }

    async fn convert_with_rate(
        &self,
        money: &Money,
        to: &Currency,
        options: data::Convert,
    ) -> laravel::Result<Conversion> {
        let rounding = options.rounding.unwrap_or_else(|| ExchangeConfig::current().rounding);
        convert_with(self, money, to, options.on, rounding).await
    }

    async fn refresh(&self, input: data::RefreshExchangeRates) -> laravel::Result<RefreshResult> {
        // Like the real refresh, an unknown source is an error.
        let manager = match package_toolkit_for_rust_laravel::app::resolve::<ExchangeManager>().await {
            Ok(manager) => (*manager).clone(),
            Err(_) => ExchangeManager::default(),
        };
        manager.source(&input.source, input.feed)?;
        let source = input.source.clone();
        push(&self.refreshed, input);
        Ok(RefreshResult {
            source,
            stored: 0,
            skipped_manual: 0,
            skipped_unknown_currency: 0,
            latest_date: None,
        })
    }

    async fn refresh_later(&self, input: data::RefreshExchangeRates) -> laravel::Result<()> {
        push(&self.queued, input);
        Ok(())
    }

    async fn store(&self, rates: Vec<ExchangeRate>) -> laravel::Result<RefreshResult> {
        for rate in &rates {
            rate.storable()?;
        }
        let source = rates
            .first()
            .map_or_else(|| "manual".to_owned(), |rate| rate.source().to_owned());
        let latest_date = rates.iter().map(ExchangeRate::date).max();
        let same = |left: &ExchangeRate, right: &ExchangeRate| {
            left.from().code() == right.from().code()
                && left.to().code() == right.to().code()
                && left.date() == right.date()
        };
        // One row per pair and day, the last one winning, as the real store's upsert keeps it.
        let mut written: Vec<ExchangeRate> = Vec::new();
        for rate in rates {
            written.retain(|kept| !same(kept, &rate));
            written.push(rate);
        }
        let stored = written.len();
        if let Ok(mut items) = self.stored.lock() {
            items.retain(|kept| !written.iter().any(|rate| same(kept, rate)));
            items.extend(written);
        }
        Ok(RefreshResult {
            source,
            stored,
            skipped_manual: 0,
            skipped_unknown_currency: 0,
            latest_date,
        })
    }

    async fn manual(
        &self,
        from: &Currency,
        to: &Currency,
        rate: Ratio,
        on: Option<Date>,
    ) -> laravel::Result<RefreshResult> {
        let on = match on {
            Some(on) => on,
            None => dates::today_in(&ExchangeConfig::current().timezone)?,
        };
        self.store(vec![ExchangeRate::new(from.clone(), to.clone(), rate, on, "manual")?])
            .await
    }

    async fn prune(&self, input: data::PruneExchangeRates) -> laravel::Result<u64> {
        push(&self.pruned, input);
        Ok(0)
    }
}
