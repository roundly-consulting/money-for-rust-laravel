//! A host app's side: money columns, request input and validation rules.

#![allow(missing_docs)]

mod common;

use laravel::db::Json;
use laravel::model::{create, model};
use laravel::numeric::Decimal;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::{InputValue, Rule, Rules, ValidationError};
use money_for_rust_laravel::{
    Currency, CurrencyCode, Money, MoneyAmount, MoneyColumns, MoneyConfig, MoneyError, MoneyJson, MoneyResource, iso,
    money_from_input,
};
use serde_json::{Map, Value, json};

laravel::db::migrations!(fn fixture_migrations = "tests/migrations");

#[model(table = "orders")]
pub struct Order {
    pub id: i64,
    pub total: Decimal,
    pub total_currency: String,
    pub currency: String,
    pub shipping: Option<Decimal>,
    pub fee: Option<Decimal>,
    pub tip: Option<Decimal>,
    pub tip_code: Option<String>,
    pub refund: Option<Json<Value>>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

fn create() -> Application {
    common::configure()
        .with_migrations(fixture_migrations())
        .with_config(|config, _| {
            config.section_mut::<MoneyConfig>().allowed_currencies = Some(vec!["eur".to_owned(), "USD".to_owned()]);
        })
        .create()
}

#[laravel::test(app = create)]
async fn money_round_trips_through_columns(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let total = Money::of_major("1234.56", "EUR")?;
    let (amount, currency) = MoneyColumns::write("total", &total)?;
    let shipping = MoneyColumns::write_in("shipping", &Money::of_minor(499, "EUR")?, &iso::EUR)?;
    let refund = MoneyJson::write("refund", &Money::of_minor(-150, "EUR")?)?;
    let order = create!(Order {
        total: amount,
        total_currency: currency.clone(),
        currency,
        shipping: Some(shipping),
        fee: None,
        tip: None,
        tip_code: None,
        refund: Some(Json(refund)),
    })
    .await?;

    let order = Order::query()
        .filter(Order::id.eq(order.id))
        .first()
        .await?
        .unwrap_or_else(|| panic!("no order"));
    assert_eq!(
        MoneyColumns::read("total", Some(&order.total), Some(&order.total_currency))?,
        Some(total)
    );
    let shipping = MoneyColumns::read("shipping", order.shipping.as_ref(), Some(&order.currency))?;
    assert_eq!(shipping.map(|money| money.to_string()), Some("4.99 EUR".to_owned()));
    assert_eq!(MoneyColumns::read("fee", order.fee.as_ref(), Some("EUR"))?, None);
    let refund = order
        .refund
        .as_ref()
        .map(|refund| MoneyJson::read("refund", &refund.0))
        .transpose()?
        .flatten();
    assert_eq!(refund.map(|money| money.minor()), Some("-150".to_owned()));
    Ok(())
}

// The test needs the application's context (the registry and the default connection), not awaits.
#[allow(clippy::unused_async)]
#[laravel::test(app = create)]
async fn bad_column_values_are_refused(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let class = |error: MoneyError| common::php_class(&error);
    let amount: Decimal = "10".parse().unwrap_or_else(|_| panic!("decimal"));
    let fraction: Decimal = "10.5".parse().unwrap_or_else(|_| panic!("decimal"));
    assert_eq!(
        MoneyColumns::read("total", Some(&amount), None).err().map(class),
        Some("InvalidMoneyValue")
    );
    assert_eq!(
        MoneyColumns::read("total", Some(&amount), Some("XYZ")).err().map(class),
        Some("InvalidMoneyValue")
    );
    assert_eq!(
        MoneyColumns::read("total", Some(&fraction), Some("EUR"))
            .err()
            .map(class),
        Some("InvalidMoneyValue")
    );

    let huge = Money::of_minor("9".repeat(20), "EUR")?;
    if common::on_sqlite() {
        let error = MoneyColumns::write("total", &huge)
            .err()
            .unwrap_or_else(|| panic!("wrote past i64 on SQLite"));
        assert!(error.to_string().contains("sqlite"), "{error}");
    } else {
        assert!(MoneyColumns::write("total", &huge).is_ok());
    }
    let beyond = Money::of_minor("9".repeat(40), "EUR")?;
    assert_eq!(
        MoneyColumns::write("total", &beyond).err().map(class),
        Some("InvalidMoneyValue")
    );
    let dollars = Money::of_minor(1, "USD")?;
    assert_eq!(
        MoneyColumns::write_in("total", &dollars, &iso::EUR).err().map(class),
        Some("CurrencyMismatch")
    );
    let custom = Money::of_minor(1, Currency::custom("PTS", 0, None, None)?)?;
    assert_eq!(
        MoneyJson::write("refund", &custom).err().map(class),
        Some("InvalidMoneyValue")
    );

    assert_eq!(MoneyJson::read("refund", &Value::Null)?, None);
    assert_eq!(
        MoneyJson::read("refund", &json!("10 EUR")).err().map(class),
        Some("InvalidMoneyValue")
    );
    assert_eq!(
        MoneyJson::read("refund", &json!({"minor": 1e20, "currency": "EUR"}))
            .err()
            .map(class),
        Some("InvalidMoneyValue")
    );
    Ok(())
}

fn input(value: Value) -> InputValue {
    match value {
        Value::Null => InputValue::Null,
        Value::Bool(flag) => InputValue::Bool(flag),
        Value::Number(number) => InputValue::Number(number.into()),
        Value::String(text) => InputValue::String(text),
        Value::Array(items) => InputValue::Array(items.into_iter().map(input).collect()),
        Value::Object(_) => panic!("objects aren't used here"),
    }
}

// The test needs the application's context (the registry and the default connection), not awaits.
#[allow(clippy::unused_async)]
#[laravel::test(app = create)]
async fn amounts_are_read_from_input(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let read = |value: Value, currency: Option<&Currency>, code: Option<Value>| {
        money_from_input(Some(&input(value)), currency, code.map(input).as_ref())
            .map(|money| money.map(|money| money.to_string()))
    };
    assert_eq!(read(json!("12.50"), None, None)?, Some("12.50 EUR".to_owned()));
    assert_eq!(read(json!(12.5), Some(&iso::USD), None)?, Some("12.50 USD".to_owned()));
    assert_eq!(read(json!(" 7 "), None, Some(json!("jpy")))?, Some("7 JPY".to_owned()));
    assert_eq!(read(json!(1.5e2), None, None)?, Some("150.00 EUR".to_owned()));
    assert_eq!(read(json!(""), None, None)?, None);
    assert_eq!(read(json!(null), None, None)?, None);
    assert!(read(json!(true), None, None).is_err());
    assert!(read(json!([1]), None, None).is_err());
    assert!(read(json!("12.555"), None, None).is_err());
    assert_eq!(money_from_input(None, None, None)?, None);
    Ok(())
}

async fn errors(rules: Rules, input: Value) -> Vec<String> {
    let Value::Object(input) = input else {
        panic!("not an object")
    };
    match rules.validate(&input).await {
        Ok(()) => Vec::new(),
        Err(ValidationError::Invalid(errors)) => {
            let rendered = serde_json::to_value(&errors).unwrap_or_default();
            let mut messages: Vec<String> = Vec::new();
            collect(&rendered, &mut messages);
            messages
        }
        Err(error) => panic!("{error}"),
    }
}

const NONE: [String; 0] = [];

fn collect(value: &Value, messages: &mut Vec<String>) {
    match value {
        Value::String(text) => messages.push(text.clone()),
        Value::Array(items) => items.iter().for_each(|item| collect(item, messages)),
        Value::Object(map) => map.values().for_each(|item| collect(item, messages)),
        _ => {}
    }
}

fn amount(rule: MoneyAmount) -> Rules {
    Rules::new().field("price", [Rule::custom(rule)])
}

#[laravel::test(app = create)]
async fn the_amount_rule_checks_currency_decimals_and_bounds(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let eur = || MoneyAmount::in_currency("EUR");
    assert_eq!(errors(amount(eur()), json!({"price": "10.50"})).await, NONE);
    assert_eq!(errors(amount(eur()), json!({"price": 10})).await, NONE);
    assert_eq!(
        errors(amount(eur()), json!({"price": "10.555"})).await,
        ["The price field must have at most 2 decimal places."]
    );
    assert_eq!(
        errors(amount(eur()), json!({"price": "abc"})).await,
        ["The price field must be a valid amount."]
    );
    assert_eq!(
        errors(amount(eur()), json!({"price": "-1"})).await,
        ["The price field must not be negative."]
    );
    assert_eq!(
        errors(amount(eur().allow_negative()), json!({"price": "-1"})).await,
        NONE
    );
    assert_eq!(
        errors(amount(eur().positive()), json!({"price": "0"})).await,
        ["The price field must be greater than zero."]
    );
    let bounded = || {
        eur()
            .min("0.50")
            .max(Money::of_minor(1000, "EUR").unwrap_or_else(|error| panic!("{error}")))
    };
    assert_eq!(
        errors(amount(bounded()), json!({"price": "0.49"})).await,
        ["The price field must be at least 0.50."]
    );
    assert_eq!(
        errors(amount(bounded()), json!({"price": "10.01"})).await,
        ["The price field must not be greater than 10.00."]
    );
    assert_eq!(errors(amount(bounded()), json!({"price": "10"})).await, NONE);
    let digits = "9".repeat(40);
    assert_eq!(
        errors(amount(eur()), json!({"price": digits})).await,
        ["The price field is too large (at most 38 digits)."]
    );
    assert_eq!(
        errors(amount(MoneyAmount::in_currency("XYZ")), json!({"price": "1"})).await,
        ["The price field must be a supported currency."]
    );
    Ok(())
}

#[laravel::test(app = create)]
async fn the_amount_rule_reads_localized_input_and_the_currency_field(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let localized = amount(MoneyAmount::in_currency("EUR").localized(Some("sk")));
    assert_eq!(errors(localized, json!({"price": "1 234,50 €"})).await, NONE);
    let localized = amount(MoneyAmount::in_currency("EUR").localized(Some("sk")));
    assert_eq!(
        errors(localized, json!({"price": "$5"})).await,
        ["The price field must be a valid amount."]
    );

    let from_field = || Rules::new().field("price", [Rule::custom(MoneyAmount::in_currency_from("currency"))]);
    assert_eq!(
        errors(from_field(), json!({"price": "10.50", "currency": "usd"})).await,
        NONE
    );
    assert_eq!(
        errors(from_field(), json!({"price": "10.5", "currency": "JPY"})).await,
        ["The price field must be a supported currency."]
    );
    assert_eq!(
        errors(from_field(), json!({"price": "10.5"})).await,
        ["The price field must be a supported currency."]
    );
    let mismatched =
        MoneyAmount::in_currency("EUR").min(Money::of_minor(1, "USD").unwrap_or_else(|error| panic!("{error}")));
    assert_eq!(
        errors(amount(mismatched), json!({"price": "1"})).await,
        ["The price field must be a supported currency."]
    );
    Ok(())
}

#[laravel::test(app = create)]
async fn the_currency_rule_accepts_registered_and_allowed_codes(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let currency = |rule: CurrencyCode| Rules::new().field("currency", [Rule::custom(rule)]);
    assert_eq!(
        errors(currency(CurrencyCode::any()), json!({"currency": "eur"})).await,
        NONE
    );
    assert_eq!(
        errors(currency(CurrencyCode::any()), json!({"currency": "JPY"})).await,
        ["The currency field must be a supported currency."]
    );
    assert_eq!(
        errors(currency(CurrencyCode::only(["JPY"])), json!({"currency": "JPY"})).await,
        NONE
    );
    assert_eq!(
        errors(currency(CurrencyCode::only(["JPY"])), json!({"currency": 5}))
            .await
            .len(),
        1
    );
    assert_eq!(
        errors(
            currency(CurrencyCode::only(["EUR"]).iso_only()),
            json!({"currency": "EUR"})
        )
        .await,
        NONE
    );
    Ok(())
}

#[laravel::test(app = create)]
async fn validation_messages_are_translated(app: Application) -> laravel::Result<()> {
    let _ = &app;
    package_toolkit_for_rust_laravel::locale::set("sk");
    let messages = errors(amount(MoneyAmount::in_currency("EUR")), json!({"price": "abc"})).await;
    assert_eq!(messages.len(), 1);
    assert!(!messages[0].contains("must be"), "{messages:?}");
    Ok(())
}

#[test]
fn the_resource_carries_no_class_names() {
    let money = Money::of_minor(1050, "EUR").unwrap_or_else(|error| panic!("{error}"));
    let resource = MoneyResource::new(&money).unwrap_or_else(|error| panic!("{error}"));
    let value = serde_json::to_value(&resource).unwrap_or_default();
    testing_for_rust_laravel::json::assert_no_class_names(&value);
    assert_eq!(MoneyResource::from_option(None).ok().flatten(), None);
    let _: Map<String, Value> = value.as_object().cloned().unwrap_or_default();
}
