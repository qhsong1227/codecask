//! iOS: keys in the Keychain that never leave this device, one of them
//! behind Face ID or Touch ID, and a cover over the app while it is not
//! active.

use std::cell::RefCell;

use block2::RcBlock;
use nsh_core::prelude::*;
use objc2::{MainThreadMarker, MainThreadOnly, rc::Retained, runtime::Bool};
use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeVideo};
use objc2_core_foundation::{
    CFBoolean, CFData, CFDictionary, CFMutableDictionary, CFRetained, CFString, CFType,
};
use objc2_foundation::{NSNotification, NSNotificationCenter, NSString};
use objc2_local_authentication::{LAContext, LAError, LAPolicy};
use objc2_security::{
    SecAccessControl, SecAccessControlCreateFlags, SecItemAdd, SecItemCopyMatching, SecItemDelete,
    errSecAuthFailed, errSecItemNotFound, errSecSuccess, errSecUserCanceled, kSecAttrAccessControl,
    kSecAttrAccessible, kSecAttrAccessibleWhenPasscodeSetThisDeviceOnly,
    kSecAttrAccessibleWhenUnlockedThisDeviceOnly, kSecAttrAccount, kSecAttrService, kSecClass,
    kSecClassGenericPassword, kSecReturnData, kSecUseAuthenticationContext, kSecValueData,
};
use objc2_ui_kit::{
    UIApplicationDidBecomeActiveNotification, UIApplicationWillResignActiveNotification, UIBlurEffect,
    UIBlurEffectStyle, UIView, UIViewAutoresizing, UIVisualEffectView,
};
use tokio::sync::oneshot;
use zeroize::Zeroizing;

use super::{CameraAccess, Failure, Prompt, Support};
use crate::{
    crypto::{self, Key},
    store::Device,
};

const SERVICE: &str = "authenticator";
const DEVICE: &str = "device-key";
const BIOMETRIC: &str = "biometric-key";

/// A Keychain query for the item `account` of the app.
fn query(account: &str) -> CFRetained<CFMutableDictionary<CFString, CFType>> {
    let query = CFMutableDictionary::<CFString, CFType>::empty();
    // SAFETY: the Security framework's constants, there on every iOS.
    unsafe {
        query.set(kSecClass, kSecClassGenericPassword);
    }
    // SAFETY: as above.
    unsafe {
        query.set(kSecAttrService, &CFString::from_str(SERVICE));
        query.set(kSecAttrAccount, &CFString::from_str(account));
    }
    query
}

fn opaque(query: &CFMutableDictionary<CFString, CFType>) -> &CFDictionary {
    query.as_opaque()
}

fn delete(account: &str) {
    // SAFETY: a valid query.
    unsafe { SecItemDelete(opaque(&query(account))) };
}

/// Reads the item's bytes, or the Keychain's status. With an item behind
/// biometrics this shows the prompt and waits: never on the main thread.
fn read(account: &str, context: Option<&LAContext>) -> Result<Zeroizing<Vec<u8>>, i32> {
    let query = query(account);
    // SAFETY: the constants as above; an `LAContext` is an object the
    // Keychain takes for this key.
    unsafe {
        query.set(kSecReturnData, CFBoolean::new(true));
        if let Some(context) = context {
            let context: &CFType = &*std::ptr::from_ref(context).cast::<CFType>();
            query.set(kSecUseAuthenticationContext, context);
        }
    }
    let mut found: *const CFType = std::ptr::null();
    // SAFETY: a valid query, and a place for its one result.
    let status = unsafe { SecItemCopyMatching(opaque(&query), &mut found) };
    if status != errSecSuccess {
        return Err(status);
    }
    let found = std::ptr::NonNull::new(found.cast_mut()).ok_or(errSecItemNotFound)?;
    // SAFETY: the Keychain gave a retained object.
    let found = unsafe { CFRetained::from_raw(found) };
    let data = found.downcast::<CFData>().map_err(|_| errSecItemNotFound)?;
    Ok(Zeroizing::new(data.to_vec()))
}

fn key_of(bytes: &[u8]) -> Option<Key> {
    Some(Zeroizing::new(bytes.try_into().ok()?))
}

/// The Keychain's key of this device. Only while it is unlocked, and in no
/// backup another device could restore.
pub struct ThisDevice;

impl ThisDevice {
    pub fn new(_: &std::path::Path) -> Self {
        ThisDevice
    }
}

impl Device for ThisDevice {
    fn seal(&self, plain: &[u8]) -> Result<Vec<u8>, String> {
        let key = match read(DEVICE, None) {
            Ok(bytes) => key_of(&bytes).ok_or("the device's key is damaged")?,
            Err(status) if status == errSecItemNotFound => {
                let key = crypto::new_key();
                let item = query(DEVICE);
                // SAFETY: the Security framework's constants.
                unsafe {
                    item.set(kSecValueData, &CFData::from_bytes(&key[..]));
                    item.set(kSecAttrAccessible, kSecAttrAccessibleWhenUnlockedThisDeviceOnly);
                }
                // SAFETY: a valid item; its result is not asked for.
                let status = unsafe { SecItemAdd(opaque(&item), std::ptr::null_mut()) };
                if status != errSecSuccess {
                    return Err(format!("the Keychain refused the device's key: {status}"));
                }
                key
            }
            Err(status) => return Err(format!("the Keychain refused: {status}")),
        };
        Ok(crypto::seal(&key, "device", plain))
    }

    fn open(&self, sealed: &[u8]) -> Result<Zeroizing<Vec<u8>>, String> {
        let bytes = read(DEVICE, None).map_err(|status| format!("the Keychain refused: {status}"))?;
        let key = key_of(&bytes).ok_or("the device's key is damaged")?;
        crypto::open(&key, "device", sealed).ok_or_else(|| "sealed by another key".into())
    }

    fn forget(&self) {
        delete(DEVICE);
    }
}

pub async fn biometric_support() -> Support {
    // SAFETY: LocalAuthentication's documented call, from any thread.
    let answer = unsafe {
        LAContext::new().canEvaluatePolicy_error(LAPolicy::DeviceOwnerAuthenticationWithBiometrics)
    };
    match answer {
        Ok(()) => Support::Ready,
        Err(error) if error.code() == LAError::BiometryNotEnrolled.0 => Support::NotEnrolled,
        // Locked out for now: still a phone with biometrics.
        Err(error) if error.code() == LAError::BiometryLockout.0 => Support::Ready,
        Err(_) => Support::Unsupported,
    }
}

/// Puts the key in the Keychain behind the biometrics enrolled now, then
/// reads it back, so the user sees the prompt (and allows Face ID) while
/// turning it on. The vault keeps only a marker.
pub async fn biometric_protect(key: Key, prompt: Prompt) -> Result<Vec<u8>, Failure> {
    let kept = blocking(move || {
        delete(BIOMETRIC);
        // SAFETY: the Security framework's constants; no error is asked for.
        let access = unsafe {
            SecAccessControl::with_flags(
                None,
                kSecAttrAccessibleWhenPasscodeSetThisDeviceOnly,
                SecAccessControlCreateFlags::BiometryCurrentSet,
                std::ptr::null_mut(),
            )
        }
        .ok_or("no access control")?;
        let item = query(BIOMETRIC);
        // SAFETY: as above.
        unsafe {
            item.set(kSecValueData, &CFData::from_bytes(&key[..]));
            item.set(kSecAttrAccessControl, &access);
        }
        // SAFETY: a valid item; its result is not asked for.
        match unsafe { SecItemAdd(opaque(&item), std::ptr::null_mut()) } {
            status if status == errSecSuccess => Ok(()),
            status => Err(format!("the Keychain refused the key: {status}")),
        }
    })
    .await
    .unwrap_or_else(|error| Err(error.to_string()));
    kept.map_err(Failure::Failed)?;
    if let Err(failure) = biometric_release(Vec::new(), prompt).await {
        delete(BIOMETRIC);
        return Err(failure);
    }
    Ok(b"keychain".to_vec())
}

pub async fn biometric_release(_: Vec<u8>, prompt: Prompt) -> Result<Key, Failure> {
    let read = blocking(move || {
        // SAFETY: LocalAuthentication's documented calls, from any thread.
        let context = unsafe {
            let context = LAContext::new();
            context.setLocalizedReason(&NSString::from_str(&prompt.title));
            context.setLocalizedFallbackTitle(Some(&NSString::from_str("")));
            context.setLocalizedCancelTitle(Some(&NSString::from_str(&prompt.cancel)));
            context
        };
        read(BIOMETRIC, Some(&context))
    })
    .await
    .map_err(|error| Failure::Failed(error.to_string()))?;
    match read {
        Ok(bytes) => key_of(&bytes).ok_or(Failure::KeyLost),
        Err(status) if status == errSecUserCanceled => Err(Failure::Cancelled),
        // Gone with the biometrics it was made for.
        Err(status) if status == errSecItemNotFound => Err(Failure::KeyLost),
        Err(status) if status == errSecAuthFailed => Err(Failure::LockedOut),
        Err(status) => Err(Failure::Failed(format!("the Keychain refused: {status}"))),
    }
}

pub fn biometric_forget() {
    delete(BIOMETRIC);
}

thread_local! {
    /// The covers shown, one per window. Main thread.
    static COVERS: RefCell<Vec<Retained<UIView>>> = const { RefCell::new(Vec::new()) };
}

/// iOS has no such mark, and shows no preview of what was copied.
pub async fn copy_sensitive(_: String) -> bool {
    false
}

/// Covers the app before iOS takes its picture for the app switcher.
/// (iOS lets no app refuse a screenshot.)
pub async fn protect_screen() {
    let watched = run_on_main_thread(|| {
        let mtm = MainThreadMarker::new()?;
        // The app has one window: the one its surface is in.
        let window = nsh_platform_ios::presenting_controller(mtm)?.viewIfLoaded()?.window()?;
        let cover = RcBlock::new(move |_: std::ptr::NonNull<NSNotification>| {
            let Some(mtm) = MainThreadMarker::new() else { return };
            let effect = UIBlurEffect::effectWithStyle(UIBlurEffectStyle::SystemThickMaterial, mtm);
            let view = UIVisualEffectView::initWithEffect(UIVisualEffectView::alloc(mtm), Some(&effect));
            view.setFrame(window.bounds());
            view.setAutoresizingMask(UIViewAutoresizing::FlexibleWidth | UIViewAutoresizing::FlexibleHeight);
            window.addSubview(&view);
            COVERS.with_borrow_mut(|covers| covers.push(Retained::into_super(view)));
        });
        let uncover = RcBlock::new(|_: std::ptr::NonNull<NSNotification>| {
            for view in COVERS.with_borrow_mut(std::mem::take) {
                view.removeFromSuperview();
            }
        });
        let center = NSNotificationCenter::defaultCenter();
        // SAFETY: UIKit posts both on the main thread, where the blocks run
        // (no queue), and they are watched for the app's whole life.
        unsafe {
            for (name, block) in [
                (UIApplicationWillResignActiveNotification, &cover),
                (UIApplicationDidBecomeActiveNotification, &uncover),
            ] {
                let _ = center.addObserverForName_object_queue_usingBlock(Some(name), None, None, block);
            }
        }
        Some(())
    })
    .await;
    if !matches!(watched, Ok(Some(()))) {
        log::error!("the app switcher's picture is not covered");
    }
}

pub async fn camera_access() -> CameraAccess {
    // SAFETY: AVFoundation's documented calls and constant.
    let (video, status) = unsafe {
        let Some(video) = AVMediaTypeVideo else {
            return CameraAccess::Unavailable;
        };
        if AVCaptureDevice::defaultDeviceWithMediaType(video).is_none() {
            return CameraAccess::Unavailable;
        }
        (video, AVCaptureDevice::authorizationStatusForMediaType(video))
    };
    match status {
        AVAuthorizationStatus::Authorized => return CameraAccess::Granted,
        AVAuthorizationStatus::NotDetermined => {}
        _ => return CameraAccess::Denied,
    }
    let answered = {
        let (send, answered) = oneshot::channel();
        let send = std::sync::Mutex::new(Some(send));
        let handler = RcBlock::new(move |granted: Bool| {
            if let Some(send) = send.lock().unwrap_or_else(|e| e.into_inner()).take() {
                let _ = send.send(granted.as_bool());
            }
        });
        // SAFETY: as above; the handler runs once, on any queue.
        unsafe { AVCaptureDevice::requestAccessForMediaType_completionHandler(video, &handler) };
        answered
    };
    match answered.await {
        Ok(true) => CameraAccess::Granted,
        _ => CameraAccess::Denied,
    }
}
