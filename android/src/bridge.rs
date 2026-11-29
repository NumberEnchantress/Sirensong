//! The Java side of the activity (`MainActivity.java`) and the Rust side
//! talking to each other.
//!
//! The activity reports the window's insets (status bar, navigation bar,
//! display cutout and keyboard) through [`nativeInsets`]; [`take_input`]
//! makes them egui's safe area.
//!
//! [`nativeInsets`]: Java_io_github_numberenchantress_sirensong_MainActivity_nativeInsets

use std::sync::{Mutex, OnceLock};

use eframe::egui;
use jni::JNIEnv;
use jni::objects::JClass;
use jni::sys::jint;

/// Input from the Java side waiting for the next frame.
struct Pending {
    /// The window's insets in pixels: left, top, right, bottom.
    insets: Option<[i32; 4]>,
}

static PENDING: Mutex<Pending> = Mutex::new(Pending { insets: None });

/// The window's context, so input arriving on Android's UI thread wakes the
/// event loop.
static CONTEXT: OnceLock<egui::Context> = OnceLock::new();

/// Called once the window's context exists.
pub fn attach(ctx: &egui::Context) {
    let _ = CONTEXT.set(ctx.clone());
}

fn push(change: impl FnOnce(&mut Pending)) {
    if let Ok(mut pending) = PENDING.lock() {
        change(&mut pending);
    }
    if let Some(ctx) = CONTEXT.get() {
        ctx.request_repaint();
    }
}

/// `MainActivity.nativeInsets(left, top, right, bottom)` in pixels, on
/// Android's UI thread, whenever the window's insets change.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_numberenchantress_sirensong_MainActivity_nativeInsets(
    _env: JNIEnv,
    _class: JClass,
    left: jint,
    top: jint,
    right: jint,
    bottom: jint,
) {
    push(|pending| pending.insets = Some([left, top, right, bottom]));
}

/// Hands egui the window's insets, when they changed since the last frame.
pub fn take_input(ctx: &egui::Context, raw_input: &mut egui::RawInput) {
    let insets = match PENDING.lock() {
        Ok(mut pending) => pending.insets.take(),
        Err(_) => return,
    };
    if let Some([left, top, right, bottom]) = insets {
        log::debug!("window insets: {left} {top} {right} {bottom} px");
        let points = |pixels: i32| pixels.max(0) as f32 / ctx.pixels_per_point();
        raw_input.safe_area_insets = Some(egui::SafeAreaInsets(egui::epaint::MarginF32 {
            left: points(left),
            top: points(top),
            right: points(right),
            bottom: points(bottom),
        }));
    }
}
