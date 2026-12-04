//! The exchange-rates table: one exact rate per pair and day.

use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    let length = laravel::config().section::<crate::MoneyConfig>().currency_length.get();
    let length = u32::try_from(length).unwrap_or(3);
    tx.schema()
        .create("money_exchange_rates", |table| {
            table.id();
            table.string("base_currency").length(length);
            table.string("quote_currency").length(length);
            // A canonical decimal string: exact on every engine (SQLite would store a fractional
            // NUMERIC as a binary float), and rates are never summed in SQL.
            table.string("rate").length(40);
            table.date("effective_date");
            table.string("source").length(32).default("manual");
            table.timestamps();
            table
                .unique(["base_currency", "quote_currency", "effective_date"])
                .name("money_rates_pair_date_unique");
            table.index(["quote_currency", "effective_date"]).name("money_rates_quote_date_index");
        })
        .await
}
