//! Currency-less helpers for integer amounts at a decimal scale (`MinorUnits`): the rescale and
//! rounding core other crates use without building a [`Money`](crate::Money). Every amount
//! comes out as a canonical integer string; the only integer out is the explicit [`to_i64`].

use crate::math::{self, Decimal};
use crate::{Minor, MoneyError, RoundingMode};

/// The canonical form of `minor` (`"007"` → `7`, `"-0"` → `0`); at most 65 significant digits.
///
/// ```
/// assert_eq!(money_for_rust_laravel::minor_units::normalize("007")?, "7");
/// # Ok::<(), money_for_rust_laravel::MoneyError>(())
/// ```
pub fn normalize(minor: impl Into<Minor>) -> Result<String, MoneyError> {
    Ok(minor.into().integer()?.to_string())
}

/// `minor` with `scale` fraction digits (`1050`, 2 → `10.50`); `trim` drops trailing fraction
/// zeros (`10.5`).
pub fn to_decimal(minor: impl Into<Minor>, scale: u32, trim: bool) -> Result<String, MoneyError> {
    let scale = math::check_scale(i64::from(scale))?;
    Ok(math::to_decimal(&minor.into().integer()?, scale, trim))
}

/// `decimal` as an integer at `scale` (`"10.5"`, 2 → `1050`). More precision than `scale` needs
/// `rounding`; without one it is a [`MoneyError::RoundingNecessary`].
pub fn from_decimal(decimal: &str, scale: u32, rounding: Option<RoundingMode>) -> Result<String, MoneyError> {
    let scale = math::check_scale(i64::from(scale))?;
    let scaled = Decimal::parse(decimal)?.to_scaled(scale, rounding)?;
    Ok(math::capped(scaled, "fromDecimal")?.to_string())
}

/// `minor` moved from `from_scale` to `to_scale`, rounding once with `rounding` when scaling down
/// (`123450`, 2 → 0 → `1235` half away from zero). Scaling up beyond 65 digits overflows.
pub fn rescale(
    minor: impl Into<Minor>,
    from_scale: u32,
    to_scale: u32,
    rounding: RoundingMode,
) -> Result<String, MoneyError> {
    let from_scale = math::check_scale(i64::from(from_scale))?;
    let to_scale = math::check_scale(i64::from(to_scale))?;
    let minor = minor.into().integer()?;
    if to_scale >= from_scale {
        return Ok(math::capped(minor * math::pow10(to_scale - from_scale), "rescale")?.to_string());
    }
    Ok(math::divide(&minor, &math::pow10(from_scale - to_scale), rounding)?.to_string())
}

/// `minor` as `i64`; outside the 64-bit range it is a [`MoneyError::AmountOverflow`].
pub fn to_i64(minor: impl Into<Minor>) -> Result<i64, MoneyError> {
    math::to_i64(&minor.into().integer()?)
}
