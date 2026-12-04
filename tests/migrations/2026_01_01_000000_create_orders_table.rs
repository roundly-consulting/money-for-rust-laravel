use laravel::db::AnyTransaction;
use money_for_rust_laravel::{CurrencyColumn, MoneyBlueprint};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("orders", |table| {
            table.id();
            table.money("total", CurrencyColumn::Suffixed, false);
            table.currency_code("currency", false);
            table.money("shipping", CurrencyColumn::None, true);
            table.money("tip", CurrencyColumn::Named("tip_code"), true);
            table.money("fee", CurrencyColumn::None, true);
            table.money_json("refund", true);
            table.timestamps();
        })
        .await
}
