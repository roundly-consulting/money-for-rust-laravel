//! Discounts: fixed amounts and percentages on the subtotal or the shipping, stacked
//! sequentially, additively or best-of, with exclusivity, per-discount and stack-wide caps.

use std::collections::BTreeMap;

use crate::error::{CurrencyMismatch, InvalidAllocation, InvalidDiscount, MoneyError};
use crate::money::PercentArg;
use crate::{DiscountTarget, DiscountType, Money, Percentage, RoundingMode, StackingStrategy};

/// One discount: a fixed amount or a percentage, on the subtotal (default) or the shipping.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Discount {
    kind: DiscountType,
    target: DiscountTarget,
    fixed_amount: Option<Money>,
    percent: Option<Percentage>,
    cap: Option<Money>,
    priority: i64,
    exclusive: bool,
    label: Option<String>,
}

impl Discount {
    fn new(kind: DiscountType, fixed_amount: Option<Money>, percent: Option<Percentage>) -> Self {
        Self {
            kind,
            target: DiscountTarget::Subtotal,
            fixed_amount,
            percent,
            cap: None,
            priority: 0,
            exclusive: false,
            label: None,
        }
    }

    /// A fixed amount off; never negative.
    pub fn fixed(amount: Money) -> Result<Self, MoneyError> {
        if amount.is_negative() {
            return Err(InvalidDiscount::Negative {
                amount: amount.to_string(),
            }
            .into());
        }
        Ok(Self::new(DiscountType::Fixed, Some(amount), None))
    }

    /// A percentage off, 0–100.
    pub fn percentage(percent: impl Into<PercentArg>) -> Result<Self, MoneyError> {
        let percent = percent.into().resolve()?;
        if percent > Percentage::whole(100) {
            return Err(InvalidDiscount::PercentOutOfRange {
                percent: percent.value(),
            }
            .into());
        }
        Ok(Self::new(DiscountType::Percentage, None, Some(percent)))
    }

    /// 100 % off the shipping.
    pub fn free_shipping() -> Self {
        Self::new(DiscountType::Percentage, None, Some(Percentage::whole(100))).on_shipping()
    }

    /// The same discount on the shipping.
    #[must_use]
    pub fn on_shipping(mut self) -> Self {
        self.target = DiscountTarget::Shipping;
        self
    }

    /// The same discount on the subtotal.
    #[must_use]
    pub fn on_subtotal(mut self) -> Self {
        self.target = DiscountTarget::Subtotal;
        self
    }

    /// The same discount, never more than `cap`.
    pub fn capped_at(mut self, cap: Money) -> Result<Self, MoneyError> {
        if cap.is_negative() {
            return Err(InvalidDiscount::NegativeCap { cap: cap.to_string() }.into());
        }
        self.cap = Some(cap);
        Ok(self)
    }

    /// The same discount with a priority: higher applies first within its target.
    #[must_use]
    pub fn with_priority(mut self, priority: i64) -> Self {
        self.priority = priority;
        self
    }

    /// The same discount, exclusive: it never combines with others, and wins over the combined
    /// non-exclusive discounts only when it is larger.
    #[must_use]
    pub fn exclusive(mut self, exclusive: bool) -> Self {
        self.exclusive = exclusive;
        self
    }

    /// The same discount with a label for receipts.
    #[must_use]
    pub fn labelled(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Fixed or percentage.
    pub fn kind(&self) -> DiscountType {
        self.kind
    }

    /// Subtotal or shipping.
    pub fn target(&self) -> DiscountTarget {
        self.target
    }

    /// The fixed amount, for a fixed discount.
    pub fn fixed_amount(&self) -> Option<&Money> {
        self.fixed_amount.as_ref()
    }

    /// The percentage, for a percentage discount.
    pub fn percent(&self) -> Option<&Percentage> {
        self.percent.as_ref()
    }

    /// The cap.
    pub fn cap(&self) -> Option<&Money> {
        self.cap.as_ref()
    }

    /// The priority.
    pub fn priority(&self) -> i64 {
        self.priority
    }

    /// Whether the discount is exclusive.
    pub fn is_exclusive(&self) -> bool {
        self.exclusive
    }

    /// The label.
    pub fn label(&self) -> Option<&str> {
        self.label.as_deref()
    }

    /// The discount on `base`: zero for a non-positive base, capped, and never more than the
    /// base.
    pub fn amount_for(&self, base: &Money, rounding: RoundingMode) -> Result<Money, MoneyError> {
        for money in [&self.fixed_amount, &self.cap].into_iter().flatten() {
            if !money.is_same_currency(base) {
                return Err(CurrencyMismatch::between(base.currency(), money.currency()));
            }
        }
        if !base.is_positive() {
            return Money::zero(base.currency());
        }
        let mut amount = match (&self.fixed_amount, &self.percent) {
            (Some(fixed), _) => fixed.clone(),
            (None, Some(percent)) => base.percentage(percent, rounding)?,
            (None, None) => base.percentage(0, rounding)?,
        };
        if let Some(cap) = &self.cap {
            amount = Money::min([&amount, cap])?;
        }
        Money::min([&amount, base])
    }

    /// `base` minus the discount.
    pub fn apply_to(&self, base: &Money, rounding: RoundingMode) -> Result<Money, MoneyError> {
        base.subtract(&self.amount_for(base, rounding)?)
    }
}

/// One discount as a stack applied it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppliedDiscount {
    /// The discount.
    pub discount: Discount,
    /// What it reduced.
    pub target: DiscountTarget,
    /// By how much.
    pub amount: Money,
}

/// The result of a [`DiscountStack`]: the bases, the discount on each, and the rows applied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscountBreakdown {
    /// The subtotal before discounts.
    pub subtotal: Money,
    /// The discount on the subtotal.
    pub subtotal_discount: Money,
    /// The shipping before discounts (zero without shipping).
    pub shipping: Money,
    /// The discount on the shipping.
    pub shipping_discount: Money,
    /// The discounts that applied, in application order; zero rows dropped.
    pub applied: Vec<AppliedDiscount>,
}

impl DiscountBreakdown {
    /// The subtotal after its discount.
    pub fn discounted_subtotal(&self) -> Result<Money, MoneyError> {
        self.subtotal.subtract(&self.subtotal_discount)
    }

    /// The shipping after its discount.
    pub fn discounted_shipping(&self) -> Result<Money, MoneyError> {
        self.shipping.subtract(&self.shipping_discount)
    }

    /// Both discounts.
    pub fn total_discount(&self) -> Result<Money, MoneyError> {
        self.subtotal_discount.add(&self.shipping_discount)
    }

    /// What the customer pays.
    pub fn total(&self) -> Result<Money, MoneyError> {
        self.discounted_subtotal()?.add(&self.discounted_shipping()?)
    }
}

/// Several discounts on one order.
///
/// ```
/// use money_for_rust_laravel::{Discount, DiscountStack, Money, RoundingMode, iso};
///
/// let breakdown = DiscountStack::of([Discount::percentage(10)?, Discount::free_shipping()])
///     .apply(&Money::of_minor(10_000, iso::EUR)?, Some(&Money::of_minor(990, iso::EUR)?), RoundingMode::HalfAwayFromZero)?;
///
/// assert_eq!(breakdown.total()?.minor(), "9000");
/// # Ok::<(), money_for_rust_laravel::MoneyError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DiscountStack {
    discounts: Vec<Discount>,
    strategy: StackingStrategy,
    cap: Option<Money>,
}

type Bases = BTreeMap<&'static str, Money>;

impl DiscountStack {
    /// A sequential stack of `discounts`.
    pub fn of(discounts: impl IntoIterator<Item = Discount>) -> Self {
        Self {
            discounts: discounts.into_iter().collect(),
            strategy: StackingStrategy::Sequential,
            cap: None,
        }
    }

    /// The same stack with another strategy.
    #[must_use]
    pub fn using(mut self, strategy: StackingStrategy) -> Self {
        self.strategy = strategy;
        self
    }

    /// The same stack, never discounting more than `maximum` in total.
    #[must_use]
    pub fn cap_total_at(mut self, maximum: Money) -> Self {
        self.cap = Some(maximum);
        self
    }

    /// Applies the stack to a subtotal and an optional shipping cost.
    pub fn apply(
        &self,
        subtotal: &Money,
        shipping: Option<&Money>,
        rounding: RoundingMode,
    ) -> Result<DiscountBreakdown, MoneyError> {
        if let Some(shipping) = shipping
            && !shipping.is_same_currency(subtotal)
        {
            return Err(CurrencyMismatch::between(subtotal.currency(), shipping.currency()));
        }
        if let Some(cap) = &self.cap
            && !cap.is_same_currency(subtotal)
        {
            return Err(CurrencyMismatch::between(subtotal.currency(), cap.currency()));
        }
        let shipping_base = match shipping {
            Some(shipping) => shipping.clone(),
            None => Money::zero(subtotal.currency())?,
        };
        let bases: Bases = BTreeMap::from([("subtotal", subtotal.clone()), ("shipping", shipping_base.clone())]);
        let ordered = self.ordered(shipping.is_some());
        let regular: Vec<&Discount> = ordered.iter().copied().filter(|discount| !discount.exclusive).collect();
        let combined = self.finalize(self.combine(&regular, &bases, rounding)?, &bases)?;
        let exclusives: Vec<&Discount> = ordered.iter().copied().filter(|discount| discount.exclusive).collect();
        let exclusive = if exclusives.is_empty() {
            None
        } else {
            Some(self.finalize(best(&exclusives, &bases, rounding)?, &bases)?)
        };
        let applied = match exclusive {
            Some(exclusive) if total(&exclusive, subtotal)?.is_greater_than(&total(&combined, subtotal)?)? => exclusive,
            _ => combined,
        };
        Ok(DiscountBreakdown {
            subtotal: subtotal.clone(),
            subtotal_discount: target_total(&applied, DiscountTarget::Subtotal, subtotal)?,
            shipping: shipping_base,
            shipping_discount: target_total(&applied, DiscountTarget::Shipping, subtotal)?,
            applied,
        })
    }

    fn ordered(&self, with_shipping: bool) -> Vec<&Discount> {
        let mut ordered = Vec::new();
        for target in [DiscountTarget::Subtotal, DiscountTarget::Shipping] {
            if target == DiscountTarget::Shipping && !with_shipping {
                continue;
            }
            let mut group: Vec<&Discount> = self
                .discounts
                .iter()
                .filter(|discount| discount.target == target)
                .collect();
            // Stable: equal priorities keep insertion order.
            group.sort_by_key(|discount| std::cmp::Reverse(discount.priority));
            ordered.extend(group);
        }
        ordered
    }

    fn combine(
        &self,
        discounts: &[&Discount],
        bases: &Bases,
        rounding: RoundingMode,
    ) -> Result<Vec<AppliedDiscount>, MoneyError> {
        if self.strategy == StackingStrategy::BestOf {
            return best(discounts, bases, rounding);
        }
        let mut remaining = bases.clone();
        let mut applied = Vec::new();
        for discount in discounts {
            let target = discount.target.as_str();
            let base = if self.strategy == StackingStrategy::Sequential {
                &remaining[target]
            } else {
                &bases[target]
            };
            let amount = discount.amount_for(base, rounding)?;
            let left = remaining[target].subtract(&amount)?;
            remaining.insert(target, left);
            applied.push(AppliedDiscount {
                discount: (*discount).clone(),
                target: discount.target,
                amount,
            });
        }
        Ok(applied)
    }

    fn finalize(&self, mut rows: Vec<AppliedDiscount>, bases: &Bases) -> Result<Vec<AppliedDiscount>, MoneyError> {
        // PHP walks the bases in insertion order: subtotal, then shipping.
        for target in [DiscountTarget::Subtotal, DiscountTarget::Shipping] {
            rows = trim(rows, &bases[target.as_str()], |row| row.target == target)?;
        }
        if let Some(cap) = &self.cap {
            rows = trim(rows, cap, |_| true)?;
        }
        rows.retain(|row| !row.amount.is_zero());
        Ok(rows)
    }
}

fn best(discounts: &[&Discount], bases: &Bases, rounding: RoundingMode) -> Result<Vec<AppliedDiscount>, MoneyError> {
    let mut best: Option<AppliedDiscount> = None;
    for discount in discounts {
        let row = AppliedDiscount {
            discount: (*discount).clone(),
            target: discount.target,
            amount: discount.amount_for(&bases[discount.target.as_str()], rounding)?,
        };
        best = Some(match best {
            Some(current) if !row.amount.is_greater_than(&current.amount)? => current,
            _ => row,
        });
    }
    Ok(best.into_iter().collect())
}

fn trim(
    mut rows: Vec<AppliedDiscount>,
    limit: &Money,
    matches: impl Fn(&AppliedDiscount) -> bool,
) -> Result<Vec<AppliedDiscount>, MoneyError> {
    let zero = Money::zero(limit.currency())?;
    let mut sum = zero.clone();
    for row in rows.iter().filter(|row| matches(row)) {
        sum = sum.add(&row.amount)?;
    }
    let mut excess = sum.subtract(&Money::max([limit, &zero])?)?;
    for row in rows.iter_mut().rev() {
        if !excess.is_positive() {
            break;
        }
        if !matches(row) {
            continue;
        }
        let cut = Money::min([&row.amount, &excess])?;
        row.amount = row.amount.subtract(&cut)?;
        excess = excess.subtract(&cut)?;
    }
    Ok(rows)
}

fn total(rows: &[AppliedDiscount], subtotal: &Money) -> Result<Money, MoneyError> {
    Money::sum(rows.iter().map(|row| &row.amount), Some(subtotal.currency()))
}

fn target_total(rows: &[AppliedDiscount], target: DiscountTarget, subtotal: &Money) -> Result<Money, MoneyError> {
    Money::sum(
        rows.iter().filter(|row| row.target == target).map(|row| &row.amount),
        Some(subtotal.currency()),
    )
}

/// Spreads an order-level discount over its lines in proportion to their totals (largest
/// remainder), so per-line refunds and taxes add up exactly.
#[derive(Debug, Clone, Copy, Default)]
pub struct DiscountAllocator;

impl DiscountAllocator {
    /// The share of `discount` for each of `line_totals`, in order.
    pub fn allocate(&self, discount: &Money, line_totals: &[Money]) -> Result<Vec<Money>, MoneyError> {
        if line_totals.is_empty() {
            return Err(InvalidAllocation::EmptyRatios.into());
        }
        if discount.is_negative() {
            return Err(InvalidDiscount::Negative {
                amount: discount.to_string(),
            }
            .into());
        }
        for line in line_totals {
            if !line.is_same_currency(discount) {
                return Err(CurrencyMismatch::between(discount.currency(), line.currency()));
            }
            if line.is_negative() {
                return Err(InvalidDiscount::NegativeLine { line: line.to_string() }.into());
            }
        }
        let sum = Money::sum(line_totals, None)?;
        if discount.is_greater_than(&sum)? {
            return Err(InvalidDiscount::ExceedsLines {
                discount: discount.to_string(),
                lines: sum.to_string(),
            }
            .into());
        }
        if sum.is_zero() {
            return line_totals.iter().map(|line| Money::zero(line.currency())).collect();
        }
        discount.allocate(line_totals.iter().map(Money::minor))
    }
}
