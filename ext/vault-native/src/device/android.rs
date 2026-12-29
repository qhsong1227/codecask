//! Android: the Keystore and the system's biometric prompt, through the
//! crate's Java (`android/src`), and `FLAG_SECURE`.

use std::sync::Mutex;

use nsh::{
    jni::{
        JNIEnv,
        errors::Result as JniResult,
        objects::{JByteArray, JClass, JObject, JObjectArray, JString, JValue},
    },
    permissions::{self, Permission},
    proxy,
};
use nsh_core::prelude::*;
use tokio::sync::oneshot;
use zeroize::Zeroizing;

use super::{CameraAccess, Failure, Prompt, Support};
use crate::{crypto::Key, store::Device};

const DEVICE_KEY: &str = "io.github.qhsong1227.codecask.DeviceKey";
const BIOMETRICS: &str = "io.github.qhsong1227.codecask.Biometrics";
const CAMERA: &str = "android.permission.CAMERA";
/// `WindowManager.LayoutParams.FLAG_SECURE`.
const FLAG_SECURE: i32 = 0x2000;

/// A class of the app's. `FindClass` sees only the system's on threads Rust
/// started, so this asks the class loader of `context`.
pub(crate) fn app_class<'local>(
    env: &mut JNIEnv<'local>,
    context: &JObject<'_>,
    name: &str,
) -> JniResult<JClass<'local>> {
    let loader = env.call_method(context, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?.l()?;
    let name = env.new_string(name)?;
    let class = env
        .call_method(&loader, "loadClass", "(Ljava/lang/String;)Ljava/lang/Class;", &[JValue::Object(&name)])?
        .l()?;
    Ok(class.into())
}

/// The application, for what needs no activity.
fn application() -> JObject<'static> {
    // SAFETY: NSH sets `ndk-context` before any app code runs, to a global
    // reference it keeps for the process.
    unsafe { JObject::from_raw(ndk_context::android_context().context().cast()) }
}

/// The Keystore's key of this device.
pub struct ThisDevice;

impl ThisDevice {
    pub fn new(_: &std::path::Path) -> Self {
        ThisDevice
    }
}

/// `DeviceKey.<method>(byte[])`.
fn device_key(method: &str, input: &[u8]) -> Result<Zeroizing<Vec<u8>>, String> {
    nsh::with_env(|env| {
        let class = app_class(env, &application(), DEVICE_KEY)?;
        let input = env.byte_array_from_slice(input)?;
        let output = env.call_static_method(class, method, "([B)[B", &[JValue::Object(&input)])?.l()?;
        env.convert_byte_array(JByteArray::from(output))
    })
    .map(Zeroizing::new)
    .map_err(|error| format!("the Keystore refused: {error}"))
}

impl Device for ThisDevice {
    fn seal(&self, plain: &[u8]) -> Result<Vec<u8>, String> {
        device_key("seal", plain).map(|sealed| sealed.to_vec())
    }

    fn open(&self, sealed: &[u8]) -> Result<Zeroizing<Vec<u8>>, String> {
        device_key("open", sealed)
    }

    fn forget(&self) {
        forget(DEVICE_KEY);
    }
}

/// `<class>.forget()`.
fn forget(class: &str) {
    let done = nsh::with_env(|env| {
        let class = app_class(env, &application(), class)?;
        env.call_static_method(class, "forget", "()V", &[]).map(drop)
    });
    if let Err(error) = done {
        log::warn!("a key could not be deleted: {error}");
    }
}

pub async fn biometric_support() -> Support {
    let answer = nsh::with_env(|env| {
        let context = application();
        let class = app_class(env, &context, BIOMETRICS)?;
        env.call_static_method(class, "support", "(Landroid/content/Context;)I", &[JValue::Object(&context)])?
            .i()
    });
    match answer {
        Ok(0) => Support::Ready,
        Ok(1) => Support::NotEnrolled,
        _ => Support::Unsupported,
    }
}

type Answer = Result<Zeroizing<Vec<u8>>, Failure>;

/// Reads what `Biometrics.ask` told: a code, then bytes or a message.
fn read_answer(env: &mut JNIEnv<'_>, args: &JObjectArray<'_>) -> JniResult<Answer> {
    let code = JString::from(env.get_object_array_element(args, 0)?);
    let code = String::from(env.get_string(&code)?);
    let detail = env.get_object_array_element(args, 1)?;
    Ok(match code.as_str() {
        "ok" => Ok(Zeroizing::new(env.convert_byte_array(JByteArray::from(detail))?)),
        "cancelled" => Err(Failure::Cancelled),
        "keyLost" => Err(Failure::KeyLost),
        "lockedOut" => Err(Failure::LockedOut),
        _ if detail.is_null() => Err(Failure::Failed(code)),
        _ => Err(Failure::Failed(env.get_string(&JString::from(detail))?.into())),
    })
}

/// Shows the prompt; `protect` encrypts `data`, else decrypts it.
async fn ask(protect: bool, data: Zeroizing<Vec<u8>>, prompt: Prompt) -> Answer {
    let failed = |error: String| Err(Failure::Failed(error));
    let (send, told) = oneshot::channel();
    let send = Mutex::new(Some(send));
    let shown = run_on_main_thread(move || {
        nsh::with_env(|env| {
            let Some(activity) = nsh::presenting_activity(env)? else {
                return Ok(None);
            };
            let listener = proxy::implement(env, &["java.util.function.BiConsumer"], move |env, method, args| {
                if method == "accept" {
                    let answer = read_answer(env, args)?;
                    if let Some(send) = send.lock().unwrap_or_else(|e| e.into_inner()).take() {
                        let _ = send.send(answer);
                    }
                }
                Ok(None)
            })?;
            let class = app_class(env, activity.as_obj(), BIOMETRICS)?;
            let data = env.byte_array_from_slice(&data)?;
            let title = env.new_string(&prompt.title)?;
            let cancel = env.new_string(&prompt.cancel)?;
            env.call_static_method(
                class,
                "ask",
                "(Landroid/app/Activity;Z[BLjava/lang/String;Ljava/lang/String;Ljava/util/function/BiConsumer;)V",
                &[
                    JValue::Object(activity.as_obj()),
                    JValue::Bool(protect.into()),
                    JValue::Object(&data),
                    JValue::Object(&title),
                    JValue::Object(&cancel),
                    JValue::Object(listener.as_obj()),
                ],
            )?;
            Ok(Some(listener))
        })
    })
    .await;
    // The listener lives until the prompt has answered.
    let _listener = match shown {
        Ok(Ok(Some(listener))) => listener,
        Ok(Ok(None)) => return failed("no activity to ask from".into()),
        Ok(Err(error)) => return failed(error.to_string()),
        Err(error) => return failed(error.to_string()),
    };
    told.await.unwrap_or_else(|_| failed("the prompt went away".into()))
}

pub async fn biometric_protect(key: Key, prompt: Prompt) -> Result<Vec<u8>, Failure> {
    let sealed = ask(true, Zeroizing::new(key.to_vec()), prompt).await?;
    Ok(sealed.to_vec())
}

pub async fn biometric_release(sealed: Vec<u8>, prompt: Prompt) -> Result<Key, Failure> {
    let key = ask(false, Zeroizing::new(sealed), prompt).await?;
    let key: [u8; 32] = key.as_slice().try_into().map_err(|_| Failure::KeyLost)?;
    Ok(Zeroizing::new(key))
}

pub fn biometric_forget() {
    forget(BIOMETRICS);
}

/// Keeps the app out of screenshots, recordings and the recent apps.
pub async fn protect_screen() {
    let done = run_on_main_thread(|| {
        nsh::with_env(|env| {
            let Some(activity) = nsh::presenting_activity(env)? else {
                return Ok(false);
            };
            let window =
                env.call_method(activity.as_obj(), "getWindow", "()Landroid/view/Window;", &[])?.l()?;
            env.call_method(&window, "addFlags", "(I)V", &[JValue::Int(FLAG_SECURE)])?;
            Ok(true)
        })
    })
    .await;
    if !matches!(done, Ok(Ok(true))) {
        log::error!("the screen is not protected: {done:?}");
    }
}

/// Copies `text` with `ClipDescription.EXTRA_IS_SENSITIVE`, which Android 13
/// and later hide from the preview they show after a copy.
pub async fn copy_sensitive(text: String) -> bool {
    let done = run_on_main_thread(move || {
        nsh::with_env(|env| {
            let clipboard = env.new_string("clipboard")?;
            let manager = env
                .call_method(
                    application(),
                    "getSystemService",
                    "(Ljava/lang/String;)Ljava/lang/Object;",
                    &[JValue::Object(&clipboard)],
                )?
                .l()?;
            let label = env.new_string("")?;
            let text = env.new_string(text)?;
            let clip = env
                .call_static_method(
                    "android/content/ClipData",
                    "newPlainText",
                    "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Landroid/content/ClipData;",
                    &[JValue::Object(&label), JValue::Object(&text)],
                )?
                .l()?;
            let extras = env.new_object("android/os/PersistableBundle", "()V", &[])?;
            // The constant's value, which older versions pass over.
            let sensitive = env.new_string("android.content.extra.IS_SENSITIVE")?;
            env.call_method(
                &extras,
                "putBoolean",
                "(Ljava/lang/String;Z)V",
                &[JValue::Object(&sensitive), JValue::Bool(1)],
            )?;
            let description =
                env.call_method(&clip, "getDescription", "()Landroid/content/ClipDescription;", &[])?.l()?;
            env.call_method(
                &description,
                "setExtras",
                "(Landroid/os/PersistableBundle;)V",
                &[JValue::Object(&extras)],
            )?;
            env.call_method(
                &manager,
                "setPrimaryClip",
                "(Landroid/content/ClipData;)V",
                &[JValue::Object(&clip)],
            )
            .map(drop)
        })
    })
    .await;
    match done {
        Ok(Ok(())) => true,
        failed => {
            log::warn!("the code was not copied as sensitive: {failed:?}");
            false
        }
    }
}

pub async fn camera_access() -> CameraAccess {
    match permissions::request(&[CAMERA]).await.as_deref() {
        Ok([Permission::Granted]) => CameraAccess::Granted,
        Ok(_) => CameraAccess::Denied,
        Err(error) => {
            log::warn!("the camera's permission: {error}");
            CameraAccess::Unavailable
        }
    }
}
