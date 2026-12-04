use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use laravel::time::civil::Date;

use crate::error::MoneyError;
use crate::exchange::ExchangeRate;

/// One stored exchange rate: `1 base_currency = rate quote_currency` on `effective_date`.
#[model(table = "money_exchange_rates")]
pub struct CurrencyRate {
    /// The key.
    pub id: i64,
    /// The base currency code.
    pub base_currency: String,
    /// The quote currency code.
    pub quote_currency: String,
    /// The exact rate as a canonical decimal string (exact on every engine).
    pub rate: String,
    /// The day the rate is for.
    pub effective_date: Date,
    /// Where it came from: `ecb`, `manual`, …; `manual` rows are never overwritten by a refresh.
    #[default]
    pub source: String,
    /// When the row was created.
    pub created_at: Option<Timestamp>,
    /// When the row was last written.
    pub updated_at: Option<Timestamp>,
}

impl CurrencyRate {
    /// The row as an exchange rate.
    pub fn to_exchange_rate(&self) -> Result<ExchangeRate, MoneyError> {
        ExchangeRate::from_decimal(
            self.base_currency.as_str(),
            self.quote_currency.as_str(),
            self.rate.as_str(),
            self.effective_date,
            self.source.clone(),
        )
    }
}

/// Builds `CurrencyRate` rows for tests: `CurrencyRate::factory().pair("EUR", "USD", "1.1").on(date)`.
#[factory(CurrencyRate)]
pub struct CurrencyRateFactory;

impl CurrencyRateFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<CurrencyRate> {
        create!(CurrencyRate {
            base_currency: "EUR",
            quote_currency: fake.pick(&["USD", "CZK", "GBP", "JPY", "CHF"]).to_string(),
            rate: fake.decimal(1..200, 4).to_string(),
            effective_date: laravel::time::today(),
            source: "manual",
        })
    }

    /// A row for the pair at `rate`.
    #[must_use]
    pub fn pair(self, base: &str, quote: &str, rate: &str) -> Self {
        let (base, quote, rate) = (base.to_owned(), quote.to_owned(), rate.to_owned());
        self.state(move |row, _| {
            row.base_currency(base.clone())
                .quote_currency(quote.clone())
                .rate(rate.clone())
        })
    }

    /// A row for `date`.
    #[must_use]
    pub fn on(self, date: Date) -> Self {
        self.state(move |row, _| row.effective_date(date))
    }

    /// A row from `source`.
    #[must_use]
    pub fn from_source(self, source: &str) -> Self {
        let source = source.to_owned();
        self.state(move |row, _| row.source(source.clone()))
    }
}
