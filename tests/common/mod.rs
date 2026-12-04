//! Shared test helpers.

#![allow(dead_code, clippy::missing_panics_doc)]

use laravel::testing::prelude::*;
use money_for_rust_laravel::{Currency, MoneyError, MoneyServiceProvider, RoundingMode};
use serde_json::{Value, json};

pub const DIR: &str = env!("CARGO_MANIFEST_DIR");

/// A test application with the package and a fresh database: in-memory SQLite, unless the
/// process names one (`DB_CONNECTION` + `DATABASE_URL`, as the PostgreSQL and MySQL CI legs do).
pub fn configure() -> laravel::foundation::ApplicationBuilder {
    let builder = testing_for_rust_laravel::app::configure(DIR, MoneyServiceProvider);
    let builder = if std::env::var_os("DB_CONNECTION").is_some() {
        builder
    } else {
        builder.with_envs([("DB_CONNECTION", "sqlite"), ("DATABASE_URL", "sqlite::memory:")])
    };
    builder.refresh_database()
}

/// [`configure`]d and created.
pub fn create() -> Application {
    configure().create()
}

/// Whether the test database is SQLite (the default) rather than a CI leg's engine.
pub fn on_sqlite() -> bool {
    laravel::db::default_connection().is_ok_and(|connection| connection.driver() == laravel::db::Driver::Sqlite)
}

/// A golden contract fixture.
pub fn golden(name: &str) -> Value {
    testing_for_rust_laravel::goldens::json(DIR, &format!("contract/{name}.json"))
}

/// The PHP exception class the error maps to.
pub fn php_class(error: &MoneyError) -> &'static str {
    match error {
        MoneyError::AmountOverflow(_) => "AmountOverflow",
        MoneyError::CurrencyAlreadyRegistered(_) => "CurrencyAlreadyRegistered",
        MoneyError::CurrencyMismatch(_) => "CurrencyMismatch",
        MoneyError::DivisionByZero => "DivisionByZero",
        MoneyError::EmptyMoneyCollection { .. } => "EmptyMoneyCollection",
        MoneyError::ExchangeRateFetchFailed(_) => "ExchangeRateFetchFailed",
        MoneyError::ExchangeRateUnavailable(_) => "ExchangeRateUnavailable",
        MoneyError::InvalidAllocation(_) => "InvalidAllocation",
        MoneyError::InvalidAmount(_) => "InvalidAmount",
        MoneyError::InvalidCurrency(_) => "InvalidCurrency",
        MoneyError::InvalidDiscount(_) => "InvalidDiscount",
        MoneyError::InvalidExchangeRate(_) => "InvalidExchangeRate",
        MoneyError::InvalidConfiguration(_) => "InvalidMoneyConfiguration",
        MoneyError::InvalidMoneyValue(_) => "InvalidMoneyValue",
        MoneyError::InvalidPercentage(_) => "InvalidPercentage",
        MoneyError::InvalidRatio(_) => "InvalidRatio",
        MoneyError::RoundingNecessary { .. } => "RoundingNecessary",
        MoneyError::UnknownCurrency { .. } => "UnknownCurrency",
    }
}

/// PHP's `outcome()`: `{value}` or `{error: class}`.
pub fn outcome<T: Into<Value>>(result: Result<T, MoneyError>) -> Value {
    match result {
        Ok(value) => json!({ "value": value.into() }),
        Err(error) => json!({ "error": php_class(&error) }),
    }
}

/// The custom currencies the PHP fixtures use.
pub fn currency(code: &str) -> Currency {
    let custom = match code {
        "PTS" => Currency::custom("PTS", 0, Some("Loyalty points"), Some("pts")),
        "BTC" => Currency::custom("BTC", 8, Some("Bitcoin"), Some("₿")),
        "ETH" => Currency::custom("ETH", 18, Some("Ether"), Some("Ξ")),
        "XP" => Currency::custom("XP", 0, None, None),
        _ => Currency::of(code),
    };
    custom.unwrap_or_else(|error| panic!("{error}"))
}

/// A rounding mode by its config name.
pub fn mode(name: &str) -> RoundingMode {
    name.parse().unwrap_or_else(|error| panic!("{error}"))
}

/// A string field of a golden case.
pub fn text<'a>(case: &'a Value, key: &str) -> &'a str {
    case[key]
        .as_str()
        .unwrap_or_else(|| panic!("missing [{key}] in {case}"))
}

/// The cases of a golden list.
pub fn cases(value: &Value) -> &Vec<Value> {
    value.as_array().unwrap_or_else(|| panic!("not a list: {value}"))
}

/// `{mode: outcome}` for every mode, computed by `compute`.
pub fn per_mode<T: Into<Value>>(compute: impl Fn(RoundingMode) -> Result<T, MoneyError>) -> Value {
    let mut results = serde_json::Map::new();
    for mode in RoundingMode::ALL {
        results.insert(mode.as_str().to_owned(), outcome(compute(mode)));
    }
    Value::Object(results)
}
