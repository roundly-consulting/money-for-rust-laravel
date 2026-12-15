use std::sync::Arc;

use laravel::config::{Config, Env};
use laravel::container::{Container, Registrar};
use laravel::embed::Embedded;
use laravel::foundation::ServiceProvider;
use package_toolkit_for_rust_laravel::translation;

use crate::error::{InvalidConfiguration, MoneyError};
use crate::exchange::dates;
use crate::schedule::Cron;
use crate::{CurrencyRegistry, ExchangeApi, ExchangeConfig, ExchangeManager, MoneyConfig, NAMESPACE};

static LANG: Embedded = laravel::embed!("resources/lang");

laravel::db::migrations!(fn migrations = "database/migrations");

/// Registers the package: its config and currency registry, translations, the exchange API,
/// commands, the rates migration and (when `MONEY_EXCHANGE_SCHEDULE` is on) the rates refresh.
#[derive(Debug, Clone, Copy, Default)]
pub struct MoneyServiceProvider;

impl ServiceProvider for MoneyServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        package_toolkit_for_rust_laravel::configure(config, env);
        config.discover(env!("CARGO_CRATE_NAME"), env);
        // `with_config` runs after this hook: the registry takes the final settings at boot.
        config.set(CurrencyRegistry::configuring());
    }

    fn register(&self, app: &mut Registrar) {
        translation::register(NAMESPACE, &LANG);
        let manager = ExchangeManager::default();
        app.instance(manager.clone());
        app.instance_as(Arc::new(manager) as Arc<dyn ExchangeApi>);
        app.discover(env!("CARGO_CRATE_NAME"));
        #[cfg(feature = "views")]
        crate::views::register(app.views());
        if app.config().section::<MoneyConfig>().run_migrations {
            app.migrations().add(migrations());
        }
        let exchange = app.config().section::<ExchangeConfig>().clone();
        if exchange.schedule
            && let Ok(cron) = Cron::parse(&exchange.refresh_cron)
        {
            let timezone = exchange.refresh_timezone.clone();
            app.schedule()
                .command(format!("money:rates:refresh {}", exchange.refresh_source))
                .every_minute()
                .when(move || {
                    let (cron, timezone) = (cron.clone(), timezone.clone());
                    async move { Ok::<bool, laravel::Error>(cron.matches(&laravel::now().in_tz(&timezone)?)) }
                })
                .without_overlapping()
                .on_one_runner();
        }
    }

    // The trait's `boot` is async; these checks only read the configuration.
    #[allow(clippy::unused_async_trait_impl)]
    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        let config = app.config();
        let money = config.section::<MoneyConfig>();
        let registry = config.section::<CurrencyRegistry>().aligned(money)?;
        check(money, config.section::<ExchangeConfig>(), &registry)?;
        Ok(())
    }
}

/// The startup checks: everything the PHP twin reads strictly fails here, at deploy time.
fn check(money: &MoneyConfig, exchange: &ExchangeConfig, registry: &CurrencyRegistry) -> Result<(), MoneyError> {
    registry.get(&money.default_currency)?;
    if let Some(pivot) = &exchange.pivot {
        registry.get(pivot)?;
    }
    for code in money.allowed_currencies.iter().flatten() {
        registry.get(code)?;
    }
    dates::zone(&exchange.timezone)?;
    // The PHP twin's minimums; the cache lifetime also stays within what a timestamp can add.
    if !(1..=31_536_000).contains(&exchange.ecb_cache_ttl) {
        return Err(InvalidConfiguration::invalid(
            "money.exchange.providers.ecb.cache_ttl",
            format!("[{}] is not between 1 and 31536000 seconds", exchange.ecb_cache_ttl),
        ));
    }
    if exchange.ecb_max_bytes == 0 {
        return Err(InvalidConfiguration::invalid(
            "money.exchange.providers.ecb.max_bytes",
            "the largest ECB response must be at least 1 byte",
        ));
    }
    if exchange.schedule {
        Cron::parse(&exchange.refresh_cron)?;
        dates::zone(&exchange.refresh_timezone).map_err(|_| {
            InvalidConfiguration::invalid(
                "money.exchange.refresh.timezone",
                format!("[{}] is not a known timezone", exchange.refresh_timezone),
            )
        })?;
    }
    if money.decimal_separator.is_empty() {
        return Err(InvalidConfiguration::invalid(
            "money.formatting.fallback.decimal_separator",
            "the decimal separator cannot be empty",
        ));
    }
    Ok(())
}
