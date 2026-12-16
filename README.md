<!-- roundly-hero:start -->
<p align="center">
  <a href="https://roundly-consulting.com/open-source/docs/money-for-rust-laravel?utm_source=github&utm_medium=readme&utm_campaign=open-source&utm_content=money-for-rust-laravel">
    <img src="https://raw.githubusercontent.com/roundly-consulting/money-for-rust-laravel/main/art/hero.png" alt="Money for Rust Laravel — Roundly open source" width="100%">
  </a>
</p>
<!-- roundly-hero:end -->

<!-- roundly-badges:start -->
<p align="center">
  <a href="https://crates.io/crates/money-for-rust-laravel"><img src="https://img.shields.io/crates/v/money-for-rust-laravel?style=flat-square&label=release" alt="Latest release"></a>
  <a href="https://docs.rs/money-for-rust-laravel"><img src="https://img.shields.io/docsrs/money-for-rust-laravel?style=flat-square&label=docs.rs" alt="docs.rs"></a>
  <a href="https://github.com/roundly-consulting/money-for-rust-laravel/actions/workflows/run-tests.yml"><img src="https://img.shields.io/github/actions/workflow/status/roundly-consulting/money-for-rust-laravel/run-tests.yml?branch=main&style=flat-square&label=tests" alt="Tests"></a>
  <a href="https://github.com/roundly-consulting/money-for-rust-laravel/actions/workflows/lint.yml"><img src="https://img.shields.io/github/actions/workflow/status/roundly-consulting/money-for-rust-laravel/lint.yml?branch=main&style=flat-square&label=lint" alt="Lint"></a>
  <a href="https://donate.stripe.com/dRmeVe8FX5PF1Qd9pXcEw00"><img src="https://img.shields.io/badge/donate-support%20our%20open%20source-F24E29?style=flat-square&logo=stripe&logoColor=white" alt="Donate"></a>
  <a href="https://www.patreon.com/cw/roundly"><img src="https://img.shields.io/badge/patreon-become%20a%20patron-F96854?style=flat-square&logo=patreon&logoColor=white" alt="Patreon"></a>
  <a href="https://roundly-consulting.com/support-us?utm_source=github&utm_medium=readme&utm_campaign=open-source&utm_content=money-for-rust-laravel#crypto"><img src="https://img.shields.io/badge/crypto-BTC%20%C2%B7%20ETH%20%C2%B7%20BNB%20%C2%B7%20SOL-F7931A?style=flat-square&logo=bitcoin&logoColor=white" alt="Crypto"></a>
</p>
<!-- roundly-badges:end -->

# Money for Rust Laravel

Exact, currency-safe money for Laravel Rust: integer minor units with exact rounding, ISO 4217
and custom currencies, fair allocation, discounts and tax, en/sk formatting and parsing, and
exchange rates from your config, your database or the European Central Bank.

## Installation

Requires Rust 1.99 and Laravel Rust 0.3.

```bash
cargo add money-for-rust-laravel
```

The crate's `sqlite`, `postgres` and `mysql` features are for its standalone builds, tests and
docs.rs only: your app's own `laravel-rust` driver feature (`database-postgres`, `database-mysql`
or `database-sqlite`) completes the build.

## Usage

Register the provider, then work with exact amounts anywhere:

```rust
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
async fn quote() -> laravel::Result<Money> {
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
```

Tests swap in the fake, with static rates:

```rust
use std::sync::Arc;

use money_for_rust_laravel::{ExchangeApi, ExchangeFake};

#[laravel::test(app = create)]
async fn quotes_in_dollars(app: Application) -> laravel::Result<()> {
    let fake = Arc::new(ExchangeFake::new([("EUR/USD", "1.10")])?);
    app.swap_as(fake.clone() as Arc<dyn ExchangeApi>);
    assert_eq!(quote().await?.to_string(), "65.97 USD");
    fake.assert_rate_requested("EUR", "USD");
    Ok(())
}
```

<!-- roundly-docs:start -->
## Documentation

The full documentation (configuration, every feature and its API, and testing) lives on our
website: **[roundly-consulting.com/open-source/docs/money-for-rust-laravel](https://roundly-consulting.com/open-source/docs/money-for-rust-laravel?utm_source=github&utm_medium=readme&utm_campaign=open-source&utm_content=money-for-rust-laravel)**

Release notes are in [CHANGELOG.md](CHANGELOG.md). To contribute, see the
[contributing guide](https://github.com/roundly-consulting/.github/blob/main/CONTRIBUTING.md).
<!-- roundly-docs:end -->

<!-- roundly-support:start -->
## Support our work

This crate is free and open source, built and maintained by
[Roundly Consulting](https://roundly-consulting.com/open-source?utm_source=github&utm_medium=readme&utm_campaign=open-source&utm_content=money-for-rust-laravel).
If it saves you time, please consider supporting our open-source work — a one-time donation, a
monthly pledge on Patreon or a crypto donation helps fund maintenance, new features and new
packages.

<a href="https://donate.stripe.com/dRmeVe8FX5PF1Qd9pXcEw00"><img src="https://img.shields.io/badge/Donate-Support%20Roundly%20open%20source-F24E29?style=for-the-badge&logo=stripe&logoColor=white" alt="Donate to Roundly open source"></a>
<a href="https://www.patreon.com/cw/roundly"><img src="https://img.shields.io/badge/Patreon-Become%20a%20patron-F96854?style=for-the-badge&logo=patreon&logoColor=white" alt="Become a patron on Patreon"></a>
<a href="https://roundly-consulting.com/support-us?utm_source=github&utm_medium=readme&utm_campaign=open-source&utm_content=money-for-rust-laravel#crypto"><img src="https://img.shields.io/badge/Crypto-BTC%20%C2%B7%20ETH%20%C2%B7%20BNB%20%C2%B7%20SOL-F7931A?style=for-the-badge&logo=bitcoin&logoColor=white" alt="Donate crypto: BTC, ETH, BNB or SOL"></a>
<!-- roundly-support:end -->

## License

The MIT License (MIT). See [LICENSE.md](LICENSE.md).
