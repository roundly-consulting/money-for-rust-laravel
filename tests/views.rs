//! The `money` template filter: the PHP twin's `@money` Blade directive (`--features views`).

#![cfg(feature = "views")]
#![allow(clippy::unused_async)] // `laravel::test` runs async fns; rendering is sync.

mod common;

use laravel::testing::prelude::*;
use laravel::view::{data, view};
use money_for_rust_laravel::Money;

fn create() -> Application {
    common::configure()
        .with_services(|app| {
            app.views().namespace("host", laravel::embed!("tests/views"));
        })
        .create()
}

#[laravel::test(app = create)]
async fn the_filter_formats_money_and_skips_a_missing_price(_app: Application) -> laravel::Result<()> {
    let price = Money::of_major("1234.5", "EUR")?;
    let expected = format!("<p>{}|{}|</p>", price.format()?, price.format_in("sk")?);
    let html = view("host::price", data! { price }).render()?.into_string();
    assert_eq!(html.trim(), expected);
    Ok(())
}

#[laravel::test(app = create)]
async fn a_bare_number_is_refused(_app: Application) {
    let error = view("host::bare", data! {})
        .render()
        .err()
        .map(|error| format!("{error:#}"));
    assert!(
        error
            .as_deref()
            .is_some_and(|error| error.contains("expects a Money instance or null, int given")),
        "{error:?}"
    );
}
