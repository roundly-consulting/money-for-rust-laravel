use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

use laravel::time::civil::Date;
use package_toolkit_for_rust_laravel::{app, async_trait};

use crate::actions::{PruneExchangeRates, RefreshExchangeRates, StoreExchangeRates};
use crate::data::{self, RefreshResult};
use crate::error::{InvalidConfiguration, MoneyError};
use crate::exchange::{
    ArrayExchangeRateProvider, CachingExchangeRateProvider, ChainExchangeRateProvider, Conversion,
    DatabaseExchangeRateProvider, EcbExchangeRateProvider, ExchangeRate, ExchangeRateProvider, ExchangeRateSource,
    convert_with, dates,
};
use crate::{Currency, EcbFeed, ExchangeApi, ExchangeConfig, Money, Ratio};

type Providers = BTreeMap<String, Arc<dyn ExchangeRateProvider>>;
type Sources = BTreeMap<String, Arc<dyn ExchangeRateSource>>;

/// The exchange layer: builds the configured drivers (`config`, `database`, `ecb`, `chain`
/// and extensions), wraps the cacheable ones in the rates cache, and runs the actions.
/// Cheap to clone; clones share their extensions.
#[derive(Clone, Default)]
pub struct ExchangeManager {
    providers: Arc<RwLock<Providers>>,
    sources: Arc<RwLock<Sources>>,
}

impl std::fmt::Debug for ExchangeManager {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("ExchangeManager").finish_non_exhaustive()
    }
}

/// Drivers the rates cache doesn't wrap: static rates, and the chain (its links are cached).
const UNCACHED: [&str; 2] = ["config", "chain"];

impl ExchangeManager {
    /// Adds a driver: `MONEY_EXCHANGE_DRIVER=<name>` and the chain can then use it. It is
    /// cached like the built-in ones.
    pub fn extend(&self, name: &str, provider: Arc<dyn ExchangeRateProvider>) {
        if let Ok(mut providers) = self.providers.write() {
            providers.insert(name.to_owned(), provider);
        }
    }

    /// Adds a source `money:rates:refresh <name>` can fetch from.
    pub fn extend_source(&self, name: &str, source: Arc<dyn ExchangeRateSource>) {
        if let Ok(mut sources) = self.sources.write() {
            sources.insert(name.to_owned(), source);
        }
    }

    /// The driver `name` (`None`: `MONEY_EXCHANGE_DRIVER`), cached unless it is `config` or
    /// `chain` or caching is off.
    pub fn provider(&self, name: Option<&str>) -> laravel::Result<Arc<dyn ExchangeRateProvider>> {
        let config = ExchangeConfig::current();
        let name = name.unwrap_or(&config.driver).to_owned();
        self.build(&name, &config, &mut Vec::new())
    }

    fn build(
        &self,
        name: &str,
        config: &ExchangeConfig,
        chain: &mut Vec<String>,
    ) -> laravel::Result<Arc<dyn ExchangeRateProvider>> {
        let extension = self
            .providers
            .read()
            .ok()
            .and_then(|providers| providers.get(name).cloned());
        let provider: Arc<dyn ExchangeRateProvider> = match (name, extension) {
            (_, Some(extension)) => extension,
            ("config", None) => Arc::new(ArrayExchangeRateProvider::new(
                &config.rates,
                config.pivot.as_deref(),
                "config",
            )?),
            ("database", None) => Arc::new(DatabaseExchangeRateProvider::new(config)),
            ("ecb", None) => Arc::new(EcbExchangeRateProvider::new(crate::currencies(), config.clone())),
            ("chain", None) => {
                if chain.iter().any(|link| link == name) {
                    return Err(InvalidConfiguration::invalid(
                        "money.exchange.chain",
                        "the chain cannot contain itself",
                    )
                    .into());
                }
                chain.push(name.to_owned());
                let mut links = Vec::new();
                for link in &config.chain {
                    links.push((link.clone(), self.build(link, config, chain)?));
                }
                Arc::new(ChainExchangeRateProvider::new(links))
            }
            _ => {
                return Err(InvalidConfiguration::invalid(
                    "money.exchange.default",
                    format!("the driver [{name}] is not defined"),
                )
                .into());
            }
        };
        if UNCACHED.contains(&name) || !config.cache_enabled {
            return Ok(provider);
        }
        Ok(Arc::new(CachingExchangeRateProvider::new(provider, name, config)))
    }

    /// The source `name`, uncached; the ECB source reads `feed`.
    pub fn source(&self, name: &str, feed: EcbFeed) -> laravel::Result<Arc<dyn ExchangeRateSource>> {
        if let Some(source) = self.sources.read().ok().and_then(|sources| sources.get(name).cloned()) {
            return Ok(source);
        }
        if name == "ecb" {
            let provider = EcbExchangeRateProvider::new(crate::currencies(), ExchangeConfig::current());
            return Ok(Arc::new(provider.using_feed(feed)));
        }
        Err(MoneyError::from(InvalidConfiguration::NotASource {
            driver: name.to_owned(),
        })
        .into())
    }
}

#[async_trait]
impl ExchangeRateProvider for ExchangeManager {
    async fn rate(&self, from: &Currency, to: &Currency, on: Option<Date>) -> laravel::Result<ExchangeRate> {
        self.provider(None)?.rate(from, to, on).await
    }
}

#[async_trait]
impl ExchangeApi for ExchangeManager {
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
        let provider = self.provider(options.driver.as_deref())?;
        convert_with(provider.as_ref(), money, to, options.on, rounding).await
    }

    async fn refresh(&self, input: data::RefreshExchangeRates) -> laravel::Result<RefreshResult> {
        app::ensure_running("ExchangeManager::refresh()")?;
        RefreshExchangeRates::new(self.clone(), ExchangeConfig::current())
            .execute(input)
            .await
    }

    async fn refresh_later(&self, input: data::RefreshExchangeRates) -> laravel::Result<()> {
        app::ensure_running("ExchangeManager::refresh_later()")?;
        crate::jobs::RefreshExchangeRates::queue(input).await
    }

    async fn store(&self, rates: Vec<ExchangeRate>) -> laravel::Result<RefreshResult> {
        app::ensure_running("ExchangeManager::store()")?;
        StoreExchangeRates::new(ExchangeConfig::current()).execute(rates).await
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
        let rate = ExchangeRate::new(from.clone(), to.clone(), rate, on, "manual")?;
        self.store(vec![rate]).await
    }

    async fn prune(&self, input: data::PruneExchangeRates) -> laravel::Result<u64> {
        app::ensure_running("ExchangeManager::prune()")?;
        PruneExchangeRates::new(ExchangeConfig::current()).execute(input).await
    }
}
