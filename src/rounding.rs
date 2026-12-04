use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// How a lossy operation rounds: PHP's `\RoundingMode`, with the same eight modes and the
/// same `snake_case` names in configuration (`MONEY_ROUNDING=half_even`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum RoundingMode {
    /// Half away from zero: 2.5 → 3, −2.5 → −3. The value objects' default.
    #[default]
    HalfAwayFromZero,
    /// Half towards zero: 2.5 → 2, −2.5 → −2.
    HalfTowardsZero,
    /// Half to even (banker's rounding): 2.5 → 2, 3.5 → 4.
    HalfEven,
    /// Half to odd: 2.5 → 3, 3.5 → 3.
    HalfOdd,
    /// Always towards zero (truncation).
    TowardsZero,
    /// Always away from zero.
    AwayFromZero,
    /// Always down (floor).
    NegativeInfinity,
    /// Always up (ceiling).
    PositiveInfinity,
}

impl RoundingMode {
    /// Every mode, in PHP's declaration order.
    pub const ALL: [Self; 8] = [
        Self::HalfAwayFromZero,
        Self::HalfTowardsZero,
        Self::HalfEven,
        Self::HalfOdd,
        Self::TowardsZero,
        Self::AwayFromZero,
        Self::NegativeInfinity,
        Self::PositiveInfinity,
    ];

    /// The configuration name: `half_away_from_zero`, `half_even`, …
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::HalfAwayFromZero => "half_away_from_zero",
            Self::HalfTowardsZero => "half_towards_zero",
            Self::HalfEven => "half_even",
            Self::HalfOdd => "half_odd",
            Self::TowardsZero => "towards_zero",
            Self::AwayFromZero => "away_from_zero",
            Self::PositiveInfinity => "positive_infinity",
            Self::NegativeInfinity => "negative_infinity",
        }
    }
}

impl fmt::Display for RoundingMode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// A string that names no rounding mode.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("[{0}] is not a rounding mode (e.g. half_even, half_away_from_zero)")]
pub struct UnknownRoundingMode(String);

impl FromStr for RoundingMode {
    type Err = UnknownRoundingMode;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|mode| mode.as_str() == value)
            .ok_or_else(|| UnknownRoundingMode(value.to_owned()))
    }
}

impl Serialize for RoundingMode {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for RoundingMode {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        value.parse().map_err(serde::de::Error::custom)
    }
}
