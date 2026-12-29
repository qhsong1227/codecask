//! `authenticator/scanner`: a native component showing the camera, which
//! reads QR codes on the phone. Events: `code { text }` for each new code,
//! `error { message }` when there is no picture. Command: `resume`, to tell
//! the code in view again. Make it only once the camera is allowed
//! (`Phone.cameraAccess`).

#[cfg(target_os = "android")]
pub mod android;
#[cfg(target_os = "ios")]
pub mod ios;

#[cfg(any(target_os = "android", target_os = "ios"))]
pub const NAME: &str = "authenticator/scanner";
