//! The desktops, for developing and testing the app without a phone. The
//! device's key is a plain file here, so this is **not** a place for real
//! accounts: only the iOS and Android builds are the product.

use std::{fs, path::PathBuf};

use zeroize::Zeroizing;

use super::{CameraAccess, Failure, Prompt, Support};
use crate::{
    crypto::{self, Key},
    store::Device,
};

pub struct ThisDevice {
    path: PathBuf,
}

impl ThisDevice {
    pub fn new(dir: &std::path::Path) -> Self {
        ThisDevice { path: dir.join("development-device.key") }
    }

    fn key(&self) -> Option<Key> {
        let bytes = Zeroizing::new(fs::read(&self.path).ok()?);
        Some(Zeroizing::new(bytes.as_slice().try_into().ok()?))
    }
}

impl Device for ThisDevice {
    fn seal(&self, plain: &[u8]) -> Result<Vec<u8>, String> {
        let key = match self.key() {
            Some(key) => key,
            None => {
                let key = crypto::new_key();
                if let Some(dir) = self.path.parent() {
                    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                }
                fs::write(&self.path, &key[..]).map_err(|e| e.to_string())?;
                key
            }
        };
        Ok(crypto::seal(&key, "device", plain))
    }

    fn open(&self, sealed: &[u8]) -> Result<Zeroizing<Vec<u8>>, String> {
        let key = self.key().ok_or("the device's key is gone")?;
        crypto::open(&key, "device", sealed).ok_or_else(|| "sealed by another key".into())
    }

    fn forget(&self) {
        let _ = fs::remove_file(&self.path);
    }
}

pub async fn biometric_support() -> Support {
    Support::Unsupported
}

pub async fn biometric_protect(_: Key, _: Prompt) -> Result<Vec<u8>, Failure> {
    Err(Failure::Failed("no biometrics on a desktop".into()))
}

pub async fn biometric_release(_: Vec<u8>, _: Prompt) -> Result<Key, Failure> {
    Err(Failure::Failed("no biometrics on a desktop".into()))
}

pub fn biometric_forget() {}

pub async fn protect_screen() {}

pub async fn copy_sensitive(_: String) -> bool {
    false
}

pub async fn camera_access() -> CameraAccess {
    CameraAccess::Unavailable
}
