//! Minor-unit integers as decimal strings (`MinorUnits`).

use crate::{Minor, MoneyError, math};

/// `minor` with `scale` fraction digits (`1050`, 2 → `10.50`); `trim` drops trailing fraction
/// zeros (`10.5`).
pub fn to_decimal(minor: impl Into<Minor>, scale: u32, trim: bool) -> Result<String, MoneyError> {
    let scale = math::check_scale(i64::from(scale))?;
    Ok(math::to_decimal(&minor.into().integer()?, scale, trim))
}
