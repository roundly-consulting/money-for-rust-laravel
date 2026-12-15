//! The crate's errors: one [`MoneyError`] with a variant per failure family of the PHP twin,
//! each wrapping the precise reason. Messages are the PHP twin's, word for word.

/// Everything that can go wrong in the crate.
///
/// Every variant is one failure family; match the family (`MoneyError::InvalidAmount(_)`) to
/// handle all of its reasons at once. The HTTP status applies when a handler returns the
/// error with `?`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, laravel::errors::Status)]
pub enum MoneyError {
    /// A result has more significant digits than an amount may hold, or doesn't fit `i64`.
    #[error(transparent)]
    #[status(422)]
    AmountOverflow(#[from] AmountOverflow),
    /// A currency code is registered already.
    #[error(transparent)]
    #[status(500)]
    CurrencyAlreadyRegistered(#[from] CurrencyAlreadyRegistered),
    /// Two amounts in different currencies were combined.
    #[error(transparent)]
    #[status(422)]
    CurrencyMismatch(#[from] CurrencyMismatch),
    /// A division by zero.
    #[error("Division by zero.")]
    #[status(422)]
    DivisionByZero,
    /// An aggregate of no amounts.
    #[error("Cannot compute [{operation}] of an empty collection; pass a currency for the empty case.")]
    #[status(422)]
    EmptyMoneyCollection {
        /// The aggregate: `min`, `max` or `average`.
        operation: &'static str,
    },
    /// An exchange-rate feed couldn't be fetched or read.
    #[error(transparent)]
    #[status(502)]
    ExchangeRateFetchFailed(#[from] ExchangeRateFetchFailed),
    /// No exchange rate is available for a pair and date.
    #[error(transparent)]
    #[status(503)]
    ExchangeRateUnavailable(#[from] ExchangeRateUnavailable),
    /// An allocation or split can't be made.
    #[error(transparent)]
    #[status(422)]
    InvalidAllocation(#[from] InvalidAllocation),
    /// An amount isn't a valid number, or can't be read.
    #[error(transparent)]
    #[status(422)]
    InvalidAmount(#[from] InvalidAmount),
    /// A currency definition is invalid.
    #[error(transparent)]
    #[status(422)]
    InvalidCurrency(#[from] InvalidCurrency),
    /// A discount definition is invalid.
    #[error(transparent)]
    #[status(422)]
    InvalidDiscount(#[from] InvalidDiscount),
    /// An exchange rate is invalid.
    #[error(transparent)]
    #[status(500)]
    InvalidExchangeRate(#[from] InvalidExchangeRate),
    /// The crate's configuration is invalid.
    #[error(transparent)]
    #[status(500)]
    InvalidConfiguration(#[from] InvalidConfiguration),
    /// A stored value isn't a valid money amount, or an amount can't be stored. The data came
    /// from the database or the application, not the request, so it is a server error (PHP:
    /// a plain exception).
    #[error(transparent)]
    #[status(500)]
    InvalidMoneyValue(#[from] InvalidMoneyValue),
    /// A percentage is invalid.
    #[error(transparent)]
    #[status(422)]
    InvalidPercentage(#[from] InvalidPercentage),
    /// A ratio is invalid.
    #[error(transparent)]
    #[status(422)]
    InvalidRatio(#[from] InvalidRatio),
    /// A value has more precision than allowed and no rounding mode was given.
    #[error("[{value}] has more precision than {scale} decimal place(s); pass a rounding mode to round it explicitly.")]
    #[status(422)]
    RoundingNecessary {
        /// The canonical decimal.
        value: String,
        /// The scale it had to fit.
        scale: u32,
    },
    /// A currency code isn't registered.
    #[error(
        "The currency [{code}] is not registered. Register custom currencies with CurrencyRegistry::register (config.section_mut::<CurrencyRegistry>())."
    )]
    #[status(422)]
    UnknownCurrency {
        /// The normalised code.
        code: String,
    },
}

impl MoneyError {
    pub(crate) fn unknown_currency(code: &str) -> Self {
        Self::UnknownCurrency {
            code: crate::currency::normalize_code(code),
        }
    }

    pub(crate) fn rounding_necessary(value: impl Into<String>, scale: u32) -> Self {
        Self::RoundingNecessary {
            value: value.into(),
            scale,
        }
    }
}

/// [`MoneyError::AmountOverflow`] reasons.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AmountOverflow {
    /// A result has more significant digits than allowed.
    #[error("The result of [{operation}] has more than {max} significant digits of minor units.")]
    Digits {
        /// The operation that overflowed.
        operation: &'static str,
        /// The digit limit.
        max: usize,
    },
    /// An amount doesn't fit a 64-bit integer.
    #[error("The amount [{minor}] does not fit a 64-bit integer; use minor() (a string) instead of minor_i64().")]
    Int64 {
        /// The amount in minor units.
        minor: String,
    },
}

/// [`MoneyError::CurrencyAlreadyRegistered`] reasons.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CurrencyAlreadyRegistered {
    /// A custom currency is registered already.
    #[error(
        "The currency [{code}] is already registered; pass replace = true to CurrencyRegistry::register to redefine a custom currency."
    )]
    Code {
        /// The code.
        code: String,
    },
    /// An ISO currency can never be redefined.
    #[error(
        "The ISO currency [{code}] cannot be redefined: a different exponent would silently corrupt stored amounts."
    )]
    Iso {
        /// The code.
        code: String,
    },
}

/// [`MoneyError::CurrencyMismatch`] reasons.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CurrencyMismatch {
    /// Two currencies were combined.
    #[error(
        "Cannot combine [{code}] (exponent {exponent}) with [{other_code}] (exponent {other_exponent}); convert explicitly first."
    )]
    Between {
        /// The first currency's code.
        code: String,
        /// The first currency's exponent.
        exponent: u32,
        /// The second currency's code.
        other_code: String,
        /// The second currency's exponent.
        other_exponent: u32,
    },
    /// A currency column already holds another currency.
    #[error(
        "The currency column [{column}] already holds [{stored}]; refusing to re-denominate it to [{given}]. Set the currency column first to change it on purpose."
    )]
    Column {
        /// The currency column.
        column: String,
        /// The stored code.
        stored: String,
        /// The code of the amount being written.
        given: String,
    },
}

impl CurrencyMismatch {
    pub(crate) fn between(a: &crate::Currency, b: &crate::Currency) -> MoneyError {
        Self::Between {
            code: a.code().to_owned(),
            exponent: a.exponent(),
            other_code: b.code().to_owned(),
            other_exponent: b.exponent(),
        }
        .into()
    }
}

/// [`MoneyError::ExchangeRateFetchFailed`] reasons.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ExchangeRateFetchFailed {
    /// The feed answered with an error status.
    #[error("Fetching exchange rates from [{url}] failed with HTTP {status}.")]
    Http {
        /// The feed URL.
        url: String,
        /// The HTTP status.
        status: u16,
    },
    /// The feed couldn't be reached.
    #[error("Fetching exchange rates from [{url}] failed: {message}")]
    Transport {
        /// The feed URL.
        url: String,
        /// The transport error.
        message: String,
    },
    /// The feed isn't a valid ECB envelope.
    #[error("The exchange-rate feed is malformed: {reason}.")]
    Malformed {
        /// What is wrong with it.
        reason: String,
    },
    /// The feed is larger than allowed.
    #[error("The exchange-rate feed is {bytes} bytes; at most {max} are accepted.")]
    TooLarge {
        /// The feed size.
        bytes: usize,
        /// The limit.
        max: usize,
    },
}

/// [`MoneyError::ExchangeRateUnavailable`] reasons.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ExchangeRateUnavailable {
    /// No rate for the pair.
    #[error("No exchange rate from [{from}] to [{to}] ({date}).")]
    Between {
        /// The base code.
        from: String,
        /// The quote code.
        to: String,
        /// `latest`, or the requested `Y-m-d` date.
        date: String,
    },
    /// The newest rate is older than allowed.
    #[error(
        "The newest [{from}→{to}] rate is from {date}, older than {max_age_days} days (money.exchange.max_age_days)."
    )]
    Stale {
        /// The base code.
        from: String,
        /// The quote code.
        to: String,
        /// The rate's date.
        date: String,
        /// The allowed age.
        max_age_days: u32,
    },
    /// The requested date hasn't begun anywhere yet.
    #[error("No exchange rate exists yet for {date}: the date is in the future.")]
    FutureDate {
        /// The requested date.
        date: String,
    },
    /// Every driver of a chain failed.
    #[error("Every exchange driver in the chain failed: {}", reasons.join("; "))]
    Chain {
        /// `driver: message` per driver.
        reasons: Vec<String>,
    },
}

/// [`MoneyError::InvalidAllocation`] reasons.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InvalidAllocation {
    /// No ratios.
    #[error("Allocation needs at least one ratio.")]
    EmptyRatios,
    /// A negative ratio.
    #[error("Allocation ratios cannot be negative, [{ratio}] given.")]
    NegativeRatio {
        /// The ratio.
        ratio: String,
    },
    /// The ratios sum to zero.
    #[error("Allocation ratios must sum to more than zero.")]
    ZeroTotal,
    /// A part count out of range.
    #[error("Cannot split into {parts} parts; between 1 and {max} are allowed.")]
    Parts {
        /// The requested parts.
        parts: i64,
        /// The limit.
        max: usize,
    },
}

/// [`MoneyError::InvalidAmount`] reasons.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InvalidAmount {
    /// Not a plain decimal.
    #[error("[{value}] is not a plain decimal number (expected e.g. 10.50, no grouping, no exponent).")]
    NotDecimal {
        /// The input.
        value: String,
    },
    /// Not an integer.
    #[error(
        "[{value}] is not an integer amount of minor units (expected ASCII digits with an optional leading minus)."
    )]
    NotInteger {
        /// The input.
        value: String,
    },
    /// Too many characters or digits.
    #[error("The amount has {length} characters/digits; at most {max} are accepted.")]
    TooLong {
        /// The input length.
        length: usize,
        /// The limit.
        max: usize,
    },
    /// A float that can't be converted exactly.
    #[error("The floating-point amount cannot be converted exactly: {reason}. Send amounts as strings.")]
    Float {
        /// Why.
        reason: String,
    },
    /// A symbol several currencies use.
    #[error("The currency symbol [{symbol}] is used by several currencies; pass the currency explicitly.")]
    AmbiguousCurrency {
        /// The symbol.
        symbol: String,
    },
    /// A scale out of range.
    #[error("A scale of {scale} is outside the supported range 0..{max}.")]
    Scale {
        /// The scale.
        scale: i64,
        /// The limit.
        max: u32,
    },
    /// Input that can't be parsed as money.
    #[error("[{input}] cannot be parsed as money: {reason}.")]
    Unparsable {
        /// The input.
        input: String,
        /// Why.
        reason: String,
    },
    /// A payload whose minor and decimal amounts disagree.
    #[error("The payload's minor amount [{minor}] does not match its decimal amount [{decimal}].")]
    Inconsistent {
        /// The minor amount.
        minor: String,
        /// The decimal amount.
        decimal: String,
    },
    /// A payload without a required key.
    #[error("The money payload is missing the [{key}] key.")]
    MissingKey {
        /// The key.
        key: &'static str,
    },
    /// A rounding increment that isn't a positive integer.
    #[error("A rounding increment must be a positive integer number of minor units, [{increment}] given.")]
    Increment {
        /// The increment.
        increment: String,
    },
}

impl InvalidAmount {
    pub(crate) fn unparsable(input: &str, reason: &str) -> MoneyError {
        Self::Unparsable {
            input: input.to_owned(),
            reason: reason.to_owned(),
        }
        .into()
    }
}

/// [`MoneyError::InvalidCurrency`] reasons.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InvalidCurrency {
    /// A malformed code.
    #[error("[{code}] is not a valid currency code ({}).", if *iso { "three upper-case letters" } else { "2–10 characters: an upper-case letter followed by upper-case letters or digits" })]
    Code {
        /// The code.
        code: String,
        /// Whether ISO rules applied.
        iso: bool,
    },
    /// An exponent out of range.
    #[error("The currency [{code}] has exponent {exponent}; it must be between 0 and {max}.")]
    Exponent {
        /// The code.
        code: String,
        /// The exponent.
        exponent: i64,
        /// The limit.
        max: u32,
    },
    /// An ISO currency without a valid numeric code.
    #[error("The ISO currency [{code}] needs a numeric code between 1 and 999, {} given.", numeric.map_or_else(|| "none".to_owned(), |numeric| numeric.to_string()))]
    Numeric {
        /// The code.
        code: String,
        /// The numeric code.
        numeric: Option<i64>,
    },
    /// An empty name.
    #[error("The currency [{code}] needs a non-empty name.")]
    Name {
        /// The code.
        code: String,
    },
    /// A symbol that is empty or longer than 8 characters.
    #[error("The currency [{code}] symbol [{symbol}] is longer than 8 characters.")]
    Symbol {
        /// The code.
        code: String,
        /// The symbol.
        symbol: String,
    },
    /// A code longer than the currency columns.
    #[error(
        "The currency code [{code}] is longer than money.schema.currency_length ({length}); currency columns would truncate or reject it."
    )]
    TooLongForSchema {
        /// The code.
        code: String,
        /// The column length.
        length: u32,
    },
}

/// [`MoneyError::InvalidDiscount`] reasons.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InvalidDiscount {
    /// A negative discount.
    #[error("A discount cannot be negative, [{amount}] given.")]
    Negative {
        /// The amount.
        amount: String,
    },
    /// A percentage outside 0..=100.
    #[error("A percentage discount must be between 0 and 100, [{percent}] given.")]
    PercentOutOfRange {
        /// The percentage.
        percent: String,
    },
    /// A negative cap.
    #[error("A discount cap cannot be negative, [{cap}] given.")]
    NegativeCap {
        /// The cap.
        cap: String,
    },
    /// A discount larger than the lines.
    #[error("The discount [{discount}] is larger than the lines it is spread over [{lines}].")]
    ExceedsLines {
        /// The discount.
        discount: String,
        /// The lines' total.
        lines: String,
    },
    /// A negative line.
    #[error("Discounts can only be spread over non-negative lines, [{line}] given.")]
    NegativeLine {
        /// The line.
        line: String,
    },
}

/// [`MoneyError::InvalidExchangeRate`] reasons.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InvalidExchangeRate {
    /// Zero or negative.
    #[error("An exchange rate must be positive, [{rate}] given.")]
    NonPositive {
        /// The rate.
        rate: String,
    },
    /// A same-currency rate other than 1.
    #[error("An exchange rate from [{code}] to itself can only be 1.")]
    SameCurrency {
        /// The code.
        code: String,
    },
    /// A rate without a short exact decimal.
    #[error("The rate [{rate}] has no exact decimal of at most 40 characters and cannot be stored without rounding.")]
    NotStorable {
        /// The rate.
        rate: String,
    },
}

/// [`MoneyError::InvalidConfiguration`] reasons.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InvalidConfiguration {
    /// A value that isn't a rounding mode.
    #[error("[{key}] must name a rounding mode (e.g. half_even, half_away_from_zero), [{given}] given.")]
    Rounding {
        /// The setting.
        key: String,
        /// The value.
        given: String,
    },
    /// A driver that can't be fetched from.
    #[error("The exchange driver [{driver}] cannot be fetched from: it does not implement ExchangeRateSource.")]
    NotASource {
        /// The driver.
        driver: String,
    },
    /// A schema precision out of range.
    #[error("[money.schema.precision] must be between 19 and 65, {precision} given.")]
    Precision {
        /// The precision.
        precision: i64,
    },
    /// Any other misconfiguration.
    #[error("[{key}] is misconfigured: {reason}.")]
    Invalid {
        /// The setting.
        key: String,
        /// Why.
        reason: String,
    },
    /// A malformed locale.
    #[error("[{locale}] is not a valid locale identifier (e.g. en, sk, de_CH, en-US).")]
    Locale {
        /// The locale.
        locale: String,
    },
}

impl InvalidConfiguration {
    pub(crate) fn invalid(key: impl Into<String>, reason: impl Into<String>) -> MoneyError {
        Self::Invalid {
            key: key.into(),
            reason: reason.into(),
        }
        .into()
    }
}

/// [`MoneyError::InvalidMoneyValue`] reasons.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InvalidMoneyValue {
    /// A stored value that isn't a valid amount.
    #[error("The stored value of [{key}] is not a valid money amount: {reason}. Refusing to round or guess.")]
    Corrupt {
        /// The attribute.
        key: String,
        /// Why.
        reason: String,
    },
    /// An amount without its currency.
    #[error("[{key}] has an amount but its currency column [{column}] is null.")]
    MissingCurrency {
        /// The attribute.
        key: String,
        /// The currency column.
        column: String,
    },
    /// A currency that isn't registered.
    #[error(
        "[{key}] cannot store an amount in [{code}]: only the code is persisted, so the currency must be registered with the same exponent."
    )]
    UnregisteredCurrency {
        /// The attribute.
        key: String,
        /// The code.
        code: String,
    },
    /// More digits than the column holds.
    #[error(
        "[{key}] has {digits} digits of minor units; the column holds at most {precision} (money.schema.precision)."
    )]
    ExceedsPrecision {
        /// The attribute.
        key: String,
        /// The amount's digits.
        digits: usize,
        /// The column precision.
        precision: u32,
    },
    /// Something other than money where money is expected, such as a bare number given to the
    /// `money` template filter.
    #[error("[{key}] expects a Money instance or null, {given} given. Bare numbers carry no currency and no unit.")]
    NotMoney {
        /// Where it was given.
        key: String,
        /// Its type, as PHP's `get_debug_type` names it.
        given: String,
    },
    /// An amount beyond SQLite's exact range.
    #[error(
        "[{key}] does not fit a 64-bit integer, which is the exact range of a money column on {driver}; larger amounts need pgsql or MySQL."
    )]
    ExceedsEngineRange {
        /// The database driver.
        driver: String,
        /// The attribute.
        key: String,
    },
}

/// [`MoneyError::InvalidPercentage`] reasons.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InvalidPercentage {
    /// A negative percentage.
    #[error("A percentage cannot be negative, [{value}] given.")]
    Negative {
        /// The value.
        value: String,
    },
    /// More fraction digits than allowed.
    #[error("A percentage has at most {max} fraction digits, [{value}] given.")]
    Precision {
        /// The value.
        value: String,
        /// The limit.
        max: u32,
    },
}

/// [`MoneyError::InvalidRatio`] reasons.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InvalidRatio {
    /// A zero denominator.
    #[error("A ratio cannot have a zero denominator (inverting zero is undefined).")]
    ZeroDenominator,
    /// A numerator or denominator beyond the digit limit.
    #[error("The ratio's numerator or denominator exceeds {max} digits after reduction.")]
    TooLarge {
        /// The limit.
        max: usize,
    },
}
