# Changelog

All notable changes to `money-for-rust-laravel` are documented in this file. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## Unreleased

### Added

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
