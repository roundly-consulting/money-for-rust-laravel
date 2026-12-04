//! The number arguments the API accepts: integers or decimal strings, never floats.

use num_bigint::BigInt;

use crate::Ratio;
use crate::error::MoneyError;
use crate::math::{self, Decimal};

/// A decimal number argument: an integer, or a plain decimal string (`"10.50"`, `"-0.5"`,
/// `"+3"`; no grouping, no exponent, at most 90 digits). Floats are not accepted: convert one
/// with [`Amount::from_f64`] to say so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Amount(Repr);

#[derive(Debug, Clone, PartialEq, Eq)]
enum Repr {
    Integer(BigInt),
    Text(String),
}

impl Amount {
    /// The shortest decimal that reads back as `value`, refusing NaN, infinities and
    /// magnitudes from 2^53, where doubles no longer hold every integer.
    pub fn from_f64(value: f64) -> Result<Self, MoneyError> {
        math::decimal_from_float(value).map(|decimal| Self(Repr::Text(decimal)))
    }

    pub(crate) fn decimal(&self) -> Result<Decimal, MoneyError> {
        match &self.0 {
            Repr::Integer(value) => Ok(Decimal::integer(value.clone())),
            Repr::Text(text) => Decimal::parse(text),
        }
    }

    /// The canonical decimal string (`"+010.500"` → `"10.5"`).
    pub fn normalized(&self) -> Result<String, MoneyError> {
        self.decimal().map(|decimal| decimal.to_canonical())
    }
}

macro_rules! amount_from_integer {
    ($($type:ty),*) => {$(
        impl From<$type> for Amount {
            fn from(value: $type) -> Self {
                Self(Repr::Integer(BigInt::from(value)))
            }
        }
    )*};
}

amount_from_integer!(i8, i16, i32, i64, i128, u8, u16, u32, u64, u128, usize, isize);

impl From<BigInt> for Amount {
    fn from(value: BigInt) -> Self {
        Self(Repr::Integer(value))
    }
}

impl From<&BigInt> for Amount {
    fn from(value: &BigInt) -> Self {
        Self(Repr::Integer(value.clone()))
    }
}

impl From<&str> for Amount {
    fn from(value: &str) -> Self {
        Self(Repr::Text(value.to_owned()))
    }
}

impl From<String> for Amount {
    fn from(value: String) -> Self {
        Self(Repr::Text(value))
    }
}

impl From<&String> for Amount {
    fn from(value: &String) -> Self {
        Self(Repr::Text(value.clone()))
    }
}

/// An integer amount of minor units: an integer, or its text (`"-1050"`, leading zeros
/// allowed, at most 65 significant digits).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Minor(MinorRepr);

#[derive(Debug, Clone, PartialEq, Eq)]
enum MinorRepr {
    Integer(BigInt),
    Text(String),
}

impl Minor {
    pub(crate) fn integer(&self) -> Result<BigInt, MoneyError> {
        match &self.0 {
            MinorRepr::Integer(value) => math::capped_at(value.clone(), "normalize", math::MAX_DIGITS),
            MinorRepr::Text(text) => math::parse_integer(text, math::MAX_DIGITS),
        }
    }
}

macro_rules! minor_from_integer {
    ($($type:ty),*) => {$(
        impl From<$type> for Minor {
            fn from(value: $type) -> Self {
                Self(MinorRepr::Integer(BigInt::from(value)))
            }
        }
    )*};
}

minor_from_integer!(i8, i16, i32, i64, i128, u8, u16, u32, u64, u128, usize, isize);

impl From<BigInt> for Minor {
    fn from(value: BigInt) -> Self {
        Self(MinorRepr::Integer(value))
    }
}

impl From<&BigInt> for Minor {
    fn from(value: &BigInt) -> Self {
        Self(MinorRepr::Integer(value.clone()))
    }
}

impl From<&str> for Minor {
    fn from(value: &str) -> Self {
        Self(MinorRepr::Text(value.to_owned()))
    }
}

impl From<String> for Minor {
    fn from(value: String) -> Self {
        Self(MinorRepr::Text(value))
    }
}

impl From<&String> for Minor {
    fn from(value: &String) -> Self {
        Self(MinorRepr::Text(value.clone()))
    }
}

/// A multiplier or divisor: a decimal [`Amount`] or an exact [`Ratio`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Factor {
    /// A decimal.
    Amount(Amount),
    /// An exact fraction.
    Ratio(Ratio),
}

impl Factor {
    /// The factor as `numerator / denominator`, not reduced.
    pub(crate) fn fraction(&self) -> Result<(BigInt, BigInt), MoneyError> {
        match self {
            Self::Ratio(ratio) => Ok((ratio.numerator().clone(), ratio.denominator().clone())),
            Self::Amount(amount) => {
                let decimal = amount.decimal()?;
                Ok((decimal.unscaled, math::pow10(decimal.scale)))
            }
        }
    }
}

impl From<Ratio> for Factor {
    fn from(value: Ratio) -> Self {
        Self::Ratio(value)
    }
}

impl From<&Ratio> for Factor {
    fn from(value: &Ratio) -> Self {
        Self::Ratio(value.clone())
    }
}

impl From<Amount> for Factor {
    fn from(value: Amount) -> Self {
        Self::Amount(value)
    }
}

macro_rules! factor_from {
    ($($type:ty),*) => {$(
        impl From<$type> for Factor {
            fn from(value: $type) -> Self {
                Self::Amount(Amount::from(value))
            }
        }
    )*};
}

factor_from!(
    i8, i16, i32, i64, i128, u8, u16, u32, u64, u128, usize, isize, BigInt, &str, String, &String
);
