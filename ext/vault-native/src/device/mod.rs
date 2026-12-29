//! What the vault asks of the phone: a key only its keystore holds, a second
//! one behind the user's fingerprint or face, and a screen others cannot
//! record. One implementation per platform, chosen when building.

// A desktop build uses a part of these.
#![cfg_attr(not(any(target_os = "android", target_os = "ios")), allow(dead_code))]

#[cfg(target_os = "android")]
pub(crate) mod android;
#[cfg(target_os = "android")]
pub(crate) use android as platform;

#[cfg(target_os = "ios")]
pub(crate) mod ios;
#[cfg(target_os = "ios")]
pub(crate) use ios as platform;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub(crate) mod desktop;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub(crate) use desktop as platform;

/// Whether the user can unlock with a fingerprint or face.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Support {
    Ready,
    /// The phone can, and the user has set none up.
    NotEnrolled,
    Unsupported,
}

/// Why biometrics gave no key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    Cancelled,
    /// The key is gone: the phone's fingerprints or faces changed.
    KeyLost,
    /// Too many tries; the phone refuses for a while.
    LockedOut,
    Failed(String),
}

impl Failure {
    pub fn code(&self) -> &'static str {
        match self {
            Failure::Cancelled => "cancelled",
            Failure::KeyLost => "keyLost",
            Failure::LockedOut => "lockedOut",
            Failure::Failed(_) => "failed",
        }
    }
}

/// What the system's prompt for a fingerprint or face says.
pub struct Prompt {
    pub title: String,
    /// The button that goes for the password instead.
    pub cancel: String,
}

/// Whether the app may use the camera, after asking the user if needed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraAccess {
    Granted,
    Denied,
    Unavailable,
}
