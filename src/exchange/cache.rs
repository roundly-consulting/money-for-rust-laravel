use laravel::cache::{self, Repository};
use laravel::time::ToSpan;
use serde::de::DeserializeOwned;

use crate::ExchangeConfig;

/// The rates cache's generation token: every write to the rates table moves it, so cached
/// lookups from before the write are never read again (`RateCacheGeneration`).
#[derive(Debug, Clone)]
pub(crate) struct RateCacheGeneration {
    store: Option<String>,
    prefix: String,
}

impl RateCacheGeneration {
    pub(crate) fn new(store: Option<String>, prefix: String) -> Self {
        Self { store, prefix }
    }

    /// The configured generation, when caching is on.
    pub(crate) fn configured(config: &ExchangeConfig) -> Option<Self> {
        config
            .cache_enabled
            .then(|| Self::new(config.cache_store.clone(), config.cache_prefix.clone()))
    }

    pub(crate) fn repository(&self) -> laravel::Result<Repository> {
        repository(self.store.as_deref())
    }

    /// The current token, starting a generation when there is none.
    pub(crate) async fn current(&self) -> laravel::Result<String> {
        let repository = self.repository()?;
        if let Some(current) = get_shaped::<String>(&repository, &self.key())
            .await?
            .filter(|token| !token.is_empty())
        {
            return Ok(current);
        }
        // Two processes starting a generation at once only cost each other one miss.
        let token = token();
        repository.put(&self.key(), &token, FOREVER_DAYS.days()).await?;
        Ok(token)
    }

    /// Starts a new generation.
    pub(crate) async fn bump(&self) -> laravel::Result<()> {
        self.repository()?.put(&self.key(), token(), FOREVER_DAYS.days()).await
    }

    /// Starts a new generation now and again once the current transaction commits, so a
    /// lookup that ran between the write and the commit can't keep a stale rate.
    pub(crate) async fn bump_after_write(&self) -> laravel::Result<()> {
        self.bump().await?;
        let again = self.clone();
        laravel::db::after_commit(move || async move { again.bump().await }).await
    }

    fn key(&self) -> String {
        format!("{}:generation", self.prefix)
    }
}

/// "Forever" for the generation key: ten years.
const FOREVER_DAYS: i64 = 3650;

fn token() -> String {
    laravel::str::random(16)
}

/// The named store, or the default one.
pub(crate) fn repository(store: Option<&str>) -> laravel::Result<Repository> {
    match store {
        Some(name) => cache::store(name),
        None => cache::manager().default_store(),
    }
}

/// The entry at `key` when it decodes as `T`. Anything else (another release's shape, another
/// writer's value under the prefix) is a miss that the next write replaces, as in the PHP twin,
/// rather than an error on every lookup until the entry expires.
pub(crate) async fn get_shaped<T: DeserializeOwned>(repository: &Repository, key: &str) -> laravel::Result<Option<T>> {
    let value = repository.get::<serde_json::Value>(key).await?;
    Ok(value.and_then(|value| serde_json::from_value(value).ok()))
}
