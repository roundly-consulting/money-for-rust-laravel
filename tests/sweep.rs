//! Final fleet sweep: the API returns errors, never panics, outside a running application.

use money_for_rust_laravel::exchange::DatabaseExchangeRateProvider;
use money_for_rust_laravel::{ExchangeApi, ExchangeConfig, ExchangeManager, ExchangeRateProvider, currencies};

#[tokio::test]
async fn outside_an_application_the_api_is_an_error_not_a_panic() {
    let message = |error: laravel::Error| error.to_string();
    let outside = |text: &str| text.contains("needs a running Laravel Rust application");

    let helper = money_for_rust_laravel::exchange().await.err().map(message);
    assert!(helper.as_deref().is_some_and(outside), "{helper:?}");

    let stored = ExchangeManager::default().store(Vec::new()).await.err().map(message);
    assert!(stored.as_deref().is_some_and(outside), "{stored:?}");

    let eur = currencies().find("EUR").unwrap_or_else(|| panic!("EUR"));
    let usd = currencies().find("USD").unwrap_or_else(|| panic!("USD"));
    let rate = DatabaseExchangeRateProvider::new(&ExchangeConfig::default())
        .rate(&eur, &usd, None)
        .await
        .err()
        .map(message);
    assert!(rate.as_deref().is_some_and(outside), "{rate:?}");
}
