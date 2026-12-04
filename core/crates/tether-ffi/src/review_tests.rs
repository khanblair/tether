use std::sync::Arc;

use tether_types::{ModelCaps, ModelInfo};

use super::*;
use crate::{SecretsPlatform, SecretsPlatformFailure};

struct PlainPlatform;

impl SecretsPlatform for PlainPlatform {
    fn wrap(
        &self,
        plaintext: Vec<u8>,
        _context: Vec<u8>,
    ) -> Result<Vec<u8>, SecretsPlatformFailure> {
        Ok(plaintext)
    }

    fn unwrap(
        &self,
        wrapped: Vec<u8>,
        _context: Vec<u8>,
    ) -> Result<Vec<u8>, SecretsPlatformFailure> {
        Ok(wrapped)
    }
}

fn fixture() -> (tempfile::TempDir, Arc<ReviewRuntime>) {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("tether.db");
    let vault = SecretVault::new(
        dir.path().join("secrets").to_string_lossy().into_owned(),
        Arc::new(PlainPlatform),
    );
    vault.put("provider-anthropic", "test-key").unwrap();
    let runtime = ReviewRuntime::new(
        database.to_str().unwrap(),
        dir.path().to_str().unwrap(),
        vault,
    )
    .unwrap();
    (dir, runtime)
}

#[test]
fn other_provider_uses_its_catalog_model() {
    let (dir, runtime) = fixture();
    runtime.vault.put("provider-openai", "test-key").unwrap();
    let mut store = Store::open(&dir.path().join("tether.db")).unwrap();
    store
        .replace_models(
            Provider::OpenAi,
            &[ModelInfo {
                provider: Provider::OpenAi,
                id: "catalog-review-model".into(),
                display_name: "Catalog review model".into(),
                context_window: None,
                max_output_tokens: None,
                price: None,
                caps: ModelCaps::UNKNOWN,
            }],
            1,
        )
        .unwrap();

    let (_, model, label) = runtime
        .select_model(Provider::Anthropic, "session-model")
        .unwrap();
    assert_eq!(model, "catalog-review-model");
    assert_eq!(label, "openai / catalog-review-model");
}

#[test]
fn no_other_key_uses_session_provider_and_model() {
    let (_dir, runtime) = fixture();
    let (_, model, label) = runtime
        .select_model(Provider::Anthropic, "session-model")
        .unwrap();
    assert_eq!(model, "session-model");
    assert_eq!(label, "anthropic / session-model (same model)");
}

#[test]
fn other_key_without_catalog_uses_session_provider_and_model() {
    let (_dir, runtime) = fixture();
    runtime.vault.put("provider-openai", "test-key").unwrap();
    let (_, model, label) = runtime
        .select_model(Provider::Anthropic, "session-model")
        .unwrap();
    assert_eq!(model, "session-model");
    assert_eq!(label, "anthropic / session-model (same model)");
}

#[test]
fn saved_review_model_is_used_as_is() {
    let (_dir, runtime) = fixture();
    runtime.vault.put("provider-openai", "test-key").unwrap();
    runtime
        .set_review_model(ProviderView::OpenAi, "saved-model".into())
        .unwrap();
    let (_, model, label) = runtime
        .select_model(Provider::Anthropic, "session-model")
        .unwrap();
    assert_eq!(model, "saved-model");
    assert_eq!(label, "openai / saved-model");
}
