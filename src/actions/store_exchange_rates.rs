use std::collections::{BTreeMap, BTreeSet};

use laravel::db::sqlx::AssertSqlSafe;
use laravel::db::{self, Driver, values};
use laravel::time::civil::Date;

use crate::ExchangeConfig;
use crate::data::RefreshResult;
use crate::exchange::{ExchangeRate, RateCacheGeneration, dates};
use crate::models::CurrencyRate;

const TABLE: &str = "money_exchange_rates";
const CHUNK: usize = 500;

/// Writes rates to the rates table: one row per pair and day, in chunked upserts. A `manual`
/// row is never overwritten by a fetched one, checked before the write and again inside the
/// upsert itself, so a manual rate saved concurrently survives too.
#[derive(Debug, Clone)]
pub struct StoreExchangeRates {
    config: ExchangeConfig,
}

struct Row {
    base: String,
    quote: String,
    rate: String,
    date: Date,
    source: String,
}

impl Row {
    fn key(&self) -> String {
        format!("{}|{}|{}", self.base, self.quote, self.date)
    }
}

impl StoreExchangeRates {
    /// The action, bumping `config`'s cache generation after a write.
    pub fn new(config: ExchangeConfig) -> Self {
        Self { config }
    }

    /// Stores `rates`; fails before writing anything when a rate has no short exact decimal.
    pub async fn execute(&self, rates: impl IntoIterator<Item = ExchangeRate>) -> laravel::Result<RefreshResult> {
        let mut rows: Vec<Row> = Vec::new();
        let mut index: BTreeMap<String, usize> = BTreeMap::new();
        for rate in rates {
            let row = Row {
                base: rate.from().code().to_owned(),
                quote: rate.to().code().to_owned(),
                rate: rate.storable()?,
                date: rate.date(),
                source: rate.source().to_owned(),
            };
            if let Some(&position) = index.get(&row.key()) {
                if let Some(slot) = rows.get_mut(position) {
                    *slot = row;
                }
            } else {
                index.insert(row.key(), rows.len());
                rows.push(row);
            }
        }
        let source = rows
            .first()
            .map_or_else(|| "manual".to_owned(), |row| row.source.clone());
        let protected = self.protected_keys(&rows).await?;
        let before = rows.len();
        rows.retain(|row| row.source == "manual" || !protected.contains(&row.key()));
        let skipped_manual = before - rows.len();
        let latest_date = rows.iter().map(|row| row.date).max();

        let now = dates::now();
        let driver = db::default_connection()?.driver();
        let generation = RateCacheGeneration::configured(&self.config);
        // One transaction: a later chunk failing keeps none of the earlier ones, so no cached
        // lookup outlives rows the table no longer agrees with.
        db::transaction(async |_tx| {
            for chunk in rows.chunks(CHUNK) {
                let values: Vec<_> = chunk
                    .iter()
                    .map(|row| {
                        values! {
                            base_currency: row.base.as_str(),
                            quote_currency: row.quote.as_str(),
                            rate: row.rate.as_str(),
                            effective_date: row.date,
                            source: row.source.as_str(),
                            created_at: now,
                            updated_at: now,
                        }
                    })
                    .collect();
                db::table(TABLE)
                    .upsert(
                        values,
                        ["base_currency", "quote_currency", "effective_date"],
                        values! {
                            rate: keep_manual(driver, "rate"),
                            updated_at: keep_manual(driver, "updated_at"),
                            source: keep_manual(driver, "source"),
                        },
                    )
                    .await?;
            }
            if !rows.is_empty()
                && let Some(generation) = &generation
            {
                generation.bump_after_write().await?;
            }
            Ok(())
        })
        .await?;
        Ok(RefreshResult {
            source,
            stored: rows.len(),
            skipped_manual,
            skipped_unknown_currency: 0,
            latest_date,
        })
    }

    /// The incoming keys a stored manual row already holds.
    async fn protected_keys(&self, rows: &[Row]) -> laravel::Result<BTreeSet<String>> {
        let (Some(first), Some(last)) = (
            rows.iter().map(|row| row.date).min(),
            rows.iter().map(|row| row.date).max(),
        ) else {
            return Ok(BTreeSet::new());
        };
        let bases: BTreeSet<&str> = rows.iter().map(|row| row.base.as_str()).collect();
        let quotes: BTreeSet<&str> = rows.iter().map(|row| row.quote.as_str()).collect();
        let existing = CurrencyRate::query()
            .filter(
                CurrencyRate::source.eq("manual")
                    & CurrencyRate::base_currency.is_in(bases.into_iter().map(str::to_owned).collect::<Vec<_>>())
                    & CurrencyRate::quote_currency.is_in(quotes.into_iter().map(str::to_owned).collect::<Vec<_>>())
                    & CurrencyRate::effective_date.ge(first)
                    & CurrencyRate::effective_date.le(last),
            )
            .get()
            .await?;
        Ok(existing
            .iter()
            .map(|row| format!("{}|{}|{}", row.base_currency, row.quote_currency, row.effective_date))
            .collect())
    }
}

/// `KeepManualRate`: on conflict, a stored `manual` row keeps its value unless the incoming
/// row is manual too. Only constant identifiers are interpolated.
fn keep_manual(driver: Driver, column: &str) -> db::Raw {
    let incoming = |name: &str| match driver {
        Driver::MariaDb => format!("values({name})"),
        _ => format!("excluded.{name}"),
    };
    db::raw!(AssertSqlSafe(format!(
        "case when {TABLE}.source = 'manual' and {} <> 'manual' then {TABLE}.{column} else {} end",
        incoming("source"),
        incoming(column),
    )))
}
