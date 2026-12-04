use std::collections::BTreeMap;

use laravel::config::Section;
use laravel::context::Context;
use package_toolkit_for_rust_laravel::config::Ranged;

use crate::{CurrencyDisplay, FormatterDriver, RoundingMode};

/// The `money` settings, read from the same environment variables as the PHP twin.
///
/// Code-only settings (no environment variable in PHP either) are changed with
/// `config.section_mut::<MoneyConfig>()` in `with_config`.
#[derive(Clone, Debug, Section)]
pub struct MoneyConfig {
    /// The currency an amount without one is in (`MONEY_DEFAULT_CURRENCY`).
    #[env("MONEY_DEFAULT_CURRENCY", default = "EUR")]
    pub default_currency: String,

    /// Whether the registry holds the ISO 4217 table (`MONEY_ISO_CURRENCIES`).
    #[env("MONEY_ISO_CURRENCIES", default = true)]
    pub iso_currencies: bool,

    /// The currencies the `CurrencyCode` rule accepts; `None` accepts every registered one.
    pub allowed_currencies: Option<Vec<String>>,

    /// The length of currency columns, and the longest custom code (`MONEY_CURRENCY_LENGTH`,
    /// 3–10). Read when the migrations run.
    #[env("MONEY_CURRENCY_LENGTH", default = "3")]
    pub currency_length: Ranged<3, 10>,

    /// P of the `decimal(P, 0)` amount columns (`MONEY_PRECISION`, 19–65).
    #[env("MONEY_PRECISION", default = "38")]
    pub precision: Ranged<19, 65>,

    /// The service-level rounding mode: formatter digit reduction and averages
    /// (`MONEY_ROUNDING`).
    #[env("MONEY_ROUNDING", default = RoundingMode::HalfAwayFromZero)]
    pub rounding: RoundingMode,

    /// `auto`, `intl` or `decimal` (`MONEY_FORMATTER`).
    #[env("MONEY_FORMATTER", default = FormatterDriver::Auto)]
    pub formatter: FormatterDriver,

    /// The formatting locale; `None` follows the application locale (`MONEY_LOCALE`).
    #[env("MONEY_LOCALE")]
    pub locale: Option<String>,

    /// How formatted amounts show the currency.
    #[section(default = CurrencyDisplay::Symbol)]
    pub display: CurrencyDisplay,

    /// The decimal formatter's pattern: `{sign}`, `{amount}`, `{code}` and `{symbol}`.
    #[section(default = "{sign}{amount} {code}")]
    pub fallback_pattern: String,

    /// The decimal formatter's decimal separator, also the parser's outside `en`/`sk`.
    #[section(default = ".")]
    pub decimal_separator: String,

    /// The decimal formatter's grouping separator; empty means no grouping.
    #[section(default = ",")]
    pub thousands_separator: String,

    /// Whether the provider registers the rates migration (`MONEY_RUN_MIGRATIONS`); switch it
    /// off to copy the migration into the application.
    #[env("MONEY_RUN_MIGRATIONS", default = true)]
    pub run_migrations: bool,
}

impl MoneyConfig {
    /// The running application's settings; the defaults outside one.
    pub fn current() -> Self {
        Context::current()
            .and_then(|_| laravel::config().get::<Self>().cloned())
            .unwrap_or_default()
    }
}

/// The `money.exchange` settings.
#[derive(Clone, Debug, Section)]
pub struct ExchangeConfig {
    /// The default driver: `config`, `database`, `ecb`, `chain` or an extension
    /// (`MONEY_EXCHANGE_DRIVER`).
    #[env("MONEY_EXCHANGE_DRIVER", default = "ecb")]
    pub driver: String,

    /// The drivers the `chain` driver tries, in order.
    #[section(default = vec!["database".to_owned(), "ecb".to_owned()])]
    pub chain: Vec<String>,

    /// The currency cross rates go through; `None` disables pivoting.
    #[section(default = "EUR")]
    pub pivot: Option<String>,

    /// How conversions round (`MONEY_EXCHANGE_ROUNDING`).
    #[env("MONEY_EXCHANGE_ROUNDING", default = RoundingMode::HalfEven)]
    pub rounding: RoundingMode,

    /// The timezone "today" means for rate dates (`MONEY_EXCHANGE_TIMEZONE`).
    #[env("MONEY_EXCHANGE_TIMEZONE", default = "Europe/Berlin")]
    pub timezone: String,

    /// How old the newest rate may be before it is refused (`MONEY_EXCHANGE_MAX_AGE_DAYS`).
    #[env("MONEY_EXCHANGE_MAX_AGE_DAYS", default = 7)]
    pub max_age_days: u32,

    /// Whether looked-up rates are cached (`MONEY_EXCHANGE_CACHE`).
    #[env("MONEY_EXCHANGE_CACHE", default = true)]
    pub cache_enabled: bool,

    /// The cache store; `None` is the default store (`MONEY_EXCHANGE_CACHE_STORE`).
    #[env("MONEY_EXCHANGE_CACHE_STORE")]
    pub cache_store: Option<String>,

    /// How long a cached rate lives, in seconds (`MONEY_EXCHANGE_CACHE_TTL`).
    #[env("MONEY_EXCHANGE_CACHE_TTL", default = "3600")]
    pub cache_ttl: Ranged<1, 31_536_000>,

    /// The cache key prefix.
    #[section(default = "money:exchange")]
    pub cache_prefix: String,

    /// The `config` driver's rates: `"EUR/USD" => "1.0854"`.
    pub rates: BTreeMap<String, String>,

    /// The ECB daily feed.
    #[section(default = "https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml")]
    pub ecb_daily_url: String,

    /// The ECB 90-day feed.
    #[section(default = "https://www.ecb.europa.eu/stats/eurofxref/eurofxref-hist-90d.xml")]
    pub ecb_recent_url: String,

    /// The ECB full-history feed.
    #[section(default = "https://www.ecb.europa.eu/stats/eurofxref/eurofxref-hist.xml")]
    pub ecb_history_url: String,

    /// The ECB request timeout, in seconds (`MONEY_ECB_TIMEOUT`).
    #[env("MONEY_ECB_TIMEOUT", default = "10")]
    pub ecb_timeout: Ranged<1, 3600>,

    /// Extra ECB attempts after a failure.
    #[section(default = 2)]
    pub ecb_retries: u32,

    /// The largest ECB response accepted, in bytes.
    #[section(default = 33_554_432)]
    pub ecb_max_bytes: usize,

    /// How long a downloaded ECB feed is cached, in seconds.
    #[section(default = 3600)]
    pub ecb_cache_ttl: u64,

    /// Whether the provider schedules the rates refresh (`MONEY_EXCHANGE_SCHEDULE`).
    #[env("MONEY_EXCHANGE_SCHEDULE", default = false)]
    pub schedule: bool,

    /// When the refresh runs: a five-field cron expression in `refresh_timezone`.
    #[section(default = "30 16 * * 1-5")]
    pub refresh_cron: String,

    /// The timezone of `refresh_cron`.
    #[section(default = "Europe/Berlin")]
    pub refresh_timezone: String,

    /// The source the scheduled refresh fetches from.
    #[section(default = "ecb")]
    pub refresh_source: String,
}

impl ExchangeConfig {
    /// The running application's settings; the defaults outside one.
    pub fn current() -> Self {
        Context::current()
            .and_then(|_| laravel::config().get::<Self>().cloned())
            .unwrap_or_default()
    }
}
