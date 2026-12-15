//! Regressions from the wave 2a dual review: hostile feeds, odd configuration, poisoned caches
//! and stored rows the PHP twin reads.

mod common;

use common::php_class;
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use laravel::time::{Timestamp, ToSpan};
use money_for_rust_laravel::exchange::{
    ArrayExchangeRateProvider, DatabaseExchangeRateProvider, EcbExchangeRateProvider,
};
use money_for_rust_laravel::models::CurrencyRate;
use money_for_rust_laravel::{
    Currency, CurrencyRegistry, ExchangeConfig, ExchangeFake, ExchangeRateProvider, InvalidAmount, InvalidMoneyValue,
    Money, MoneyError, MoneyJson, RoundingMode, currencies, iso, minor_units,
};
use serde_json::json;

const DAILY: &str = include_str!("fixtures/ecb/daily.xml");

fn create() -> Application {
    common::configure()
        .with_config(|config, _| config.section_mut::<ExchangeConfig>().ecb_retries = 0)
        .create()
}

fn create_never_stale() -> Application {
    common::configure()
        .with_envs([("MONEY_EXCHANGE_MAX_AGE_DAYS", "100000000")])
        .create()
}

fn on_friday(app: &Application) {
    app.travel_to(
        "2026-09-25T14:00:00Z"
            .parse::<Timestamp>()
            .unwrap_or_else(|error| panic!("{error}")),
    );
}

fn money_error(error: &laravel::Error) -> &MoneyError {
    error
        .downcast_ref::<MoneyError>()
        .unwrap_or_else(|| panic!("not a money error: {error}"))
}

#[laravel::test(app = create)]
async fn a_deeply_nested_feed_is_malformed_not_a_stack_overflow(app: Application) -> laravel::Result<()> {
    on_friday(&app);
    let depth = 100_000;
    let body = format!("{}{}", "<a>".repeat(depth), "</a>".repeat(depth));
    let _http = client::fake().with("*eurofxref-daily.xml", body);
    let provider = EcbExchangeRateProvider::new(CurrencyRegistry::default(), ExchangeConfig::current());
    let error = provider
        .rate(&iso::EUR, &iso::USD, None)
        .await
        .err()
        .unwrap_or_else(|| panic!("a nested feed must fail"));
    assert_eq!(php_class(money_error(&error)), "ExchangeRateFetchFailed");
    assert!(error.to_string().contains("not well-formed XML"), "{error}");
    Ok(())
}

#[laravel::test(app = create_never_stale)]
async fn a_huge_max_age_never_panics(app: Application) -> laravel::Result<()> {
    on_friday(&app);
    CurrencyRate::factory()
        .pair("EUR", "USD", "1.1")
        .on(date(2026, 1, 1))
        .create()
        .await?;
    let provider = DatabaseExchangeRateProvider::new(&ExchangeConfig::current());
    let rate = provider.rate(&iso::EUR, &iso::USD, None).await?;
    assert_eq!(rate.rate().to_decimal(4, RoundingMode::HalfEven)?, "1.1000");
    app.command("money:rates:prune --keep-days=99999999 --pretend")
        .await
        .assert_successful();
    Ok(())
}

#[test]
fn a_lowercase_pivot_still_crosses() -> Result<(), MoneyError> {
    let provider = ArrayExchangeRateProvider::new([("EUR/USD", "1.1"), ("EUR/GBP", "0.8")], Some("eur"), "config")?;
    let usd = Currency::of("USD")?;
    let gbp = Currency::of("GBP")?;
    futures_block_on(async {
        let rate = provider
            .rate(&usd, &gbp, Some(date(2026, 1, 1)))
            .await
            .unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(
            rate.rate().to_decimal(6, RoundingMode::HalfEven).unwrap_or_default(),
            "0.727273"
        );
    });
    let fake = ExchangeFake::with_pivot([("EUR/USD", "1.1"), ("EUR/GBP", "0.8")], Some("eur"))?;
    futures_block_on(async {
        fake.rate(&usd, &gbp, Some(date(2026, 1, 1)))
            .await
            .unwrap_or_else(|error| panic!("{error}"));
    });
    Ok(())
}

fn futures_block_on(future: impl Future<Output = ()>) {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap_or_else(|error| panic!("{error}"))
        .block_on(future);
}

#[laravel::test(app = create)]
async fn a_poisoned_feed_cache_entry_is_a_miss(app: Application) -> laravel::Result<()> {
    on_friday(&app);
    let _http = client::fake().with("*eurofxref-daily.xml", DAILY);
    laravel::cache::put("money:exchange:ecb:feed:daily", "not a feed", 3600.seconds()).await?;
    let provider = EcbExchangeRateProvider::new(CurrencyRegistry::default(), ExchangeConfig::current());
    provider.rate(&iso::EUR, &iso::USD, None).await?;
    let rewritten: Option<serde_json::Value> = laravel::cache::get("money:exchange:ecb:feed:daily").await?;
    assert!(rewritten.is_some_and(|feed| feed.is_array()));
    Ok(())
}

#[laravel::test(app = create)]
async fn a_poisoned_generation_and_rate_entry_are_misses(app: Application) -> laravel::Result<()> {
    on_friday(&app);
    let _http = client::fake().with("*eurofxref-daily.xml", DAILY);
    laravel::cache::put("money:exchange:generation", 5, 3600.seconds()).await?;
    money_for_rust_laravel::exchange()
        .await?
        .rate(&iso::EUR, &iso::USD, None)
        .await?;
    let generation: Option<serde_json::Value> = laravel::cache::get("money:exchange:generation").await?;
    let generation = generation
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_else(|| panic!("the generation was not rewritten"));
    let key = format!("money:exchange:{generation}:ecb:EUR:JPY:latest");
    laravel::cache::put(&key, json!({ "num": 5 }), 3600.seconds()).await?;
    money_for_rust_laravel::exchange()
        .await?
        .rate(&iso::EUR, &iso::JPY, None)
        .await?;
    let rewritten: Option<serde_json::Value> = laravel::cache::get(&key).await?;
    assert!(
        rewritten.is_some_and(|entry| entry["num"].is_string()),
        "the poisoned rate entry was not replaced"
    );
    Ok(())
}

#[test]
fn currency_codes_fold_ascii_only() {
    assert!(currencies().find("ſek").is_none());
    assert!(currencies().find("ıdr").is_none());
    assert!(currencies().find("\u{a0}EUR").is_none());
    assert!(Currency::of("ıſk").is_err());
    assert!(Money::of_major("1", "ſek").is_err());
    assert!(Currency::custom("ſx", 0, None, None).is_err());
    assert_eq!(
        currencies().find(" eur\n").map(|currency| currency.code().to_owned()),
        Some("EUR".to_owned())
    );
}

#[test]
fn money_json_reads_the_decimal_key_too() -> Result<(), MoneyError> {
    let decimal_only = MoneyJson::read("price", &json!({ "decimal": "10.50", "currency": "EUR" }))?;
    assert_eq!(
        decimal_only.map(|money| money.to_string()),
        Some("10.50 EUR".to_owned())
    );
    let tampered = MoneyJson::read(
        "price",
        &json!({ "minor": "1050", "decimal": "99.00", "currency": "EUR" }),
    );
    assert!(
        matches!(
            tampered,
            Err(MoneyError::InvalidAmount(InvalidAmount::Inconsistent { .. }))
        ),
        "{tampered:?}"
    );
    Ok(())
}

#[test]
fn minor_units_has_the_php_helpers() -> Result<(), MoneyError> {
    assert_eq!(minor_units::normalize("007")?, "7");
    assert_eq!(minor_units::normalize("-0")?, "0");
    assert_eq!(minor_units::normalize(-12)?, "-12");
    assert_eq!(
        minor_units::rescale(123_450, 2, 0, RoundingMode::HalfAwayFromZero)?,
        "1235"
    );
    assert_eq!(
        minor_units::rescale(123_450, 2, 0, RoundingMode::HalfTowardsZero)?,
        "1234"
    );
    assert_eq!(
        minor_units::rescale(-123_450, 2, 0, RoundingMode::HalfAwayFromZero)?,
        "-1235"
    );
    assert_eq!(
        minor_units::rescale(i64::MAX, 0, 6, RoundingMode::HalfAwayFromZero)?,
        "9223372036854775807000000"
    );
    assert_eq!(minor_units::rescale(0, 0, 6, RoundingMode::HalfAwayFromZero)?, "0");
    assert_eq!(minor_units::rescale(5, 2, 2, RoundingMode::HalfAwayFromZero)?, "5");
    assert!(matches!(
        minor_units::rescale("9".repeat(60).as_str(), 0, 6, RoundingMode::HalfAwayFromZero),
        Err(MoneyError::AmountOverflow(_))
    ));
    assert!(matches!(
        minor_units::rescale(1, 37, 0, RoundingMode::HalfAwayFromZero),
        Err(MoneyError::InvalidAmount(InvalidAmount::Scale { .. }))
    ));
    assert_eq!(minor_units::from_decimal("10.5", 2, None)?, "1050");
    assert_eq!(
        minor_units::from_decimal("10.555", 2, Some(RoundingMode::HalfEven))?,
        "1056"
    );
    assert_eq!(minor_units::from_decimal("-0.001", 3, None)?, "-1");
    assert!(matches!(
        minor_units::from_decimal("10.555", 2, None),
        Err(MoneyError::RoundingNecessary { .. })
    ));
    assert!(matches!(
        minor_units::from_decimal("1", 37, None),
        Err(MoneyError::InvalidAmount(InvalidAmount::Scale { .. }))
    ));
    assert_eq!(minor_units::to_i64("9223372036854775807")?, i64::MAX);
    assert_eq!(minor_units::to_i64(-5)?, -5);
    assert!(matches!(
        minor_units::to_i64("9223372036854775808"),
        Err(MoneyError::AmountOverflow(_))
    ));
    Ok(())
}

#[test]
fn corrupt_stored_values_are_server_errors() {
    let corrupt = MoneyError::from(InvalidMoneyValue::Corrupt {
        key: "price".to_owned(),
        reason: "bad".to_owned(),
    });
    assert_eq!(laravel::Error::from(corrupt).status().as_u16(), 500);
    let missing = MoneyError::from(InvalidMoneyValue::MissingCurrency {
        key: "price".to_owned(),
        column: "price_currency".to_owned(),
    });
    assert_eq!(laravel::Error::from(missing).status().as_u16(), 500);
}

#[laravel::test(app = create)]
async fn the_queued_refresh_goes_through_the_swapped_api(app: Application) -> laravel::Result<()> {
    let fake = std::sync::Arc::new(ExchangeFake::new([("EUR/USD", "1.10")])?);
    app.swap_as(fake.clone() as std::sync::Arc<dyn money_for_rust_laravel::ExchangeApi>);
    money_for_rust_laravel::jobs::RefreshExchangeRates {
        source: "ecb".to_owned(),
        feed: "recent".to_owned(),
        from: None,
        to: None,
    }
    .dispatch()
    .await?;
    fake.assert_refreshed(Some("ecb"), Some(money_for_rust_laravel::EcbFeed::Recent));
    Ok(())
}

fn create_with_a_broken_queue() -> Application {
    common::configure()
        .with_envs([("QUEUE_CONNECTION", "database")])
        .create()
}

#[laravel::test(app = create_with_a_broken_queue)]
async fn a_failed_dispatch_releases_the_unique_lock(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let exchange = money_for_rust_laravel::exchange().await?;
    let input = money_for_rust_laravel::data::RefreshExchangeRates::default();
    assert!(
        exchange.refresh_later(input).await.is_err(),
        "the database queue has no jobs table"
    );
    assert!(!laravel::cache::has("money:exchange:refresh:ecb:daily").await?);
    Ok(())
}

/// A JSON integer above `i64::MAX` decodes to a float in PHP, which refuses it: so does Rust.
#[test]
fn a_json_minor_above_the_largest_integer_is_refused() {
    let payload = json!({ "minor": 9_223_372_036_854_775_808_u64, "currency": "EUR" });
    assert!(
        matches!(
            Money::from_json(&payload),
            Err(MoneyError::InvalidAmount(InvalidAmount::Float { .. }))
        ),
        "{:?}",
        Money::from_json(&payload)
    );
    assert!(MoneyJson::read("price", &payload).is_err());
}

/// Error texts reach HTTP responses: they name the Rust API, never the PHP twin's.
#[test]
fn error_messages_name_the_rust_api() {
    let mut registry = CurrencyRegistry::new(true, 10);
    let custom = Currency::custom("LOYALTY", 0, None, None).unwrap_or_else(|error| panic!("{error}"));
    let _ = registry.register(custom.clone(), false);
    let messages = [
        Money::of_minor(1, "NOPE").err().map(|error| error.to_string()),
        registry.register(custom, false).err().map(|error| error.to_string()),
        Money::of_minor("99999999999999999999", "EUR")
            .and_then(|money| money.minor_i64())
            .err()
            .map(|error| error.to_string()),
    ];
    for message in messages {
        let message = message.unwrap_or_else(|| panic!("an error"));
        for php in [
            "Currencies::register",
            "money.currencies.custom",
            "minorInt",
            "replace: true",
        ] {
            assert!(!message.contains(php), "{message}");
        }
    }
}
