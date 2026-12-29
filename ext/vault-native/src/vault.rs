//! What TSX sees of the vault: a class over [`Store`], with the slow work
//! off the engine's thread. Secrets never cross to TSX: it gets names and
//! the codes of the moment.

use std::{
    path::PathBuf,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use nsh_core::prelude::*;
use zeroize::Zeroizing;

use crate::{
    crypto::{self, Key},
    device::{Failure, Prompt, Support, platform},
    otp::decode_secret,
    otpauth::{self, NewAccount, ScanError, clean_label},
    store::{self, Attempt, Error, Opened, PasswordKey, State, Store},
};

/// Whether there is a vault, and whether it is open.
#[derive(Debug, Clone, Copy, PartialEq, PropEnum)]
pub enum VaultState {
    /// No password was set yet.
    New,
    Locked,
    Unlocked,
    /// The file cannot be read; only erasing it helps.
    Damaged,
}

/// How something the user asked for ended.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Outcome {
    /// `"ok"`, or why not: a code of [`Error::code`], of [`Failure::code`],
    /// or of [`Vault::add_scanned`] for a QR code that adds no account.
    /// `src/messages.ts` has the words for each.
    pub code: String,
    /// Milliseconds before a password may be tried again (0: now).
    pub wait_ms: f64,
}

impl Outcome {
    fn new(code: &str) -> Self {
        Outcome { code: code.into(), wait_ms: 0.0 }
    }

    fn of(result: Result<(), Error>) -> Self {
        match result {
            Ok(()) => Outcome::new("ok"),
            Err(error) => {
                if let Error::Device(detail) | Error::Disk(detail) = &error {
                    log::error!("vault: {detail}");
                }
                let mut outcome = Outcome::new(error.code());
                if let Error::Wait(ms) = error {
                    outcome.wait_ms = ms as f64;
                }
                outcome
            }
        }
    }

    fn of_failure(failure: &Failure) -> Self {
        if let Failure::Failed(detail) = failure {
            log::error!("biometrics: {detail}");
        }
        Outcome::new(failure.code())
    }
}

/// An account and its code now.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct AccountCode {
    pub id: String,
    /// The service, such as `"GitHub"`; may be empty.
    pub issuer: String,
    /// The user's name there; may be empty.
    pub name: String,
    /// The one-time code, with its leading zeros.
    pub code: String,
    /// Seconds each code lasts.
    pub period: u32,
    /// Milliseconds until the next code.
    pub remaining_ms: f64,
}

/// Unlocking with a fingerprint or face.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Biometrics {
    /// `"ready"`, `"notEnrolled"` or `"unsupported"`.
    pub support: String,
    /// The user turned it on.
    pub enabled: bool,
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_millis() as u64)
}

/// Runs slow `f` off the engine's thread; a panic there is an error.
async fn slowly<R: Send + 'static>(
    f: impl FnOnce() -> Result<R, Error> + Send + 'static,
) -> Result<R, Error> {
    blocking(f).await.unwrap_or_else(|error| Err(Error::Device(error.to_string())))
}

/// Where the vault is kept.
fn data_dir() -> Option<PathBuf> {
    let dir = nsh_core::data_dir();
    // Some versions of nsh give a test none: each vault then gets its own.
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let dir = dir.or_else(|| {
        use std::sync::atomic::{AtomicU32, Ordering};
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let all = std::env::temp_dir().join("codecask-test");
        if count == 0 {
            clear_old(&all);
        }
        let dir = all.join(format!("{}-{count}", std::process::id()));
        // Left by an earlier process of the same id.
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).ok().map(|()| dir)
    });
    dir
}

/// Deletes what tests of an hour ago or more left in `dir`; later ones may
/// still be running.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn clear_old(dir: &std::path::Path) {
    const HOUR: std::time::Duration = std::time::Duration::from_secs(3600);
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let changed = entry.metadata().and_then(|about| about.modified());
        let old = changed.is_ok_and(|at| at.elapsed().is_ok_and(|age| age > HOUR));
        if old {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// The accounts of this phone, encrypted: locked until the password or the
/// user's fingerprint or face opens them.
#[class]
pub struct Vault {
    store: Store,
    device: Arc<platform::ThisDevice>,
}

#[class]
impl Vault {
    /// The app's vault, locked. An app makes one.
    pub fn new() -> Result<Self, String> {
        let dir = data_dir().ok_or("this host gives the app no data directory")?;
        Ok(Vault { store: Store::load(&dir), device: Arc::new(platform::ThisDevice::new(&dir)) })
    }

    /// Whether there is a vault, and whether it is open.
    #[getter]
    pub fn state(&self) -> VaultState {
        match self.store.state() {
            State::New => VaultState::New,
            State::Locked => VaultState::Locked,
            State::Unlocked => VaultState::Unlocked,
            State::Damaged => VaultState::Damaged,
        }
    }

    /// Makes the vault with its password, and opens it.
    pub async fn create(this: Instance<Self>, password: String) -> Outcome {
        let password = Zeroizing::new(password);
        let device = this.with(|vault| vault.device.clone());
        let made = slowly(move || {
            let key = crypto::new_key();
            let locked = PasswordKey::make(&*device, &password, &key, false)?;
            Ok((key, locked))
        })
        .await;
        Outcome::of(made.and_then(|(key, locked)| this.with_mut(|vault| vault.store.create(key, locked))))
    }

    /// Opens the vault with its password.
    pub async fn unlock(this: Instance<Self>, password: String) -> Outcome {
        match Self::check(&this, password).await {
            Ok(opened) => Outcome::of(this.with_mut(|vault| {
                vault.store.unlock(opened.key)?;
                opened.moved.map_or(Ok(()), |moved| vault.store.settle(moved))
            })),
            Err(outcome) => outcome,
        }
    }

    /// Opens the vault with the user's fingerprint or face. `"keyLost"`
    /// (the phone's biometrics changed) also turns them off.
    /// The system's prompt says `title`, and `cancel` on its button.
    pub async fn unlock_with_biometrics(this: Instance<Self>, title: String, cancel: String) -> Outcome {
        let Some(sealed) = this.with(|vault| vault.store.biometric_key()) else {
            return Outcome::of_failure(&Failure::KeyLost);
        };
        match platform::biometric_release(sealed, Prompt { title, cancel }).await {
            Ok(key) => Outcome::of(this.with_mut(|vault| vault.store.unlock(key))),
            Err(failure) => {
                if failure == Failure::KeyLost {
                    platform::biometric_forget();
                    let _ = this.with_mut(|vault| vault.store.set_biometric_key(None));
                }
                Outcome::of_failure(&failure)
            }
        }
    }

    /// Forgets the key and the accounts until the next unlock.
    pub fn lock(&mut self) {
        self.store.lock();
    }

    /// Whether the user can unlock with a fingerprint or face, and does.
    pub async fn biometrics(this: Instance<Self>) -> Biometrics {
        let support = match platform::biometric_support().await {
            Support::Ready => "ready",
            Support::NotEnrolled => "notEnrolled",
            Support::Unsupported => "unsupported",
        };
        Biometrics {
            support: support.into(),
            enabled: this.with(|vault| vault.store.biometric_key().is_some()),
        }
    }

    /// Turns unlocking with a fingerprint or face on, after the user shows
    /// one, or off. The vault is open. The system's prompt says `title`, and
    /// `cancel` on its button.
    pub async fn set_biometrics(
        this: Instance<Self>,
        enabled: bool,
        title: String,
        cancel: String,
    ) -> Outcome {
        let key = match this.with(|vault| vault.store.data_key()) {
            Ok(key) => key,
            Err(error) => return Outcome::of(Err(error)),
        };
        if !enabled {
            platform::biometric_forget();
            return Outcome::of(this.with_mut(|vault| vault.store.set_biometric_key(None)));
        }
        match platform::biometric_protect(key, Prompt { title, cancel }).await {
            Ok(sealed) => Outcome::of(this.with_mut(|vault| vault.store.set_biometric_key(Some(&sealed)))),
            Err(failure) => Outcome::of_failure(&failure),
        }
    }

    /// Replaces the password, after checking the one it has.
    pub async fn change_password(this: Instance<Self>, current: String, next: String) -> Outcome {
        let next = Zeroizing::new(next);
        let key = match Self::check(&this, current).await {
            Ok(opened) => opened.key,
            Err(outcome) => return outcome,
        };
        let portable = this.with(|vault| vault.store.portable());
        Self::set_password(&this, next, key, portable).await
    }

    /// Whether the accounts move to a new phone with the system's backup.
    #[getter]
    pub fn portable(&self) -> bool {
        self.store.portable()
    }

    /// Lets the accounts move to a new phone with the system's backup, where
    /// `password`, the one in use, opens them.
    pub async fn make_portable(this: Instance<Self>, password: String) -> Outcome {
        let password = Zeroizing::new(password);
        let key = match Self::check(&this, password.to_string()).await {
            Ok(opened) => opened.key,
            Err(outcome) => return outcome,
        };
        Self::set_password(&this, password, key, true).await
    }

    /// Whether `password` may become this vault's.
    pub fn check_new_password(&self, password: String) -> Outcome {
        let password = Zeroizing::new(password);
        Outcome::of(store::check_new(&password))
    }

    /// Keeps the accounts to this phone: later backups open nowhere else.
    pub fn keep_here(&mut self) -> Outcome {
        Outcome::of(self.store.keep_here())
    }

    /// Deletes the vault, its accounts and its keys. It cannot be undone.
    pub fn erase(&mut self) -> Outcome {
        let erased = self.store.erase();
        if erased.is_ok() {
            use crate::store::Device;
            self.device.forget();
            platform::biometric_forget();
        }
        Outcome::of(erased)
    }

    /// Every account with its code now, in the order they were added; none
    /// while locked.
    pub fn codes(&self) -> Vec<AccountCode> {
        let now = now_ms();
        let accounts = self.store.accounts().unwrap_or_default();
        accounts
            .iter()
            .map(|account| {
                let period = account.period * 1000;
                AccountCode {
                    id: account.id.clone(),
                    issuer: account.issuer.clone(),
                    name: account.name.clone(),
                    code: account.code(now),
                    period: account.period as u32,
                    remaining_ms: (period - now % period) as f64,
                }
            })
            .collect()
    }

    /// Adds the account of a scanned QR code's text.
    pub fn add_scanned(&mut self, text: String) -> Outcome {
        let text = Zeroizing::new(text);
        match otpauth::parse(&text) {
            Ok(account) => Outcome::of(self.store.add(account).map(drop)),
            Err(error) => Outcome::new(match error {
                ScanError::NotOtp => "notOtp",
                ScanError::VendorPush => "vendorPush",
                ScanError::BulkExport => "bulkExport",
                ScanError::CounterBased => "counterBased",
                ScanError::Malformed => "malformed",
            }),
        }
    }

    /// Adds an account typed in: `secret` as the service shows it.
    pub fn add_typed(&mut self, issuer: String, name: String, secret: String) -> Outcome {
        let secret = Zeroizing::new(secret);
        let Some(secret) = decode_secret(&secret) else {
            return Outcome::of(Err(Error::BadSecret));
        };
        let account = NewAccount {
            issuer: clean_label(&issuer),
            name: clean_label(&name),
            secret,
            algorithm: crate::otp::Algorithm::Sha1,
            digits: 6,
            period: 30,
        };
        Outcome::of(self.store.add(account).map(drop))
    }

    /// Changes how an account is called here.
    pub fn rename(&mut self, id: String, issuer: String, name: String) -> Outcome {
        Outcome::of(self.store.rename(&id, &issuer, &name))
    }

    /// Deletes an account. It cannot be undone.
    pub fn remove(&mut self, id: String) -> Outcome {
        Outcome::of(self.store.remove(&id))
    }

    /// Seconds in the background before the app locks (60 while locked).
    #[getter]
    pub fn auto_lock(&self) -> u32 {
        self.store.auto_lock().unwrap_or(60)
    }

    /// Sets the seconds in the background before the app locks.
    pub fn change_auto_lock(&mut self, seconds: u32) -> Outcome {
        Outcome::of(self.store.set_auto_lock(seconds))
    }

    async fn set_password(
        this: &Instance<Self>,
        password: Zeroizing<String>,
        key: Key,
        portable: bool,
    ) -> Outcome {
        let device = this.with(|vault| vault.device.clone());
        let made = slowly(move || PasswordKey::make(&*device, &password, &key, portable)).await;
        Outcome::of(made.and_then(|locked| this.with_mut(|vault| vault.store.set_password(locked))))
    }

    /// The data key `password` opens, counting a wrong one.
    async fn check(this: &Instance<Self>, password: String) -> Result<Opened, Outcome> {
        let password = Zeroizing::new(password);
        let (device, attempt) = this.with(|vault| (vault.device.clone(), vault.store.attempt(now_ms())));
        let attempt: Attempt = attempt.map_err(|error| Outcome::of(Err(error)))?;
        match slowly(move || attempt.run(&*device, &password)).await {
            Ok(opened) => Ok(opened),
            Err(Error::WrongPassword) => {
                let wait = this.with_mut(|vault| vault.store.failed(now_ms()));
                Err(match wait {
                    Ok(wait) => Outcome { code: "wrongPassword".into(), wait_ms: wait as f64 },
                    Err(error) => Outcome::of(Err(error)),
                })
            }
            Err(error) => Err(Outcome::of(Err(error))),
        }
    }
}
