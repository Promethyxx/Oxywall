use android_activity::AndroidApp;
use anyhow::Result;
use jni::objects::{JObject, JString, JValue};
use jni::{Env, JavaVM, jni_sig, jni_str};
use std::mem::ManuallyDrop;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

static APP: Mutex<Option<AndroidApp>> = Mutex::new(None);

pub fn init(app: AndroidApp) {
    if let Ok(mut slot) = APP.lock() {
        *slot = Some(app);
    }
}

fn app() -> Option<AndroidApp> {
    APP.lock().ok().and_then(|slot| slot.clone())
}

fn with_activity<R>(f: impl FnOnce(&mut Env, &JObject) -> jni::errors::Result<R>) -> Option<R> {
    let app = app()?;
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr() as *mut _) };
    vm.attach_current_thread(|env| {
        let activity = ManuallyDrop::new(unsafe {
            JObject::from_raw(env, app.activity_as_ptr() as jni::sys::jobject)
        });
        f(env, &activity)
    })
    .ok()
}

pub fn data_dir() -> PathBuf {
    app()
        .and_then(|a| a.internal_data_path())
        .unwrap_or_else(|| PathBuf::from("."))
}

fn to_string(env: &mut Env, object: JObject) -> jni::errors::Result<String> {
    let string = env.cast_local::<JString>(object)?;
    string.try_to_string(env)
}

pub fn pictures_dir() -> PathBuf {
    with_activity(|env, _| {
        let name = env.new_string("Pictures")?;
        let file = env
            .call_static_method(
                jni_str!("android/os/Environment"),
                jni_str!("getExternalStoragePublicDirectory"),
                jni_sig!("(Ljava/lang/String;)Ljava/io/File;"),
                &[JValue::Object(name.as_ref())],
            )?
            .l()?;
        let path = env
            .call_method(
                &file,
                jni_str!("getAbsolutePath"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        to_string(env, path)
    })
    .map_or_else(
        || PathBuf::from("/storage/emulated/0/Pictures"),
        PathBuf::from,
    )
}

pub fn has_storage_access() -> bool {
    with_activity(|env, _| {
        env.call_static_method(
            jni_str!("android/os/Environment"),
            jni_str!("isExternalStorageManager"),
            jni_sig!("()Z"),
            &[],
        )?
        .z()
    })
    .unwrap_or(false)
}

pub fn request_storage_access() {
    let _ = with_activity(|env, activity| {
        let package = env
            .call_method(
                activity,
                jni_str!("getPackageName"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        let package = to_string(env, package)?;
        let address = env.new_string(format!("package:{package}"))?;
        let uri = env
            .call_static_method(
                jni_str!("android/net/Uri"),
                jni_str!("parse"),
                jni_sig!("(Ljava/lang/String;)Landroid/net/Uri;"),
                &[JValue::Object(address.as_ref())],
            )?
            .l()?;
        let action = env.new_string("android.settings.MANAGE_APP_ALL_FILES_ACCESS_PERMISSION")?;
        let intent = env.new_object(
            jni_str!("android/content/Intent"),
            jni_sig!("(Ljava/lang/String;Landroid/net/Uri;)V"),
            &[JValue::Object(action.as_ref()), JValue::Object(&uri)],
        )?;
        env.call_method(
            activity,
            jni_str!("startActivity"),
            jni_sig!("(Landroid/content/Intent;)V"),
            &[JValue::Object(&intent)],
        )?;
        Ok(())
    });
}

pub fn clipboard_text() -> Option<String> {
    with_activity(|env, activity| {
        let name = env.new_string("clipboard")?;
        let manager = env
            .call_method(
                activity,
                jni_str!("getSystemService"),
                jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"),
                &[JValue::Object(name.as_ref())],
            )?
            .l()?;
        let clip = env
            .call_method(
                &manager,
                jni_str!("getPrimaryClip"),
                jni_sig!("()Landroid/content/ClipData;"),
                &[],
            )?
            .l()?;
        if clip.is_null() {
            return Ok(None);
        }
        let item = env
            .call_method(
                &clip,
                jni_str!("getItemAt"),
                jni_sig!("(I)Landroid/content/ClipData$Item;"),
                &[JValue::Int(0)],
            )?
            .l()?;
        let chars = env
            .call_method(
                &item,
                jni_str!("coerceToText"),
                jni_sig!("(Landroid/content/Context;)Ljava/lang/CharSequence;"),
                &[JValue::Object(activity)],
            )?
            .l()?;
        let text = env
            .call_method(
                &chars,
                jni_str!("toString"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        to_string(env, text).map(Some)
    })
    .flatten()
}

/// System bar and cutout sizes in physical pixels: left, top, right, bottom.
pub fn system_insets() -> Option<[i32; 4]> {
    with_activity(|env, activity| {
        let window = env
            .call_method(
                activity,
                jni_str!("getWindow"),
                jni_sig!("()Landroid/view/Window;"),
                &[],
            )?
            .l()?;
        let view = env
            .call_method(
                &window,
                jni_str!("getDecorView"),
                jni_sig!("()Landroid/view/View;"),
                &[],
            )?
            .l()?;
        let insets = env
            .call_method(
                &view,
                jni_str!("getRootWindowInsets"),
                jni_sig!("()Landroid/view/WindowInsets;"),
                &[],
            )?
            .l()?;
        if insets.is_null() {
            return Ok(None);
        }
        let bars = env
            .call_static_method(
                jni_str!("android/view/WindowInsets$Type"),
                jni_str!("systemBars"),
                jni_sig!("()I"),
                &[],
            )?
            .i()?;
        let cutout = env
            .call_static_method(
                jni_str!("android/view/WindowInsets$Type"),
                jni_str!("displayCutout"),
                jni_sig!("()I"),
                &[],
            )?
            .i()?;
        let area = env
            .call_method(
                &insets,
                jni_str!("getInsets"),
                jni_sig!("(I)Landroid/graphics/Insets;"),
                &[JValue::Int(bars | cutout)],
            )?
            .l()?;
        Ok(Some([
            env.get_field(&area, jni_str!("left"), jni_sig!("I"))?.i()?,
            env.get_field(&area, jni_str!("top"), jni_sig!("I"))?.i()?,
            env.get_field(&area, jni_str!("right"), jni_sig!("I"))?
                .i()?,
            env.get_field(&area, jni_str!("bottom"), jni_sig!("I"))?
                .i()?,
        ]))
    })
    .flatten()
}

pub fn tls_config() -> Result<rustls::ClientConfig> {
    let roots = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    Ok(rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .with_root_certificates(roots)
        .with_no_client_auth())
}
