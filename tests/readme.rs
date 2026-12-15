//! The README's usage example, run as written.

mod common;

use std::sync::Arc;

use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use money_for_rust_laravel::models::CurrencyRate;
use money_for_rust_laravel::{ExchangeApi, ExchangeFake, Money, MoneyServiceProvider, RoundingMode, TaxRate};

// The README's code, as written.
#[allow(dead_code, unused_variables)]
mod readme {
    use laravel::Application;
    use laravel::foundation::ApplicationBuilder;
    use money_for_rust_laravel::data::Convert;
    use money_for_rust_laravel::{Money, MoneyServiceProvider, RoundingMode, TaxRate, exchange, iso};

    // src/app.rs
    pub fn configure() -> ApplicationBuilder {
        Application::configure().with_providers(|providers| {
            providers.add(MoneyServiceProvider);
        })
    }

    // In a handler, command or job:
    pub async fn quote() -> laravel::Result<Money> {
        let price = Money::of_major("19.99", "EUR")?;
        let total = price.multiply(3, RoundingMode::HalfEven)?; // 59.97 EUR
        let vat = TaxRate::of(20)?.tax_on_net(&total, RoundingMode::HalfAwayFromZero)?; // 11.99 EUR

        // Split it four ways without losing a cent: 15.00, 14.99, 14.99, 14.99.
        let shares = total.split(4)?;

        total.format_in("en")?; // "€59.97"
        total.format_in("sk")?; // "59,97\u{a0}€" (a no-break space before the sign)
        Money::parse("1 234,50 €", None, Some("sk"))?; // 1234.50 EUR

        // Exchange rates (ECB by default), through the helper:
        exchange().await?.convert(&total, &iso::USD, Convert::new()).await
    }
}

use readme::quote;

fn create() -> Application {
    common::configure()
        .with_envs([("MONEY_EXCHANGE_DRIVER", "database")])
        .create()
}

/// The README's `configure()` builds an application that boots.
#[test]
fn the_readme_app_boots() {
    let app = readme::configure().create();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap_or_else(|error| panic!("{error}"));
    runtime.block_on(app.boot()).unwrap_or_else(|error| panic!("{error}"));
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

    assert_eq!(quote().await?.to_string(), "65.97 USD");
    Ok(())
}

#[laravel::test(app = create)]
async fn quotes_in_dollars(app: Application) -> laravel::Result<()> {
    let fake = Arc::new(ExchangeFake::new([("EUR/USD", "1.10")])?);
    app.swap_as(fake.clone() as Arc<dyn ExchangeApi>);
    assert_eq!(quote().await?.to_string(), "65.97 USD");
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
