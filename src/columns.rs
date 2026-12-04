//! Storing amounts in columns: the PHP casts as explicit read/write helpers (Laravel Rust has
//! no casts), and the schema helpers for the columns themselves.

use std::str::FromStr;

use laravel::db::schema::{Blueprint, ColumnDefinition};
use laravel::numeric::Decimal;
use serde_json::{Value, json};

use crate::error::{CurrencyMismatch, InvalidMoneyValue, MoneyError};
use crate::{Currency, Money, MoneyConfig};

/// An amount stored as `decimal(P, 0)` minor units plus a currency column (`AsMoney`).
///
/// ```ignore
/// let price = MoneyColumns::read("price", order.price.as_ref(), order.price_currency.as_deref())?;
/// let (amount, currency) = MoneyColumns::write("price", &price)?;
/// ```
#[derive(Debug, Clone, Copy)]
pub struct MoneyColumns;

impl MoneyColumns {
    /// The stored amount (`None` when the amount column is null). The amount must be a whole
    /// number of minor units and the currency registered; nothing is rounded or guessed.
    pub fn read(key: &str, amount: Option<&Decimal>, currency: Option<&str>) -> Result<Option<Money>, MoneyError> {
        let Some(amount) = amount else {
            return Ok(None);
        };
        let Some(code) = currency.filter(|code| !code.trim_matches(crate::currency::PHP_TRIM).is_empty()) else {
            return Err(InvalidMoneyValue::MissingCurrency {
                key: key.to_owned(),
                column: format!("{key}_currency"),
            }
            .into());
        };
        let currency = crate::currencies()
            .find(code)
            .ok_or_else(|| InvalidMoneyValue::UnregisteredCurrency {
                key: key.to_owned(),
                code: crate::currency::normalize_code(code),
            })?;
        let text = amount.to_string();
        let corrupt = || InvalidMoneyValue::Corrupt {
            key: key.to_owned(),
            reason: "expected an integer number of minor units of at most 65 digits".to_owned(),
        };
        let digits = text.strip_prefix('-').unwrap_or(&text);
        if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) || digits.len() > Money::MAX_DIGITS {
            return Err(corrupt().into());
        }
        Money::of_minor(text.as_str(), currency).map(Some)
    }

    /// The columns for `money`: its minor units and its code. It must be in a registered
    /// currency and fit `money.schema.precision` (and SQLite's 64-bit integers there).
    pub fn write(key: &str, money: &Money) -> Result<(Decimal, String), MoneyError> {
        check_registered(key, money.currency())?;
        let precision = u32::try_from(MoneyConfig::current().precision.get()).unwrap_or(u32::MAX);
        if money.digits() > usize::try_from(precision).unwrap_or(usize::MAX) {
            return Err(InvalidMoneyValue::ExceedsPrecision {
                key: key.to_owned(),
                digits: money.digits(),
                precision,
            }
            .into());
        }
        if is_sqlite() && !money.fits_i64() {
            return Err(InvalidMoneyValue::ExceedsEngineRange {
                driver: "sqlite".to_owned(),
                key: key.to_owned(),
            }
            .into());
        }
        let amount = Decimal::from_str(&money.minor()).map_err(|_| InvalidMoneyValue::Corrupt {
            key: key.to_owned(),
            reason: "not a decimal".to_owned(),
        })?;
        Ok((amount, money.currency().code().to_owned()))
    }

    /// Like [`write`](Self::write), for a column fixed to one currency: another one is a
    /// mismatch.
    pub fn write_in(key: &str, money: &Money, currency: &Currency) -> Result<Decimal, MoneyError> {
        if money.currency() != currency {
            return Err(CurrencyMismatch::between(currency, money.currency()));
        }
        Self::write(key, money).map(|(amount, _)| amount)
    }
}

/// An amount stored as one JSON object `{"minor": "1050", "currency": "EUR"}` (`AsMoneyJson`).
#[derive(Debug, Clone, Copy)]
pub struct MoneyJson;

impl MoneyJson {
    /// The stored amount (`None` for JSON `null`).
    pub fn read(key: &str, value: &Value) -> Result<Option<Money>, MoneyError> {
        let corrupt = |reason: &str| InvalidMoneyValue::Corrupt {
            key: key.to_owned(),
            reason: reason.to_owned(),
        };
        match value {
            Value::Null => Ok(None),
            Value::Object(object) => {
                if object
                    .get("minor")
                    .is_some_and(|minor| minor.as_number().is_some_and(serde_json::Number::is_f64))
                {
                    return Err(
                        corrupt("the minor amount decoded to a float (a JSON number beyond PHP_INT_MAX)").into(),
                    );
                }
                let payload = json!({
                    "minor": object.get("minor"),
                    "decimal": object.get("decimal"),
                    "currency": object.get("currency"),
                });
                Money::from_json(&payload).map(Some)
            }
            _ => Err(corrupt("expected a JSON object with minor and currency").into()),
        }
    }

    /// The JSON for `money`; its currency must be registered.
    pub fn write(key: &str, money: &Money) -> Result<Value, MoneyError> {
        check_registered(key, money.currency())?;
        Ok(json!({ "minor": money.minor(), "currency": money.currency().code() }))
    }
}

fn check_registered(key: &str, currency: &Currency) -> Result<(), MoneyError> {
    match crate::currencies().find(currency.code()) {
        Some(registered) if &registered == currency => Ok(()),
        _ => Err(InvalidMoneyValue::UnregisteredCurrency {
            key: key.to_owned(),
            code: currency.code().to_owned(),
        }
        .into()),
    }
}

fn is_sqlite() -> bool {
    laravel::context::Context::current().is_some()
        && laravel::db::default_connection().is_ok_and(|connection| connection.driver() == laravel::db::Driver::Sqlite)
}

/// Where [`MoneyBlueprint::money`] keeps the currency.
///
/// Laravel Rust's `Blueprint` can't tell which columns were already added, so a currency column
/// several amounts share is added once with [`MoneyBlueprint::currency_code`], and each amount
/// then uses [`CurrencyColumn::None`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CurrencyColumn<'a> {
    /// A `{column}_currency` column next to the amount.
    #[default]
    Suffixed,
    /// A currency column with this name, added with the amount.
    Named(&'a str),
    /// No currency column: the amount is in a fixed currency, or shares one added separately.
    None,
}

/// Money columns for migrations (the PHP `Blueprint` macros).
pub trait MoneyBlueprint {
    /// A `decimal(MONEY_PRECISION, 0)` amount, after its currency column (the PHP macro adds
    /// the currency column second; Laravel Rust's builder can't hand back the amount then).
    fn money(&mut self, column: &str, currency: CurrencyColumn<'_>, nullable: bool) -> &mut ColumnDefinition;

    /// A JSON `{minor, currency}` column.
    fn money_json(&mut self, column: &str, nullable: bool) -> &mut ColumnDefinition;

    /// A currency-code column (`money.schema.currency_length` characters).
    fn currency_code(&mut self, column: &str, nullable: bool) -> &mut ColumnDefinition;
}

impl MoneyBlueprint for Blueprint {
    fn money(&mut self, column: &str, currency: CurrencyColumn<'_>, nullable: bool) -> &mut ColumnDefinition {
        let name = match currency {
            CurrencyColumn::Suffixed => Some(format!("{column}_currency")),
            CurrencyColumn::Named(name) => Some(name.to_owned()),
            CurrencyColumn::None => None,
        };
        if let Some(name) = name {
            self.currency_code(&name, nullable);
        }
        let precision = u8::try_from(MoneyConfig::current().precision.get()).unwrap_or(38);
        let amount = self.decimal(column, precision, 0);
        if nullable {
            amount.nullable();
        }
        amount
    }

    fn money_json(&mut self, column: &str, nullable: bool) -> &mut ColumnDefinition {
        let definition = self.jsonb(column);
        if nullable {
            definition.nullable();
        }
        definition
    }

    fn currency_code(&mut self, column: &str, nullable: bool) -> &mut ColumnDefinition {
        let length = u32::try_from(MoneyConfig::current().currency_length.get()).unwrap_or(3);
        let definition = self.string(column).length(length);
        if nullable {
            definition.nullable();
        }
        definition
    }
}
