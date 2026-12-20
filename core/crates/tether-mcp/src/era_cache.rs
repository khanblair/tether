use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};

const MAX_KEYS: usize = 256;

static CACHE: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();

pub(crate) fn key_for_url(url: &str) -> String {
    let end = url.find(['?', '#']).unwrap_or(url.len());
    url[..end].to_owned()
}

pub(crate) fn contains_url(url: &str) -> bool {
    let key = key_for_url(url);
    with_cache(|cache| cache.contains(&key))
}

pub(crate) fn insert_url(url: &str) {
    let key = key_for_url(url);
    with_cache(|cache| {
        if cache.len() >= MAX_KEYS
            && !cache.contains(&key)
            && let Some(old) = cache.iter().next().cloned()
        {
            cache.remove(&old);
        }
        cache.insert(key);
    });
}

pub(crate) fn remove_url(url: &str) {
    let key = key_for_url(url);
    with_cache(|cache| {
        cache.remove(&key);
    });
}

#[cfg(test)]
pub(crate) fn len() -> usize {
    with_cache(|cache| cache.len())
}

fn with_cache<T>(operation: impl FnOnce(&mut HashSet<String>) -> T) -> T {
    let mutex = CACHE.get_or_init(|| Mutex::new(HashSet::new()));
    let mut cache = match mutex.lock() {
        Ok(cache) => cache,
        Err(poisoned) => poisoned.into_inner(),
    };
    operation(&mut cache)
}

#[cfg(test)]
#[path = "era_cache_tests.rs"]
mod tests;
