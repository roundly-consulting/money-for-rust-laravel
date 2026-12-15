//! Exchange rates: the rates table, the drivers, the cache, refreshes and the manager.

mod common;

use std::sync::Arc;

use common::{DIR, php_class};
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::{Date, date};
use money_for_rust_laravel::data::{Convert, PruneExchangeRates, RefreshExchangeRates};
use money_for_rust_laravel::events::{ExchangeRatesRefreshFailed, ExchangeRatesRefreshed};
use money_for_rust_laravel::exchange::{
    ArrayExchangeRateProvider, CachingExchangeRateProvider, ChainExchangeRateProvider, DatabaseExchangeRateProvider,
    EcbExchangeRateProvider,
};
use money_for_rust_laravel::models::CurrencyRate;
use money_for_rust_laravel::{
    CurrencyRegistry, EcbFeed, ExchangeApi, ExchangeConfig, ExchangeManager, ExchangeRate, ExchangeRateProvider, Money,
    MoneyBag, MoneyError, Ratio, RoundingMode, iso,
};

const DAILY: &str = include_str!("fixtures/ecb/daily.xml");
const RECENT: &str = include_str!("fixtures/ecb/hist-90d-trimmed.xml");
const HISTORY: &str = include_str!("fixtures/ecb/hist-trimmed.xml");

fn configure() -> laravel::foundation::ApplicationBuilder {
    common::configure()
        .with_envs([("MONEY_EXCHANGE_DRIVER", "database")])
        .with_config(|config, _| config.section_mut::<ExchangeConfig>().ecb_retries = 0)
}

fn create() -> Application {
    configure().create()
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

fn rate(from: &str, to: &str, value: &str, on: Date, source: &str) -> ExchangeRate {
    ExchangeRate::from_decimal(from, to, value, on, source).unwrap_or_else(|error| panic!("{error}"))
}

async fn manager() -> laravel::Result<laravel::container::Inject<ExchangeManager>> {
    laravel::resolve::<ExchangeManager>().await
}

#[laravel::test(app = create)]
async fn the_rates_table_matches_the_php_schema(app: Application) -> laravel::Result<()> {
    let _ = &app;
    if !common::on_sqlite() {
        return Ok(());
    }
    testing_for_rust_laravel::schema::assert_matches_golden(
        DIR,
        "contract/schema.sqlite.json",
        &["money_exchange_rates"],
    )
    .await
}

#[laravel::test(app = create)]
async fn storing_writes_one_row_per_pair_and_day(app: Application) -> laravel::Result<()> {
    on_friday(&app);
    let day = date(2026, 9, 24);
    let result = manager()
        .await?
        .store(vec![
            rate("EUR", "USD", "1.10", day, "ecb"),
            rate("EUR", "USD", "1.1403", day, "ecb"),
            rate("EUR", "JPY", "179.70", date(2026, 9, 25), "ecb"),
        ])
        .await?;
    assert_eq!(
        (result.stored, result.skipped_manual, result.latest_date),
        (2, 0, Some(date(2026, 9, 25)))
    );
    let rows = CurrencyRate::query()
        .order_by(CurrencyRate::quote_currency.asc())
        .get()
        .await?;
    let stored: Vec<(&str, &str, &str)> = rows
        .iter()
        .map(|row| (row.quote_currency.as_str(), row.rate.as_str(), row.source.as_str()))
        .collect();
    assert_eq!(stored, vec![("JPY", "179.7", "ecb"), ("USD", "1.1403", "ecb")]);

    let again = manager()
        .await?
        .store(vec![rate("EUR", "USD", "1.2", day, "ecb")])
        .await?;
    assert_eq!(again.stored, 1);
    assert_eq!(CurrencyRate::query().count().await?, 2);
    Ok(())
}

#[laravel::test(app = create)]
async fn a_manual_rate_is_never_overwritten_by_a_fetched_one(app: Application) -> laravel::Result<()> {
    on_friday(&app);
    let day = date(2026, 9, 24);
    let manual = manager()
        .await?
        .manual(&iso::EUR, &iso::USD, Ratio::of("1.5", 1)?, Some(day))
        .await?;
    assert_eq!((manual.source.as_str(), manual.stored), ("manual", 1));

    let fetched = manager()
        .await?
        .store(vec![rate("EUR", "USD", "1.1", day, "ecb")])
        .await?;
    assert_eq!((fetched.stored, fetched.skipped_manual), (0, 1));
    let row = CurrencyRate::query().first().await?.unwrap_or_else(|| panic!("no row"));
    assert_eq!((row.rate.as_str(), row.source.as_str()), ("1.5", "manual"));

    manager()
        .await?
        .manual(&iso::EUR, &iso::USD, Ratio::of("1.6", 1)?, Some(day))
        .await?;
    let row = CurrencyRate::query().first().await?.unwrap_or_else(|| panic!("no row"));
    assert_eq!(row.rate, "1.6");
    Ok(())
}

#[laravel::test(app = create)]
async fn a_rate_without_a_short_exact_decimal_is_not_stored(app: Application) -> laravel::Result<()> {
    on_friday(&app);
    let third = ExchangeRate::new(
        iso::EUR.clone(),
        iso::USD.clone(),
        Ratio::of(1, 3)?,
        date(2026, 9, 24),
        "ecb",
    )?;
    let error = manager()
        .await?
        .store(vec![third])
        .await
        .err()
        .unwrap_or_else(|| panic!("stored 1/3"));
    assert_eq!(php_class(money_error(&error)), "InvalidExchangeRate");
    assert_eq!(CurrencyRate::query().count().await?, 0);
    Ok(())
}

#[laravel::test(app = create)]
async fn pruning_keeps_manual_rates_unless_asked(app: Application) -> laravel::Result<()> {
    on_friday(&app);
    CurrencyRate::factory()
        .pair("EUR", "USD", "1.1")
        .on(date(2026, 1, 1))
        .from_source("ecb")
        .create()
        .await?;
    CurrencyRate::factory()
        .pair("EUR", "JPY", "170")
        .on(date(2026, 1, 2))
        .from_source("manual")
        .create()
        .await?;
    CurrencyRate::factory()
        .pair("EUR", "GBP", "0.8")
        .on(date(2026, 9, 1))
        .from_source("ecb")
        .create()
        .await?;
    let exchange = manager().await?;

    let pretend = exchange
        .prune(PruneExchangeRates::new(date(2026, 6, 1)).pretend(true))
        .await?;
    assert_eq!((pretend, CurrencyRate::query().count().await?), (1, 3));
    assert_eq!(exchange.prune(PruneExchangeRates::new(date(2026, 6, 1))).await?, 1);
    assert_eq!(
        exchange
            .prune(PruneExchangeRates::new(date(2026, 6, 1)).include_manual(true))
            .await?,
        1
    );
    assert_eq!(CurrencyRate::query().count().await?, 1);
    Ok(())
}

#[laravel::test(app = create)]
async fn the_database_driver_reads_direct_inverse_and_pivot_rates(app: Application) -> laravel::Result<()> {
    on_friday(&app);
    CurrencyRate::factory()
        .pair("EUR", "USD", "1.25")
        .on(date(2026, 9, 23))
        .create()
        .await?;
    CurrencyRate::factory()
        .pair("EUR", "USD", "1.1")
        .on(date(2026, 9, 24))
        .create()
        .await?;
    CurrencyRate::factory()
        .pair("JPY", "EUR", "0.005")
        .on(date(2026, 9, 24))
        .create()
        .await?;
    let provider = DatabaseExchangeRateProvider::new(&ExchangeConfig::current());

    let direct = provider.rate(&iso::EUR, &iso::USD, None).await?;
    assert_eq!(
        (direct.decimal(4, RoundingMode::HalfEven)?, direct.date()),
        ("1.1000".to_owned(), date(2026, 9, 24))
    );
    let older = provider.rate(&iso::EUR, &iso::USD, Some(date(2026, 9, 23))).await?;
    assert_eq!(older.decimal(2, RoundingMode::HalfEven)?, "1.25");
    let inverse = provider.rate(&iso::USD, &iso::EUR, None).await?;
    assert_eq!(inverse.rate().to_string(), "10/11");
    let pivot = provider.rate(&iso::JPY, &iso::USD, None).await?;
    assert_eq!(
        (pivot.rate().to_string(), pivot.source()),
        ("11/2000".to_owned(), "manual")
    );
    let identity = provider.rate(&iso::USD, &iso::USD, None).await?;
    assert_eq!((identity.rate(), identity.source()), (&Ratio::one(), "database"));

    let missing = provider
        .rate(&iso::EUR, &iso::GBP, None)
        .await
        .err()
        .unwrap_or_else(|| panic!("found GBP"));
    assert_eq!(php_class(money_error(&missing)), "ExchangeRateUnavailable");
    let future = provider.rate(&iso::EUR, &iso::USD, Some(date(2026, 9, 28))).await.err();
    assert_eq!(
        future.map(|error| php_class(money_error(&error))),
        Some("ExchangeRateUnavailable")
    );
    Ok(())
}

#[laravel::test(app = create)]
async fn the_database_driver_refuses_a_stale_rate(app: Application) -> laravel::Result<()> {
    on_friday(&app);
    CurrencyRate::factory()
        .pair("EUR", "USD", "1.1")
        .on(date(2026, 9, 1))
        .create()
        .await?;
    let provider = DatabaseExchangeRateProvider::new(&ExchangeConfig::current());
    let error = provider
        .rate(&iso::EUR, &iso::USD, None)
        .await
        .err()
        .unwrap_or_else(|| panic!("stale rate used"));
    assert!(error.to_string().contains("2026-09-01"), "{error}");
    assert_eq!(php_class(money_error(&error)), "ExchangeRateUnavailable");
    assert!(
        provider
            .rate(&iso::EUR, &iso::USD, Some(date(2026, 9, 5)))
            .await
            .is_ok()
    );
    Ok(())
}

#[laravel::test(app = create)]
async fn the_config_driver_reads_configured_rates_through_the_pivot(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let provider = ArrayExchangeRateProvider::new([("EUR/USD", "1.25"), ("EUR/GBP", "0.8")], Some("EUR"), "config")?;
    let cross = provider.rate(&iso::USD, &iso::GBP, Some(date(2026, 9, 24))).await?;
    assert_eq!(cross.rate().to_string(), "16/25");
    let missing = provider
        .rate(&iso::USD, &iso::JPY, None)
        .await
        .err()
        .unwrap_or_else(|| panic!("found JPY"));
    assert_eq!(php_class(money_error(&missing)), "ExchangeRateUnavailable");
    let invalid = ArrayExchangeRateProvider::new([("EURUSD", "1.25")], None, "config").err();
    assert!(invalid.is_some());
    Ok(())
}

#[laravel::test(app = create)]
async fn the_ecb_driver_reads_the_daily_and_recent_feeds(app: Application) -> laravel::Result<()> {
    on_friday(&app);
    let http = client::fake()
        .with("*eurofxref-daily.xml", DAILY)
        .with("*eurofxref-hist-90d.xml", RECENT)
        .prevent_stray_requests();
    let provider = EcbExchangeRateProvider::new(CurrencyRegistry::default(), ExchangeConfig::current());

    let latest = provider.rate(&iso::EUR, &iso::USD, None).await?;
    assert_eq!(
        (latest.decimal(4, RoundingMode::HalfEven)?, latest.source()),
        ("1.1403".to_owned(), "ecb")
    );
    let cross = provider.rate(&iso::USD, &iso::JPY, None).await?;
    assert_eq!(cross.rate(), &Ratio::of("179.70", "1.1403")?);
    let earlier = provider.rate(&iso::EUR, &iso::USD, Some(date(2026, 9, 24))).await?;
    assert_eq!(earlier.decimal(4, RoundingMode::HalfEven)?, "1.1367");
    let sunday = provider.rate(&iso::EUR, &iso::USD, Some(date(2026, 9, 27))).await.err();
    assert_eq!(
        sunday.map(|error| php_class(money_error(&error))),
        Some("ExchangeRateUnavailable")
    );

    provider.rate(&iso::EUR, &iso::GBP, None).await?;
    http.assert_sent_count(2);
    Ok(())
}

#[laravel::test(app = create)]
async fn the_ecb_driver_refuses_old_and_broken_feeds(app: Application) -> laravel::Result<()> {
    on_friday(&app);
    let _http = client::fake()
        .with("*eurofxref-daily.xml", include_str!("fixtures/ecb/doctype.xml"))
        .with("*eurofxref-hist-90d.xml", 503);
    let provider = EcbExchangeRateProvider::new(CurrencyRegistry::default(), ExchangeConfig::current());
    let doctype = provider
        .rate(&iso::EUR, &iso::USD, None)
        .await
        .err()
        .unwrap_or_else(|| panic!("read a DOCTYPE"));
    assert_eq!(php_class(money_error(&doctype)), "ExchangeRateFetchFailed");
    let status = provider.rate(&iso::EUR, &iso::USD, Some(date(2026, 9, 1))).await.err();
    let status = status.unwrap_or_else(|| panic!("read a 503"));
    assert!(status.to_string().contains("503"), "{status}");
    let ancient = provider.rate(&iso::EUR, &iso::USD, Some(date(2026, 1, 1))).await.err();
    assert_eq!(
        ancient.map(|error| php_class(money_error(&error))),
        Some("ExchangeRateUnavailable")
    );
    Ok(())
}

#[laravel::test(app = create)]
async fn a_refresh_stores_the_feed_and_reports_it(app: Application) -> laravel::Result<()> {
    on_friday(&app);
    let events = laravel::event::fake();
    let _http = client::fake()
        .with("*eurofxref-hist.xml", HISTORY)
        .with("*eurofxref-daily.xml", DAILY);

    let history = manager()
        .await?
        .refresh(
            RefreshExchangeRates::new("ecb")
                .feed(EcbFeed::History)
                .from(date(2026, 9, 17)),
        )
        .await?;
    assert_eq!(
        (history.source.as_str(), history.latest_date),
        ("ecb", Some(date(2026, 9, 18)))
    );
    assert_eq!(
        CurrencyRate::query()
            .filter(CurrencyRate::effective_date.lt(date(2026, 9, 17)))
            .count()
            .await?,
        0
    );
    assert_eq!(
        CurrencyRate::query().count().await?,
        u64::try_from(history.stored).unwrap_or_default()
    );

    let daily = manager().await?.refresh(RefreshExchangeRates::default()).await?;
    assert_eq!(daily.latest_date, Some(date(2026, 9, 25)));
    events.assert_dispatched_times::<ExchangeRatesRefreshed>(2);

    let unknown = manager().await?.refresh(RefreshExchangeRates::new("nope")).await.err();
    assert_eq!(
        unknown.map(|error| php_class(money_error(&error))),
        Some("InvalidMoneyConfiguration")
    );
    events.assert_dispatched_where::<ExchangeRatesRefreshFailed>(|event| event.source == "nope");
    Ok(())
}

#[laravel::test(app = create)]
async fn the_chain_falls_through_to_the_next_driver(app: Application) -> laravel::Result<()> {
    on_friday(&app);
    let _http = client::fake().with("*eurofxref-daily.xml", DAILY);
    let exchange = manager().await?;
    let rate = exchange
        .provider(Some("chain"))?
        .rate(&iso::EUR, &iso::USD, None)
        .await?;
    assert_eq!(rate.source(), "ecb");

    let empty = ChainExchangeRateProvider::new(vec![(
        "database".to_owned(),
        Arc::new(DatabaseExchangeRateProvider::new(&ExchangeConfig::current())) as Arc<dyn ExchangeRateProvider>,
    )]);
    let error = empty
        .rate(&iso::EUR, &iso::USD, None)
        .await
        .err()
        .unwrap_or_else(|| panic!("found a rate"));
    assert!(error.to_string().contains("database:"), "{error}");
    Ok(())
}

#[laravel::test(app = create)]
async fn cached_rates_are_dropped_when_rates_are_stored(app: Application) -> laravel::Result<()> {
    on_friday(&app);
    CurrencyRate::factory()
        .pair("EUR", "USD", "1.1")
        .on(date(2026, 9, 24))
        .create()
        .await?;
    let database = Arc::new(DatabaseExchangeRateProvider::new(&ExchangeConfig::current()));
    let cached = CachingExchangeRateProvider::new(database, "database", &ExchangeConfig::current());
    assert_eq!(
        cached.rate(&iso::EUR, &iso::USD, None).await?.rate().to_string(),
        "11/10"
    );

    CurrencyRate::query().delete().await?;
    assert_eq!(
        cached.rate(&iso::EUR, &iso::USD, None).await?.rate().to_string(),
        "11/10"
    );

    manager()
        .await?
        .store(vec![rate("EUR", "USD", "1.2", date(2026, 9, 24), "ecb")])
        .await?;
    assert_eq!(cached.rate(&iso::EUR, &iso::USD, None).await?.rate().to_string(), "6/5");
    Ok(())
}

#[laravel::test(app = create)]
async fn the_manager_converts_with_the_configured_driver(app: Application) -> laravel::Result<()> {
    on_friday(&app);
    CurrencyRate::factory()
        .pair("EUR", "USD", "1.0854")
        .on(date(2026, 9, 24))
        .create()
        .await?;
    let exchange = money_for_rust_laravel::exchange().await?;
    let euros = Money::of_minor(1050, &iso::EUR)?;
    assert_eq!(
        exchange.convert(&euros, &iso::USD, Convert::new()).await?.minor(),
        "1140"
    );
    let up = Convert::new()
        .rounding(RoundingMode::PositiveInfinity)
        .on(date(2026, 9, 24));
    let conversion = exchange.convert_with_rate(&euros, &iso::USD, up).await?;
    assert_eq!(
        (conversion.converted.minor(), conversion.rate.source()),
        ("1140".to_owned(), "manual")
    );
    let same = exchange.convert_with_rate(&euros, &iso::EUR, Convert::new()).await?;
    assert_eq!((same.converted, same.rate.source()), (euros.clone(), "identity"));

    let unknown = exchange
        .convert(&euros, &iso::USD, Convert::new().driver("nope"))
        .await
        .err();
    assert_eq!(
        unknown.map(|error| php_class(money_error(&error))),
        Some("InvalidMoneyConfiguration")
    );
    let config = exchange
        .convert(&euros, &iso::USD, Convert::new().driver("config"))
        .await
        .err();
    assert_eq!(
        config.map(|error| php_class(money_error(&error))),
        Some("ExchangeRateUnavailable")
    );

    assert_eq!(euros.convert_to(&iso::USD, None).await?.minor(), "1140");
    let bag = MoneyBag::of([&euros, &Money::of_minor(1085, &iso::USD)?])?;
    assert_eq!(bag.total(&iso::USD, None, None).await?.minor(), "2225");
    Ok(())
}

#[laravel::test(app = create)]
async fn extensions_add_drivers_and_sources(app: Application) -> laravel::Result<()> {
    on_friday(&app);
    let exchange = manager().await?;
    let fixed = ArrayExchangeRateProvider::new([("EUR/USD", "2")], None, "fixed")?;
    exchange.extend("fixed", Arc::new(fixed));
    let euros = Money::of_minor(100, &iso::EUR)?;
    let converted = exchange
        .convert(&euros, &iso::USD, Convert::new().driver("fixed"))
        .await?;
    assert_eq!(converted.minor(), "200");

    let not_a_source = exchange.refresh(RefreshExchangeRates::new("database")).await.err();
    assert_eq!(
        not_a_source.map(|error| php_class(money_error(&error))),
        Some("InvalidMoneyConfiguration")
    );
    Ok(())
}

fn with_config_rates() -> Application {
    configure()
        .with_envs([("MONEY_EXCHANGE_DRIVER", "config")])
        .with_config(|config, _| {
            config.section_mut::<ExchangeConfig>().rates =
                [("EUR/USD".to_owned(), "1.25".to_owned())].into_iter().collect();
        })
        .create()
}

#[laravel::test(app = with_config_rates)]
async fn the_config_driver_reads_the_rates_setting(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let dollars = Money::of_minor(125, &iso::USD)?;
    assert_eq!(dollars.convert_to(&iso::EUR, None).await?.minor(), "100");
    Ok(())
}

fn tiny_feeds() -> Application {
    configure()
        .with_config(|config, _| config.section_mut::<ExchangeConfig>().ecb_max_bytes = 64)
        .create()
}

#[laravel::test(app = tiny_feeds)]
async fn the_ecb_driver_refuses_oversized_malformed_and_unreachable_feeds(app: Application) -> laravel::Result<()> {
    on_friday(&app);
    let _http = client::fake()
        .with("*eurofxref-daily.xml", DAILY)
        .with("*eurofxref-hist-90d.xml", client::failed_connection());
    let provider = EcbExchangeRateProvider::new(CurrencyRegistry::default(), ExchangeConfig::current());
    let large = provider
        .rate(&iso::EUR, &iso::USD, None)
        .await
        .err()
        .unwrap_or_else(|| panic!("read a large feed"));
    assert!(large.to_string().contains("64"), "{large}");
    let offline = provider.rate(&iso::EUR, &iso::USD, Some(date(2026, 9, 1))).await.err();
    assert_eq!(
        offline.map(|error| php_class(money_error(&error))),
        Some("ExchangeRateFetchFailed")
    );
    Ok(())
}

#[laravel::test(app = create)]
async fn a_malformed_feed_is_refused(app: Application) -> laravel::Result<()> {
    on_friday(&app);
    let _http = client::fake().with("*eurofxref-daily.xml", include_str!("fixtures/ecb/malformed.xml"));
    let events = laravel::event::fake();
    let error = manager().await?.refresh(RefreshExchangeRates::default()).await.err();
    assert_eq!(
        error.map(|error| php_class(money_error(&error))),
        Some("ExchangeRateFetchFailed")
    );
    events.assert_dispatched::<ExchangeRatesRefreshFailed>();
    Ok(())
}

/// A store failing in a later chunk keeps nothing of the earlier ones, so a cached lookup never
/// serves rates the table no longer agrees with.
#[laravel::test(app = create)]
async fn a_store_failing_in_a_later_chunk_writes_nothing(app: Application) -> laravel::Result<()> {
    on_friday(&app);
    if laravel::db::default_connection()?.driver() != laravel::db::Driver::Sqlite {
        return Ok(());
    }
    let connection = laravel::db::default_connection()?;
    laravel::db::query!(
        connection,
        "create trigger refuse_gbp before insert on money_exchange_rates when new.quote_currency = 'GBP' \
         begin select raise(abort, 'refused'); end"
    )
    .statement()
    .await?;
    let mut rates: Vec<ExchangeRate> = (0..500)
        .map(|day| {
            rate(
                "EUR",
                "USD",
                "1.1",
                date(2020, 1, 1) + laravel::time::ToSpan::days(day),
                "ecb",
            )
        })
        .collect();
    rates.push(rate("EUR", "GBP", "0.8", date(2026, 9, 24), "ecb"));
    assert!(manager().await?.store(rates).await.is_err());
    assert_eq!(
        CurrencyRate::query().count().await?,
        0,
        "the first chunk was rolled back"
    );
    Ok(())
}

/// The most retries a host can set still reads the feed (no overflow on the attempt count).
#[laravel::test(app = create)]
async fn the_most_ecb_retries_still_read_the_feed(app: Application) -> laravel::Result<()> {
    on_friday(&app);
    let _http = client::fake()
        .with("*eurofxref-daily.xml", DAILY)
        .prevent_stray_requests();
    let mut config = ExchangeConfig::current();
    config.ecb_retries = u32::MAX;
    let provider = EcbExchangeRateProvider::new(CurrencyRegistry::default(), config);
    provider.rate(&iso::EUR, &iso::USD, None).await?;
    Ok(())
}
