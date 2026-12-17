//! Reading amounts from request input.

use laravel::validation::InputValue;

use crate::error::{InvalidAmount, MoneyError};
use crate::{Currency, Money, MoneyConfig, math};

/// The decimal an input value holds: integers and decimals as written (JSON numbers keep their
/// exact text), exponent-form numbers through the float rule, strings trimmed. `None` for
/// null and blank strings.
pub(crate) fn decimal(value: &InputValue) -> Result<Option<String>, MoneyError> {
    if value.is_null() {
        return Ok(None);
    }
    if let Some(text) = value.as_str() {
        let text = text.trim();
        return Ok((!text.is_empty()).then(|| text.to_owned()));
    }
    if let Some(number) = value.as_number() {
        let text = number.as_str();
        if text.contains(['e', 'E']) {
            let float: f64 = text
                .parse()
                .map_err(|_| InvalidAmount::NotDecimal { value: text.to_owned() })?;
            return math::decimal_from_float(float).map(Some);
        }
        return Ok(Some(text.to_owned()));
    }
    let kind = if value.is_bool() {
        "bool"
    } else if value.is_file() {
        "file"
    } else {
        "array"
    };
    Err(InvalidAmount::NotDecimal { value: kind.to_owned() }.into())
}

/// The amount in `value` (the PHP `$request->money()` macro): `None` for null and blank input;
/// the currency is `currency`, else the `currency_input` value, else `MONEY_DEFAULT_CURRENCY`.
pub fn money_from_input(
    value: Option<&InputValue>,
    currency: Option<&Currency>,
    currency_input: Option<&InputValue>,
) -> Result<Option<Money>, MoneyError> {
    let Some(amount) = value.map(decimal).transpose()?.flatten() else {
        return Ok(None);
    };
    let currency = match (currency, currency_input.and_then(InputValue::as_str)) {
        (Some(currency), _) => currency.clone(),
        (None, Some(code)) if !code.trim().is_empty() => Currency::of(code)?,
        _ => Currency::of(&MoneyConfig::current().default_currency)?,
    };
    Money::of_major(amount.as_str(), currency).map(Some)
}
