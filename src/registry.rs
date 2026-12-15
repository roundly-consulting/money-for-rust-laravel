use std::collections::BTreeMap;
use std::sync::Arc;

use laravel::context::Context;

use crate::error::{CurrencyAlreadyRegistered, InvalidCurrency, MoneyError};
use crate::{Currency, MoneyConfig, iso};

/// The currencies an application knows: the bundled ISO 4217 table (unless switched off) and
/// its custom currencies.
///
/// It is a config section, set by the service provider from `MONEY_ISO_CURRENCIES` and
/// `MONEY_CURRENCY_LENGTH`. Register custom currencies while the application is configured;
/// it is read-only afterwards:
///
/// ```ignore
/// Application::configure().with_config(|config, _env| {
///     config
///         .section_mut::<CurrencyRegistry>()
///         .register(Currency::custom("PTS", 0, Some("Loyalty points"), Some("pts"))?, false)?;
/// });
/// ```
///
/// Cloning is cheap.
#[derive(Debug, Clone)]
pub struct CurrencyRegistry {
    iso: bool,
    max_code_length: u32,
    /// The provider's registry: the length is checked at boot, against the final config.
    length_checked_at_boot: bool,
    custom: Arc<BTreeMap<String, Currency>>,
}

impl Default for CurrencyRegistry {
    /// The ISO table, with 3-character currency columns.
    fn default() -> Self {
        Self::new(true, 3)
    }
}

impl CurrencyRegistry {
    /// A registry holding the ISO table (when `iso`) and no custom currencies, accepting codes
    /// up to `max_code_length` characters (the currency columns' length).
    pub fn new(iso: bool, max_code_length: u32) -> Self {
        Self {
            iso,
            max_code_length,
            length_checked_at_boot: false,
            custom: Arc::default(),
        }
    }

    /// The provider's registry. `with_config` callbacks run after the provider's config hook and
    /// may still change `MONEY_ISO_CURRENCIES` or the column length, so a custom code's length is
    /// checked at boot ([`aligned`](Self::aligned)), not when it is registered.
    pub(crate) fn configuring() -> Self {
        Self {
            length_checked_at_boot: true,
            ..Self::default()
        }
    }

    /// This registry with the final settings: the ISO table switch and the column length from
    /// `money`. A custom code longer than the columns is refused.
    pub(crate) fn aligned(&self, money: &MoneyConfig) -> Result<Self, MoneyError> {
        let max_code_length = u32::try_from(money.currency_length.get()).unwrap_or(3);
        if let Some(code) = self.custom.keys().find(|code| code.len() > max_code_length as usize) {
            return Err(InvalidCurrency::TooLongForSchema {
                code: code.clone(),
                length: max_code_length,
            }
            .into());
        }
        Ok(Self {
            iso: money.iso_currencies,
            max_code_length,
            length_checked_at_boot: false,
            custom: Arc::clone(&self.custom),
        })
    }

    /// The currency with `code` (case-insensitive and trimmed).
    pub fn get(&self, code: &str) -> Result<Currency, MoneyError> {
        self.find(code).ok_or_else(|| MoneyError::unknown_currency(code))
    }

    /// The currency with `code`, when registered.
    pub fn find(&self, code: &str) -> Option<Currency> {
        let code = crate::currency::normalize_code(code);
        if let Some(custom) = self.custom.get(&code) {
            return Some(custom.clone());
        }
        if !self.iso {
            return None;
        }
        iso::TABLE
            .binary_search_by(|currency| currency.code().cmp(code.as_str()))
            .ok()
            .and_then(|index| iso::TABLE.get(index).cloned())
    }

    /// Whether `code` is registered.
    pub fn has(&self, code: &str) -> bool {
        self.find(code).is_some()
    }

    /// The ISO currency with this numeric code (`978`, or `"008"` as text).
    pub fn find_by_numeric_code(&self, numeric: &str) -> Option<Currency> {
        let numeric = numeric.trim();
        if numeric.is_empty() || !numeric.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        let numeric: u32 = numeric.parse().ok()?;
        self.all()
            .into_iter()
            .find(|currency| currency.numeric_code().map(u32::from) == Some(numeric))
    }

    /// Registers a custom currency; `replace` redefines a custom one registered before. An ISO
    /// currency can never be redefined, and a code longer than the currency columns is refused.
    pub fn register(&mut self, currency: Currency, replace: bool) -> Result<&mut Self, MoneyError> {
        let code = currency.code().to_owned();
        if let Some(existing) = self.find(&code) {
            if existing.is_iso() {
                return Err(CurrencyAlreadyRegistered::Iso { code }.into());
            }
            if !replace {
                return Err(CurrencyAlreadyRegistered::Code { code }.into());
            }
        }
        if !self.length_checked_at_boot && code.len() > self.max_code_length as usize {
            return Err(InvalidCurrency::TooLongForSchema {
                code,
                length: self.max_code_length,
            }
            .into());
        }
        Arc::make_mut(&mut self.custom).insert(code, currency);
        Ok(self)
    }

    /// Every registered currency, sorted by code.
    pub fn all(&self) -> Vec<Currency> {
        let mut all: BTreeMap<&str, Currency> = self
            .custom
            .iter()
            .map(|(code, currency)| (code.as_str(), currency.clone()))
            .collect();
        if self.iso {
            for currency in &iso::TABLE {
                all.entry(currency.code()).or_insert_with(|| currency.clone());
            }
        }
        all.into_values().collect()
    }

    /// The registered ISO currencies, sorted by code.
    pub fn iso(&self) -> Vec<Currency> {
        self.all().into_iter().filter(Currency::is_iso).collect()
    }

    /// The custom currencies, sorted by code.
    pub fn custom(&self) -> Vec<Currency> {
        self.custom.values().cloned().collect()
    }

    /// The longest code [`register`](Self::register) accepts.
    pub fn max_code_length(&self) -> u32 {
        self.max_code_length
    }
}

/// The application's [`CurrencyRegistry`]; outside a running application (or before the
/// provider ran), the ISO table alone.
pub fn currencies() -> CurrencyRegistry {
    Context::current()
        .and_then(|_| {
            let config = laravel::config();
            let registry = config.get::<CurrencyRegistry>()?;
            // Boot refused a registry the final settings don't fit, so this only lines it up.
            Some(match config.get::<MoneyConfig>() {
                Some(money) => registry.aligned(money).unwrap_or_else(|_| registry.clone()),
                None => registry.clone(),
            })
        })
        .unwrap_or_default()
}
