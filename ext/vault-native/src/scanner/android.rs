//! The scanner on Android: `Scanner.java` in the component's view.

use nsh::{
    ComponentContext, NativeComponent,
    jni::{
        JNIEnv,
        errors::Result as JniResult,
        objects::{GlobalRef, JString, JValue},
    },
    proxy::{self, Proxy},
};
use nsh_core::JsonValue;
use serde_json::json;

use crate::device::platform::app_class;

const SCANNER: &str = "io.github.qhsong1227.codecask.Scanner";

/// The camera's view, or an empty one when it could not be made.
pub struct Scanner {
    view: GlobalRef,
    /// `None` without a camera view.
    events: Option<Proxy>,
}

impl Scanner {
    pub fn new(context: ComponentContext) -> Self {
        match context.with_env(|env| Self::camera(env, &context)) {
            Ok(scanner) => scanner,
            Err(error) => {
                context.emit("error", json!({ "message": error.to_string() }));
                let view = context
                    .with_env(|env| {
                        let view = env.new_object(
                            "android/view/View",
                            "(Landroid/content/Context;)V",
                            &[JValue::Object(context.android_context().as_obj())],
                        )?;
                        env.new_global_ref(view)
                    })
                    .expect("Android makes an empty view");
                Scanner { view, events: None }
            }
        }
    }

    fn camera(env: &mut JNIEnv<'_>, context: &ComponentContext) -> JniResult<Self> {
        let to_app = context.clone();
        let events = proxy::implement(env, &["java.util.function.BiConsumer"], move |env, method, args| {
            if method == "accept" {
                let mut text = |i| -> JniResult<String> {
                    let text = JString::from(env.get_object_array_element(args, i)?);
                    Ok(env.get_string(&text)?.into())
                };
                let (event, detail) = (text(0)?, text(1)?);
                let field = if event == "code" { "text" } else { "message" };
                to_app.emit(&event, json!({ field: detail }));
            }
            Ok(None)
        })?;
        let android = context.android_context().as_obj();
        let class = app_class(env, android, SCANNER)?;
        let view = env.new_object(
            class,
            "(Landroid/content/Context;Ljava/util/function/BiConsumer;)V",
            &[JValue::Object(android), JValue::Object(events.as_obj())],
        )?;
        Ok(Scanner { view: env.new_global_ref(view)?, events: Some(events) })
    }

    fn call(&self, env: &mut JNIEnv<'_>, method: &str) {
        if self.events.is_some() && env.call_method(self.view.as_obj(), method, "()V", &[]).is_err() {
            let _ = env.exception_clear();
        }
    }
}

impl NativeComponent for Scanner {
    fn view(&self) -> &GlobalRef {
        &self.view
    }

    fn set_prop(&mut self, _: &mut JNIEnv<'_>, _: &str, _: Option<&JsonValue>) {}

    fn command(&mut self, env: &mut JNIEnv<'_>, name: &str, _: &JsonValue) {
        if name == "resume" {
            self.call(env, "resume");
        }
    }

    fn destroy(&mut self, env: &mut JNIEnv<'_>) {
        self.call(env, "stop");
    }
}
