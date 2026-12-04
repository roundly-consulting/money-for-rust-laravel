use std::cmp::Ordering;
use std::fmt;

use num_bigint::BigInt;
use num_traits::Signed;

use crate::Ratio;
use crate::amount::Amount;
use crate::error::{InvalidPercentage, MoneyError};
use crate::math::{self, Decimal};

/// A non-negative percentage with at most six fraction digits: `19`, `8.5`, `33.333333`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Percentage(Decimal);

impl Percentage {
    /// The most fraction digits a percentage may have.
    pub const MAX_SCALE: u32 = 6;

    /// The percentage `percent` (`Percentage::of("8.5")` is 8.5 %).
    pub fn of(percent: impl Into<Amount>) -> Result<Self, MoneyError> {
        let decimal = percent.into().decimal()?;
        if decimal.unscaled.is_negative() {
            return Err(InvalidPercentage::Negative {
                value: decimal.to_canonical(),
            }
            .into());
        }
        if decimal.scale > Self::MAX_SCALE {
            return Err(InvalidPercentage::Precision {
                value: decimal.to_canonical(),
                max: Self::MAX_SCALE,
            }
            .into());
        }
        Ok(Self(decimal))
    }

    /// Zero percent.
    pub fn zero() -> Self {
        Self::whole(0)
    }

    /// A whole percentage, which is always valid.
    pub(crate) fn whole(percent: u32) -> Self {
        Self(Decimal::integer(BigInt::from(percent)))
    }

    /// The percentage of `basis_points` hundredths of a percent (`850` is 8.5 %).
    pub fn from_basis_points(basis_points: i64) -> Result<Self, MoneyError> {
        if basis_points < 0 {
            return Err(InvalidPercentage::Negative {
                value: basis_points.to_string(),
            }
            .into());
        }
        Self::of(math::to_decimal(&BigInt::from(basis_points), 2, false))
    }

    /// The percentage a fraction is (`17/200` is 8.5 %), when it is exact within six digits.
    pub fn from_ratio(fraction: &Ratio) -> Result<Self, MoneyError> {
        let percent = fraction.multiply(&Ratio::of(100, 1)?)?;
        let decimal = percent
            .to_exact_decimal(Self::MAX_SCALE)
            .ok_or_else(|| MoneyError::rounding_necessary(percent.to_string(), Self::MAX_SCALE))?;
        Self::of(decimal)
    }

    /// The canonical decimal value: `8.5`.
    pub fn value(&self) -> String {
        self.0.to_canonical()
    }

    /// Hundredths of a percent; fails for a percentage with more than two fraction digits.
    pub fn basis_points(&self) -> Result<i64, MoneyError> {
        math::to_i64(&self.0.to_scaled(2, None)?)
    }

    /// The fraction: `8.5 %` is `17/200`.
    pub fn to_ratio(&self) -> Result<Ratio, MoneyError> {
        Ratio::of(self.value(), 100)
    }

    /// Whether this is zero.
    pub fn is_zero(&self) -> bool {
        self.0.unscaled.sign() == num_bigint::Sign::NoSign
    }

    pub(crate) fn decimal(&self) -> &Decimal {
        &self.0
    }
}

impl PartialOrd for Percentage {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Percentage {
    fn cmp(&self, other: &Self) -> Ordering {
        let scale = self.0.scale.max(other.0.scale);
        let left = &self.0.unscaled * math::pow10(scale - self.0.scale);
        let right = &other.0.unscaled * math::pow10(scale - other.0.scale);
        left.cmp(&right)
    }
}

impl fmt::Display for Percentage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}%", self.value())
    }
}
