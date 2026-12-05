//! The `money` template filter, the PHP twin's `@money($price, 'sk')` Blade directive (the
//! `views` feature).
//!
//! ```jinja
//! {{ price | money }}          {# €19.99, in the configured locale #}
//! {{ price | money("sk") }}    {# 19,99 € #}
//! ```
//!
//! The output is escaped like any template value, and a missing price (`none`) renders as an
//! empty string, since nullable price columns are common. Anything that isn't a serialized
//! [`Money`] is an error: a bare number carries no currency.

use laravel::view::minijinja::value::ValueKind;
use laravel::view::minijinja::{self, Error, ErrorKind, Value};

use crate::{InvalidMoneyValue, Money, MoneyError};

/// The filter's name in templates.
pub const FILTER: &str = "money";

/// Registers the filter in the application's `MiniJinja` environment.
pub(crate) fn register(views: &mut laravel::view::ViewConfig) {
    views.minijinja(|environment: &mut minijinja::Environment<'static>| {
        environment.add_filter(FILTER, money);
    });
}

fn money(value: &Value, locale: Option<&str>) -> Result<String, Error> {
    if value.is_none() || value.is_undefined() {
        return Ok(String::new());
    }
    let money = parse(value).ok_or_else(|| {
        failure(
            InvalidMoneyValue::NotMoney {
                key: format!("|{FILTER}"),
                given: describe(value).to_owned(),
            }
            .into(),
        )
    })?;
    match locale {
        Some(locale) => money.format_in(locale),
        None => money.format(),
    }
    .map_err(failure)
}

/// A serialized [`Money`] (`{minor, decimal, currency}`) back as one.
fn parse(value: &Value) -> Option<Money> {
    if value.kind() != ValueKind::Map {
        return None;
    }
    serde_json::to_value(value)
        .ok()
        .and_then(|json| serde_json::from_value(json).ok())
}

/// The value's type as PHP's `get_debug_type` names it.
fn describe(value: &Value) -> &'static str {
    match value.kind() {
        ValueKind::Bool => "bool",
        ValueKind::Number if value.as_i64().is_some() => "int",
        ValueKind::Number => "float",
        ValueKind::String => "string",
        ValueKind::Seq | ValueKind::Map | ValueKind::Iterable => "array",
        _ => "object",
    }
}

fn failure(error: MoneyError) -> Error {
    Error::new(ErrorKind::InvalidOperation, error.to_string()).with_source(error)
}
