//! The `money:*` commands, the queued refresh, the schedule and the startup checks.

mod common;

use laravel::http::client;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::date;
use money_for_rust_laravel::models::CurrencyRate;
use money_for_rust_laravel::{ExchangeConfig, MoneyServiceProvider};

const DAILY: &str = include_str!("fixtures/ecb/daily.xml");

fn create() -> Application {
    common::configure()
        .with_envs([("MONEY_EXCHANGE_DRIVER", "database")])
        .with_config(|config, _| config.section_mut::<ExchangeConfig>().ecb_retries = 0)
        .create()
}

fn on_friday(app: &Application) {
    app.travel_to(
        "2026-09-25T14:00:00Z"
            .parse::<Timestamp>()
            .unwrap_or_else(|error| panic!("{error}")),
    );
}

#[laravel::test(app = create)]
async fn currencies_are_listed_and_filtered(app: Application) -> laravel::Result<()> {
    app.command("money:currencies --code eur --code jpy")
        .await
        .assert_successful()
        .assert_output_contains("EUR")
        .assert_output_contains("Yen")
        .assert_output_contains("ISO 4217")
        .assert_output_missing("USD");
    app.command("money:currencies --custom")
        .await
        .assert_successful()
        .assert_output_missing("EUR");
    app.command("money:currencies --iso")
        .await
        .assert_successful()
        .assert_output_contains("CHF");
    Ok(())
}

#[laravel::test(app = create)]
async fn rates_are_refreshed_from_the_command_line(app: Application) -> laravel::Result<()> {
    on_friday(&app);
    let _http = client::fake().with("*eurofxref-daily.xml", DAILY);
    app.command("money:rates:refresh")
        .await
        .assert_successful()
        .assert_output_contains("Source: ecb")
        .assert_output_contains("Latest date: 2026-09-25");
    assert!(CurrencyRate::query().count().await? > 20);

    app.command("money:rates:refresh ecb --feed weekly")
        .await
        .assert_exit_code(2);
    app.command("money:rates:refresh ecb --from 2026-02-30")
        .await
        .assert_exit_code(2);
    app.command("money:rates:refresh ecb --to nope")
        .await
        .assert_exit_code(2);
    Ok(())
}

#[laravel::test(app = create)]
async fn a_queued_refresh_runs_once_per_source_and_feed(app: Application) -> laravel::Result<()> {
    on_friday(&app);
    let queue = laravel::queue::fake();
    app.command("money:rates:refresh ecb --queue --from 2026-09-20")
        .await
        .assert_successful()
        .assert_error_output_contains("Queued a daily refresh from [ecb].");
    app.command("money:rates:refresh ecb --queue").await.assert_successful();
    queue.assert_pushed_times::<money_for_rust_laravel::jobs::RefreshExchangeRates>(1);
    Ok(())
}

#[laravel::test(app = create)]
async fn the_refresh_job_stores_the_rates(app: Application) -> laravel::Result<()> {
    on_friday(&app);
    let _http = client::fake().with("*eurofxref-daily.xml", DAILY);
    app.command("money:rates:refresh ecb --queue").await.assert_successful();
    assert!(CurrencyRate::query().count().await? > 20);
    app.command("money:rates:refresh ecb --queue").await.assert_successful();
    Ok(())
}

#[laravel::test(app = create)]
async fn old_rates_are_pruned(app: Application) -> laravel::Result<()> {
    on_friday(&app);
    CurrencyRate::factory()
        .pair("EUR", "USD", "1.1")
        .on(date(2026, 1, 1))
        .from_source("ecb")
        .create()
        .await?;
    CurrencyRate::factory()
        .pair("EUR", "JPY", "170")
        .on(date(2026, 1, 1))
        .create()
        .await?;
    app.command("money:rates:prune --keep-days 30 --pretend")
        .await
        .assert_successful()
        .assert_error_output_contains("Would delete 1 exchange rate(s) before 2026-08-26.");
    app.command("money:rates:prune --before 2026-06-01 --include-manual")
        .await
        .assert_successful()
        .assert_error_output_contains("Deleted 2 exchange rate(s)");
    app.command("money:rates:prune").await.assert_exit_code(2);
    app.command("money:rates:prune --keep-days -3")
        .await
        .assert_exit_code(2);
    Ok(())
}

#[laravel::test(app = create)]
async fn an_amount_is_converted_from_the_command_line(app: Application) -> laravel::Result<()> {
    on_friday(&app);
    CurrencyRate::factory()
        .pair("EUR", "USD", "1.0854")
        .on(date(2026, 9, 24))
        .create()
        .await?;
    app.command("money:convert 10.50 EUR USD")
        .await
        .assert_successful()
        .assert_output_contains("Rate: 1.0854000000")
        .assert_output_contains("Date: 2026-09-24")
        .assert_output_contains("10.50 EUR: 11.40 USD");
    app.command("money:convert 10.50 EUR USD --date 2026-13-01")
        .await
        .assert_exit_code(2);
    app.command("money:convert 10.50 EUR USD --driver database --date 2026-09-24")
        .await
        .assert_successful();
    Ok(())
}

fn scheduled() -> Application {
    common::configure()
        .with_envs([("MONEY_EXCHANGE_SCHEDULE", "true")])
        .create()
}

#[laravel::test(app = scheduled)]
async fn the_refresh_is_scheduled_when_enabled(app: Application) -> laravel::Result<()> {
    app.command("schedule:list")
        .await
        .assert_successful()
        .assert_output_contains("money:rates:refresh ecb");
    Ok(())
}

#[laravel::test(app = create)]
async fn the_refresh_is_not_scheduled_by_default(app: Application) -> laravel::Result<()> {
    app.command("schedule:list")
        .await
        .assert_output_missing("money:rates:refresh");
    Ok(())
}

/// The boot error, or `None` when the application starts.
fn boot_error(builder: laravel::foundation::ApplicationBuilder) -> Option<String> {
    let app = builder.create();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .ok()?;
    runtime.block_on(app.boot()).err().map(|error| format!("{error:#}"))
}

fn boot(envs: &[(&'static str, &'static str)]) {
    let builder =
        testing_for_rust_laravel::app::configure(common::DIR, MoneyServiceProvider).with_envs(envs.iter().copied());
    if let Some(error) = boot_error(builder) {
        panic!("{error}");
    }
}

#[test]
fn the_default_settings_boot() {
    assert_eq!(
        boot_error(testing_for_rust_laravel::app::configure(
            common::DIR,
            MoneyServiceProvider
        )),
        None
    );
}

#[test]
#[should_panic(expected = "XYZ")]
fn an_unknown_default_currency_stops_the_app() {
    boot(&[("MONEY_DEFAULT_CURRENCY", "XYZ")]);
}

#[test]
#[should_panic(expected = "Mars/Olympus")]
fn an_unknown_exchange_timezone_stops_the_app() {
    boot(&[("MONEY_EXCHANGE_TIMEZONE", "Mars/Olympus")]);
}

#[test]
#[should_panic(expected = "MONEY_CURRENCY_LENGTH")]
fn an_out_of_range_currency_length_stops_the_app() {
    boot(&[("MONEY_CURRENCY_LENGTH", "2")]);
}

#[test]
#[should_panic(expected = "MONEY_ROUNDING")]
fn an_unknown_rounding_mode_stops_the_app() {
    boot(&[("MONEY_ROUNDING", "bankers")]);
}

#[test]
#[should_panic(expected = "money.exchange.refresh")]
fn a_bad_refresh_cron_stops_the_app_when_scheduled() {
    let builder = testing_for_rust_laravel::app::configure(common::DIR, MoneyServiceProvider)
        .with_envs([("MONEY_EXCHANGE_SCHEDULE", "true")])
        .with_config(|config, _| config.section_mut::<ExchangeConfig>().refresh_cron = "61 * * * *".to_owned());
    if let Some(error) = boot_error(builder) {
        panic!("{error}");
    }
}

/// The settings and a custom currency, all set in `with_config` (after the provider's hook).
fn configured_in_code(length: i64) -> laravel::foundation::ApplicationBuilder {
    testing_for_rust_laravel::app::configure(common::DIR, MoneyServiceProvider).with_config(move |config, _| {
        let money = config.section_mut::<money_for_rust_laravel::MoneyConfig>();
        money.currency_length = package_toolkit_for_rust_laravel::config::Ranged::new(10).unwrap();
        money.iso_currencies = false;
        money.default_currency = "LOYALTY".to_owned();
        config.section_mut::<ExchangeConfig>().pivot = None;
        config
            .section_mut::<money_for_rust_laravel::CurrencyRegistry>()
            .register(
                money_for_rust_laravel::Currency::custom("LOYALTY", 0, None, None).unwrap(),
                false,
            )
            .unwrap();
        config
            .section_mut::<money_for_rust_laravel::MoneyConfig>()
            .currency_length = package_toolkit_for_rust_laravel::config::Ranged::new(length).unwrap();
    })
}

#[test]
fn settings_and_currencies_from_with_config_reach_the_registry() {
    let app = configured_in_code(10).create();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        app.boot().await.unwrap();
        app.scope(async || {
            let registry = money_for_rust_laravel::currencies();
            assert!(registry.has("LOYALTY"));
            assert!(!registry.has("EUR"), "MONEY_ISO_CURRENCIES=false set in with_config");
            assert_eq!(registry.max_code_length(), 10);
        })
        .await;
    });
}

#[test]
#[should_panic(expected = "LOYALTY")]
fn a_custom_code_longer_than_the_final_length_stops_the_app() {
    if let Some(error) = boot_error(configured_in_code(3)) {
        panic!("{error}");
    }
}

fn with_exchange(change: fn(&mut ExchangeConfig)) -> laravel::foundation::ApplicationBuilder {
    testing_for_rust_laravel::app::configure(common::DIR, MoneyServiceProvider)
        .with_config(move |config, _| change(config.section_mut::<ExchangeConfig>()))
}

#[test]
fn ecb_cache_and_size_settings_out_of_range_stop_the_app() {
    for (change, key) in [
        (
            (|exchange| exchange.ecb_cache_ttl = 0) as fn(&mut ExchangeConfig),
            "cache_ttl",
        ),
        (|exchange| exchange.ecb_cache_ttl = u64::MAX, "cache_ttl"),
        (|exchange| exchange.ecb_max_bytes = 0, "max_bytes"),
    ] {
        let error = boot_error(with_exchange(change)).unwrap_or_else(|| panic!("{key} booted"));
        assert!(error.contains(key), "{error}");
    }
    assert_eq!(
        boot_error(with_exchange(|exchange| exchange.ecb_retries = u32::MAX)),
        None
    );
}

/// An empty date option is absent, as PHP's `DateOption::given` reads it.
#[laravel::test(app = create)]
async fn an_empty_date_option_is_absent(app: Application) -> laravel::Result<()> {
    on_friday(&app);
    let _http = client::fake().with("*eurofxref-daily.xml", DAILY);
    app.command("money:rates:prune --before= --keep-days=30")
        .await
        .assert_successful();
    app.command("money:rates:refresh ecb --from= --to=")
        .await
        .assert_successful();
    Ok(())
}

/// A tick checked late (16:31 for the 16:30 refresh) still runs that refresh, once.
#[test]
fn a_late_scheduler_tick_still_runs_the_refresh_once() -> laravel::Result<()> {
    on_a_big_stack(late_tick)
}

/// Runs `test` in a `scheduled` application on a thread with an 8 MiB stack. In a debug build of
/// Laravel Rust 0.4, `schedule:run` takes about 1.9 MiB of stack before it reaches a scheduled
/// command, so the refresh it runs overflows a test thread's default 2 MiB. The crate's own share
/// (command → action → the upsert) is under 100 KiB.
fn on_a_big_stack<F: Future<Output = laravel::Result<()>>>(
    test: impl FnOnce(Application) -> F + Send + 'static,
) -> laravel::Result<()> {
    std::thread::Builder::new()
        .stack_size(8 << 20)
        .spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap_or_else(|error| panic!("{error}"));
            runtime.block_on(async {
                let app = scheduled();
                app.scope(async || test(app.clone()).await).await
            })
        })
        .unwrap_or_else(|error| panic!("{error}"))
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

async fn late_tick(app: Application) -> laravel::Result<()> {
    let at = |time: &str| time.parse::<Timestamp>().unwrap_or_else(|error| panic!("{error}"));
    let http = client::fake().with("*eurofxref-daily.xml", DAILY);
    // Friday 16:29 in Berlin: not yet.
    app.travel_to(at("2026-09-25T14:29:10Z"));
    app.command("schedule:run").await.assert_successful();
    http.assert_sent_count(0);
    // 16:31: the 16:30 refresh was missed by a minute.
    app.travel_to(at("2026-09-25T14:31:10Z"));
    app.command("schedule:run").await.assert_successful();
    http.assert_sent_count(1);
    assert!(CurrencyRate::query().count().await? > 20);
    app.travel_to(at("2026-09-25T14:32:10Z"));
    app.command("schedule:run").await.assert_successful();
    http.assert_sent_count(1);
    Ok(())
}
