//! Validation rules: `CurrencyCode` and `MoneyAmount`, with the `money::validation.*` messages.

use laravel::validation::InputValue;
use laravel::validation::{Field, Message, RuleError, ValidationRule};
use package_toolkit_for_rust_laravel::translation;

use crate::math::Decimal;
use crate::{Amount, Currency, Money, MoneyConfig, MoneyParser, RoundingMode};

fn message(key: &str) -> Message {
    Message::new(translation::trans(&format!("money::validation.{key}")))
}

/// Accepts a registered currency code, within `MONEY_*` allowed currencies or an explicit
/// list.
///
/// ```ignore
/// #[validate(required, CurrencyCode::any())]
/// currency: String,
/// ```
#[derive(Debug, Clone, Default)]
pub struct CurrencyCode {
    allowed: Option<Vec<String>>,
    iso_only: bool,
}

impl CurrencyCode {
    /// Any registered currency the configuration allows.
    pub fn any() -> Self {
        Self::default()
    }

    /// Only these codes (still registered ones).
    pub fn only<I, S>(codes: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        Self {
            allowed: Some(
                codes
                    .into_iter()
                    .map(|code| crate::currency::normalize_code(code.as_ref()))
                    .collect(),
            ),
            iso_only: false,
        }
    }

    /// Only ISO 4217 currencies.
    #[must_use]
    pub fn iso_only(mut self) -> Self {
        self.iso_only = true;
        self
    }

    /// Whether `value` passes.
    pub(crate) fn accepts(&self, value: Option<&InputValue>) -> bool {
        let Some(InputValue::String(code)) = value else {
            return false;
        };
        let Some(currency) = crate::currencies().find(code) else {
            return false;
        };
        let allowed = self
            .allowed
            .clone()
            .or_else(|| MoneyConfig::current().allowed_currencies.map(normalize));
        (!self.iso_only || currency.is_iso())
            && allowed.is_none_or(|allowed| allowed.iter().any(|code| code == currency.code()))
    }
}

fn normalize(codes: Vec<String>) -> Vec<String> {
    codes
        .into_iter()
        .map(|code| crate::currency::normalize_code(&code))
        .collect()
}

impl ValidationRule for CurrencyCode {
    // The trait's `validate` is async; the registry is read synchronously.
    #[allow(clippy::unused_async_trait_impl)]
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        if self.accepts(field.value) {
            Ok(())
        } else {
            Err(field.reject(message("currency")))
        }
    }
}

/// A bound of [`MoneyAmount`]: an amount, or a major decimal in the rule's currency.
#[derive(Debug, Clone)]
pub enum Bound {
    /// An amount; another currency fails validation.
    Money(Money),
    /// A major decimal, rounded inwards to the currency.
    Major(Amount),
}

impl From<Money> for Bound {
    fn from(money: Money) -> Self {
        Self::Money(money)
    }
}

impl<T: Into<Amount>> From<T> for Bound {
    fn from(amount: T) -> Self {
        Self::Major(amount.into())
    }
}

#[derive(Debug, Clone)]
enum CurrencySource {
    Fixed(String),
    Field(String),
}

/// Accepts an amount in a currency: a decimal (or, `localized`, a formatted string) with at
/// most the currency's decimals, within the schema precision, non-negative unless allowed,
/// within the bounds.
///
/// ```ignore
/// #[validate(required, MoneyAmount::in_currency("EUR").min("0.50").max(1000))]
/// price: String,
/// ```
#[derive(Debug, Clone)]
pub struct MoneyAmount {
    currency: CurrencySource,
    min: Option<Bound>,
    max: Option<Bound>,
    positive: bool,
    allow_negative: bool,
    localized: bool,
    locale: Option<String>,
}

/// The outcome of checking one value: the message key and its placeholder.
type Failure = (&'static str, Option<(&'static str, String)>);

impl MoneyAmount {
    fn new(currency: CurrencySource) -> Self {
        Self {
            currency,
            min: None,
            max: None,
            positive: false,
            allow_negative: false,
            localized: false,
            locale: None,
        }
    }

    /// Amounts in `currency`.
    pub fn in_currency(currency: &str) -> Self {
        Self::new(CurrencySource::Fixed(currency.to_owned()))
    }

    /// Amounts in the currency another input field names (held to the allowed currencies).
    pub fn in_currency_from(field: &str) -> Self {
        Self::new(CurrencySource::Field(field.to_owned()))
    }

    /// At least `min` (a major decimal rounds up to the currency).
    #[must_use]
    pub fn min(mut self, min: impl Into<Bound>) -> Self {
        self.min = Some(min.into());
        self
    }

    /// At most `max` (a major decimal rounds down to the currency).
    #[must_use]
    pub fn max(mut self, max: impl Into<Bound>) -> Self {
        self.max = Some(max.into());
        self
    }

    /// Above zero.
    #[must_use]
    pub fn positive(mut self) -> Self {
        self.positive = true;
        self
    }

    /// Negative amounts pass too.
    #[must_use]
    pub fn allow_negative(mut self) -> Self {
        self.allow_negative = true;
        self
    }

    /// Strings are read like people type them (`"1 234,50 €"`) in `locale` (`None`: the
    /// configured one).
    #[must_use]
    pub fn localized(mut self, locale: Option<&str>) -> Self {
        self.localized = true;
        self.locale = locale.map(str::to_owned);
        self
    }

    fn currency(&self, other: impl Fn(&str) -> Option<InputValue>) -> Option<Currency> {
        let registry = crate::currencies();
        match &self.currency {
            CurrencySource::Fixed(code) => registry.find(code),
            CurrencySource::Field(field) => {
                let Some(InputValue::String(code)) = other(field) else {
                    return None;
                };
                let currency = registry.find(&code)?;
                match MoneyConfig::current().allowed_currencies.map(normalize) {
                    Some(allowed) if !allowed.iter().any(|code| code == currency.code()) => None,
                    _ => Some(currency),
                }
            }
        }
    }

    fn money(&self, value: Option<&InputValue>, currency: &Currency) -> Result<Money, Failure> {
        let precision = || {
            (
                "too_large",
                Some(("digits", MoneyConfig::current().precision.get().to_string())),
            )
        };
        if let (true, Some(InputValue::String(text))) = (self.localized, value) {
            return MoneyParser::from_config()
                .parse(text, Some(currency), self.locale.as_deref())
                .map_err(|_| ("amount", None));
        }
        let decimal = value
            .and_then(|value| crate::input::decimal(value).ok().flatten())
            .and_then(|text: String| Decimal::parse(&text).ok())
            .ok_or(("amount", None))?;
        if decimal.scale > currency.exponent() {
            return Err(("precision", Some(("digits", currency.exponent().to_string()))));
        }
        Money::of_major(decimal.to_canonical(), currency).map_err(|_| precision())
    }

    fn bound(bound: Option<&Bound>, currency: &Currency, inwards: RoundingMode) -> Result<Option<Money>, Failure> {
        match bound {
            None => Ok(None),
            Some(Bound::Money(money)) if money.currency() == currency => Ok(Some(money.clone())),
            Some(Bound::Money(_)) => Err(("currency", None)),
            Some(Bound::Major(amount)) => Money::of_major_rounded(amount.clone(), currency, inwards)
                .map(Some)
                .map_err(|_| ("amount", None)),
        }
    }

    /// The failure for `value`, if any.
    pub(crate) fn check(
        &self,
        value: Option<&InputValue>,
        other: impl Fn(&str) -> Option<InputValue>,
    ) -> Option<Failure> {
        let Some(currency) = self.currency(other) else {
            return Some(("currency", None));
        };
        let money = match self.money(value, &currency) {
            Ok(money) => money,
            Err(failure) => return Some(failure),
        };
        let precision = MoneyConfig::current().precision.get();
        if money.digits() > usize::try_from(precision).unwrap_or(usize::MAX) {
            return Some(("too_large", Some(("digits", precision.to_string()))));
        }
        if money.is_negative() && !self.allow_negative {
            return Some(("negative", None));
        }
        if self.positive && !money.is_positive() {
            return Some(("positive", None));
        }
        let min = match Self::bound(self.min.as_ref(), &currency, RoundingMode::PositiveInfinity) {
            Ok(min) => min,
            Err(failure) => return Some(failure),
        };
        let max = match Self::bound(self.max.as_ref(), &currency, RoundingMode::NegativeInfinity) {
            Ok(max) => max,
            Err(failure) => return Some(failure),
        };
        if let Some(min) = min
            && money.is_less_than(&min).unwrap_or(false)
        {
            return Some(("min", Some(("min", min.to_decimal()))));
        }
        if let Some(max) = max
            && money.is_greater_than(&max).unwrap_or(false)
        {
            return Some(("max", Some(("max", max.to_decimal()))));
        }
        None
    }
}

impl ValidationRule for MoneyAmount {
    // The trait's `validate` is async; the check itself is synchronous.
    #[allow(clippy::unused_async_trait_impl)]
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match self.check(field.value, |name| field.get(name).cloned()) {
            None => Ok(()),
            Some((key, replacement)) => {
                let message = match replacement {
                    Some((name, value)) => message(key).with(name, value),
                    None => message(key),
                };
                Err(field.reject(message))
            }
        }
    }
}
