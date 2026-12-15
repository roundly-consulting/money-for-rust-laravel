use std::collections::BTreeMap;
use std::sync::Arc;

use laravel::time::ToSpan;
use laravel::time::civil::Date;
use package_toolkit_for_rust_laravel::{app, async_trait};
use serde::{Deserialize, Serialize};

use super::cache::{RateCacheGeneration, get_shaped, repository};
use super::ecb_xml::{self, Feed};
use super::{ExchangeRate, dates};
use crate::currency::normalize_code;
use crate::error::{ExchangeRateFetchFailed, ExchangeRateUnavailable, InvalidConfiguration, MoneyError};
use crate::models::CurrencyRate;
use crate::{Currency, CurrencyRegistry, EcbFeed, ExchangeConfig, Ratio};

/// Looks up exchange rates.
#[async_trait]
pub trait ExchangeRateProvider: Send + Sync {
    /// The rate from `from` to `to` on `on` (`None`: the latest).
    async fn rate(&self, from: &Currency, to: &Currency, on: Option<Date>) -> laravel::Result<ExchangeRate>;
}

/// A provider rates can be downloaded from in bulk (the `money:rates:refresh` sources).
#[async_trait]
pub trait ExchangeRateSource: Send + Sync {
    /// The source's name, stored with each rate.
    fn name(&self) -> &str;

    /// Every rate published from `from` to `to`, inclusive.
    async fn fetch(&self, from: Date, to: Date) -> laravel::Result<FetchedRates>;
}

/// What a source returned.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FetchedRates {
    /// The rates.
    pub rates: Vec<ExchangeRate>,
    /// Rows skipped because the currency isn't registered.
    pub skipped_unknown_currencies: usize,
}

fn unavailable(from: &Currency, to: &Currency, on: Option<Date>) -> laravel::Error {
    MoneyError::from(ExchangeRateUnavailable::Between {
        from: from.code().to_owned(),
        to: to.code().to_owned(),
        date: on.map_or_else(|| "latest".to_owned(), dates::format),
    })
    .into()
}

fn stale(rate: &ExchangeRate, max_age_days: u32) -> laravel::Error {
    MoneyError::from(ExchangeRateUnavailable::Stale {
        from: rate.from().code().to_owned(),
        to: rate.to().code().to_owned(),
        date: dates::format(rate.date()),
        max_age_days,
    })
    .into()
}

fn future(date: Date) -> laravel::Error {
    MoneyError::from(ExchangeRateUnavailable::FutureDate {
        date: dates::format(date),
    })
    .into()
}

/// Static rates (`money.exchange.providers.config.rates` and the fake): direct, inverse, then
/// through the pivot.
#[derive(Debug, Clone)]
pub struct ArrayExchangeRateProvider {
    rates: BTreeMap<String, BTreeMap<String, Ratio>>,
    pivot: Option<String>,
    source: String,
}

impl ArrayExchangeRateProvider {
    /// Rates keyed `"BASE/QUOTE"`, each a positive decimal.
    pub fn new<K, V>(
        rates: impl IntoIterator<Item = (K, V)>,
        pivot: Option<&str>,
        source: &str,
    ) -> Result<Self, MoneyError>
    where
        K: AsRef<str>,
        V: AsRef<str>,
    {
        let mut provider = Self {
            rates: BTreeMap::new(),
            // `MoneyConfig::pivot()` upper-cases the pivot; the rate keys are upper-cased too.
            pivot: pivot.map(normalize_code),
            source: source.to_owned(),
        };
        for (key, value) in rates {
            let key = key.as_ref();
            let pair: Vec<&str> = key.split('/').collect();
            let [base, quote] = pair.as_slice() else {
                return Err(InvalidConfiguration::invalid(
                    "money.exchange.providers.config.rates",
                    format!("[{key}] is not a BASE/QUOTE pair"),
                ));
            };
            provider.put(base, quote, value.as_ref())?;
        }
        Ok(provider)
    }

    fn put(&mut self, base: &str, quote: &str, rate: &str) -> Result<(), MoneyError> {
        let ratio = Ratio::of_decimal(rate)?;
        if ratio.is_zero() || ratio.is_negative() {
            return Err(InvalidConfiguration::invalid(
                "money.exchange.providers.config.rates",
                format!("the {base}/{quote} rate must be positive"),
            ));
        }
        self.rates
            .entry(normalize_code(base))
            .or_default()
            .insert(normalize_code(quote), ratio);
        Ok(())
    }

    fn ratio(&self, from: &str, to: &str) -> Option<Ratio> {
        if let Some(ratio) = self.rates.get(from).and_then(|quotes| quotes.get(to)) {
            return Some(ratio.clone());
        }
        self.rates
            .get(to)
            .and_then(|quotes| quotes.get(from))
            .and_then(|ratio| ratio.invert().ok())
    }

    /// The rate, synchronously.
    pub(crate) fn lookup(&self, from: &Currency, to: &Currency, on: Option<Date>) -> laravel::Result<ExchangeRate> {
        let date = match on {
            Some(date) => date,
            None => dates::now().to_zoned_datetime(laravel::time::tz::TimeZone::UTC).date(),
        };
        if from == to {
            return Ok(ExchangeRate::identity(from, date, &self.source));
        }
        let mut ratio = self.ratio(from.code(), to.code());
        if ratio.is_none()
            && let Some(pivot) = &self.pivot
            && pivot != from.code()
            && pivot != to.code()
            && let (Some(first), Some(second)) = (self.ratio(from.code(), pivot), self.ratio(pivot, to.code()))
        {
            ratio = Some(first.multiply(&second)?);
        }
        let ratio = ratio.ok_or_else(|| unavailable(from, to, on))?;
        Ok(ExchangeRate::new(
            from.clone(),
            to.clone(),
            ratio,
            date,
            self.source.clone(),
        )?)
    }
}

#[async_trait]
impl ExchangeRateProvider for ArrayExchangeRateProvider {
    async fn rate(&self, from: &Currency, to: &Currency, on: Option<Date>) -> laravel::Result<ExchangeRate> {
        self.lookup(from, to, on)
    }
}

/// Rates from the `money_exchange_rates` table: the newest row on or before the day, direct or
/// inverse, then through the pivot; a newest row older than `max_age_days` is refused.
#[derive(Debug, Clone)]
pub struct DatabaseExchangeRateProvider {
    max_age_days: u32,
    timezone: String,
    pivot: Option<String>,
}

impl DatabaseExchangeRateProvider {
    /// The provider with `config`'s age limit, timezone and pivot.
    pub fn new(config: &ExchangeConfig) -> Self {
        Self {
            max_age_days: config.max_age_days,
            timezone: config.timezone.clone(),
            pivot: config.pivot.as_deref().map(normalize_code),
        }
    }

    /// The newest row for the pair on or before `date`.
    pub async fn row(&self, base: &str, quote: &str, date: Date) -> laravel::Result<Option<CurrencyRate>> {
        CurrencyRate::query()
            .filter(
                CurrencyRate::base_currency.eq(normalize_code(base))
                    & CurrencyRate::quote_currency.eq(normalize_code(quote))
                    & CurrencyRate::effective_date.le(date),
            )
            .order_by(CurrencyRate::effective_date.desc())
            .first()
            .await
    }

    async fn pair(
        &self,
        from: &Currency,
        to: &Currency,
        date: Date,
        stale_rate: &mut Option<ExchangeRate>,
    ) -> laravel::Result<Option<ExchangeRate>> {
        let direct = self.row(from.code(), to.code(), date).await?;
        let inverse = self.row(to.code(), from.code(), date).await?;
        let rate = match (direct, inverse) {
            (direct, Some(inverse))
                if direct
                    .as_ref()
                    .is_none_or(|direct| inverse.effective_date > direct.effective_date) =>
            {
                inverse.to_exchange_rate()?.invert()?
            }
            (Some(direct), _) => direct.to_exchange_rate()?,
            (None, _) => return Ok(None),
        };
        if rate.date() < dates::days_before(date, i64::from(self.max_age_days)) {
            stale_rate.get_or_insert(rate);
            return Ok(None);
        }
        Ok(Some(rate))
    }
}

#[async_trait]
impl ExchangeRateProvider for DatabaseExchangeRateProvider {
    async fn rate(&self, from: &Currency, to: &Currency, on: Option<Date>) -> laravel::Result<ExchangeRate> {
        app::ensure_running("the database exchange driver")?;
        let date = match on {
            Some(date) if dates::is_future(date) => return Err(future(date)),
            Some(date) => date,
            None => dates::today_in(&self.timezone)?,
        };
        if from == to {
            return Ok(ExchangeRate::identity(from, date, "database"));
        }
        let mut stale_rate = None;
        let mut rate = self.pair(from, to, date, &mut stale_rate).await?;
        if rate.is_none()
            && let Some(pivot) = &self.pivot
            && pivot != from.code()
            && pivot != to.code()
        {
            let pivot = Currency::of(pivot)?;
            if let Some(first) = self.pair(from, &pivot, date, &mut stale_rate).await?
                && let Some(second) = self.pair(&pivot, to, date, &mut stale_rate).await?
            {
                rate = Some(first.through(&second)?);
            }
        }
        match (rate, stale_rate) {
            (Some(rate), _) => Ok(rate),
            (None, Some(stale_rate)) => Err(stale(&stale_rate, self.max_age_days)),
            (None, None) => Err(unavailable(from, to, on)),
        }
    }
}

/// The ECB's euro reference rates: the daily feed for today, the 90-day feed for the last
/// 90 days; cross rates are exact quotients of the two euro rates.
#[derive(Debug, Clone)]
pub struct EcbExchangeRateProvider {
    registry: CurrencyRegistry,
    config: ExchangeConfig,
    feed: EcbFeed,
}

impl EcbExchangeRateProvider {
    /// How far back the 90-day feed reaches.
    pub const RECENT_DAYS: i64 = 90;

    /// The provider with `config`'s URLs, limits and cache, reading the daily feed when fetching.
    pub fn new(registry: CurrencyRegistry, config: ExchangeConfig) -> Self {
        Self {
            registry,
            config,
            feed: EcbFeed::Daily,
        }
    }

    /// The same provider, fetching `feed`.
    #[must_use]
    pub fn using_feed(&self, feed: EcbFeed) -> Self {
        Self { feed, ..self.clone() }
    }

    fn url(&self, feed: EcbFeed) -> &str {
        match feed {
            EcbFeed::Daily => &self.config.ecb_daily_url,
            EcbFeed::Recent => &self.config.ecb_recent_url,
            EcbFeed::History => &self.config.ecb_history_url,
        }
    }

    fn cache_key(&self, feed: EcbFeed) -> String {
        format!("{}:ecb:feed:{}", self.config.cache_prefix, feed.as_str())
    }

    async fn days(&self, feed: EcbFeed) -> laravel::Result<Feed> {
        let repository = repository(self.config.cache_store.as_deref())?;
        let key = self.cache_key(feed);
        if let Some(cached) = get_shaped::<Feed>(&repository, &key)
            .await?
            .filter(|feed| !feed.is_empty())
        {
            return Ok(cached);
        }
        let days = self.download(feed).await?;
        repository.put(&key, &days, self.ttl().seconds()).await?;
        Ok(days)
    }

    fn ttl(&self) -> i64 {
        i64::try_from(self.config.ecb_cache_ttl).unwrap_or(i64::MAX)
    }

    async fn download(&self, feed: EcbFeed) -> laravel::Result<Feed> {
        let url = self.url(feed).to_owned();
        let timeout = self.config.ecb_timeout.get();
        let response = laravel::http::client::get(&url)
            .timeout(timeout.seconds())
            .retry(self.config.ecb_retries.saturating_add(1), 250.milliseconds())
            .accept("application/xml")
            .send()
            .await;
        let response = match response {
            Ok(response) => response,
            Err(laravel::http::client::Error::Status(response)) => {
                return Err(MoneyError::from(ExchangeRateFetchFailed::Http {
                    url,
                    status: response.status().as_u16(),
                })
                .into());
            }
            Err(error) => {
                return Err(MoneyError::from(ExchangeRateFetchFailed::Transport {
                    url,
                    message: error.to_string(),
                })
                .into());
            }
        };
        let body = response.bytes();
        if body.len() > self.config.ecb_max_bytes {
            return Err(MoneyError::from(ExchangeRateFetchFailed::TooLarge {
                bytes: body.len(),
                max: self.config.ecb_max_bytes,
            })
            .into());
        }
        Ok(ecb_xml::parse(&String::from_utf8_lossy(body))?)
    }
}

#[async_trait]
impl ExchangeRateProvider for EcbExchangeRateProvider {
    async fn rate(&self, from: &Currency, to: &Currency, on: Option<Date>) -> laravel::Result<ExchangeRate> {
        if let Some(date) = on
            && dates::is_future(date)
        {
            return Err(future(date));
        }
        // East of the exchange timezone the requested day may already be tomorrow there; the
        // daily feed serves it like today.
        let today = dates::today_in(&self.config.timezone)?;
        let date = on.unwrap_or(today);
        if from == to {
            return Ok(ExchangeRate::identity(from, date, "ecb"));
        }
        let feed = if date >= today {
            EcbFeed::Daily
        } else if date >= dates::days_before(today, Self::RECENT_DAYS) {
            EcbFeed::Recent
        } else {
            return Err(unavailable(from, to, on));
        };
        let wanted = dates::format(date);
        for (day, rates) in self.days(feed).await? {
            let euro_to_from = if from.code() == "EUR" {
                Some("1")
            } else {
                rates.get(from.code()).map(String::as_str)
            };
            let euro_to_to = if to.code() == "EUR" {
                Some("1")
            } else {
                rates.get(to.code()).map(String::as_str)
            };
            let (Some(euro_to_from), Some(euro_to_to)) = (euro_to_from, euro_to_to) else {
                continue;
            };
            if day > wanted {
                continue;
            }
            let Some(day) = dates::parse(&day) else {
                continue;
            };
            // 1 from = (EUR→to) / (EUR→from) to, exactly.
            let ratio = Ratio::of_decimal(euro_to_to)?.divide(&Ratio::of_decimal(euro_to_from)?)?;
            let rate = ExchangeRate::new(from.clone(), to.clone(), ratio, day, "ecb")?;
            if rate.date() < dates::days_before(date, i64::from(self.config.max_age_days)) {
                return Err(stale(&rate, self.config.max_age_days));
            }
            return Ok(rate);
        }
        Err(unavailable(from, to, on))
    }
}

#[async_trait]
impl ExchangeRateSource for EcbExchangeRateProvider {
    fn name(&self) -> &'static str {
        "ecb"
    }

    async fn fetch(&self, from: Date, to: Date) -> laravel::Result<FetchedRates> {
        let days = self.download(self.feed).await?;
        // Refresh only what rate() reads: the full history is megabytes no lookup reads.
        if self.feed != EcbFeed::History {
            repository(self.config.cache_store.as_deref())?
                .put(&self.cache_key(self.feed), &days, self.ttl().seconds())
                .await?;
        }
        let euro = self.registry.get("EUR")?;
        let (from, to) = (dates::format(from), dates::format(to));
        let mut fetched = FetchedRates::default();
        for (day, quotes) in days {
            if day < from || day > to {
                continue;
            }
            let Some(date) = dates::parse(&day) else {
                continue;
            };
            for (code, rate) in quotes {
                let Some(currency) = self.registry.find(&code) else {
                    fetched.skipped_unknown_currencies += 1;
                    continue;
                };
                fetched.rates.push(ExchangeRate::new(
                    euro.clone(),
                    currency,
                    Ratio::of_decimal(rate)?,
                    date,
                    "ecb",
                )?);
            }
        }
        Ok(fetched)
    }
}

/// Tries providers in order; only an unavailable rate or a failed fetch falls through.
#[derive(Clone)]
pub struct ChainExchangeRateProvider {
    providers: Vec<(String, Arc<dyn ExchangeRateProvider>)>,
}

impl ChainExchangeRateProvider {
    /// A chain of named providers.
    pub fn new(providers: Vec<(String, Arc<dyn ExchangeRateProvider>)>) -> Self {
        Self { providers }
    }
}

impl std::fmt::Debug for ChainExchangeRateProvider {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_list()
            .entries(self.providers.iter().map(|(name, _)| name))
            .finish()
    }
}

#[async_trait]
impl ExchangeRateProvider for ChainExchangeRateProvider {
    async fn rate(&self, from: &Currency, to: &Currency, on: Option<Date>) -> laravel::Result<ExchangeRate> {
        let mut reasons = Vec::new();
        for (name, provider) in &self.providers {
            match provider.rate(from, to, on).await {
                Ok(rate) => return Ok(rate),
                Err(error)
                    if matches!(
                        error.downcast_ref::<MoneyError>(),
                        Some(MoneyError::ExchangeRateUnavailable(_) | MoneyError::ExchangeRateFetchFailed(_))
                    ) =>
                {
                    reasons.push(format!("{name}: {error}"));
                }
                Err(error) => return Err(error),
            }
        }
        Err(MoneyError::from(ExchangeRateUnavailable::Chain { reasons }).into())
    }
}

/// Caches another provider's lookups per generation (see `money.exchange.cache`).
#[derive(Clone)]
pub struct CachingExchangeRateProvider {
    inner: Arc<dyn ExchangeRateProvider>,
    driver: String,
    generation: RateCacheGeneration,
    ttl: i64,
    prefix: String,
}

#[derive(Serialize, Deserialize)]
struct CachedRate {
    num: String,
    den: String,
    date: String,
    source: String,
}

impl CachingExchangeRateProvider {
    /// Caches `inner`'s rates under `driver`, with `config`'s store, TTL and prefix.
    pub fn new(inner: Arc<dyn ExchangeRateProvider>, driver: &str, config: &ExchangeConfig) -> Self {
        Self {
            inner,
            driver: driver.to_owned(),
            generation: RateCacheGeneration::new(config.cache_store.clone(), config.cache_prefix.clone()),
            ttl: config.cache_ttl.get(),
            prefix: config.cache_prefix.clone(),
        }
    }

    /// The provider it caches.
    pub fn inner(&self) -> &Arc<dyn ExchangeRateProvider> {
        &self.inner
    }

    fn hit(cached: CachedRate, from: &Currency, to: &Currency) -> Option<ExchangeRate> {
        let numerator = num_bigint::BigInt::parse_bytes(cached.num.as_bytes(), 10)?;
        let denominator = num_bigint::BigInt::parse_bytes(cached.den.as_bytes(), 10)?;
        let ratio = Ratio::from_integers(numerator, denominator).ok()?;
        ExchangeRate::new(
            from.clone(),
            to.clone(),
            ratio,
            dates::parse(&cached.date)?,
            cached.source,
        )
        .ok()
    }
}

impl std::fmt::Debug for CachingExchangeRateProvider {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CachingExchangeRateProvider")
            .field("driver", &self.driver)
            .finish_non_exhaustive()
    }
}

#[async_trait]
impl ExchangeRateProvider for CachingExchangeRateProvider {
    async fn rate(&self, from: &Currency, to: &Currency, on: Option<Date>) -> laravel::Result<ExchangeRate> {
        app::ensure_running("the exchange rates cache")?;
        let date = on.map_or_else(|| "latest".to_owned(), dates::format);
        let generation = self.generation.current().await?;
        let key = format!(
            "{}:{generation}:{}:{}:{}:{date}",
            self.prefix,
            self.driver,
            from.code(),
            to.code()
        );
        let repository = self.generation.repository()?;
        if let Some(rate) = get_shaped::<CachedRate>(&repository, &key)
            .await?
            .and_then(|cached| Self::hit(cached, from, to))
        {
            return Ok(rate);
        }
        let rate = self.inner.rate(from, to, on).await?;
        let cached = CachedRate {
            num: rate.rate().numerator().to_string(),
            den: rate.rate().denominator().to_string(),
            date: dates::format(rate.date()),
            source: rate.source().to_owned(),
        };
        repository.put(&key, &cached, self.ttl.seconds()).await?;
        Ok(rate)
    }
}
