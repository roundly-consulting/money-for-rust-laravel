use std::cmp::Ordering;
use std::fmt;

use num_bigint::BigInt;
use num_integer::Integer;
use num_traits::{One, Signed, Zero};

use crate::RoundingMode;
use crate::amount::Amount;
use crate::error::{InvalidRatio, MoneyError};
use crate::math;

/// An exact fraction, always reduced, with a positive denominator: exchange rates, tax and
/// allocation weights without a rounding step. It displays as `numerator/denominator`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Ratio {
    numerator: BigInt,
    denominator: BigInt,
}

impl Ratio {
    /// The most digits a reduced numerator or denominator may have.
    pub const MAX_DIGITS: usize = 80;

    /// `numerator / denominator` from decimals (`Ratio::of("1.0854", 1)`), reduced.
    pub fn of(numerator: impl Into<Amount>, denominator: impl Into<Amount>) -> Result<Self, MoneyError> {
        let numerator = numerator.into().decimal()?;
        let denominator = denominator.into().decimal()?;
        // a/10^s1 ÷ b/10^s2 = (a·10^s2) / (b·10^s1)
        Self::from_integers(
            numerator.unscaled * math::pow10(denominator.scale),
            denominator.unscaled * math::pow10(numerator.scale),
        )
    }

    /// A decimal as a ratio over one.
    pub fn of_decimal(value: impl Into<Amount>) -> Result<Self, MoneyError> {
        Self::of(value, 1)
    }

    /// One.
    pub fn one() -> Self {
        Self {
            numerator: BigInt::one(),
            denominator: BigInt::one(),
        }
    }

    /// Zero.
    pub fn zero() -> Self {
        Self {
            numerator: BigInt::zero(),
            denominator: BigInt::one(),
        }
    }

    /// `numerator / denominator` from integers, reduced.
    pub fn from_integers(numerator: BigInt, denominator: BigInt) -> Result<Self, MoneyError> {
        if denominator.is_zero() {
            return Err(InvalidRatio::ZeroDenominator.into());
        }
        let (mut numerator, mut denominator) = if denominator.is_negative() {
            (-numerator, -denominator)
        } else {
            (numerator, denominator)
        };
        if numerator.is_zero() {
            return Ok(Self::zero());
        }
        let gcd = math::gcd(&numerator, &denominator);
        if !gcd.is_one() {
            numerator = numerator.div_floor(&gcd);
            denominator = denominator.div_floor(&gcd);
        }
        if math::digits(&numerator) > Self::MAX_DIGITS || math::digits(&denominator) > Self::MAX_DIGITS {
            return Err(InvalidRatio::TooLarge { max: Self::MAX_DIGITS }.into());
        }
        Ok(Self { numerator, denominator })
    }

    /// The numerator (negative for a negative ratio).
    pub fn numerator(&self) -> &BigInt {
        &self.numerator
    }

    /// The denominator, always positive.
    pub fn denominator(&self) -> &BigInt {
        &self.denominator
    }

    /// `self × other`.
    pub fn multiply(&self, other: &Self) -> Result<Self, MoneyError> {
        Self::from_integers(
            &self.numerator * &other.numerator,
            &self.denominator * &other.denominator,
        )
    }

    /// `self ÷ other`.
    pub fn divide(&self, other: &Self) -> Result<Self, MoneyError> {
        self.multiply(&other.invert()?)
    }

    /// `1 / self`; zero has no inverse.
    pub fn invert(&self) -> Result<Self, MoneyError> {
        if self.numerator.is_zero() {
            return Err(InvalidRatio::ZeroDenominator.into());
        }
        Self::from_integers(self.denominator.clone(), self.numerator.clone())
    }

    /// Whether this is zero.
    pub fn is_zero(&self) -> bool {
        self.numerator.is_zero()
    }

    /// Whether this is below zero.
    pub fn is_negative(&self) -> bool {
        self.numerator.is_negative()
    }

    /// The decimal with exactly `scale` fraction digits, rounded once.
    pub fn to_decimal(&self, scale: u32, rounding: RoundingMode) -> Result<String, MoneyError> {
        let scaled = math::divide(&(&self.numerator * math::pow10(scale)), &self.denominator, rounding)?;
        Ok(math::to_decimal(&scaled, scale, false))
    }

    /// The exact decimal with the fewest fraction digits, when one with at most `max_scale`
    /// digits exists (`1/8` → `0.125`; `1/3` → `None`).
    pub fn to_exact_decimal(&self, max_scale: u32) -> Option<String> {
        (0..=max_scale).find_map(|scale| {
            let (quotient, remainder) = (&self.numerator * math::pow10(scale)).div_rem(&self.denominator);
            remainder.is_zero().then(|| math::to_decimal(&quotient, scale, false))
        })
    }
}

impl PartialOrd for Ratio {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Ratio {
    fn cmp(&self, other: &Self) -> Ordering {
        (&self.numerator * &other.denominator).cmp(&(&other.numerator * &self.denominator))
    }
}

impl fmt::Display for Ratio {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}/{}", self.numerator, self.denominator)
    }
}
