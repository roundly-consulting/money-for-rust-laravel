//! The README's usage example, run as written.

mod common;

use std::sync::Arc;

use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use money_for_rust_laravel::data::Convert;
use money_for_rust_laravel::models::CurrencyRate;
use money_for_rust_laravel::{
    ExchangeApi, ExchangeFake, Money, MoneyServiceProvider, RoundingMode, TaxRate, exchange, iso,
};

fn create() -> Application {
    common::configure()
        .with_envs([("MONEY_EXCHANGE_DRIVER", "database")])
        .create()
}

#[laravel::test(app = create)]
async fn the_readme_example_works(app: Application) -> laravel::Result<()> {
    app.travel_to(
        "2026-09-25T14:00:00Z"
            .parse::<Timestamp>()
            .unwrap_or_else(|error| panic!("{error}")),
    );
    CurrencyRate::factory().pair("EUR", "USD", "1.10").create().await?;

    let price = Money::of_major("19.99", "EUR")?;
    let total = price.multiply(3, RoundingMode::HalfEven)?;
    assert_eq!(total.to_string(), "59.97 EUR");
    let vat = TaxRate::of(20)?.tax_on_net(&total, RoundingMode::HalfAwayFromZero)?;
    assert_eq!(vat.to_string(), "11.99 EUR");

    let shares = total.split(4)?;
    let shares: Vec<String> = shares.iter().map(Money::to_decimal).collect();
    assert_eq!(shares, ["15.00", "14.99", "14.99", "14.99"]);

    assert_eq!(total.format_in("en")?, "€59.97");
    assert_eq!(total.format_in("sk")?, "59,97\u{a0}€");
    assert_eq!(Money::parse("1 234,50 €", None, Some("sk"))?.to_string(), "1234.50 EUR");

    let dollars = exchange().await?.convert(&total, &iso::USD, Convert::new()).await?;
    assert_eq!(dollars.to_string(), "65.97 USD");
    Ok(())
}

#[laravel::test(app = create)]
async fn the_fake_records_lookups(app: Application) -> laravel::Result<()> {
    let fake = Arc::new(ExchangeFake::new([("EUR/USD", "1.10")])?);
    app.swap_as(fake.clone() as Arc<dyn ExchangeApi>);
    fake.assert_nothing_requested();

    let total = Money::of_major("59.97", "EUR")?;
    let dollars = exchange().await?.convert(&total, &iso::USD, Convert::new()).await?;
    assert_eq!(dollars.to_string(), "65.97 USD");
    fake.assert_rate_requested("EUR", "USD");
    Ok(())
}

#[test]
#[should_panic(expected = "MONEY_PRECISION")]
fn an_out_of_range_setting_stops_the_app() {
    let _ = testing_for_rust_laravel::app::configure(common::DIR, MoneyServiceProvider)
        .with_envs([("MONEY_PRECISION", "9")])
        .create();
}
