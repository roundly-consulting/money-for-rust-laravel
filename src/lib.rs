//! Exact, currency-safe money for Laravel Rust: integer minor units with exact rounding,
//! ISO 4217 and custom currencies, allocation, discounts, tax, en/sk formatting and parsing,
//! and exchange rates (config, database, ECB) with a rates table.
//!
//! The value objects ([`Money`], [`Currency`], [`Ratio`], [`Percentage`]) work anywhere. The
//! exchange layer comes in three layers that run the same code:
//!
//! - [`exchange()`]: the facade stand-in, resolving the [`ExchangeApi`] contract from the
//!   container (a test can swap in [`ExchangeFake`]);
//! - [`ExchangeManager`]: the contract's implementation, for dependency injection;
//! - [`actions`]: the use cases themselves.
//!
//! Register [`MoneyServiceProvider`] in your application:
//!
//! ```ignore
//! Application::configure().with_providers(|providers| {
//!     providers.add(money_for_rust_laravel::MoneyServiceProvider);
//! });
//! ```

use laravel::container::Inject;

pub mod actions;
mod amount;
mod columns;
pub mod commands;
mod config;
mod contract;
mod currency;
pub mod data;
mod discounts;
mod enums;
mod error;
pub mod events;
pub mod exchange;
mod fake;
mod formatting;
mod input;
pub mod iso;
pub mod jobs;
mod manager;
mod math;
pub mod minor_units;
pub mod models;
mod money;
mod money_bag;
mod parsing;
mod percentage;
mod provider;
mod ratio;
mod registry;
mod resource;
mod rounding;
mod schedule;
mod tax;
mod validation;
#[cfg(feature = "views")]
pub mod views;

pub use amount::{Amount, Factor, Minor};
pub use columns::{CurrencyColumn, MoneyBlueprint, MoneyColumns, MoneyJson};
pub use config::{ExchangeConfig, MoneyConfig};
pub use contract::ExchangeApi;
pub use currency::{Currency, IntoCurrency, MAX_CUSTOM_EXPONENT, MAX_ISO_EXPONENT};
pub use discounts::{AppliedDiscount, Discount, DiscountAllocator, DiscountBreakdown, DiscountStack};
pub use enums::{CurrencyDisplay, DiscountTarget, DiscountType, EcbFeed, FormatterDriver, StackingStrategy};
pub use error::*;
pub use exchange::{Conversion, ExchangeRate, ExchangeRateProvider, ExchangeRateSource};
pub use fake::ExchangeFake;
pub use formatting::{DecimalMoneyFormatter, FormatOptions, LocaleMoneyFormatter, MoneyFormatter, formatter};
pub use input::money_from_input;
pub use manager::ExchangeManager;
pub use money::{Money, PercentArg};
pub use money_bag::{MoneyBag, MoneyIteratorExt};
pub use parsing::MoneyParser;
pub use percentage::Percentage;
pub use provider::MoneyServiceProvider;
pub use ratio::Ratio;
pub use registry::{CurrencyRegistry, currencies};
pub use resource::MoneyResource;
pub use rounding::{RoundingMode, UnknownRoundingMode};
pub use tax::{TaxBreakdown, TaxRate, TaxSummary};
pub use validation::{Bound, CurrencyCode, MoneyAmount};

// Hosts implement `ExchangeRateProvider` / `ExchangeRateSource` (`async_trait`) and call
// `label()` / `to_options()` on the enums (`Helpers`) without adding those crates.
pub use enums_for_rust_laravel::Helpers;
pub use package_toolkit_for_rust_laravel::async_trait;

/// The translation namespace: `money::validation.amount`.
pub const NAMESPACE: &str = "money";

/// The exchange API, as registered in the container: the manager, or a fake in tests.
///
/// # Errors
///
/// [`NoApplication`](package_toolkit_for_rust_laravel::app::NoApplication) outside a running
/// application (never a panic), or the container's error when no provider registered the API.
pub async fn exchange() -> laravel::Result<Inject<dyn ExchangeApi>> {
    package_toolkit_for_rust_laravel::app::resolve::<dyn ExchangeApi>().await
}
