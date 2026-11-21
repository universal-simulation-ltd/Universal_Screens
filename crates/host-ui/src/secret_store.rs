//! Where the desktop hosts keep the Universal ID's refresh token: the
//! operating system's own credential store, not a file.
//!
//! - **macOS:** the login Keychain (a generic password).
//! - **Windows:** Credential Manager (a generic credential).
//! - **Linux:** the Secret Service over D-Bus (GNOME Keyring, KWallet, KeePassXC).
//!
//! Each OS gets only its own backend crate (`keyring-core` plus one
//! `*-keyring-store`, see Cargo.toml), so no host carries another platform's
//! code. Anything else, and any OS where the store cannot be reached (a headless
//! Linux box with no session bus, a locked keychain, a sandbox), falls back to
//! the owner-only file `account.rs` has always written. See `account.rs` for
//! that fallback and for the migration out of the file.
//!
//! ⚠️ **Never put the token in a log line.** Every error that leaves this file
//! goes through [`describe`], which keeps the store's own wording but drops any
//! bytes it carried back.
//!
//! ⚠️ The names are part of the format: change [`SERVICE`] or [`ACCOUNT`] and
//! every signed-in host loses its session (the item is still there, nothing
//! reads it).

use std::sync::OnceLock;

/// The service the item is filed under — reverse-DNS, so it sorts with the
/// suite's other items and cannot collide with another product's.
pub(crate) const SERVICE: &str = "uk.co.unisim.screens";
/// The account name. A fixed name rather than the address or user id: a host
/// holds at most one sign-in per OS user, and a fixed name means the item can
/// always be found (and deleted) without first reading anything else.
pub(crate) const ACCOUNT: &str = "universal-id";

/// One secret, in one place. A trait so the session logic in `account.rs` can
/// be tested against a stand-in rather than the real keychain.
pub(crate) trait SecretStore: Send + Sync {
    /// What to call the store in a log line ("the macOS Keychain").
    fn name(&self) -> &'static str;
    /// `Ok(None)`: the store works and holds nothing. `Err`: it could not be
    /// reached, and the caller must not conclude anything about the session.
    fn get(&self) -> Result<Option<String>, String>;
    fn set(&self, secret: &str) -> Result<(), String>;
    /// Deleting an item that is not there is success.
    fn delete(&self) -> Result<(), String>;
}

/// A store's error in words, never with the secret's bytes in them.
#[cfg(any(target_os = "macos", windows, target_os = "linux"))]
fn describe(e: &keyring_core::Error) -> String {
    use keyring_core::Error as E;
    match e {
        // These two carry the stored bytes. Their Display does not print them
        // today, but that is the store crate's promise, not ours.
        E::BadEncoding(_) | E::BadDataFormat(..) => "the stored item is not readable text".into(),
        other => other.to_string(),
    }
}

/// The OS credential store, opened on first use — on Linux that is a D-Bus
/// connection, which must not be made on the UI thread or for a host that is
/// never signed in.
#[cfg_attr(not(any(target_os = "macos", windows, target_os = "linux")), allow(dead_code))]
pub(crate) struct OsStore {
    service: String,
    account: String,
    #[cfg(any(target_os = "macos", windows, target_os = "linux"))]
    entry: OnceLock<Result<keyring_core::Entry, String>>,
    #[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
    entry: OnceLock<()>,
}

impl OsStore {
    pub(crate) fn new() -> Self {
        Self::named(SERVICE, ACCOUNT)
    }

    /// Another name in the same store — for the live test, which must never
    /// touch a real session's item.
    pub(crate) fn named(service: &str, account: &str) -> Self {
        Self { service: service.into(), account: account.into(), entry: OnceLock::new() }
    }

    #[cfg(any(target_os = "macos", windows, target_os = "linux"))]
    fn entry(&self) -> Result<&keyring_core::Entry, String> {
        self.entry
            .get_or_init(|| {
                let store: std::sync::Arc<keyring_core::CredentialStore> = {
                    #[cfg(target_os = "macos")]
                    {
                        apple_native_keyring_store::keychain::Store::new()
                    }
                    #[cfg(windows)]
                    {
                        windows_native_keyring_store::Store::new()
                    }
                    #[cfg(target_os = "linux")]
                    {
                        dbus_secret_service_keyring_store::Store::new()
                    }
                }
                .map_err(|e| describe(&e))?;
                keyring_core::Entry::new_in_store(&store, &self.service, &self.account)
                    .map_err(|e| describe(&e))
            })
            .as_ref()
            .map_err(Clone::clone)
    }
}

#[cfg(any(target_os = "macos", windows, target_os = "linux"))]
impl SecretStore for OsStore {
    fn name(&self) -> &'static str {
        #[cfg(target_os = "macos")]
        {
            "the macOS Keychain"
        }
        #[cfg(windows)]
        {
            "Windows Credential Manager"
        }
        #[cfg(target_os = "linux")]
        {
            "the Secret Service"
        }
    }

    fn get(&self) -> Result<Option<String>, String> {
        match self.entry()?.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(keyring_core::Error::NoEntry) => Ok(None),
            Err(e) => Err(describe(&e)),
        }
    }

    fn set(&self, secret: &str) -> Result<(), String> {
        self.entry()?.set_password(secret).map_err(|e| describe(&e))
    }

    fn delete(&self) -> Result<(), String> {
        match self.entry()?.delete_credential() {
            Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
            Err(e) => Err(describe(&e)),
        }
    }
}

/// No credential store this build knows: every call says so, and the session
/// stays in the file.
#[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
impl SecretStore for OsStore {
    fn name(&self) -> &'static str {
        "the OS credential store"
    }
    fn get(&self) -> Result<Option<String>, String> {
        Err("not available on this platform".into())
    }
    fn set(&self, _: &str) -> Result<(), String> {
        Err("not available on this platform".into())
    }
    fn delete(&self) -> Result<(), String> {
        Err("not available on this platform".into())
    }
}
