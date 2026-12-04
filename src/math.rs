//! Exact integer and decimal arithmetic: the PHP twin's `Math\*` classes on `BigInt`.
//!
//! PHP computes on canonical integer strings with bcmath at scale 0, and every lossy step goes
//! through `Rounder::divide`. The same truncating division plus the same increment rule makes
//! every result here byte-identical (pinned by `tests/goldens/contract/arithmetic.json`).

use num_bigint::{BigInt, Sign};
use num_integer::Integer;
use num_traits::{Signed, Zero};

use crate::RoundingMode;
use crate::error::{AmountOverflow, InvalidAmount, MoneyError};

/// The most significant digits an amount of minor units may have.
pub const MAX_DIGITS: usize = 65;

/// The most digits a decimal string may have (`DecimalString::MAX_DIGITS`).
pub const MAX_DECIMAL_DIGITS: usize = 90;

/// The largest scale minor units may be expressed in (`MinorUnits::MAX_SCALE`).
pub const MAX_SCALE: u32 = 36;

/// The number of decimal digits of `value`'s magnitude (`0` has one).
pub fn digits(value: &BigInt) -> usize {
    if value.is_zero() {
        return 1;
    }
    value.magnitude().to_str_radix(10).len()
}

/// `10^exponent`.
pub fn pow10(exponent: u32) -> BigInt {
    num_traits::pow(BigInt::from(10u8), exponent as usize)
}

/// Fails when `value` has more than [`MAX_DIGITS`] digits (`IntegerString::capped`).
pub fn capped(value: BigInt, operation: &'static str) -> Result<BigInt, MoneyError> {
    capped_at(value, operation, MAX_DIGITS)
}

/// Fails when `value` has more than `max` digits.
pub fn capped_at(value: BigInt, operation: &'static str, max: usize) -> Result<BigInt, MoneyError> {
    if digits(&value) > max {
        return Err(AmountOverflow::Digits { operation, max }.into());
    }
    Ok(value)
}

/// Parses an integer string (`-?[0-9]+`, leading zeros allowed) of at most `max` significant
/// digits (`IntegerString::normalize`).
pub fn parse_integer(value: &str, max: usize) -> Result<BigInt, MoneyError> {
    let digits_part = value.strip_prefix('-').unwrap_or(value);
    if digits_part.is_empty() || !digits_part.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(InvalidAmount::NotInteger {
            value: value.to_owned(),
        }
        .into());
    }
    let significant = digits_part.trim_start_matches('0');
    if significant.len() > max {
        return Err(AmountOverflow::Digits {
            operation: "normalize",
            max,
        }
        .into());
    }
    if significant.is_empty() {
        return Ok(BigInt::zero());
    }
    let magnitude = BigInt::parse_bytes(significant.as_bytes(), 10).unwrap_or_default();
    Ok(if value.starts_with('-') { -magnitude } else { magnitude })
}

/// `numerator / denominator`, rounded once with `mode` (`Rounder::divide`).
pub fn divide(numerator: &BigInt, denominator: &BigInt, mode: RoundingMode) -> Result<BigInt, MoneyError> {
    if denominator.is_zero() {
        return Err(MoneyError::DivisionByZero);
    }
    // Normalise to a positive denominator so the remainder's sign is the value's sign.
    let (numerator, denominator) = if denominator.is_negative() {
        (-numerator, -denominator)
    } else {
        (numerator.clone(), denominator.clone())
    };
    // Truncating division, like bcdivmod: the remainder takes the dividend's sign.
    let (quotient, remainder) = numerator.div_rem(&denominator);
    if remainder.is_zero() {
        return Ok(quotient);
    }
    let positive = remainder.sign() == Sign::Plus;
    let twice = remainder.abs() * 2u8;
    let half = twice.cmp(&denominator);
    let odd = quotient.is_odd();
    let increment = match mode {
        RoundingMode::TowardsZero => false,
        RoundingMode::AwayFromZero => true,
        RoundingMode::PositiveInfinity => positive,
        RoundingMode::NegativeInfinity => !positive,
        RoundingMode::HalfAwayFromZero => half.is_ge(),
        RoundingMode::HalfTowardsZero => half.is_gt(),
        RoundingMode::HalfEven => half.is_gt() || (half.is_eq() && odd),
        RoundingMode::HalfOdd => half.is_gt() || (half.is_eq() && !odd),
    };
    if !increment {
        return Ok(quotient);
    }
    Ok(if positive { quotient + 1u8 } else { quotient - 1u8 })
}

/// A canonical decimal: an unscaled integer and its scale, trailing zeros removed
/// (`DecimalString::normalize`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Decimal {
    pub unscaled: BigInt,
    pub scale: u32,
}

impl Decimal {
    /// Parses `[+-]?[0-9]+(\.[0-9]+)?` of at most 90 digits.
    pub fn parse(value: &str) -> Result<Self, MoneyError> {
        if value.len() > MAX_DECIMAL_DIGITS + 2 {
            return Err(InvalidAmount::TooLong {
                length: value.len(),
                max: MAX_DECIMAL_DIGITS,
            }
            .into());
        }
        let not_decimal = || {
            MoneyError::from(InvalidAmount::NotDecimal {
                value: value.to_owned(),
            })
        };
        let (negative, rest) = match value.as_bytes().first() {
            Some(b'-') => (true, &value[1..]),
            Some(b'+') => (false, &value[1..]),
            _ => (false, value),
        };
        let (integer, fraction) = match rest.split_once('.') {
            Some((integer, fraction)) => (integer, Some(fraction)),
            None => (rest, None),
        };
        let all_digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
        if !all_digits(integer) || fraction.is_some_and(|fraction| !all_digits(fraction)) {
            return Err(not_decimal());
        }
        let fraction = fraction.unwrap_or("");
        if integer.len() + fraction.len() > MAX_DECIMAL_DIGITS {
            return Err(InvalidAmount::TooLong {
                length: integer.len() + fraction.len(),
                max: MAX_DECIMAL_DIGITS,
            }
            .into());
        }
        let fraction = fraction.trim_end_matches('0');
        let joined = format!("{integer}{fraction}");
        let magnitude = BigInt::parse_bytes(joined.as_bytes(), 10).ok_or_else(not_decimal)?;
        let scale = u32::try_from(fraction.len()).map_err(|_| not_decimal())?;
        Ok(Self {
            unscaled: if negative { -magnitude } else { magnitude },
            scale,
        })
    }

    /// An integer as a decimal.
    pub fn integer(value: BigInt) -> Self {
        Self {
            unscaled: value,
            scale: 0,
        }
    }

    /// The canonical string: no `+`, no leading or trailing zeros, `0` for zero.
    pub fn to_canonical(&self) -> String {
        if self.unscaled.is_zero() {
            return "0".to_owned();
        }
        to_decimal(&self.unscaled, self.scale, false)
    }

    /// The value as an integer at `scale`, rounded with `rounding` when it has more precision
    /// (`DecimalString::toScaledInteger`); without a mode, excess precision is an error.
    pub fn to_scaled(&self, scale: u32, rounding: Option<RoundingMode>) -> Result<BigInt, MoneyError> {
        if self.scale <= scale {
            return Ok(&self.unscaled * pow10(scale - self.scale));
        }
        let Some(rounding) = rounding else {
            return Err(MoneyError::rounding_necessary(self.to_canonical(), scale));
        };
        divide(&self.unscaled, &pow10(self.scale - scale), rounding)
    }
}

/// `value` rendered with `scale` fraction digits (`IntegerString::toDecimal`).
pub fn to_decimal(value: &BigInt, scale: u32, trim_trailing_zeros: bool) -> String {
    let negative = value.is_negative();
    let digits = value.magnitude().to_str_radix(10);
    if scale == 0 {
        return value.to_str_radix(10);
    }
    let scale = scale as usize;
    let padded = format!("{digits:0>width$}", width = scale + 1);
    let (integer, fraction) = padded.split_at(padded.len() - scale);
    let fraction = if trim_trailing_zeros {
        fraction.trim_end_matches('0')
    } else {
        fraction
    };
    let rendered = if fraction.is_empty() {
        integer.to_owned()
    } else {
        format!("{integer}.{fraction}")
    };
    if negative { format!("-{rendered}") } else { rendered }
}

/// Fails unless `scale` is within `0..=36` (`MinorUnits::assertScale`).
pub fn check_scale(scale: i64) -> Result<u32, MoneyError> {
    u32::try_from(scale)
        .ok()
        .filter(|scale| *scale <= MAX_SCALE)
        .ok_or_else(|| InvalidAmount::Scale { scale, max: MAX_SCALE }.into())
}

/// The greatest common divisor of two magnitudes.
pub fn gcd(a: &BigInt, b: &BigInt) -> BigInt {
    a.abs().gcd(&b.abs())
}

/// A float as the shortest decimal that reads back as the same float
/// (`DecimalString::fromFloat`); `±2^53` and beyond, NaN and infinities are refused.
pub fn decimal_from_float(value: f64) -> Result<String, MoneyError> {
    const FLOAT_LIMIT: f64 = 9_007_199_254_740_992.0;
    let float = |reason: &str| {
        MoneyError::from(InvalidAmount::Float {
            reason: reason.to_owned(),
        })
    };
    if !value.is_finite() {
        return Err(float("the value is not finite"));
    }
    if value.abs() >= FLOAT_LIMIT {
        return Err(float(
            "it is at or beyond 2^53, where doubles no longer hold every integer",
        ));
    }
    // `{:e}` is the shortest round-tripping rendering, which is what PHP's precision loop finds.
    let scientific = format!("{value:e}");
    let (mantissa, exponent) = scientific
        .split_once('e')
        .ok_or_else(|| float("unexpected rendering"))?;
    let (negative, mantissa) = match mantissa.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, mantissa),
    };
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let exponent: i64 = exponent.parse().map_err(|_| float("unexpected rendering"))?;
    let point = 1 + exponent;
    let length = i64::try_from(digits.len()).unwrap_or(i64::MAX);
    let plain = if point <= 0 {
        format!("0.{}{digits}", "0".repeat(usize::try_from(-point).unwrap_or_default()))
    } else if point >= length {
        format!(
            "{digits}{}",
            "0".repeat(usize::try_from(point - length).unwrap_or_default())
        )
    } else {
        let split = usize::try_from(point).unwrap_or_default();
        format!("{}.{}", &digits[..split], &digits[split..])
    };
    let decimal = Decimal::parse(&if negative { format!("-{plain}") } else { plain })?;
    Ok(decimal.to_canonical())
}

/// `value` as `i64`, or the overflow error naming it.
pub fn to_i64(value: &BigInt) -> Result<i64, MoneyError> {
    i64::try_from(value).map_err(|_| {
        AmountOverflow::Int64 {
            minor: value.to_string(),
        }
        .into()
    })
}
