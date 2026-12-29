//! The vault: accounts encrypted in one file, and the two ways to its key.
//!
//! ```text
//! password ─Argon2id─► key ─┐
//!                           ├─ opens ─► data key ─► accounts
//! device key (hardware) ────┘
//! biometrics ─► device keystore ─► data key
//! ```
//!
//! The accounts are encrypted with a random *data key*. The file holds that
//! key encrypted twice for the password: by the key Argon2id makes of it,
//! then by a key the device's keystore never gives out ([`Device`]). A copy
//! of the file alone is therefore useless off the device, even against a
//! guessed password. Biometrics keep a second copy of the data key in the keystore,
//! released only by a fingerprint or face (`crate::device::biometric`).
//!
//! A user who wants the accounts to move to a new phone with the system's
//! backup turns that on: the file then also holds the data key sealed by the
//! password alone ([`MIN_PASSWORD`]). On the new phone the password
//! opens that copy, and the vault is sealed anew with that phone's key.
//!
//! While the vault is locked neither the data key nor an account is in
//! memory. This module knows no platform and no UI.

use std::{
    fs, io,
    io::Write,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, Zeroizing};

use crate::{
    crypto::{self, Kdf, Key, from_base64, to_base64},
    otp::{self, Algorithm},
    otpauth::{NewAccount, clean_label},
};

/// Shortest password accepted, in characters. It also takes an upper-case
/// and a lower-case letter, a digit and a special character. Long enough for
/// a backup, where the password stands alone, without the device's key.
pub const MIN_PASSWORD: usize = 10;

/// Wrong passwords before the vault makes the user wait.
const FREE_ATTEMPTS: u32 = 5;

const DATA: &str = "authenticator/data/1";
const DATA_KEY: &str = "authenticator/data-key/1";
const RECOVERY_KEY: &str = "authenticator/recovery-key/1";

/// The device's own encryption, with a key that never leaves its keystore.
pub trait Device: Send + Sync {
    /// Encrypts `plain` with the device's key, making the key if needed.
    fn seal(&self, plain: &[u8]) -> Result<Vec<u8>, String>;
    /// Opens what [`Self::seal`] made on this device.
    fn open(&self, sealed: &[u8]) -> Result<Zeroizing<Vec<u8>>, String>;
    /// Deletes the device's key: what it sealed is lost.
    fn forget(&self);
}

/// What went wrong. [`Error::code`] is what TSX tells the user from.
#[derive(Debug, PartialEq)]
pub enum Error {
    Locked,
    AlreadyCreated,
    NotCreated,
    WeakPassword,
    WrongPassword,
    /// Too many wrong passwords: the milliseconds to wait.
    Wait(u64),
    Duplicate,
    NoSuchAccount,
    BadSecret,
    /// The device's keystore refused, or its key is gone.
    Device(String),
    /// The file cannot be read as a vault.
    Damaged,
    Disk(String),
}

impl Error {
    pub fn code(&self) -> &'static str {
        match self {
            Error::Locked => "locked",
            Error::AlreadyCreated => "alreadyCreated",
            Error::NotCreated => "notCreated",
            Error::WeakPassword => "weakPassword",
            Error::WrongPassword => "wrongPassword",
            Error::Wait(_) => "wait",
            Error::Duplicate => "duplicate",
            Error::NoSuchAccount => "noSuchAccount",
            Error::BadSecret => "badSecret",
            Error::Device(_) => "device",
            Error::Damaged => "damaged",
            Error::Disk(_) => "disk",
        }
    }
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Error::Disk(error.to_string())
    }
}

/// One account. Its secret is Base64 in the encrypted JSON.
#[derive(Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub issuer: String,
    pub name: String,
    secret: String,
    algorithm: Algorithm,
    pub digits: u32,
    pub period: u64,
}

impl Drop for Account {
    fn drop(&mut self) {
        self.secret.zeroize();
    }
}

impl Account {
    /// The code at `now_ms`.
    pub fn code(&self, now_ms: u64) -> String {
        let secret = Zeroizing::new(from_base64(&self.secret).unwrap_or_default());
        otp::totp(&secret, self.algorithm, self.digits, self.period, now_ms / 1000)
    }
}

/// What the encrypted part holds.
#[derive(Clone, Serialize, Deserialize)]
struct Contents {
    accounts: Vec<Account>,
    /// Seconds in the background before the app locks.
    auto_lock: u32,
}

/// The file.
#[derive(Clone, Serialize, Deserialize)]
struct File {
    version: u32,
    kdf: Kdf,
    /// The data key: sealed by the password's key, then by the device's.
    password_key: String,
    /// The data key sealed by the password's key alone, when the vault may
    /// move to another device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    recovery_key: Option<String>,
    /// What the platform needs to give the data key for biometrics.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    biometric_key: Option<String>,
    data: String,
    #[serde(default)]
    failures: u32,
    /// When the last wrong password was, in milliseconds since the epoch.
    #[serde(default)]
    failed_at: u64,
}

struct Open {
    key: Key,
    contents: Contents,
}

/// Whether there is a vault, and whether it is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    New,
    Locked,
    Unlocked,
    /// The file is there and is no vault this version reads.
    Damaged,
}

/// A password checked off the engine's thread ([`Store::attempt`]).
pub struct Attempt {
    kdf: Kdf,
    password_key: String,
    recovery_key: Option<String>,
}

/// What the right password opens.
pub struct Opened {
    pub key: Key,
    /// The vault came from another device: its key locked with this one's,
    /// for [`Store::settle`].
    pub moved: Option<PasswordKey>,
}

impl Attempt {
    /// The data key, when `password` is right. Slow on purpose.
    pub fn run(&self, device: &dyn Device, password: &str) -> Result<Opened, Error> {
        let sealed = from_base64(&self.password_key).ok_or(Error::Damaged)?;
        let (context, inner, moved) = match (device.open(&sealed), &self.recovery_key) {
            (Ok(inner), _) => (DATA_KEY, inner, false),
            (Err(_), Some(recovery)) => {
                let inner = from_base64(recovery).ok_or(Error::Damaged)?;
                (RECOVERY_KEY, Zeroizing::new(inner), true)
            }
            (Err(error), None) => return Err(Error::Device(error)),
        };
        let key = self.kdf.derive(password).ok_or(Error::Damaged)?;
        let opened = crypto::open(&key, context, &inner).ok_or(Error::WrongPassword)?;
        let mut data_key = Zeroizing::new([0; 32]);
        if opened.len() != data_key.len() {
            return Err(Error::Damaged);
        }
        data_key.copy_from_slice(&opened);
        let moved = if moved { Some(PasswordKey::lock(device, password, &data_key, true)?) } else { None };
        Ok(Opened { key: data_key, moved })
    }
}

/// A data key locked with a password, made off the engine's thread.
pub struct PasswordKey {
    kdf: Kdf,
    sealed: String,
    recovery: Option<String>,
}

impl PasswordKey {
    /// Locks `data_key` with a `password` the user chose and the device, and,
    /// when the vault is `portable`, with the password alone. Slow on purpose.
    pub fn make(device: &dyn Device, password: &str, data_key: &Key, portable: bool) -> Result<Self, Error> {
        check_new(password)?;
        Self::lock(device, password, data_key, portable)
    }

    fn lock(device: &dyn Device, password: &str, data_key: &Key, portable: bool) -> Result<Self, Error> {
        let kdf = Kdf::new();
        let key = kdf.derive(password).ok_or(Error::Damaged)?;
        let inner = crypto::seal(&key, DATA_KEY, &data_key[..]);
        let sealed = device.seal(&inner).map_err(Error::Device)?;
        let recovery = portable.then(|| to_base64(&crypto::seal(&key, RECOVERY_KEY, &data_key[..])));
        Ok(PasswordKey { kdf, sealed: to_base64(&sealed), recovery })
    }
}

/// Whether a password may protect a vault: one rule wherever it is chosen.
pub fn check_new(password: &str) -> Result<(), Error> {
    if strong(password) { Ok(()) } else { Err(Error::WeakPassword) }
}

/// Whether a new password is long and mixed enough.
fn strong(password: &str) -> bool {
    let special = |c: char| !c.is_alphanumeric() && !c.is_whitespace() && !c.is_control();
    password.chars().count() >= MIN_PASSWORD
        && password.contains(char::is_uppercase)
        && password.contains(char::is_lowercase)
        && password.contains(|c: char| c.is_ascii_digit())
        && password.contains(special)
}

/// The vault of one app.
pub struct Store {
    path: PathBuf,
    file: Result<Option<File>, Error>,
    open: Option<Open>,
}

impl Store {
    /// The vault in `dir`, locked, or a new one.
    pub fn load(dir: &Path) -> Self {
        let path = dir.join("vault.json");
        let file = match fs::read(&path) {
            Ok(bytes) => match serde_json::from_slice::<File>(&bytes) {
                Ok(file) if file.version == 1 => Ok(Some(file)),
                _ => Err(Error::Damaged),
            },
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            // Not "new": a vault that cannot be read must not be replaced.
            Err(error) => Err(error.into()),
        };
        Store { path, file, open: None }
    }

    pub fn state(&self) -> State {
        match &self.file {
            _ if self.open.is_some() => State::Unlocked,
            Ok(None) => State::New,
            Ok(Some(_)) => State::Locked,
            Err(_) => State::Damaged,
        }
    }

    fn file(&self) -> Result<&File, Error> {
        match &self.file {
            Ok(Some(file)) => Ok(file),
            Ok(None) => Err(Error::NotCreated),
            Err(_) => Err(Error::Damaged),
        }
    }

    /// Writes `file` so that a crash leaves the old one or the new one.
    fn write(&mut self, file: File) -> Result<(), Error> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let next = self.path.with_extension("json.new");
        let mut out = fs::File::create(&next)?;
        out.write_all(&serde_json::to_vec(&file).expect("a vault is plain JSON"))?;
        out.sync_all()?;
        fs::rename(&next, &self.path)?;
        // The new name must last too. Where a directory cannot be synced, the
        // worst case is the old file after a power cut.
        if let Some(dir) = self.path.parent() {
            let _ = fs::File::open(dir).and_then(|dir| dir.sync_all());
        }
        self.file = Ok(Some(file));
        Ok(())
    }

    /// Makes the vault, open and empty.
    pub fn create(&mut self, data_key: Key, password: PasswordKey) -> Result<(), Error> {
        match self.state() {
            State::New => {}
            State::Damaged => return Err(Error::Damaged),
            _ => return Err(Error::AlreadyCreated),
        }
        let contents = Contents { accounts: Vec::new(), auto_lock: 60 };
        self.write(File {
            version: 1,
            kdf: password.kdf,
            password_key: password.sealed,
            recovery_key: password.recovery,
            biometric_key: None,
            data: encrypt(&data_key, &contents),
            failures: 0,
            failed_at: 0,
        })?;
        self.open = Some(Open { key: data_key, contents });
        Ok(())
    }

    /// Starts checking a password, unless the user has to wait.
    pub fn attempt(&self, now_ms: u64) -> Result<Attempt, Error> {
        match self.wait_ms(now_ms) {
            0 => {}
            wait => return Err(Error::Wait(wait)),
        }
        let file = self.file()?;
        Ok(Attempt {
            kdf: file.kdf.clone(),
            password_key: file.password_key.clone(),
            recovery_key: file.recovery_key.clone(),
        })
    }

    /// Milliseconds before another password may be tried.
    pub fn wait_ms(&self, now_ms: u64) -> u64 {
        let Ok(file) = self.file() else { return 0 };
        if file.failures < FREE_ATTEMPTS {
            return 0;
        }
        // 30 s, 1 min, 2 min ... 32 min, then an hour.
        let wait = (30_000_u64 << (file.failures - FREE_ATTEMPTS).min(7)).min(3_600_000);
        // A clock set back to before the failure waits in full.
        match now_ms.checked_sub(file.failed_at) {
            Some(passed) => wait.saturating_sub(passed),
            None => wait,
        }
    }

    /// Counts a wrong password; the milliseconds to wait now.
    pub fn failed(&mut self, now_ms: u64) -> Result<u64, Error> {
        let mut file = self.file()?.clone();
        file.failures = file.failures.saturating_add(1);
        file.failed_at = now_ms;
        self.write(file)?;
        Ok(self.wait_ms(now_ms))
    }

    /// Opens the vault with its data key.
    pub fn unlock(&mut self, data_key: Key) -> Result<(), Error> {
        let file = self.file()?;
        let sealed = from_base64(&file.data).ok_or(Error::Damaged)?;
        let plain = crypto::open(&data_key, DATA, &sealed).ok_or(Error::Damaged)?;
        let contents = serde_json::from_slice(&plain).map_err(|_| Error::Damaged)?;
        if file.failures > 0 {
            let mut file = file.clone();
            file.failures = 0;
            file.failed_at = 0;
            self.write(file)?;
        }
        self.open = Some(Open { key: data_key, contents });
        Ok(())
    }

    /// Forgets the data key and the accounts.
    pub fn lock(&mut self) {
        self.open = None;
    }

    /// The data key of the open vault, to lock it another way.
    pub fn data_key(&self) -> Result<Key, Error> {
        self.open.as_ref().map(|open| open.key.clone()).ok_or(Error::Locked)
    }

    /// Replaces the password. The caller checked the old one, so the wrong
    /// ones before it no longer count.
    pub fn set_password(&mut self, password: PasswordKey) -> Result<(), Error> {
        let file = self.with_password(password)?;
        self.write(file)
    }

    /// The file as it is with another password.
    fn with_password(&self, password: PasswordKey) -> Result<File, Error> {
        self.data_key()?;
        Ok(File {
            kdf: password.kdf,
            password_key: password.sealed,
            recovery_key: password.recovery,
            failures: 0,
            failed_at: 0,
            ..self.file()?.clone()
        })
    }

    /// Makes a vault that came from another device this one's. The other
    /// device's biometrics open nothing here.
    pub fn settle(&mut self, password: PasswordKey) -> Result<(), Error> {
        let file = File { biometric_key: None, ..self.with_password(password)? };
        self.write(file)
    }

    /// Whether the vault opens on another device, restored from a backup.
    pub fn portable(&self) -> bool {
        self.file().is_ok_and(|file| file.recovery_key.is_some())
    }

    /// Keeps the vault to this device: later backups open nowhere else.
    pub fn keep_here(&mut self) -> Result<(), Error> {
        self.data_key()?;
        let mut file = self.file()?.clone();
        file.recovery_key = None;
        self.write(file)
    }

    /// What the platform kept for biometrics, when they are on.
    pub fn biometric_key(&self) -> Option<Vec<u8>> {
        from_base64(self.file().ok()?.biometric_key.as_deref()?)
    }

    /// Turns biometrics on with what the platform needs, or off.
    pub fn set_biometric_key(&mut self, key: Option<&[u8]>) -> Result<(), Error> {
        let mut file = self.file()?.clone();
        file.biometric_key = key.map(to_base64);
        self.write(file)
    }

    /// Deletes the vault and everything in it.
    pub fn erase(&mut self) -> Result<(), Error> {
        self.open = None;
        match fs::remove_file(&self.path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
        let _ = fs::remove_file(self.path.with_extension("json.new"));
        self.file = Ok(None);
        Ok(())
    }

    pub fn accounts(&self) -> Result<&[Account], Error> {
        self.open.as_ref().map(|open| &open.contents.accounts[..]).ok_or(Error::Locked)
    }

    pub fn auto_lock(&self) -> Result<u32, Error> {
        self.open.as_ref().map(|open| open.contents.auto_lock).ok_or(Error::Locked)
    }

    pub fn set_auto_lock(&mut self, seconds: u32) -> Result<(), Error> {
        self.change(|contents| {
            contents.auto_lock = seconds;
            Ok(())
        })
    }

    /// Adds an account; its id.
    pub fn add(&mut self, new: NewAccount) -> Result<String, Error> {
        let secret = to_base64(&new.secret);
        let id: String = crypto::random::<8>().iter().map(|b| format!("{b:02x}")).collect();
        let account = Account {
            id: id.clone(),
            issuer: new.issuer,
            name: new.name,
            secret,
            algorithm: new.algorithm,
            digits: new.digits,
            period: new.period,
        };
        self.change(|contents| {
            let same = |a: &Account| {
                a.secret == account.secret && a.issuer == account.issuer && a.name == account.name
            };
            if contents.accounts.iter().any(same) {
                return Err(Error::Duplicate);
            }
            contents.accounts.push(account);
            Ok(())
        })?;
        Ok(id)
    }

    pub fn rename(&mut self, id: &str, issuer: &str, name: &str) -> Result<(), Error> {
        self.change(|contents| {
            let account =
                contents.accounts.iter_mut().find(|account| account.id == id).ok_or(Error::NoSuchAccount)?;
            account.issuer = clean_label(issuer);
            account.name = clean_label(name);
            Ok(())
        })
    }

    pub fn remove(&mut self, id: &str) -> Result<(), Error> {
        self.change(|contents| {
            let before = contents.accounts.len();
            contents.accounts.retain(|account| account.id != id);
            (contents.accounts.len() < before).then_some(()).ok_or(Error::NoSuchAccount)
        })
    }

    /// Changes the contents and saves them; on any error nothing changed.
    fn change(&mut self, f: impl FnOnce(&mut Contents) -> Result<(), Error>) -> Result<(), Error> {
        let open = self.open.as_ref().ok_or(Error::Locked)?;
        let mut contents = open.contents.clone();
        f(&mut contents)?;
        let mut file = self.file()?.clone();
        file.data = encrypt(&open.key, &contents);
        self.write(file)?;
        if let Some(open) = &mut self.open {
            open.contents = contents;
        }
        Ok(())
    }
}

fn encrypt(key: &Key, contents: &Contents) -> String {
    let plain = Zeroizing::new(serde_json::to_vec(contents).expect("the contents are plain JSON"));
    to_base64(&crypto::seal(key, DATA, &plain))
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::otpauth;

    /// A device whose key can be lost, as a phone's when it is replaced.
    struct FakeDevice(Mutex<Key>);

    impl FakeDevice {
        fn new() -> Self {
            FakeDevice(Mutex::new(crypto::new_key()))
        }
    }

    impl Device for FakeDevice {
        fn seal(&self, plain: &[u8]) -> Result<Vec<u8>, String> {
            Ok(crypto::seal(&self.0.lock().unwrap(), "device", plain))
        }
        fn open(&self, sealed: &[u8]) -> Result<Zeroizing<Vec<u8>>, String> {
            crypto::open(&self.0.lock().unwrap(), "device", sealed).ok_or_else(|| "no key".into())
        }
        fn forget(&self) {
            *self.0.lock().unwrap() = crypto::new_key();
        }
    }

    /// A directory of the test's own, deleted when dropped.
    struct Dir(PathBuf);

    impl Dir {
        fn new() -> Self {
            Dir(std::env::temp_dir()
                .join(format!("vault-{}", to_base64(&crypto::random::<9>()).replace('/', "_"))))
        }
        fn text(&self) -> String {
            fs::read_to_string(self.0.join("vault.json")).unwrap()
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const PASSWORD: &str = "Correct-Horse-1";
    const URI: &str = "otpauth://totp/GitHub:dana?secret=JBSWY3DPEHPK3PXP";

    fn created(dir: &Dir, device: &dyn Device) -> Store {
        let mut store = Store::load(&dir.0);
        assert_eq!(store.state(), State::New);
        let key = crypto::new_key();
        let password = PasswordKey::make(device, PASSWORD, &key, false).unwrap();
        store.create(key, password).unwrap();
        store
    }

    fn unlock(store: &mut Store, device: &dyn Device, password: &str) -> Result<(), Error> {
        let opened = store.attempt(0)?.run(device, password)?;
        store.unlock(opened.key)?;
        opened.moved.map_or(Ok(()), |moved| store.settle(moved))
    }

    #[test]
    fn accounts_survive_a_restart_behind_the_password() {
        let (dir, device) = (Dir::new(), FakeDevice::new());
        let mut store = created(&dir, &device);
        store.add(otpauth::parse(URI).unwrap()).unwrap();
        let code = store.accounts().unwrap()[0].code(59_000);

        let mut store = Store::load(&dir.0);
        assert_eq!(store.state(), State::Locked);
        assert_eq!(store.accounts().err(), Some(Error::Locked));
        assert_eq!(unlock(&mut store, &device, "wrong horse"), Err(Error::WrongPassword));
        assert_eq!(store.state(), State::Locked);
        unlock(&mut store, &device, PASSWORD).unwrap();
        assert_eq!(store.accounts().unwrap()[0].name, "dana");
        assert_eq!(store.accounts().unwrap()[0].code(59_000), code);

        store.lock();
        assert_eq!(store.state(), State::Locked);
        assert!(store.accounts().is_err() && store.data_key().is_err());
    }

    #[test]
    fn the_file_shows_nothing_of_the_accounts() {
        let (dir, device) = (Dir::new(), FakeDevice::new());
        let mut store = created(&dir, &device);
        store.add(otpauth::parse(URI).unwrap()).unwrap();
        let text = dir.text();
        let secret = to_base64(b"Hello!\xde\xad\xbe\xef");
        for leak in ["GitHub", "dana", "JBSWY3DPEHPK3PXP", secret.as_str(), PASSWORD] {
            assert!(!text.contains(leak), "{leak} is in the file");
        }
    }

    #[test]
    fn a_copied_file_does_not_open_on_another_device() {
        let (dir, device) = (Dir::new(), FakeDevice::new());
        created(&dir, &device);
        let mut copy = Store::load(&dir.0);
        let other = FakeDevice::new();
        assert!(matches!(unlock(&mut copy, &other, PASSWORD), Err(Error::Device(_))));
    }

    #[test]
    fn wrong_passwords_make_the_user_wait_longer() {
        let (dir, device) = (Dir::new(), FakeDevice::new());
        let mut store = created(&dir, &device);
        store.lock();
        for _ in 0..4 {
            assert_eq!(store.failed(1_000_000), Ok(0));
        }
        assert_eq!(store.failed(1_000_000), Ok(30_000));
        assert!(matches!(store.attempt(1_010_000), Err(Error::Wait(20_000))));
        // A restart, or a clock set back, changes nothing.
        let mut store = Store::load(&dir.0);
        assert_eq!(store.wait_ms(1_010_000), 20_000);
        assert_eq!(store.wait_ms(5), 30_000);
        assert!(store.attempt(1_030_000).is_ok());
        assert_eq!(store.failed(1_030_000), Ok(60_000));
        for _ in 0..40 {
            store.failed(2_000_000).unwrap();
        }
        assert_eq!(store.wait_ms(2_000_000), 3_600_000);
        // The right password starts over.
        let key = store.attempt(6_000_000).unwrap().run(&device, PASSWORD).unwrap().key;
        store.unlock(key).unwrap();
        assert_eq!(store.failed(6_000_000), Ok(0));
    }

    #[test]
    fn a_new_password_replaces_the_old() {
        let (dir, device) = (Dir::new(), FakeDevice::new());
        let mut store = created(&dir, &device);
        store.add(otpauth::parse(URI).unwrap()).unwrap();
        assert!(matches!(
            PasswordKey::make(&device, "12345", &store.data_key().unwrap(), false),
            Err(Error::WeakPassword)
        ));
        let next = PasswordKey::make(&device, "Battery-Staple-2", &store.data_key().unwrap(), false).unwrap();
        store.set_password(next).unwrap();
        store.lock();
        assert_eq!(unlock(&mut store, &device, PASSWORD), Err(Error::WrongPassword));
        unlock(&mut store, &device, "Battery-Staple-2").unwrap();
        assert_eq!(store.accounts().unwrap().len(), 1);
    }

    #[test]
    fn accounts_are_renamed_removed_and_never_doubled() {
        let (dir, device) = (Dir::new(), FakeDevice::new());
        let mut store = created(&dir, &device);
        let id = store.add(otpauth::parse(URI).unwrap()).unwrap();
        assert_eq!(store.add(otpauth::parse(URI).unwrap()), Err(Error::Duplicate));
        store.rename(&id, " Work\n", "dana@example.com").unwrap();
        assert_eq!(store.accounts().unwrap()[0].issuer, "Work");
        assert_eq!(store.rename("nope", "a", "b"), Err(Error::NoSuchAccount));
        store.remove(&id).unwrap();
        assert_eq!(store.remove(&id), Err(Error::NoSuchAccount));
        assert!(store.accounts().unwrap().is_empty());
        let mut store = Store::load(&dir.0);
        unlock(&mut store, &device, PASSWORD).unwrap();
        assert!(store.accounts().unwrap().is_empty());
    }

    #[test]
    fn a_damaged_file_is_kept_until_erased() {
        let (dir, device) = (Dir::new(), FakeDevice::new());
        created(&dir, &device);
        fs::write(dir.0.join("vault.json"), "{").unwrap();
        let mut store = Store::load(&dir.0);
        assert_eq!(store.state(), State::Damaged);
        let key = crypto::new_key();
        let password = PasswordKey::make(&device, PASSWORD, &key, false).unwrap();
        assert_eq!(store.create(key, password), Err(Error::Damaged));
        store.erase().unwrap();
        assert_eq!(store.state(), State::New);
        assert!(!dir.0.join("vault.json").exists());
    }

    #[test]
    fn biometrics_are_turned_on_and_off() {
        let (dir, device) = (Dir::new(), FakeDevice::new());
        let mut store = created(&dir, &device);
        assert_eq!(store.biometric_key(), None);
        store.set_biometric_key(Some(b"blob")).unwrap();
        assert_eq!(Store::load(&dir.0).biometric_key().as_deref(), Some(&b"blob"[..]));
        store.set_biometric_key(None).unwrap();
        assert_eq!(Store::load(&dir.0).biometric_key(), None);
    }

    #[test]
    fn a_portable_vault_opens_on_another_device_with_the_password() {
        let (dir, old, new) = (Dir::new(), FakeDevice::new(), FakeDevice::new());
        let mut store = created(&dir, &old);
        store.add(otpauth::parse(URI).unwrap()).unwrap();
        store.set_biometric_key(Some(b"old phone")).unwrap();
        let key = store.data_key().unwrap();
        assert!(!store.portable());
        store.set_password(PasswordKey::make(&old, PASSWORD, &key, true).unwrap()).unwrap();
        assert!(store.portable());

        let mut store = Store::load(&dir.0);
        assert_eq!(unlock(&mut store, &new, "wrong password"), Err(Error::WrongPassword));
        unlock(&mut store, &new, PASSWORD).unwrap();
        assert_eq!(store.accounts().unwrap().len(), 1);
        assert_eq!(store.biometric_key(), None);

        // Now it is the new device's, and still portable.
        let mut store = Store::load(&dir.0);
        assert!(store.attempt(0).unwrap().run(&new, PASSWORD).unwrap().moved.is_none());
        unlock(&mut store, &new, PASSWORD).unwrap();
        assert!(store.portable());

        // Kept here again, it opens nowhere else.
        store.keep_here().unwrap();
        let mut store = Store::load(&dir.0);
        assert!(matches!(unlock(&mut store, &old, PASSWORD), Err(Error::Device(_))));
        unlock(&mut store, &new, PASSWORD).unwrap();
    }

    #[test]
    fn a_new_password_mixes_letters_digits_and_special_characters() {
        for weak in [
            "Abcdefg-1",
            "abcdefgh-1",
            "ABCDEFGH-1",
            "Abcdefghi-",
            "Abcdefghi1",
            "Abcdefgh 1",
            "密码Abcdefgh1",
        ] {
            assert!(!strong(weak), "{weak}");
        }
        for fine in ["Abcdefgh-1", "1_aaaaaaaA", "Ab1！Ab1Ab1"] {
            assert!(strong(fine), "{fine}");
        }
    }

    #[test]
    fn a_new_password_ends_the_count_of_wrong_ones() {
        let (dir, device) = (Dir::new(), FakeDevice::new());
        let mut store = created(&dir, &device);
        store.failed(1).unwrap();
        let key = store.data_key().unwrap();
        store.set_password(PasswordKey::make(&device, PASSWORD, &key, false).unwrap()).unwrap();
        for _ in 1..FREE_ATTEMPTS {
            assert_eq!(store.failed(2).unwrap(), 0);
        }
        assert!(store.failed(2).unwrap() > 0);
    }
}
