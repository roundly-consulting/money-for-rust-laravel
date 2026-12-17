# Changelog

All notable changes to `money-for-rust-laravel` are documented in this file. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## 0.2.0 - 2026-12-17

### Changed

- Builds on Laravel Rust 0.4 (`laravel-rust = "0.4"`), with `package-toolkit-for-rust-laravel` and
  `enums-for-rust-laravel` 0.2.
- **Breaking:** `money_from_input` takes Laravel Rust 0.4's opaque `InputValue`; amounts, blank
  strings and currency codes read as before.

## 0.1.0 - 2026-12-16

### Added

- The `money` template filter behind the `views` feature, the PHP twin's `@money` Blade directive,
  and `InvalidMoneyValue::NotMoney`.
- Re-exports of `async_trait` and the enums' `Helpers`.
- `Money`, `Currency`, `Ratio`, `Percentage`: exact integer minor units, the eight PHP rounding modes, allocation, splitting, averages, scaling and JSON, byte-identical to the PHP twin.
- ISO 4217 table and custom currencies (`CurrencyRegistry`).
- Discounts (`DiscountStack`, `DiscountAllocator`) and tax (`TaxRate`, `TaxSummary`).
- en/sk formatting (`LocaleMoneyFormatter`), the decimal fallback formatter and the localized parser (`MoneyParser`).
- Exchange rates: `config`, `database`, `ecb` and `chain` drivers, caching, extensions, the `money_exchange_rates` table and `CurrencyRate` model with factory.
- `exchange()` helper, `ExchangeApi` contract, `ExchangeManager`, `ExchangeFake`; actions `StoreExchangeRates`, `RefreshExchangeRates`, `PruneExchangeRates`.
- `ExchangeRatesRefreshed` / `ExchangeRatesRefreshFailed` events, the queued `RefreshExchangeRates` job and the optional scheduled refresh.
- Commands `money:currencies`, `money:rates:refresh`, `money:rates:prune`, `money:convert`.
- `MoneyResource`, `MoneyColumns`/`MoneyJson` column helpers, `MoneyBlueprint` schema helpers, `money_from_input`, `MoneyBag`.
- Validation rules `MoneyAmount` and `CurrencyCode`, with en and sk messages.
- `minor_units::{normalize, from_decimal, rescale, to_i64}`, like the PHP `MinorUnits`.

### Changed

- Builds on Laravel Rust 0.3 (`laravel-rust = "0.3"`); migrations take 0.3's `Transaction`.

### Fixed

- `exchange()`, the database driver, the rates cache and the manager's writes return an error
  outside a running application instead of panicking.
- A feed nested deeper than 256 elements is malformed instead of overflowing the stack.
- `MONEY_ISO_CURRENCIES`, the currency column length and custom currencies set in `with_config`
  reach the currency registry: it takes the final settings at boot, and a custom code longer than
  the columns stops the boot.
- Storing rates is one transaction: a later chunk failing keeps none of the earlier ones, so the
  rates cache never serves rows the table no longer agrees with.
- `ExchangeFake::store` keeps one rate per pair and day, the last one winning, as the real store
  does: `stored` counts the rows and `assert_stored` no longer matches an overwritten rate.
- An ECB cache lifetime outside 1 to 31536000 seconds or a zero `ecb_max_bytes` stops the boot
  instead of downloading the feed on every lookup, panicking or refusing every feed; the most
  retries no longer overflow the attempt count.
- A JSON `minor` integer above `i64::MAX` is refused as a float, as PHP decodes it, instead of
  being read as an amount.
- An empty `--before`, `--from` or `--to` is absent, as in PHP, instead of an invalid date.
- A scheduler tick checked late (16:31 for the 16:30 refresh) still runs that day's refresh, once,
  instead of skipping it.
- Error messages name the Rust API (`CurrencyRegistry::register`, `minor_i64()`) instead of the
  PHP twin's.
- The README example is a complete program (imports, the app's `configure()`, an async function
  for the code), run as written by `tests/readme.rs`; the Slovak output shows its no-break space.
- A huge `MONEY_EXCHANGE_MAX_AGE_DAYS` or `--keep-days` no longer panics, nor fails on PostgreSQL.
- A lower-case `exchange.pivot` crosses rates like the upper-case one.
- A cron step near `u32::MAX` no longer overflows.
- A cache entry of the wrong shape is a miss, not an error on every lookup.
- Currency codes fold ASCII only, like PHP's `strtoupper(trim())`.
- `MoneyJson::read` reads the `decimal` key and refuses a payload whose amounts disagree.
- `InvalidMoneyValue` and `InvalidExchangeRate` are server errors (500), not 422.
- The queued refresh goes through the `ExchangeApi` binding (so the fake sees it), and a failed dispatch releases its unique lock.
