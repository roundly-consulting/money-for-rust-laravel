//! The PHP twin's contracts, recomputed in Rust: every value and every error must match.

mod common;

use common::{cases, currency, golden, mode, outcome, per_mode, php_class, text};
use laravel::time::civil::date;
use money_for_rust_laravel::{
    CurrencyDisplay, CurrencyRegistry, DecimalMoneyFormatter, Discount, DiscountAllocator, DiscountStack, ExchangeRate,
    FormatOptions, LocaleMoneyFormatter, Money, MoneyConfig, MoneyFormatter, MoneyParser, MoneyResource, Percentage,
    Ratio, RoundingMode, StackingStrategy, TaxRate, iso, minor_units,
};
use serde_json::{Value, json};

fn eur(minor: &str) -> Money {
    Money::of_minor(minor, &iso::EUR).unwrap_or_else(|error| panic!("{error}"))
}

#[track_caller]
fn check(expected: &Value, actual: &Value, case: &Value) {
    assert_eq!(actual, expected, "case {case}");
}

fn strings(value: &Value) -> Vec<String> {
    cases(value)
        .iter()
        .map(|item| item.as_str().unwrap_or_default().to_owned())
        .collect()
}

fn minors(result: Result<Vec<Money>, money_for_rust_laravel::MoneyError>) -> Value {
    outcome(result.map(|parts| parts.iter().map(Money::minor).collect::<Vec<_>>()))
}

fn flatten(case: &Value, outcome: &Value) -> Value {
    let mut merged = case.clone();
    if let (Some(merged), Some(outcome)) = (merged.as_object_mut(), outcome.as_object()) {
        merged.remove("value");
        merged.remove("error");
        merged.extend(outcome.clone());
    }
    merged
}

#[test]
fn the_rounding_modes_are_the_php_ones() {
    let arithmetic = golden("arithmetic");
    let names: Vec<&str> = RoundingMode::ALL.iter().map(|mode| mode.as_str()).collect();
    assert_eq!(json!(names), arithmetic["modes"]);
}

#[test]
fn the_rounder_matches() {
    for case in cases(&golden("arithmetic")["rounder"]) {
        let ratio =
            Ratio::of(text(case, "numerator"), text(case, "denominator")).unwrap_or_else(|error| panic!("{error}"));
        for mode in RoundingMode::ALL {
            let actual = ratio.to_decimal(0, mode).unwrap_or_else(|error| panic!("{error}"));
            check(&case["results"][mode.as_str()], &json!(actual), case);
        }
    }
}

#[test]
fn of_major_matches() {
    for case in cases(&golden("arithmetic")["of_major"]) {
        let (amount, code) = (text(case, "amount"), text(case, "currency"));
        check(
            &case["exact"],
            &outcome(Money::of_major(amount, code).map(|money| money.minor())),
            case,
        );
        let rounded = per_mode(|mode| Money::of_major_rounded(amount, code, mode).map(|money| money.minor()));
        check(&case["rounded"], &rounded, case);
    }
}

#[test]
fn multiply_divide_and_percentage_match() {
    let arithmetic = golden("arithmetic");
    for case in cases(&arithmetic["multiply"]) {
        let money = eur(text(case, "minor"));
        let results = per_mode(|mode| money.multiply(text(case, "factor"), mode).map(|money| money.minor()));
        check(&case["results"], &results, case);
    }
    for case in cases(&arithmetic["divide"]) {
        let money = eur(text(case, "minor"));
        let results = per_mode(|mode| money.divide(text(case, "divisor"), mode).map(|money| money.minor()));
        check(&case["results"], &results, case);
    }
    for case in cases(&arithmetic["multiply_ratio"]) {
        let money = eur(text(case, "minor"));
        let ratio =
            Ratio::of(text(case, "numerator"), text(case, "denominator")).unwrap_or_else(|error| panic!("{error}"));
        let results = per_mode(|mode| money.multiply(&ratio, mode).map(|money| money.minor()));
        check(&case["results"], &results, case);
    }
    for case in cases(&arithmetic["percentage"]) {
        let money = eur(text(case, "minor"));
        let results = per_mode(|mode| money.percentage(text(case, "percent"), mode).map(|money| money.minor()));
        check(&case["results"], &results, case);
    }
}

#[test]
fn scaling_matches() {
    let arithmetic = golden("arithmetic");
    for case in cases(&arithmetic["of_scaled"]) {
        let (value, code) = (text(case, "value"), text(case, "currency"));
        let scale = u32::try_from(case["scale"].as_u64().unwrap_or_default()).unwrap_or_default();
        check(
            &case["exact"],
            &outcome(Money::of_scaled(value, scale, code, None).map(|money| money.minor())),
            case,
        );
        let rounded = per_mode(|mode| Money::of_scaled(value, scale, code, Some(mode)).map(|money| money.minor()));
        check(&case["rounded"], &rounded, case);
    }
    for case in cases(&arithmetic["to_scaled"]) {
        let money = eur(text(case, "minor"));
        let scale = u32::try_from(case["scale"].as_u64().unwrap_or_default()).unwrap_or_default();
        let results = per_mode(|mode| money.to_scaled(scale, mode).map(|value| value.to_string()));
        check(&case["results"], &results, case);
    }
    for case in cases(&arithmetic["round_to"]) {
        let money = Money::of_minor(text(case, "minor"), &iso::CHF).unwrap_or_else(|error| panic!("{error}"));
        let results = per_mode(|mode| money.round_to(text(case, "increment"), mode).map(|money| money.minor()));
        check(&case["results"], &results, case);
    }
    for case in cases(&arithmetic["minor_units"]) {
        let scale = u32::try_from(case["scale"].as_u64().unwrap_or_default()).unwrap_or_default();
        let decimal =
            minor_units::to_decimal(text(case, "minor"), scale, false).unwrap_or_else(|error| panic!("{error}"));
        let trimmed =
            minor_units::to_decimal(text(case, "minor"), scale, true).unwrap_or_else(|error| panic!("{error}"));
        check(&case["decimal"], &json!(decimal), case);
        check(&case["trimmed"], &json!(trimmed), case);
    }
}

#[test]
fn allocation_and_split_match() {
    let arithmetic = golden("arithmetic");
    for case in cases(&arithmetic["allocate"]) {
        let money = eur(text(case, "minor"));
        let ratios = strings(&case["ratios"]);
        check(case, &flatten(case, &minors(money.allocate(ratios.iter()))), case);
    }
    for case in cases(&arithmetic["split"]) {
        let money = eur(text(case, "minor"));
        let parts = usize::try_from(case["parts"].as_u64().unwrap_or_default()).unwrap_or_default();
        check(case, &flatten(case, &minors(money.split(parts))), case);
    }
}

#[test]
fn ratios_and_percentages_match() {
    let arithmetic = golden("arithmetic");
    for case in cases(&arithmetic["ratios"]) {
        let ratio = || Ratio::of(text(case, "numerator"), text(case, "denominator"));
        check(&case["ratio"], &outcome(ratio().map(|ratio| ratio.to_string())), case);
        check(
            &case["exact"],
            &outcome(ratio().map(|ratio| json!(ratio.to_exact_decimal(20)))),
            case,
        );
        check(
            &case["decimal"],
            &per_mode(|mode| ratio().and_then(|ratio| ratio.to_decimal(4, mode))),
            case,
        );
    }
    for case in cases(&arithmetic["percentages"]) {
        if let Some(percent) = case["percent"].as_str() {
            check(
                &case["value"],
                &outcome(Percentage::of(percent).map(|percentage| percentage.value())),
                case,
            );
            check(
                &case["basis_points"],
                &outcome(Percentage::of(percent).and_then(|percentage| percentage.basis_points())),
                case,
            );
            let ratio = Percentage::of(percent)
                .and_then(|percentage| percentage.to_ratio())
                .map(|ratio| ratio.to_string());
            check(&case["ratio"], &outcome(ratio), case);
        } else {
            let pair = strings(&case["from_ratio"]);
            let value = Ratio::of(pair[0].as_str(), pair[1].as_str())
                .and_then(|ratio| Percentage::from_ratio(&ratio))
                .map(|percentage| percentage.value());
            check(&case["value"], &outcome(value), case);
        }
    }
}

#[test]
fn tax_matches() {
    for case in cases(&golden("arithmetic")["tax"]) {
        let rate = TaxRate::of(text(case, "rate")).unwrap_or_else(|error| panic!("{error}"));
        let money = eur(text(case, "minor"));
        check(
            &case["tax_on_net"],
            &per_mode(|mode| rate.tax_on_net(&money, mode).map(|money| money.minor())),
            case,
        );
        check(
            &case["net_from_gross"],
            &per_mode(|mode| rate.net_from_gross(&money, mode).map(|money| money.minor())),
            case,
        );
        let default = RoundingMode::HalfAwayFromZero;
        check(
            &case["tax_in_gross"],
            &json!(rate.tax_in_gross(&money, default).map(|money| money.minor()).ok()),
            case,
        );
        check(
            &case["gross_from_net"],
            &json!(rate.gross_from_net(&money, default).map(|money| money.minor()).ok()),
            case,
        );
    }
}

#[test]
fn conversion_matches() {
    for case in cases(&golden("arithmetic")["convert"]) {
        let (from, to) = (text(case, "from"), text(case, "to"));
        let rate = ExchangeRate::from_decimal(from, to, text(case, "rate"), date(2026, 9, 25), "manual")
            .unwrap_or_else(|error| panic!("{error}"));
        let money = Money::of_minor(text(case, "minor"), from).unwrap_or_else(|error| panic!("{error}"));
        check(
            &case["results"],
            &per_mode(|mode| rate.convert(&money, mode).map(|money| money.minor())),
            case,
        );
        let inverse = rate.invert().and_then(|rate| rate.decimal(10, RoundingMode::HalfEven));
        check(&case["inverse"], &json!(inverse.ok()), case);
    }
}

#[test]
fn averages_match() {
    for case in cases(&golden("arithmetic")["average"]) {
        let monies: Vec<Money> = strings(&case["minors"]).iter().map(|minor| eur(minor)).collect();
        check(
            &case["results"],
            &per_mode(|mode| Money::average(&monies, mode).map(|money| money.minor())),
            case,
        );
    }
}

#[test]
fn discount_stacks_match() {
    let discounts = golden("discounts");
    let percent = |value: &str| Discount::percentage(value).unwrap_or_else(|error| panic!("{error}"));
    let fixed = |minor: &str| Discount::fixed(eur(minor)).unwrap_or_else(|error| panic!("{error}"));
    let capped = |discount: Discount, cap: &str| discount.capped_at(eur(cap)).unwrap_or_else(|error| panic!("{error}"));
    let scenarios: Vec<(&str, DiscountStack, &str, Option<&str>)> = vec![
        (
            "sequential",
            DiscountStack::of([percent("10"), fixed("500").with_priority(5), percent("12.5")]),
            "10000",
            None,
        ),
        (
            "additive",
            DiscountStack::of([percent("10"), percent("20")]).using(StackingStrategy::Additive),
            "9999",
            None,
        ),
        (
            "best_of",
            DiscountStack::of([percent("10"), fixed("1500"), Discount::free_shipping()])
                .using(StackingStrategy::BestOf),
            "10000",
            Some("990"),
        ),
        (
            "exclusive_wins",
            DiscountStack::of([percent("5"), percent("30").exclusive(true), fixed("100")]),
            "10000",
            None,
        ),
        (
            "exclusive_loses",
            DiscountStack::of([percent("20"), percent("25"), fixed("100").exclusive(true)]),
            "10000",
            None,
        ),
        (
            "capped_stack",
            DiscountStack::of([percent("50"), Discount::free_shipping(), capped(fixed("300"), "200")])
                .cap_total_at(eur("5000")),
            "10000",
            Some("1000"),
        ),
        (
            "clamped",
            DiscountStack::of([fixed("8000"), fixed("5000")]),
            "10000",
            None,
        ),
        (
            "shipping_dropped",
            DiscountStack::of([Discount::free_shipping(), percent("33.333333")]),
            "1000",
            None,
        ),
        ("zero_base", DiscountStack::of([percent("10")]), "0", Some("0")),
    ];
    let expected = cases(&discounts["stacks"]);
    assert_eq!(expected.len(), scenarios.len());
    for ((name, stack, subtotal, shipping), case) in scenarios.into_iter().zip(expected) {
        let shipping = shipping.map(eur);
        let breakdown = stack
            .apply(&eur(subtotal), shipping.as_ref(), RoundingMode::HalfAwayFromZero)
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        let applied: Vec<Value> = breakdown
            .applied
            .iter()
            .map(|row| json!([row.target.as_str(), row.amount.minor()]))
            .collect();
        let actual = json!({
            "scenario": name,
            "subtotal": breakdown.subtotal.minor(),
            "subtotal_discount": breakdown.subtotal_discount.minor(),
            "shipping": breakdown.shipping.minor(),
            "shipping_discount": breakdown.shipping_discount.minor(),
            "total": breakdown.total().map(|total| total.minor()).ok(),
            "applied": applied,
        });
        check(case, &actual, case);
    }
    for case in cases(&discounts["allocations"]) {
        let lines: Vec<Money> = strings(&case["lines"]).iter().map(|minor| eur(minor)).collect();
        let shares = DiscountAllocator.allocate(&eur(text(case, "discount")), &lines);
        check(case, &flatten(case, &minors(shares)), case);
    }
}

#[test]
fn the_money_json_shape_matches() {
    let contract = golden("money-json");
    for case in cases(&contract["serialize"]) {
        let money = Money::of_minor(text(case, "minor"), currency(text(case, "currency")))
            .unwrap_or_else(|error| panic!("{error}"));
        check(&case["json"], &money.to_json(), case);
        check(&case["string"], &json!(money.to_string()), case);
        check(&case["json"], &serde_json::to_value(&money).unwrap_or_default(), case);
    }
    for case in cases(&contract["deserialize"]) {
        let read = Money::from_json(&case["payload"]).map(|money| money.to_json());
        check(case, &flatten(case, &outcome(read)), case);
        let via_serde = serde_json::from_value::<Money>(case["payload"].clone()).is_ok();
        assert_eq!(via_serde, case.get("value").is_some(), "serde {case}");
    }
}

#[test]
fn float_decimals_match() {
    for case in cases(&golden("float-decimals")) {
        let float: f64 = text(case, "float").parse().unwrap_or_else(|error| panic!("{error}"));
        let read = money_for_rust_laravel::Amount::from_f64(float).and_then(|amount| amount.normalized());
        check(case, &flatten(case, &outcome(read)), case);
    }
}

#[test]
fn the_iso_table_matches() {
    let table: Vec<Value> = CurrencyRegistry::default()
        .iso()
        .iter()
        .map(|currency| {
            json!({
                "code": currency.code(),
                "numeric": currency.numeric_code(),
                "exponent": currency.exponent(),
                "name": currency.name(),
                "symbol": currency.symbol(),
            })
        })
        .collect();
    assert_eq!(json!(table), golden("iso4217"));
}

fn options(name: &str) -> Option<FormatOptions> {
    match name {
        "default" => None,
        "code" => Some(FormatOptions::code()),
        "none" => Some(FormatOptions::none()),
        "whole" => Some(FormatOptions::whole()),
        "no_grouping" => Some(FormatOptions::new().grouping(false)),
        "digits_0" => Some(FormatOptions::new().fraction_digits(0)),
        "digits_0_half_even" => Some(FormatOptions::new().fraction_digits(0).rounding(RoundingMode::HalfEven)),
        "digits_4" => Some(FormatOptions::new().fraction_digits(4)),
        "none_whole" => Some(
            FormatOptions::new()
                .display(CurrencyDisplay::None)
                .trim_trailing_zeros(true),
        ),
        other => panic!("unknown options {other}"),
    }
}

#[test]
fn the_locale_formatter_matches_icu() {
    let formatter = LocaleMoneyFormatter::new(MoneyConfig::default());
    for case in cases(&golden("formatting-intl")) {
        let money = Money::of_minor(text(case, "minor"), currency(text(case, "currency")))
            .unwrap_or_else(|error| panic!("{error}"));
        let output = formatter
            .format(
                &money,
                Some(text(case, "locale")),
                options(text(case, "options")).as_ref(),
            )
            .unwrap_or_else(|error| panic!("{error}"));
        check(&case["formatted"], &json!(output), case);
    }
}

#[test]
fn the_decimal_formatter_matches() {
    let formatter = DecimalMoneyFormatter::new(MoneyConfig::default());
    for case in cases(&golden("formatting-decimal")) {
        let money = Money::of_minor(text(case, "minor"), currency(text(case, "currency")))
            .unwrap_or_else(|error| panic!("{error}"));
        let output = formatter
            .format(&money, Some("en"), options(text(case, "options")).as_ref())
            .unwrap_or_else(|error| panic!("{error}"));
        check(&case["formatted"], &json!(output), case);
    }
}

#[test]
fn the_embedded_locale_data_matches_icu() {
    let data = golden("locale-data");
    for (locale, decimal, grouping, pattern) in
        [("en", ".", ",", "¤#,##0.00"), ("sk", ",", "\u{a0}", "#,##0.00\u{a0}¤")]
    {
        assert_eq!(data[locale]["decimal_separator"], json!(decimal));
        assert_eq!(data[locale]["grouping_separator"], json!(grouping));
        assert_eq!(data[locale]["currency_pattern"], json!(pattern));
        assert_eq!(data[locale]["minus_sign"], json!("-"));
        assert_eq!(data[locale]["grouping_size"], json!(3));
        assert_eq!(data[locale]["secondary_grouping_size"], json!(0));
        let symbols = data[locale]["symbols"].as_object().unwrap_or_else(|| panic!("symbols"));
        let formatter = LocaleMoneyFormatter::new(MoneyConfig::default());
        for (code, symbol) in symbols {
            let money = Money::of_minor(1, code.as_str()).unwrap_or_else(|error| panic!("{error}"));
            let output = formatter
                .format(&money, Some(locale), None)
                .unwrap_or_else(|error| panic!("{error}"));
            let symbol = symbol.as_str().unwrap_or_default();
            assert!(output.contains(symbol), "{locale} {code}: {output} lacks {symbol}");
        }
    }
}

#[test]
fn the_parser_matches() {
    let parser = MoneyParser::new(CurrencyRegistry::default(), MoneyConfig::default());
    for case in cases(&golden("parsing")) {
        let expected = case["currency"].as_str().map(currency);
        let parsed = parser
            .parse(text(case, "input"), expected.as_ref(), Some(text(case, "locale")))
            .map(|money| json!({ "minor": money.minor(), "currency": money.currency().code() }));
        let actual = match parsed {
            Ok(value) => json!({ "value": value }),
            Err(error) => json!({ "error": php_class(&error) }),
        };
        check(case, &flatten(case, &actual), case);
    }
}

#[test]
fn the_resource_matches() {
    for case in cases(&golden("money-resource")) {
        let money =
            Money::of_minor(text(case, "minor"), text(case, "currency")).unwrap_or_else(|error| panic!("{error}"));
        let resource = MoneyResource::new(&money).unwrap_or_else(|error| panic!("{error}"));
        check(
            &case["resource"],
            &serde_json::to_value(&resource).unwrap_or_default(),
            case,
        );
    }
}

#[test]
fn the_rounding_mode_reads_the_config_vocabulary() {
    for name in golden("arithmetic")["modes"].as_array().into_iter().flatten() {
        let name = name.as_str().unwrap_or_default();
        assert_eq!(mode(name).as_str(), name);
    }
}
