//! Opens links and folders with the desktop.
//!
//! Other platforms use the `open` crate. Windows uses `ShellExecuteW` because
//! the crate's PowerShell launcher can be unavailable (#107), while
//! `cmd /c start` expands percent-encoded URL segments as environment
//! variables. Android sends an `ACTION_VIEW` intent, as the crate runs
//! `xdg-open` there, which Android does not have.

use std::ffi::OsStr;
use std::io;

/// Opens a URL or a path in whatever the desktop uses for it.
#[cfg(not(any(windows, target_os = "android")))]
pub fn open(target: impl AsRef<OsStr>) -> io::Result<()> {
    // A test never opens anything on the desktop.
    if cfg!(test) {
        return Ok(());
    }
    open::that(target.as_ref())
}

/// Opens a URL or a path in whatever the desktop uses for it.
#[cfg(windows)]
pub fn open(target: impl AsRef<OsStr>) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    fn wide(text: &OsStr) -> Vec<u16> {
        text.encode_wide().chain(std::iter::once(0)).collect()
    }

    // A test never opens anything on the desktop.
    if cfg!(test) {
        return Ok(());
    }
    // Shell extensions may require COM. Keep an existing apartment mode if
    // the worker thread was already initialized.
    unsafe { CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32) };

    let file = wide(target.as_ref());
    let verb = wide(OsStr::new("open"));
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    // Anything above 32 opened. At or below it the value is one of the
    // old SE_ERR_ codes, which the thread's last error carries too.
    if result as isize > 32 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// Opens a URL in the app Android picks for it, usually the browser, with
/// an `ACTION_VIEW` intent. Paths are not supported: an app's folders are
/// private to it.
#[cfg(target_os = "android")]
pub fn open(target: impl AsRef<OsStr>) -> io::Result<()> {
    use jni::objects::{JObject, JValue};

    let url = target
        .as_ref()
        .to_str()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "not UTF-8"))?;
    let failed = |error: jni::errors::Error| io::Error::other(error.to_string());
    let context = ndk_context::android_context();
    // SAFETY: android-activity records the process's VM and a global
    // reference to the application before the app starts; both live as
    // long as the process.
    let vm = unsafe { jni::JavaVM::from_raw(context.vm().cast()) }.map_err(failed)?;
    let mut env = vm.attach_current_thread().map_err(failed)?;
    let application = unsafe { JObject::from_raw(context.context().cast()) };
    let result: jni::errors::Result<()> = (|| {
        let text = env.new_string(url)?;
        let uri = env
            .call_static_method(
                "android/net/Uri",
                "parse",
                "(Ljava/lang/String;)Landroid/net/Uri;",
                &[JValue::Object(&text)],
            )?
            .l()?;
        let action = env.new_string("android.intent.action.VIEW")?;
        let intent = env.new_object(
            "android/content/Intent",
            "(Ljava/lang/String;Landroid/net/Uri;)V",
            &[JValue::Object(&action), JValue::Object(&uri)],
        )?;
        // Started from the application rather than an activity, the
        // browser needs a task of its own.
        const FLAG_ACTIVITY_NEW_TASK: i32 = 0x1000_0000;
        env.call_method(
            &intent,
            "addFlags",
            "(I)Landroid/content/Intent;",
            &[JValue::Int(FLAG_ACTIVITY_NEW_TASK)],
        )?;
        env.call_method(
            &application,
            "startActivity",
            "(Landroid/content/Intent;)V",
            &[JValue::Object(&intent)],
        )?;
        Ok(())
    })();
    // No app for the link throws ActivityNotFoundException.
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_clear();
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "no app opens this link",
        ));
    }
    result.map_err(failed)
}
