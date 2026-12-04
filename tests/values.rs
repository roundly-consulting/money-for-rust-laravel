//! The value objects beyond the golden contracts: currencies, the registry, percentages, tax,
//! bags, discounts and errors.

mod common;

use common::php_class;
use money_for_rust_laravel::Currency;
use money_for_rust_laravel::{
    CurrencyDisplay, CurrencyRegistry, Discount, DiscountAllocator, DiscountStack, DiscountTarget, DiscountType,
    EcbFeed, FormatterDriver, Money, MoneyBag, MoneyError, MoneyIteratorExt, Percentage, Ratio, RoundingMode,
    StackingStrategy, TaxRate, TaxSummary, iso,
};

fn eur(minor: i64) -> Money {
    Money::of_minor(minor, &iso::EUR).unwrap_or_else(|error| panic!("{error}"))
}

fn usd(minor: i64) -> Money {
    Money::of_minor(minor, &iso::USD).unwrap_or_else(|error| panic!("{error}"))
}

fn class<T: std::fmt::Debug>(result: Result<T, MoneyError>) -> &'static str {
    match result {
        Ok(value) => panic!("expected an error, got {value:?}"),
        Err(error) => php_class(&error),
    }
}

#[test]
fn custom_currencies_are_validated() {
    let points =
        Currency::custom("pts", 0, Some("Loyalty points"), Some("pts")).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(
        (points.code(), points.name(), points.display_symbol(), points.is_iso()),
        ("PTS", "Loyalty points", "pts", false)
    );
    assert_eq!(points.numeric_code_string(), None);
    assert_eq!(format!("{points}"), "PTS");
    assert!(format!("{points:?}").contains("PTS"));
    let unnamed = Currency::custom("XP", 0, None, None).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(
        (unnamed.name(), unnamed.display_symbol(), unnamed.symbol()),
        ("XP", "XP", None)
    );

    assert_eq!(class(Currency::custom("1X", 0, None, None)), "InvalidCurrency");
    assert_eq!(class(Currency::custom("X", 0, None, None)), "InvalidCurrency");
    assert_eq!(class(Currency::custom("PTS", 19, None, None)), "InvalidCurrency");
    assert_eq!(class(Currency::custom("PTS", 0, Some("  "), None)), "InvalidCurrency");
    assert_eq!(class(Currency::custom("PTS", 0, None, Some(""))), "InvalidCurrency");
    assert_eq!(
        class(Currency::custom("PTS", 0, None, Some("123456789"))),
        "InvalidCurrency"
    );
    assert_eq!(class(Currency::of("XYZ")), "UnknownCurrency");
}

#[test]
fn iso_currencies_carry_their_table_row() {
    let euro = Currency::of(" eur ").unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(
        (
            euro.numeric_code(),
            euro.numeric_code_string().as_deref(),
            euro.exponent()
        ),
        (Some(978), Some("978"), 2)
    );
    assert_eq!(euro.minor_per_major().to_string(), "100");
    assert_eq!(euro.max_major_amount(19).ok().as_deref(), Some("99999999999999999.99"));
    assert_eq!(class(euro.max_major_amount(18)), "InvalidMoneyConfiguration");
    let json = serde_json::to_value(&euro).unwrap_or_default();
    assert_eq!(json, serde_json::json!("EUR"));
    let back: Currency = serde_json::from_value(json).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(back, euro);
    assert!(serde_json::from_value::<Currency>(serde_json::json!("XYZ")).is_err());
}

#[test]
fn the_registry_registers_custom_currencies() {
    let mut registry = CurrencyRegistry::new(true, 4);
    let points = Currency::custom("PTS", 0, None, None).unwrap_or_else(|error| panic!("{error}"));
    registry
        .register(points.clone(), false)
        .unwrap_or_else(|error| panic!("{error}"));
    assert!(registry.has("pts"));
    assert_eq!(
        class(registry.register(points.clone(), false).map(|_| ())),
        "CurrencyAlreadyRegistered"
    );
    let renamed = Currency::custom("PTS", 2, None, None).unwrap_or_else(|error| panic!("{error}"));
    registry
        .register(renamed, true)
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(registry.get("PTS").map(|currency| currency.exponent()).ok(), Some(2));
    assert_eq!(
        class(registry.register(iso::EUR.clone(), true).map(|_| ())),
        "CurrencyAlreadyRegistered"
    );
    let long = Currency::custom("LONGER", 0, None, None).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(class(registry.register(long, false).map(|_| ())), "InvalidCurrency");
    assert_eq!(registry.max_code_length(), 4);
    assert_eq!(registry.custom().len(), 1);
    assert_eq!(registry.all().len(), registry.iso().len() + 1);

    assert_eq!(
        registry
            .find_by_numeric_code("978")
            .map(|currency| currency.code().to_owned())
            .as_deref(),
        Some("EUR")
    );
    assert_eq!(
        registry
            .find_by_numeric_code("008")
            .map(|currency| currency.code().to_owned())
            .as_deref(),
        Some("ALL")
    );
    assert_eq!(registry.find_by_numeric_code("abc"), None);
    assert_eq!(registry.find_by_numeric_code(""), None);

    let custom_only = CurrencyRegistry::new(false, 3);
    assert_eq!((custom_only.find("EUR"), custom_only.all().len()), (None, 0));
}

#[test]
fn percentages_compare_and_display() {
    let half = Percentage::of("0.5").unwrap_or_else(|error| panic!("{error}"));
    let bps = Percentage::from_basis_points(50).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(half, bps);
    assert_eq!(half.to_string(), "0.5%");
    assert!(Percentage::of(10).unwrap_or_else(|error| panic!("{error}")) > half);
    assert!(Percentage::zero().is_zero());
    assert_eq!(class(Percentage::from_basis_points(-1)), "InvalidPercentage");
    assert_eq!(class(Percentage::of("abc")), "InvalidAmount");
}

#[test]
fn tax_breaks_down_and_summarises() {
    let vat = TaxRate::of(20)
        .unwrap_or_else(|error| panic!("{error}"))
        .labelled("VAT");
    let reduced = TaxRate::from_basis_points(1000).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(
        (vat.label(), vat.percentage().value(), vat.is_zero()),
        (Some("VAT"), "20".to_owned(), false)
    );
    assert!(TaxRate::zero().is_zero());
    let mode = RoundingMode::HalfAwayFromZero;

    let line = vat
        .breakdown_from_net(&eur(1000), mode)
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(
        (line.tax.minor(), line.gross.minor()),
        ("200".to_owned(), "1200".to_owned())
    );
    let gross = reduced
        .breakdown_from_gross(&eur(1100), mode)
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(
        (gross.net.minor(), gross.tax.minor()),
        ("1000".to_owned(), "100".to_owned())
    );
    let other = vat
        .breakdown_from_net(&eur(500), mode)
        .unwrap_or_else(|error| panic!("{error}"));

    let summary = TaxSummary::of([line, gross, other]);
    let per_rate = summary.per_rate().unwrap_or_else(|error| panic!("{error}"));
    let rows: Vec<(String, String)> = per_rate
        .iter()
        .map(|row| (row.rate.percentage().value(), row.tax.minor()))
        .collect();
    assert_eq!(
        rows,
        [("10".to_owned(), "100".to_owned()), ("20".to_owned(), "300".to_owned())]
    );
    assert_eq!(summary.net().map(|money| money.minor()).ok().as_deref(), Some("2500"));
    assert_eq!(summary.tax().map(|money| money.minor()).ok().as_deref(), Some("400"));
    assert_eq!(summary.gross().map(|money| money.minor()).ok().as_deref(), Some("2900"));
    assert_eq!(class(TaxSummary::default().net()), "EmptyMoneyCollection");
}

#[test]
fn bags_hold_one_total_per_currency() {
    let bag = MoneyBag::of([&eur(100), &usd(50), &eur(25)]).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(bag.get("EUR").map(|money| money.minor()).ok().as_deref(), Some("125"));
    assert_eq!(bag.get("JPY").map(|money| money.minor()).ok().as_deref(), Some("0"));
    let codes: Vec<String> = bag
        .currencies()
        .iter()
        .map(|currency| currency.code().to_owned())
        .collect();
    assert_eq!(codes, ["EUR", "USD"]);
    let less = bag.subtract([&usd(50)]).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(less.all().len(), 1);
    assert!(!less.is_empty());
    assert!(MoneyBag::default().is_empty());
}

#[test]
fn iterators_sum_and_compare_money() {
    let amounts = [eur(100), eur(300), eur(200)];
    assert_eq!(
        amounts
            .iter()
            .sum_money(None)
            .map(|money| money.minor())
            .ok()
            .as_deref(),
        Some("600")
    );
    assert_eq!(
        amounts.iter().min_money().map(|money| money.minor()).ok().as_deref(),
        Some("100")
    );
    assert_eq!(
        amounts.iter().max_money().map(|money| money.minor()).ok().as_deref(),
        Some("300")
    );
    assert_eq!(
        amounts
            .iter()
            .avg_money(None)
            .map(|money| money.minor())
            .ok()
            .as_deref(),
        Some("200")
    );
    let none: [Money; 0] = [];
    assert_eq!(
        none.iter()
            .sum_money(Some(&iso::EUR))
            .map(|money| money.minor())
            .ok()
            .as_deref(),
        Some("0")
    );
    assert_eq!(class(none.iter().sum_money(None)), "EmptyMoneyCollection");
    assert_eq!(class(none.iter().max_money()), "EmptyMoneyCollection");
    assert_eq!(class([eur(1), usd(1)].iter().sum_money(None)), "CurrencyMismatch");
}

#[test]
fn money_compares_and_combines() {
    let (ten, five) = (eur(1000), eur(500));
    assert!(ten.is_greater_than(&five).unwrap_or(false));
    assert!(five.is_less_than_or_equal_to(&ten).unwrap_or(false));
    assert!(ten.is_greater_than_or_equal_to(&ten).unwrap_or(false));
    assert_eq!(class(ten.compare(&usd(1))), "CurrencyMismatch");
    assert_eq!(
        ten.add_all([&five, &five]).map(|money| money.minor()).ok().as_deref(),
        Some("2000")
    );
    assert_eq!(
        ten.subtract_all([&five, &five])
            .map(|money| money.minor())
            .ok()
            .as_deref(),
        Some("0")
    );
    assert_eq!(ten.negate().abs(), ten);
    assert!(ten.negate().is_negative() && Money::zero("EUR").is_ok_and(|zero| zero.is_zero()));
    assert_eq!(
        five.ratio_to(&ten).map(|ratio| ratio.to_string()).ok().as_deref(),
        Some("1/2")
    );
    assert_eq!(class(five.ratio_to(&eur(0))), "DivisionByZero");
    assert_eq!(ten.minor_i64().ok(), Some(1000));
    assert_eq!(ten.to_decimal_trimmed(), "10");
    assert_eq!(ten.minor_units().to_string(), "1000");
    assert_eq!(Money::max([&five, &ten]).ok(), Some(ten.clone()));
    assert_eq!(class(Money::min(std::iter::empty())), "EmptyMoneyCollection");
    assert_eq!(class(Money::of_major("1.005", "EUR")), "RoundingNecessary");
    let third = Ratio::of(1, 3).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(
        ten.multiply(third, RoundingMode::HalfEven)
            .map(|money| money.minor())
            .ok()
            .as_deref(),
        Some("333")
    );
}

#[test]
fn discounts_expose_their_settings() {
    let fixed = Discount::fixed(eur(500))
        .unwrap_or_else(|error| panic!("{error}"))
        .labelled("WELCOME")
        .on_shipping();
    assert_eq!(
        (fixed.kind(), fixed.target(), fixed.label()),
        (DiscountType::Fixed, DiscountTarget::Shipping, Some("WELCOME"))
    );
    assert_eq!(fixed.fixed_amount(), Some(&eur(500)));
    let percent = Discount::percentage(10)
        .unwrap_or_else(|error| panic!("{error}"))
        .on_subtotal()
        .with_priority(3);
    assert_eq!(
        (
            percent.percent().map(Percentage::value),
            percent.priority(),
            percent.is_exclusive()
        ),
        (Some("10".to_owned()), 3, false)
    );
    let capped = percent
        .clone()
        .capped_at(eur(50))
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(capped.cap(), Some(&eur(50)));
    let mode = RoundingMode::HalfAwayFromZero;
    assert_eq!(
        capped
            .amount_for(&eur(1000), mode)
            .map(|money| money.minor())
            .ok()
            .as_deref(),
        Some("50")
    );
    assert_eq!(
        capped
            .apply_to(&eur(1000), mode)
            .map(|money| money.minor())
            .ok()
            .as_deref(),
        Some("950")
    );
    assert_eq!(
        fixed
            .amount_for(&eur(100), mode)
            .map(|money| money.minor())
            .ok()
            .as_deref(),
        Some("100")
    );

    assert_eq!(class(Discount::fixed(eur(-1))), "InvalidDiscount");
    assert_eq!(class(Discount::percentage(101)), "InvalidDiscount");
    assert_eq!(class(percent.capped_at(eur(-1))), "InvalidDiscount");
    assert_eq!(class(fixed.amount_for(&usd(100), mode)), "CurrencyMismatch");

    let stack = DiscountStack::of([Discount::percentage(10).unwrap_or_else(|error| panic!("{error}"))])
        .using(StackingStrategy::Sequential);
    let breakdown = stack
        .apply(&eur(1000), Some(&eur(300)), mode)
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(
        breakdown.total_discount().map(|money| money.minor()).ok().as_deref(),
        Some("100")
    );
    assert_eq!(
        breakdown
            .discounted_shipping()
            .map(|money| money.minor())
            .ok()
            .as_deref(),
        Some("300")
    );
    assert_eq!(
        class(stack.apply(&eur(1000), Some(&usd(300)), mode)),
        "CurrencyMismatch"
    );

    let allocator = DiscountAllocator;
    assert_eq!(class(allocator.allocate(&eur(10), &[])), "InvalidAllocation");
    assert_eq!(class(allocator.allocate(&eur(-10), &[eur(1)])), "InvalidDiscount");
    assert_eq!(class(allocator.allocate(&eur(10), &[usd(1)])), "CurrencyMismatch");
    assert_eq!(class(allocator.allocate(&eur(10), &[eur(-1)])), "InvalidDiscount");
}

#[test]
fn settings_parse_from_their_config_names() {
    for mode in RoundingMode::ALL {
        assert_eq!(mode.to_string().parse::<RoundingMode>().ok(), Some(mode));
    }
    assert!("bankers".parse::<RoundingMode>().is_err());
    for feed in EcbFeed::ALL {
        assert_eq!(feed.to_string().parse::<EcbFeed>().ok(), Some(*feed));
    }
    assert!("weekly".parse::<EcbFeed>().is_err());
    assert_eq!(
        "decimal".parse::<FormatterDriver>().ok(),
        Some(FormatterDriver::Decimal)
    );
    assert_eq!("code".parse::<CurrencyDisplay>().ok(), Some(CurrencyDisplay::Code));
    assert_eq!(StackingStrategy::default(), StackingStrategy::Sequential);
}

#[test]
fn errors_read_like_the_php_ones_and_map_to_http() {
    let mismatch = eur(1)
        .add(&usd(1))
        .err()
        .unwrap_or_else(|| panic!("added across currencies"));
    assert!(
        mismatch.to_string().contains("EUR") && mismatch.to_string().contains("USD"),
        "{mismatch}"
    );
    assert_eq!(laravel::Error::from(mismatch.clone()).status().as_u16(), 422);
    let unknown = Currency::of("XYZ").err().unwrap_or_else(|| panic!("found XYZ"));
    assert!(unknown.to_string().contains("XYZ"), "{unknown}");
}
