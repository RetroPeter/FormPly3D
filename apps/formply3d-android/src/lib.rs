//! The Android app's entry: the NativeActivity (android/, MainActivity.java) loads this library
//! and calls `android_main`, which runs FormPly3D. The document picker and the keyboard live in
//! MainActivity; they are reached through JNI, and they answer through the `Java_…` functions.

#![cfg(target_os = "android")]

use jni::JNIEnv;
use jni::objects::{JClass, JObject, JString, JValueOwned};
use jni::sys::jfloat;
use std::sync::OnceLock;

/// The Java VM and the activity, to call MainActivity from the app's thread.
struct Activity {
    vm: jni::JavaVM,
    activity: jni::objects::GlobalRef,
}

static ACTIVITY: OnceLock<Activity> = OnceLock::new();

/// Calls a `void name(sig…)` method of MainActivity with the arguments `args` makes.
fn call(name: &str, sig: &str, args: impl for<'a> FnOnce(&mut JNIEnv<'a>) -> jni::errors::Result<Vec<JValueOwned<'a>>>) {
    let Some(a) = ACTIVITY.get() else { return };
    let result = (|| -> jni::errors::Result<()> {
        let mut env = a.vm.attach_current_thread()?;
        let owned = args(&mut env)?;
        let values: Vec<_> = owned.iter().map(|v| v.borrow()).collect();
        env.call_method(a.activity.as_obj(), name, sig, &values)?;
        Ok(())
    })();
    if let Err(e) = result {
        log::error!("MainActivity.{name}: {e}");
    }
}

fn pick_file() {
    call("pickFile", "()V", |_| Ok(Vec::new()));
}

fn pick_picture() {
    call("pickPicture", "()V", |_| Ok(Vec::new()));
}

fn switch_keyboard(up: bool) {
    call("showKeyboard", "(Z)V", |_| Ok(vec![JValueOwned::Bool(up.into())]));
}

fn export_file(path: &std::path::Path) {
    let path = path.to_string_lossy().into_owned();
    call("exportFile", "(Ljava/lang/String;)V", move |env| Ok(vec![JValueOwned::Object(env.new_string(path)?.into())]));
}

fn save_photo(path: &std::path::Path) {
    let path = path.to_string_lossy().into_owned();
    call("savePhoto", "(Ljava/lang/String;)V", move |env| Ok(vec![JValueOwned::Object(env.new_string(path)?.into())]));
}

/// A Java string as Rust's, or None for null.
fn string(env: &mut JNIEnv, s: &JString) -> Option<String> {
    if s.is_null() {
        return None;
    }
    env.get_string(s).ok().map(String::from)
}

/// The device's model ("Find X9 Pro"), for the sync's device list.
fn model(env: &mut JNIEnv) -> Option<String> {
    let v = env.get_static_field("android/os/Build", "MODEL", "Ljava/lang/String;").ok()?.l().ok()?;
    string(env, &JString::from(v))
}

/// A panic is written to `file` before the app goes down; StartActivity shows it on the next
/// start (there is no console to read it from on a phone).
fn keep_crash_in(file: std::path::PathBuf) {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let text = format!("FormPly3D {}\n{info}\n\n{}", env!("CARGO_PKG_VERSION"), std::backtrace::Backtrace::force_capture());
        let _ = std::fs::write(&file, text);
        before(info);
    }));
}

/// Runs the app. Called once by the activity's glue on the app's own thread.
#[unsafe(no_mangle)]
fn android_main(app: formply3d::AndroidApp) {
    android_logger::init_once(android_logger::Config::default().with_max_level(log::LevelFilter::Info).with_tag("FormPly3D"));
    // the app's private storage as home (settings, designs) and its cache as scratch
    if let Some(files) = app.internal_data_path() {
        keep_crash_in(files.join("crash.txt"));
        // SAFETY: set before any other thread of this process is started.
        unsafe { std::env::set_var("HOME", &files) };
        formply3d::platform::keep_secrets_in(files.join("FormPly 3D").join("secrets"));
        if let Some(cache) = files.parent().map(|p| p.join("cache")) {
            // SAFETY: as above.
            unsafe { std::env::set_var("TMPDIR", cache) };
        }
    }
    // SAFETY: the pointers android-activity gives are the process's Java VM and the activity,
    // both valid while the app runs.
    let attached = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) }.and_then(|vm| {
        let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
        let mut env = vm.attach_current_thread()?;
        let global = env.new_global_ref(activity)?;
        if let Some(m) = model(&mut env) {
            formply3d::platform::set_device_name(m);
        }
        drop(env);
        Ok(Activity { vm, activity: global })
    });
    match attached {
        Ok(a) => {
            let _ = ACTIVITY.set(a);
            formply3d::platform::set_files_picker(formply3d::platform::FilesPicker { pick: pick_file, picture: pick_picture, export: export_file, photo: save_photo });
            formply3d::platform::set_keyboard_switch(switch_keyboard);
        }
        Err(e) => log::error!("Java nicht erreichbar: {e}"),
    }
    if let Err(e) = formply3d::run_android(app) {
        log::error!("FormPly3D beendet: {e}");
    }
}

/// MainActivity: the document picker's file (a copy in the app's cache), or null.
#[unsafe(no_mangle)]
pub extern "system" fn Java_de_formply3d_app_MainActivity_nativePicked(mut env: JNIEnv, _: JClass, path: JString) {
    formply3d::platform::deliver_pick(string(&mut env, &path));
}

/// MainActivity: the name an export was saved under with the document picker, or null.
#[unsafe(no_mangle)]
pub extern "system" fn Java_de_formply3d_app_MainActivity_nativeExported(mut env: JNIEnv, _: JClass, name: JString) {
    formply3d::platform::deliver_exported(string(&mut env, &name));
}

/// MainActivity: whether a picture went into the gallery.
#[unsafe(no_mangle)]
pub extern "system" fn Java_de_formply3d_app_MainActivity_nativePhotoSaved(_: JNIEnv, _: JClass, saved: jni::sys::jboolean) {
    formply3d::platform::deliver_photo(saved != 0);
}

/// MainActivity: the on-screen keyboard now covers `height` dp of the screen's bottom (0: down).
#[unsafe(no_mangle)]
pub extern "system" fn Java_de_formply3d_app_MainActivity_nativeKeyboard(_: JNIEnv, _: JClass, height: jfloat) {
    formply3d::platform::set_keyboard_height(height);
}

/// MainActivity: the system's look is dark (or light), at the start and when it changes.
#[unsafe(no_mangle)]
pub extern "system" fn Java_de_formply3d_app_MainActivity_nativeDark(_: JNIEnv, _: JClass, dark: jni::sys::jboolean) {
    formply3d::platform::set_system_dark(dark != 0);
}

/// MainActivity: the milliseconds from the start of the process to the activity.
#[unsafe(no_mangle)]
pub extern "system" fn Java_de_formply3d_app_MainActivity_nativeLaunch(_: JNIEnv, _: JClass, ms: jni::sys::jlong) {
    formply3d::platform::set_launch_ms(u64::try_from(ms).unwrap_or(0));
}
