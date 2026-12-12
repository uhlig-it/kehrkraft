//! Object storage: S3-compatible store construction and tiny put/get helpers.

use std::sync::Arc;

use object_store::aws::AmazonS3Builder;
use object_store::{path::Path, ObjectStore, ObjectStoreExt, PutPayload};

use crate::backup::{BackupError, Config};

/// Install the graviola pure-Rust rustls crypto provider (idempotent). reqwest
/// is built with `rustls-no-provider`; this must run before any TLS handshake,
/// i.e. before any S3 request. Also called by test harnesses that build reqwest
/// clients. The provider prefers X25519MLKEM768, so the backup client negotiates
/// a post-quantum hybrid key exchange.
pub fn init_rustls_crypto() {
    if rustls_graviola::default_provider()
        .install_default()
        .is_ok()
    {
        tracing::info!("backup TLS provider: graviola (X25519MLKEM768 preferred)");
    }
}

/// Build the S3-compatible store for the given configuration.
///
/// When `endpoint` is set, requests use path-style URLs (the default), which
/// is what Backblaze B2 and MinIO expect. Credentials are static (application
/// key) credentials. Building performs no network I/O.
pub fn build_store(config: &Config) -> Result<Arc<dyn ObjectStore>, BackupError> {
    if !graviola::util::is_cpu_supported() {
        return Err(BackupError::Config(
            "this CPU lacks the features required by the graviola TLS provider".into(),
        ));
    }
    init_rustls_crypto();
    let mut builder = AmazonS3Builder::new()
        .with_bucket_name(&config.bucket)
        .with_region(&config.region)
        .with_access_key_id(&config.access_key)
        .with_secret_access_key(&config.secret_key);
    if let Some(endpoint) = &config.endpoint {
        if endpoint.starts_with("http://") {
            // object_store only allows HTTP for explicitly configured endpoints.
            builder = builder.with_allow_http(true);
        }
        builder = builder.with_endpoint(endpoint);
    }
    Ok(Arc::new(builder.build()?))
}

pub(crate) async fn put(
    store: &dyn ObjectStore,
    key: &str,
    payload: Vec<u8>,
) -> Result<(), BackupError> {
    store
        .put(&Path::from(key), PutPayload::from(payload))
        .await?;
    Ok(())
}

pub(crate) async fn get(store: &dyn ObjectStore, key: &str) -> Result<Vec<u8>, BackupError> {
    let result = store.get(&Path::from(key)).await?;
    let bytes = result.bytes().await?;
    Ok(bytes.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tls_provider_prefers_post_quantum_hybrid() {
        let provider = rustls_graviola::default_provider();
        assert_eq!(
            provider.kx_groups.first().map(|group| group.name()),
            Some(rustls::NamedGroup::X25519MLKEM768)
        );
    }

    #[test]
    fn rustls_provider_install_is_idempotent() {
        init_rustls_crypto();
        init_rustls_crypto();
    }
}
