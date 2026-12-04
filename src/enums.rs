//! The crate's closed sets, with the PHP twin's backing values as their Serde names.

use std::fmt;
use std::str::FromStr;

use enums_for_rust_laravel::Helpers;
use serde::{Deserialize, Serialize};

macro_rules! string_enum {
    ($name:ident { $($variant:ident => $value:literal),* $(,)? }) => {
        impl $name {
            /// Every case, in declaration order.
            pub const ALL: &'static [Self] = &[$(Self::$variant),*];

            /// The backing value, as config and the wire spell it.
            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $value,)*
                }
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(self.as_str())
            }
        }

        impl FromStr for $name {
            type Err = String;

            fn from_str(value: &str) -> Result<Self, Self::Err> {
                match value {
                    $($value => Ok(Self::$variant),)*
                    other => Err(format!(
                        "[{other}] is not one of: {}",
                        [$($value),*].join(", ")
                    )),
                }
            }
        }
    };
}

/// How a formatted amount shows its currency.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, Helpers)]
#[serde(rename_all = "snake_case")]
pub enum CurrencyDisplay {
    /// The symbol: `€10.50`.
    #[default]
    Symbol,
    /// The code: `EUR 10.50`.
    Code,
    /// No currency: `10.50`.
    None,
}

string_enum!(CurrencyDisplay { Symbol => "symbol", Code => "code", None => "none" });

/// Whether a discount reduces the subtotal or the shipping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Helpers)]
#[serde(rename_all = "snake_case")]
pub enum DiscountTarget {
    /// The order's subtotal.
    Subtotal,
    /// The shipping cost.
    Shipping,
}

string_enum!(DiscountTarget { Subtotal => "subtotal", Shipping => "shipping" });

/// A fixed amount or a percentage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Helpers)]
#[serde(rename_all = "snake_case")]
pub enum DiscountType {
    /// A fixed amount off.
    Fixed,
    /// A percentage off.
    Percentage,
}

string_enum!(DiscountType { Fixed => "fixed", Percentage => "percentage" });

/// Which ECB feed a refresh downloads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, Helpers)]
#[serde(rename_all = "snake_case")]
pub enum EcbFeed {
    /// Today's reference rates.
    #[default]
    Daily,
    /// The last 90 days.
    Recent,
    /// Every day since 1999.
    History,
}

string_enum!(EcbFeed { Daily => "daily", Recent => "recent", History => "history" });

/// Which formatter [`Money::format`](crate::Money::format) uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, Helpers)]
#[serde(rename_all = "snake_case")]
pub enum FormatterDriver {
    /// The locale formatter (always available in Rust).
    #[default]
    Auto,
    /// The locale formatter: CLDR rules for `en` and `sk`.
    Intl,
    /// The pattern formatter from `money.formatting.fallback`.
    Decimal,
}

string_enum!(FormatterDriver { Auto => "auto", Intl => "intl", Decimal => "decimal" });

/// How a discount stack combines its discounts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, Helpers)]
#[serde(rename_all = "snake_case")]
pub enum StackingStrategy {
    /// Each discount applies to what the previous ones left.
    #[default]
    Sequential,
    /// Each discount applies to the full base.
    Additive,
    /// Only the largest discount applies.
    BestOf,
}

string_enum!(StackingStrategy { Sequential => "sequential", Additive => "additive", BestOf => "best_of" });
