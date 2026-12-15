//! The `money:*` console commands (same names, arguments and options as the PHP twin).

use laravel::console::{Console, command};
use laravel::container::Inject;

use crate::data::{self, RefreshResult};
use crate::exchange::{dates, parse_date};
use crate::{EcbFeed, ExchangeApi, ExchangeConfig, Money};

/// Symfony's `Command::INVALID`.
const INVALID: u8 = 2;

/// List the currencies the money registry knows.
#[command("money:currencies")]
pub async fn list_currencies(
    /// Only the bundled ISO 4217 currencies.
    #[arg(long)]
    iso: bool,
    /// Only custom currencies.
    #[arg(long)]
    custom: bool,
    /// Only these codes.
    #[arg(long)]
    code: Vec<String>,
    console: &mut Console,
) -> laravel::Result<u8> {
    let registry = crate::currencies();
    let mut currencies = if iso {
        registry.iso()
    } else if custom {
        registry.custom()
    } else {
        registry.all()
    };
    let codes: Vec<String> = code.iter().map(|code| crate::currency::normalize_code(code)).collect();
    if !codes.is_empty() {
        currencies.retain(|currency| codes.iter().any(|code| code == currency.code()));
    }
    let rows: Vec<[String; 6]> = currencies
        .iter()
        .map(|currency| {
            [
                currency.code().to_owned(),
                currency.numeric_code_string().unwrap_or_else(|| "—".to_owned()),
                currency.exponent().to_string(),
                currency.display_symbol().to_owned(),
                currency.name().to_owned(),
                if currency.is_iso() { "ISO 4217" } else { "custom" }.to_owned(),
            ]
        })
        .collect();
    console.table(["Code", "Numeric", "Exponent", "Symbol", "Name", "Origin"], rows);
    Ok(0)
}

/// Fetch exchange rates into the money rates table.
#[command("money:rates:refresh")]
pub async fn refresh_rates(
    /// An exchange driver that can be fetched from.
    #[arg(default_value = "ecb")]
    source: String,
    /// daily, recent (90 days) or history (since 1999).
    #[arg(long, default_value = "daily")]
    feed: String,
    /// First date (Y-m-d).
    #[arg(long)]
    from: Option<String>,
    /// Last date (Y-m-d).
    #[arg(long)]
    to: Option<String>,
    /// Dispatch a queued job instead of running now.
    #[arg(long)]
    queue: bool,
    console: &mut Console,
    exchange: Inject<dyn ExchangeApi>,
) -> laravel::Result<u8> {
    let Ok(feed) = feed.parse::<EcbFeed>() else {
        let values: Vec<&str> = EcbFeed::ALL.iter().map(|feed| feed.as_str()).collect();
        console.error(format!("The feed must be one of: {}.", values.join(", ")));
        return Ok(INVALID);
    };
    let mut input = data::RefreshExchangeRates::new(source.clone()).feed(feed);
    for (option, value) in [("from", &from), ("to", &to)] {
        // An empty value is absent, as PHP's `DateOption::given` reads it.
        let Some(value) = value.as_deref().filter(|value| !value.is_empty()) else {
            continue;
        };
        let Some(date) = parse_date(value) else {
            console.error(format!("The --{option} option must be a real date as Y-m-d."));
            return Ok(INVALID);
        };
        input = if option == "from" {
            input.from(date)
        } else {
            input.to(date)
        };
    }
    if queue {
        exchange.refresh_later(input).await?;
        console.info(format!("Queued a {} refresh from [{source}].", feed.as_str()));
        return Ok(0);
    }
    let result = exchange.refresh(input).await?;
    details(console, &result);
    Ok(0)
}

fn details(console: &mut Console, result: &RefreshResult) {
    console.line(format!("Source: {}", result.source));
    console.line(format!("Stored: {}", result.stored));
    console.line(format!("Kept manual rows: {}", result.skipped_manual));
    console.line(format!(
        "Skipped unknown currencies: {}",
        result.skipped_unknown_currency
    ));
    console.line(format!(
        "Latest date: {}",
        result.latest_date.map_or_else(|| "—".to_owned(), dates::format)
    ));
}

/// Delete old exchange rates (manual rows are kept by default).
#[command("money:rates:prune")]
pub async fn prune_rates(
    /// Delete rows effective before this date (Y-m-d).
    #[arg(long)]
    before: Option<String>,
    /// Or: keep only this many days.
    #[arg(long)]
    keep_days: Option<String>,
    /// Also delete manual rows.
    #[arg(long)]
    include_manual: bool,
    /// Only count.
    #[arg(long)]
    pretend: bool,
    console: &mut Console,
    exchange: Inject<dyn ExchangeApi>,
) -> laravel::Result<u8> {
    // An empty value is absent, as PHP's `DateOption::given` reads it.
    let before = match (before.filter(|before| !before.is_empty()), keep_days) {
        (Some(before), _) => parse_date(&before),
        (None, Some(days)) if !days.is_empty() && days.bytes().all(|byte| byte.is_ascii_digit()) => {
            let today = dates::today_in(&ExchangeConfig::current().timezone)?;
            // Like PHP's `(int)` cast, a count beyond `i64` saturates.
            Some(dates::days_before(today, days.parse::<i64>().unwrap_or(i64::MAX)))
        }
        _ => None,
    };
    let Some(before) = before else {
        console.error("Pass --before=Y-m-d (a real date) or --keep-days=N.");
        return Ok(INVALID);
    };
    let count = exchange
        .prune(
            data::PruneExchangeRates::new(before)
                .include_manual(include_manual)
                .pretend(pretend),
        )
        .await?;
    let verb = if pretend { "Would delete" } else { "Deleted" };
    console.info(format!(
        "{verb} {count} exchange rate(s) before {}.",
        dates::format(before)
    ));
    Ok(0)
}

/// Convert an amount and show the rate used.
#[command("money:convert")]
pub async fn convert(
    /// A major amount, e.g. 19.99.
    amount: String,
    /// Currency code.
    from: String,
    /// Currency code.
    to: String,
    /// Rate date (Y-m-d), default latest.
    #[arg(long)]
    date: Option<String>,
    /// Exchange driver, default money.exchange.default.
    #[arg(long)]
    driver: Option<String>,
    console: &mut Console,
    exchange: Inject<dyn ExchangeApi>,
) -> laravel::Result<u8> {
    let mut options = data::Convert::new();
    if let Some(date) = date.filter(|date| !date.is_empty()) {
        let Some(on) = parse_date(&date) else {
            console.error("The --date option must be a real date as Y-m-d.");
            return Ok(INVALID);
        };
        options = options.on(on);
    }
    if let Some(driver) = driver.filter(|driver| !driver.is_empty()) {
        options = options.driver(driver);
    }
    let money = Money::of_major(amount.as_str(), from.as_str())?;
    let conversion = exchange
        .convert_with_rate(&money, &crate::Currency::of(&to)?, options)
        .await?;
    console.line(format!(
        "Rate: {}",
        conversion.rate.decimal(10, crate::RoundingMode::HalfEven)?
    ));
    console.line(format!("Source: {}", conversion.rate.source()));
    console.line(format!("Date: {}", dates::format(conversion.rate.date())));
    console.line(format!("{}: {}", conversion.original, conversion.converted));
    Ok(0)
}
