//! Tax rates (VAT and the like): tax on a net amount, the net inside a gross amount, and
//! per-rate summaries.

use num_bigint::BigInt;

use crate::error::MoneyError;
use crate::math;
use crate::money::PercentArg;
use crate::{Money, Percentage, Ratio, RoundingMode};

/// A tax rate such as 20 % VAT, with an optional label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaxRate {
    percentage: Percentage,
    label: Option<String>,
}

impl TaxRate {
    /// The rate `percent` (`TaxRate::of("8.5")`).
    pub fn of(percent: impl Into<PercentArg>) -> Result<Self, MoneyError> {
        Ok(Self {
            percentage: percent.into().resolve()?,
            label: None,
        })
    }

    /// The rate of `basis_points` hundredths of a percent.
    pub fn from_basis_points(basis_points: i64) -> Result<Self, MoneyError> {
        Ok(Self {
            percentage: Percentage::from_basis_points(basis_points)?,
            label: None,
        })
    }

    /// No tax.
    pub fn zero() -> Self {
        Self {
            percentage: Percentage::zero(),
            label: None,
        }
    }

    /// The same rate with a label (`"VAT"`).
    #[must_use]
    pub fn labelled(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The percentage.
    pub fn percentage(&self) -> &Percentage {
        &self.percentage
    }

    /// The label.
    pub fn label(&self) -> Option<&str> {
        self.label.as_deref()
    }

    /// Whether the rate is zero.
    pub fn is_zero(&self) -> bool {
        self.percentage.is_zero()
    }

    /// The tax on a net amount, rounded once.
    pub fn tax_on_net(&self, net: &Money, rounding: RoundingMode) -> Result<Money, MoneyError> {
        net.percentage(&self.percentage, rounding)
    }

    /// The gross amount for a net one.
    pub fn gross_from_net(&self, net: &Money, rounding: RoundingMode) -> Result<Money, MoneyError> {
        net.add(&self.tax_on_net(net, rounding)?)
    }

    /// The net amount inside a gross one: `gross × 100 / (100 + rate)`, rounded once.
    pub fn net_from_gross(&self, gross: &Money, rounding: RoundingMode) -> Result<Money, MoneyError> {
        let decimal = self.percentage.decimal();
        let hundred: BigInt = math::pow10(2 + decimal.scale);
        let ratio = Ratio::from_integers(hundred.clone(), hundred + &decimal.unscaled)?;
        gross.multiply(ratio, rounding)
    }

    /// The tax inside a gross amount.
    pub fn tax_in_gross(&self, gross: &Money, rounding: RoundingMode) -> Result<Money, MoneyError> {
        gross.subtract(&self.net_from_gross(gross, rounding)?)
    }

    /// Net, tax and gross from a net amount.
    pub fn breakdown_from_net(&self, net: &Money, rounding: RoundingMode) -> Result<TaxBreakdown, MoneyError> {
        let tax = self.tax_on_net(net, rounding)?;
        Ok(TaxBreakdown {
            gross: net.add(&tax)?,
            net: net.clone(),
            tax,
            rate: self.clone(),
        })
    }

    /// Net, tax and gross from a gross amount.
    pub fn breakdown_from_gross(&self, gross: &Money, rounding: RoundingMode) -> Result<TaxBreakdown, MoneyError> {
        let net = self.net_from_gross(gross, rounding)?;
        Ok(TaxBreakdown {
            tax: gross.subtract(&net)?,
            net,
            gross: gross.clone(),
            rate: self.clone(),
        })
    }
}

/// Net, tax and gross of one amount at one rate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaxBreakdown {
    /// The net amount.
    pub net: Money,
    /// The tax.
    pub tax: Money,
    /// The gross amount.
    pub gross: Money,
    /// The rate.
    pub rate: TaxRate,
}

/// The tax lines of an invoice, totalled and grouped per rate.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TaxSummary {
    lines: Vec<TaxBreakdown>,
}

impl TaxSummary {
    /// A summary of `lines`.
    pub fn of(lines: impl IntoIterator<Item = TaxBreakdown>) -> Self {
        Self {
            lines: lines.into_iter().collect(),
        }
    }

    /// One breakdown per rate (summed), sorted by rate.
    pub fn per_rate(&self) -> Result<Vec<TaxBreakdown>, MoneyError> {
        let mut groups: Vec<TaxBreakdown> = Vec::new();
        for line in &self.lines {
            let key = line.rate.percentage.value();
            match groups.iter_mut().find(|group| group.rate.percentage.value() == key) {
                Some(group) => {
                    group.net = group.net.add(&line.net)?;
                    group.tax = group.tax.add(&line.tax)?;
                    group.gross = group.gross.add(&line.gross)?;
                }
                None => groups.push(line.clone()),
            }
        }
        groups.sort_by(|a, b| a.rate.percentage.cmp(&b.rate.percentage));
        Ok(groups)
    }

    /// The total net.
    pub fn net(&self) -> Result<Money, MoneyError> {
        Money::sum(self.lines.iter().map(|line| &line.net), None)
    }

    /// The total tax.
    pub fn tax(&self) -> Result<Money, MoneyError> {
        Money::sum(self.lines.iter().map(|line| &line.tax), None)
    }

    /// The total gross.
    pub fn gross(&self) -> Result<Money, MoneyError> {
        Money::sum(self.lines.iter().map(|line| &line.gross), None)
    }
}
