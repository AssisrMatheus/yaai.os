//! OS credential adapter. Never fall back to a temporary or plaintext key store.
//! spec: docs/specs/device-store.spec.md#authorization

use super::StoreError;

/// Application-owned credential namespace.
const SERVICE: &str = "yaai.os.youtube";

/// Generate a key from the platform cryptographic random source.
fn generate() -> Result<zeroize::Zeroizing<[u8; 32]>, StoreError> {
    let mut key = zeroize::Zeroizing::new([0_u8; 32]);
    getrandom::fill(key.as_mut()).map_err(|_| StoreError)?;
    Ok(key)
}

/// Load or, on first authorization only, create a native keychain entry.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(super) fn load(id: &str, create: bool) -> Result<Vec<u8>, StoreError> {
    let entry = entry(id)?;
    match entry.get_secret() {
        Ok(key) => Ok(key),
        Err(keyring_core::Error::NoEntry) if create => {
            let key = generate()?;
            entry.set_secret(key.as_ref()).map_err(|_| StoreError)?;
            Ok(key.to_vec())
        }
        Err(_) => Err(StoreError),
    }
}

/// Bind to the macOS login keychain.
#[cfg(target_os = "macos")]
fn entry(id: &str) -> Result<keyring_core::Entry, StoreError> {
    let store: std::sync::Arc<keyring_core::CredentialStore> =
        apple_native_keyring_store::keychain::Store::new().map_err(|_| StoreError)?;
    keyring_core::Entry::new_in_store(&store, SERVICE, id).map_err(|_| StoreError)
}

/// Bind to the Windows Credential Manager with local, non-roaming persistence.
#[cfg(target_os = "windows")]
fn entry(id: &str) -> Result<keyring_core::Entry, StoreError> {
    let store: std::sync::Arc<keyring_core::CredentialStore> =
        windows_native_keyring_store::Store::new().map_err(|_| StoreError)?;
    let modifiers = std::collections::HashMap::from([("persistence", "Local")]);
    keyring_core::Entry::new_in_store_with_modifiers(&store, SERVICE, id, &modifiers)
        .map_err(|_| StoreError)
}

/// Use the desktop Secret Service on the session worker, without plaintext fallback.
#[cfg(target_os = "linux")]
pub(super) fn load(id: &str, create: bool) -> Result<Vec<u8>, StoreError> {
    futures_lite::future::block_on(async {
        let service = oo7::dbus::Service::encrypted()
            .await
            .map_err(|_| StoreError)?;
        let collection = service.default_collection().await.map_err(|_| StoreError)?;
        collection.unlock(None).await.map_err(|_| StoreError)?;
        let attributes = [("service", SERVICE), ("client_id", id)];
        let items = collection
            .search_items(&attributes)
            .await
            .map_err(|_| StoreError)?;
        match items.as_slice() {
            [item] => {
                item.unlock(None).await.map_err(|_| StoreError)?;
                let secret = item.secret().await.map_err(|_| StoreError)?;
                Ok(secret.as_bytes().to_vec())
            }
            [] if create => {
                let key = generate()?;
                let _ = collection
                    .create_item(
                        "yaai.os authorization",
                        &attributes,
                        oo7::Secret::blob(key.as_ref()),
                        false,
                        None,
                    )
                    .await
                    .map_err(|_| StoreError)?;
                Ok(key.to_vec())
            }
            _ => Err(StoreError),
        }
    })
}

/// Fail closed on unsupported OSes.
#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
pub(super) fn load(_: &str, _: bool) -> Result<Vec<u8>, StoreError> {
    Err(StoreError)
}
