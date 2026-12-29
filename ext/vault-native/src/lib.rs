//! The app's own Rust: the encrypted vault, one-time codes, and what the
//! phone gives for them (its keystore, biometrics and camera). TSX imports
//! it as `vault-native`.

mod crypto;
mod device;
mod otp;
mod otpauth;
mod scanner;
mod store;
mod vault;

use nsh_core::prelude::*;

use crate::device::{CameraAccess, platform};
pub use crate::vault::Vault;

/// What the app asks of the phone, besides its vault.
#[module]
pub struct Phone;

#[module]
impl Phone {
    /// Keeps the app's screen out of screenshots, recordings and the app
    /// switcher, as far as the platform can. Once, when the app starts.
    pub async fn protect_screen() {
        platform::protect_screen().await;
    }

    /// Copies a one-time code marked as sensitive, so Android 13 and later
    /// do not show it in their own preview. `false` where nothing was copied:
    /// the platform has no such mark, or refused.
    pub async fn copy_sensitive(text: String) -> bool {
        platform::copy_sensitive(text).await
    }

    /// Whether the app may use the camera: `"granted"`, `"denied"` or
    /// `"unavailable"`. Asks the user the first time.
    pub async fn camera_access() -> String {
        match platform::camera_access().await {
            CameraAccess::Granted => "granted",
            CameraAccess::Denied => "denied",
            CameraAccess::Unavailable => "unavailable",
        }
        .into()
    }
}

/// What `App.tsx` imports from `vault-native`.
#[native_module("vault-native")]
fn native(registry: &mut Registry) {
    registry.class::<Vault>().module::<Phone>();
}

#[cfg(target_os = "android")]
#[native_components(android)]
fn components(components: &nsh::Components) {
    components.register(
        scanner::NAME,
        std::rc::Rc::new(|context| Box::new(scanner::android::Scanner::new(context))),
    );
}

#[cfg(target_os = "ios")]
#[native_components(ios)]
fn components(components: &nsh_platform_ios::Components) {
    components
        .register(scanner::NAME, std::rc::Rc::new(|context| Box::new(scanner::ios::Scanner::new(context))));
}
