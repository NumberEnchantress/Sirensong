//! Lets the app, and the music, outlive the activity.
//!
//! When the activity is destroyed (swiped away from the recent apps, say)
//! and a song plays, the process goes on; the next launch gives it a new
//! activity. winit, though, allows one event loop per process and ignores
//! the activity's destruction, and android-activity is made for one
//! activity per `android_main`: its `onDestroy` waits on Android's UI
//! thread for `android_main` to return, it keeps the `ANativeActivity`
//! pointer it was given, which Android frees after `onDestroy`, and a second
//! `ANativeActivity_onCreate` would start a second `android_main`.
//!
//! So android-activity never sees Android's own `ANativeActivity`. The
//! manifest names [`sirensong_on_create`] as NativeActivity's entry point
//! (`android.app.func_name`). The first time, it makes one of its own, the
//! host, which lives as long as the process, and starts android-activity
//! on that. Each activity Android makes then gets callbacks that pass its
//! events on to the host while it is the current one. To android-activity,
//! winit and eframe, a destroyed activity and a new one look like a trip to
//! the background and back: pause, stop, no window, no input queue, then
//! start, resume, a new window and a new queue.
//!
//! What that rests on:
//!
//! - `ANativeActivity` and its callbacks as the NDK's public header has
//!   them, through android-activity's own bindings (ndk-sys). A wrong layout
//!   would show in `sdkVersion`, behind six pointers, which is checked.
//! - Nothing here reads an activity after its `onDestroy`: the host has
//!   copies of the paths, the process's VM and the UI thread's environment,
//!   a global reference of its own to the first Java activity, and the
//!   application's asset manager, which lasts as long as the process.
//! - Android calls every callback on the UI thread, one at a time.
//! - android-activity's `onDestroy` is never called, so `instance` (a weak
//!   reference it made) stays valid and owned once, whatever the number of
//!   activities.
//! - The NDK functions that take an `ANativeActivity*` and look behind its
//!   public fields (`ANativeActivity_finish`, `_setWindowFlags` and the soft
//!   input pair) must not get the host. android-activity calls the first
//!   after `android_main`, which therefore never returns nor unwinds, and
//!   the second for `set_window_flags`, which winit and eframe do not use.
//!   For the keyboard it calls Java, on the first activity: once that one is
//!   gone, Android ignores the call, and `MainActivity` shows the keyboard.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use jni::JNIEnv;
use jni::objects::{JClass, JObject};
use jni::sys::{JNI_FALSE, JNI_TRUE, jboolean};
use winit::platform::android::activity::ndk_sys;

use crate::background::lock;
use ndk_sys::{AInputQueue, ANativeActivity, ANativeActivityCallbacks, ANativeWindow, ARect};

unsafe extern "C" {
    /// android-activity's entry point.
    fn ANativeActivity_onCreate(activity: *mut ANativeActivity, state: *const c_void, size: usize);
}

/// The one `ANativeActivity` android-activity works with. Never freed, and
/// not written once android-activity has started.
struct Host(*mut ANativeActivity);

// SAFETY: see `Host`; here the pointer is only used on the UI thread.
unsafe impl Send for Host {}
unsafe impl Sync for Host {}

static HOST: OnceLock<Host> = OnceLock::new();

/// Whether a new activity can be given to this process's event loop.
static REOPENS: AtomicBool = AtomicBool::new(false);

/// Whether eframe has made the app, at its first resume: see
/// [`on_configuration_changed`].
static APP_MADE: AtomicBool = AtomicBool::new(false);

/// Called once eframe has made the app, which it does at the first resume,
/// when the activity's window exists.
pub fn app_made() {
    APP_MADE.store(true, Ordering::Release);
}

/// The activity whose events reach the host, and what it has told of.
#[derive(Clone, Copy)]
struct Stage {
    activity: *mut ANativeActivity,
    started: bool,
    resumed: bool,
    focused: bool,
    window: *mut ANativeWindow,
    queue: *mut AInputQueue,
}

// SAFETY: only used on Android's UI thread; the lock is there for Rust.
unsafe impl Send for Stage {}

const EMPTY: Stage = Stage {
    activity: std::ptr::null_mut(),
    started: false,
    resumed: false,
    focused: false,
    window: std::ptr::null_mut(),
    queue: std::ptr::null_mut(),
};

static STAGE: Mutex<Stage> = Mutex::new(EMPTY);

/// NativeActivity's entry point, on Android's UI thread.
///
/// # Safety
///
/// Android calls it with its own `ANativeActivity`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sirensong_on_create(
    activity: *mut ANativeActivity,
    state: *const c_void,
    size: usize,
) {
    // SAFETY: Android's own activity and arguments, valid for this call;
    // see the module's documentation for the rest.
    unsafe {
        if HOST.get().is_some() {
            // An activity that has not been destroyed yet may still be
            // attached; its later events then go nowhere.
            detach();
            attach(activity);
            log::info!("a new activity for the running app");
            return;
        }
        match make_host(activity) {
            Some(host) => {
                ANativeActivity_onCreate(host, state, size);
                let _ = HOST.set(Host(host));
                attach(activity);
                REOPENS.store(true, Ordering::Release);
            }
            None => {
                // Not expected. Music still outlives the activity, but the
                // next launch ends the process first (MainActivity).
                ANativeActivity_onCreate(activity, state, size);
                (*(*activity).callbacks).onDestroy = Some(ignore_destroy);
            }
        }
    }
}

/// `MainActivity.nativeReopens()`.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_numberenchantress_sirensong_MainActivity_nativeReopens(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    if REOPENS.load(Ordering::Acquire) {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}

/// An `ANativeActivity` like `activity` in which nothing goes when that one
/// does. `None` if `activity` does not look as expected.
unsafe fn make_host(activity: *mut ANativeActivity) -> Option<*mut ANativeActivity> {
    // SAFETY: Android's own activity, on the thread its `env` belongs to.
    unsafe {
        let real = &*activity;
        if real.sdkVersion != ndk_sys::android_get_device_api_level()
            || real.callbacks.is_null()
            || real.vm.is_null()
            || real.env.is_null()
            || real.clazz.is_null()
        {
            return None;
        }
        let Ok((java_activity, asset_manager)) = keep(real) else {
            // android-activity's own calls to Java come next.
            if let Ok(env) = JNIEnv::from_raw(real.env.cast()) {
                let _ = env.exception_clear();
            }
            return None;
        };
        Some(Box::into_raw(Box::new(ANativeActivity {
            callbacks: Box::into_raw(Box::new(std::mem::zeroed::<ANativeActivityCallbacks>())),
            vm: real.vm,
            env: real.env,
            clazz: java_activity,
            internalDataPath: copy(real.internalDataPath),
            externalDataPath: copy(real.externalDataPath),
            sdkVersion: real.sdkVersion,
            instance: std::ptr::null_mut(),
            assetManager: asset_manager,
            obbPath: copy(real.obbPath),
        })))
    }
}

/// Global references, kept for ever, to the Java activity (android-activity
/// keeps one for ever too) and to the application's asset manager. The
/// application's, as the activity's own goes with it; android-activity reads
/// the screen's configuration from it at each change.
unsafe fn keep(
    real: &ANativeActivity,
) -> jni::errors::Result<(jni::sys::jobject, *mut ndk_sys::AAssetManager)> {
    // SAFETY: `real` is Android's, on the UI thread, whose environment this
    // is; the activity's reference is valid for the call.
    unsafe {
        let mut env = JNIEnv::from_raw(real.env.cast())?;
        let activity = JObject::from_raw(real.clazz.cast());
        let application = env
            .call_method(
                &activity,
                "getApplication",
                "()Landroid/app/Application;",
                &[],
            )?
            .l()?;
        let assets = env
            .call_method(
                &application,
                "getAssets",
                "()Landroid/content/res/AssetManager;",
                &[],
            )?
            .l()?;
        let forever = |object: &JObject| -> jni::errors::Result<jni::sys::jobject> {
            let reference = env.new_global_ref(object)?;
            let raw = reference.as_obj().as_raw();
            std::mem::forget(reference);
            Ok(raw)
        };
        let assets = forever(&assets)?;
        let java_activity = forever(&activity)?;
        let manager = ndk_sys::AAssetManager_fromJava(real.env, assets);
        if manager.is_null() {
            return Err(jni::errors::Error::NullPtr("asset manager"));
        }
        Ok((java_activity, manager))
    }
}

/// A copy of `text` that is never freed; null for null.
unsafe fn copy(text: *const c_char) -> *const c_char {
    if text.is_null() {
        return text;
    }
    // SAFETY: a path Android gave, terminated with a zero.
    unsafe { CStr::from_ptr(text) }.to_owned().into_raw()
}

/// Makes `activity` the current one: its events go to the host from here.
unsafe fn attach(activity: *mut ANativeActivity) {
    *lock(&STAGE) = Stage { activity, ..EMPTY };
    // SAFETY: the table belongs to the activity, which is being created.
    unsafe {
        *(*activity).callbacks = ANativeActivityCallbacks {
            onStart: Some(on_start),
            onResume: Some(on_resume),
            onSaveInstanceState: Some(on_save_instance_state),
            onPause: Some(on_pause),
            onStop: Some(on_stop),
            onDestroy: Some(on_destroy),
            onWindowFocusChanged: Some(on_window_focus_changed),
            onNativeWindowCreated: Some(on_native_window_created),
            onNativeWindowResized: Some(on_native_window_resized),
            onNativeWindowRedrawNeeded: Some(on_native_window_redraw_needed),
            onNativeWindowDestroyed: Some(on_native_window_destroyed),
            onInputQueueCreated: Some(on_input_queue_created),
            onInputQueueDestroyed: Some(on_input_queue_destroyed),
            onContentRectChanged: Some(on_content_rect_changed),
            onConfigurationChanged: Some(on_configuration_changed),
            onLowMemory: Some(on_low_memory),
        };
    }
}

/// Takes the current activity, if any, from the host, as if it had gone to
/// the background: android-activity lets go of its window and input queue
/// before this returns.
unsafe fn detach() {
    let Some(host) = HOST.get() else {
        return;
    };
    let stage = std::mem::replace(&mut *lock(&STAGE), EMPTY);
    // SAFETY: the host's callbacks are android-activity's, and the window
    // and the queue are still the activity's: it has not told of their end.
    unsafe {
        let callbacks = &*(*host.0).callbacks;
        if stage.resumed
            && let Some(call) = callbacks.onPause
        {
            call(host.0);
        }
        if stage.focused
            && let Some(call) = callbacks.onWindowFocusChanged
        {
            call(host.0, 0);
        }
        if stage.started
            && let Some(call) = callbacks.onStop
        {
            call(host.0);
        }
        if !stage.window.is_null()
            && let Some(call) = callbacks.onNativeWindowDestroyed
        {
            call(host.0, stage.window);
        }
        if !stage.queue.is_null()
            && let Some(call) = callbacks.onInputQueueDestroyed
        {
            call(host.0, stage.queue);
        }
    }
}

/// The host, if `activity` is the current one, with `note` noted of it.
fn host(
    activity: *mut ANativeActivity,
    note: impl FnOnce(&mut Stage),
) -> Option<*mut ANativeActivity> {
    let host = HOST.get()?;
    let mut stage = lock(&STAGE);
    if stage.activity != activity {
        return None;
    }
    note(&mut stage);
    Some(host.0)
}

/// A callback for Android's activities: notes the event, and passes it on
/// to android-activity's callback while the activity is the current one.
macro_rules! pass_on {
    ($name:ident, $callback:ident, ($($arg:ident: $type:ty)?), $note:expr) => {
        unsafe extern "C" fn $name(activity: *mut ANativeActivity $(, $arg: $type)?) {
            if let Some(host) = host(activity, $note) {
                // SAFETY: Android's own argument, for a callback
                // android-activity set, with its own activity.
                unsafe {
                    if let Some(call) = (*(*host).callbacks).$callback {
                        call(host $(, $arg)?);
                    }
                }
            }
        }
    };
}

pass_on!(on_start, onStart, (), |stage| stage.started = true);
pass_on!(on_resume, onResume, (), |stage| stage.resumed = true);
pass_on!(on_pause, onPause, (), |stage| stage.resumed = false);
pass_on!(on_stop, onStop, (), |stage| stage.started = false);
pass_on!(
    on_window_focus_changed,
    onWindowFocusChanged,
    (focused: c_int),
    |stage| stage.focused = focused != 0
);
pass_on!(
    on_native_window_created,
    onNativeWindowCreated,
    (window: *mut ANativeWindow),
    |stage| stage.window = window
);
pass_on!(
    on_native_window_resized,
    onNativeWindowResized,
    (window: *mut ANativeWindow),
    |_| ()
);
pass_on!(
    on_native_window_redraw_needed,
    onNativeWindowRedrawNeeded,
    (window: *mut ANativeWindow),
    |_| ()
);
pass_on!(
    on_native_window_destroyed,
    onNativeWindowDestroyed,
    (window: *mut ANativeWindow),
    |stage| stage.window = std::ptr::null_mut()
);
pass_on!(
    on_input_queue_created,
    onInputQueueCreated,
    (queue: *mut AInputQueue),
    |stage| stage.queue = queue
);
pass_on!(
    on_input_queue_destroyed,
    onInputQueueDestroyed,
    (queue: *mut AInputQueue),
    |stage| stage.queue = std::ptr::null_mut()
);
pass_on!(
    on_content_rect_changed,
    onContentRectChanged,
    (rect: *const ARect),
    |_| ()
);
pass_on!(pass_on_configuration_changed, onConfigurationChanged, (), |_| ());

/// A change of configuration (a turn of the phone, a new language) is
/// passed on once eframe has made the app. winit tells of each one as a
/// window event, and eframe ends its event loop, and so the app, at a window
/// event that comes before the app is made: a phone turned in the first
/// second of a launch closed the app. The window that comes next is made
/// with the configuration as it is then, so nothing is lost.
unsafe extern "C" fn on_configuration_changed(activity: *mut ANativeActivity) {
    if APP_MADE.load(Ordering::Acquire) {
        // SAFETY: Android's own call, passed on as it came.
        unsafe { pass_on_configuration_changed(activity) };
    } else {
        log::info!("a change of configuration before the app was made, not passed on");
    }
}
pass_on!(on_low_memory, onLowMemory, (), |_| ());

unsafe extern "C" fn on_save_instance_state(
    activity: *mut ANativeActivity,
    size: *mut usize,
) -> *mut c_void {
    // SAFETY: as in `pass_on`; Android reads the size and frees the state.
    unsafe {
        *size = 0;
        if let Some(host) = host(activity, |_| ())
            && let Some(call) = (*(*host).callbacks).onSaveInstanceState
        {
            return call(host, size);
        }
    }
    std::ptr::null_mut()
}

/// Android frees the `ANativeActivity` after this.
unsafe extern "C" fn on_destroy(activity: *mut ANativeActivity) {
    if host(activity, |_| ()).is_some() {
        // SAFETY: on the UI thread, with the activity still there.
        unsafe { detach() };
        log::info!("the activity is gone");
    } else {
        log::info!("a replaced activity is gone");
    }
}

/// For an activity android-activity works with directly: does not wait for
/// `android_main`, which never returns.
unsafe extern "C" fn ignore_destroy(_activity: *mut ANativeActivity) {}
