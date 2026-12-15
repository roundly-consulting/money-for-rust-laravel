//! The exchange fake: static rates, and recorded calls instead of network and database work.

mod common;

use std::sync::Arc;

use laravel::testing::prelude::*;
use laravel::time::civil::date;
use money_for_rust_laravel::data::{Convert, PruneExchangeRates, RefreshExchangeRates};
use money_for_rust_laravel::{EcbFeed, ExchangeApi, ExchangeFake, ExchangeRate, Money, Ratio, exchange, iso};

type Check<'a> = Box<dyn Fn() + 'a>;

fn fake() -> ExchangeFake {
    ExchangeFake::new([("EUR/USD", "1.10"), ("EUR/GBP", "0.80")]).unwrap_or_else(|error| panic!("{error}"))
}

#[laravel::test(app = common::create)]
async fn the_fake_converts_with_its_rates_and_records_everything(app: Application) -> laravel::Result<()> {
    let fake = Arc::new(fake());
    app.swap_as(fake.clone() as Arc<dyn ExchangeApi>);
    let exchange = exchange().await?;
    fake.assert_nothing_requested();
    fake.assert_nothing_refreshed();
    fake.assert_nothing_queued();
    fake.assert_nothing_stored();
    fake.assert_nothing_pruned();

    let pounds = exchange
        .convert(&Money::of_minor(1100, "USD")?, &iso::GBP, Convert::new())
        .await?;
    assert_eq!(pounds.minor(), "800");
    fake.assert_rate_requested("usd", "gbp");
    assert_eq!(fake.requested(), ["USD/GBP"]);

    exchange
        .refresh(RefreshExchangeRates::new("ecb").feed(EcbFeed::Recent))
        .await?;
    fake.assert_refreshed(None, None);
    fake.assert_refreshed(Some("ecb"), Some(EcbFeed::Recent));
    assert!(exchange.refresh(RefreshExchangeRates::new("nope")).await.is_err());

    exchange.refresh_later(RefreshExchangeRates::default()).await?;
    fake.assert_refresh_queued(Some("ecb"), Some(EcbFeed::Daily));

    let rate = ExchangeRate::from_decimal("EUR", "JPY", "170.5", date(2026, 9, 24), "ecb")?;
    let stored = exchange.store(vec![rate]).await?;
    assert_eq!((stored.stored, stored.latest_date), (1, Some(date(2026, 9, 24))));
    exchange
        .manual(&iso::EUR, &iso::CHF, Ratio::of("0.94", 1)?, None)
        .await?;
    fake.assert_stored("eur", "jpy", Some("170.5"), Some("ecb"));
    fake.assert_stored("EUR", "CHF", None, Some("manual"));
    let third = ExchangeRate::new(
        iso::EUR.clone(),
        iso::USD.clone(),
        Ratio::of(1, 3)?,
        date(2026, 9, 24),
        "ecb",
    )?;
    assert!(exchange.store(vec![third]).await.is_err());

    assert_eq!(exchange.prune(PruneExchangeRates::new(date(2026, 1, 1))).await?, 0);
    fake.assert_pruned(None);
    fake.assert_pruned(Some(date(2026, 1, 1)));
    assert_eq!(
        (
            fake.refreshed().len(),
            fake.queued().len(),
            fake.stored().len(),
            fake.pruned().len()
        ),
        (1, 1, 2, 1)
    );
    Ok(())
}

#[test]
fn the_fake_reads_cross_rates_through_a_pivot() {
    let fake = ExchangeFake::with_pivot([("USD/EUR", "0.5"), ("USD/GBP", "0.4")], Some("USD"))
        .unwrap_or_else(|error| panic!("{error}"));
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap_or_else(|error| panic!("{error}"));
    let rate = runtime.block_on(money_for_rust_laravel::ExchangeRateProvider::rate(
        &fake,
        &iso::EUR,
        &iso::GBP,
        None,
    ));
    assert_eq!(rate.map(|rate| rate.rate().to_string()).ok().as_deref(), Some("4/5"));
}

#[test]
#[should_panic(expected = "The exchange rate [EUR/USD] was not requested.")]
fn a_missing_lookup_fails() {
    fake().assert_rate_requested("EUR", "USD");
}

#[test]
#[should_panic(expected = "No exchange-rate refresh was refreshed from [ecb] with the [history] feed.")]
fn a_missing_refresh_fails() {
    fake().assert_refreshed(Some("ecb"), Some(EcbFeed::History));
}

#[test]
#[should_panic(expected = "No exchange-rate refresh was queued.")]
fn a_missing_queued_refresh_fails() {
    fake().assert_refresh_queued(None, None);
}

#[test]
#[should_panic(expected = "No exchange rate [EUR/USD] matching the expectation was stored.")]
fn a_missing_store_fails() {
    fake().assert_stored("EUR", "USD", None, None);
}

#[test]
#[should_panic(expected = "Exchange rates were not pruned before [2026-01-01].")]
fn a_missing_prune_fails() {
    fake().assert_pruned(Some(date(2026, 1, 1)));
}

#[test]
#[should_panic(expected = "Exchange rates were not pruned.")]
fn no_prune_fails() {
    fake().assert_pruned(None);
}

#[laravel::test(app = common::create)]
async fn recorded_calls_fail_the_nothing_assertions(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let fake = fake();
    let exchange: &dyn ExchangeApi = &fake;
    exchange
        .convert(&Money::of_minor(1, "EUR")?, &iso::USD, Convert::new())
        .await?;
    exchange.refresh(RefreshExchangeRates::default()).await?;
    exchange.refresh_later(RefreshExchangeRates::default()).await?;
    exchange
        .manual(&iso::EUR, &iso::USD, Ratio::one(), Some(date(2026, 1, 1)))
        .await?;
    exchange.prune(PruneExchangeRates::new(date(2026, 1, 1))).await?;
    let checks: [(&str, Check<'_>); 5] = [
        (
            "Exchange rates were requested: EUR/USD",
            Box::new(|| fake.assert_nothing_requested()),
        ),
        (
            "1 exchange-rate refresh(es) ran.",
            Box::new(|| fake.assert_nothing_refreshed()),
        ),
        (
            "1 exchange-rate refresh(es) were queued.",
            Box::new(|| fake.assert_nothing_queued()),
        ),
        (
            "1 exchange rate(s) were stored.",
            Box::new(|| fake.assert_nothing_stored()),
        ),
        (
            "1 exchange-rate prune(s) ran.",
            Box::new(|| fake.assert_nothing_pruned()),
        ),
    ];
    for (message, check) in checks {
        let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(check)).err();
        let text = panic
            .and_then(|payload| payload.downcast_ref::<String>().cloned())
            .unwrap_or_default();
        assert_eq!(text, message);
    }
    Ok(())
}

/// One rate per pair and day, the last one winning, as the real store's upsert keeps it.
#[laravel::test(app = common::create)]
async fn the_fake_keeps_the_last_rate_per_pair_and_day(app: Application) -> laravel::Result<()> {
    let fake = Arc::new(fake());
    app.swap_as(fake.clone() as Arc<dyn ExchangeApi>);
    let day = date(2026, 9, 24);
    let stored = exchange()
        .await?
        .store(vec![
            ExchangeRate::from_decimal("EUR", "USD", "1.1", day, "ecb")?,
            ExchangeRate::from_decimal("EUR", "USD", "1.2", day, "ecb")?,
        ])
        .await?;
    assert_eq!(stored.stored, 1);
    assert_eq!(fake.stored().len(), 1);
    fake.assert_stored("EUR", "USD", Some("1.2"), None);
    Ok(())
}
