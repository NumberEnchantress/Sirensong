//! Lets the music outlive the activity.
//!
//! android-activity answers the activity's destruction by waiting for
//! `android_main` to return, which it never does: winit ignores the
//! destruction. The wait is on Android's UI thread, so nothing in the
//! process would answer again. The manifest therefore names
//! [`sirensong_on_create`] as NativeActivity's entry point
//! (`android.app.func_name`). It starts android-activity as usual and then
//! replaces that one callback with one that does not wait. The app, behind
//! its lock, goes on in the background thread (`background.rs`).
//!
//! `MainActivity` decides whether the process goes on (a song plays) or
//! ends. winit allows one event loop per process, so a process that has
//! lost its activity never gets another: the next launch ends it first.

use std::ffi::c_void;

/// The start of the NDK's `ANativeActivityCallbacks`, as far as `onDestroy`.
#[repr(C)]
struct Callbacks {
    before_destroy: [*mut c_void; 5],
    on_destroy: Option<unsafe extern "C" fn(*mut Activity)>,
}

/// The start of the NDK's `ANativeActivity`.
#[repr(C)]
pub struct Activity {
    callbacks: *mut Callbacks,
}

unsafe extern "C" {
    fn ANativeActivity_onCreate(activity: *mut Activity, state: *const c_void, size: usize);
}

/// NativeActivity's entry point, on Android's UI thread.
///
/// # Safety
///
/// Android calls it with its own `ANativeActivity`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sirensong_on_create(
    activity: *mut Activity,
    state: *const c_void,
    size: usize,
) {
    // SAFETY: Android's arguments, passed on as they came. The callbacks
    // table belongs to the activity and is filled in by this call; both
    // structs above follow the NDK's native_activity.h.
    unsafe {
        ANativeActivity_onCreate(activity, state, size);
        (*(*activity).callbacks).on_destroy = Some(on_destroy);
    }
}

/// Android frees the `ANativeActivity` after this. android-activity keeps a
/// global reference of its own to the Java activity, and gets no further
/// callbacks; its window and input queue are already gone.
unsafe extern "C" fn on_destroy(_activity: *mut Activity) {
    log::info!("the activity is gone");
}
