//! The app while the activity has no window.
//!
//! eframe runs the app only while the activity has a window: Android takes
//! the window's surface away when the app goes to the background or the
//! screen turns off, and eframe then runs no frames until it is back. The
//! music plays on in librespot's threads, but the app would stop following
//! it: the notification would keep the last song, and its buttons would
//! wait for the app to be opened again.
//!
//! So while there is no window this thread runs the app as the desktop's
//! tray does (`fastframe_shell`): one headless tick at a time, on an egui
//! context of its own, as often as the app asks for one. `MainActivity`
//! reports the surface going and coming back ([`nativeWindow`]); Android
//! waits for eframe to let the surface go before it reports it gone, so
//! eframe and this thread never run the app at the same time. The app sits
//! behind one lock all the same.
//!
//! [`nativeWindow`]: Java_io_github_numberenchantress_sirensong_MainActivity_nativeWindow

use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use eframe::egui;
use fastframe_shell::{HEADLESS_TICK, Headless, Resident as _};
use jni::JNIEnv;
use jni::objects::JClass;
use jni::sys::jboolean;
use spotifast::app::App;
use spotifast::backend::Waker;

use crate::media::{self, Media};

/// The app and what the shell keeps beside it, shared by eframe's frames
/// and the background ticks.
pub struct Core {
    pub app: App,
    pub media: Media,
    /// The demo build's stand-ins for librespot and the music.
    #[cfg(feature = "demo")]
    pub demo: crate::demo_engine::Engine,
    #[cfg(feature = "demo")]
    pub tone: crate::tone::Tone,
}

impl Core {
    /// One frame or tick: the media buttons pressed since the last, then
    /// `run`, then what the notification shows.
    pub fn frame<T>(&mut self, ctx: &egui::Context, run: impl FnOnce(&mut App) -> T) -> T {
        if media::take_commands(&mut self.app) {
            self.media.sought();
        }
        #[cfg(feature = "demo")]
        self.demo.run(&mut self.app);
        let answer = run(&mut self.app);
        self.media.sync(&self.app, ctx);
        #[cfg(feature = "demo")]
        self.tone.sync(self.media.playing());
        answer
    }
}

pub type Shared = Arc<Mutex<Core>>;

pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Whether eframe has a window, and what wakes the background thread.
struct State {
    /// The activity has a window: eframe runs the app.
    shown: bool,
    /// A media button was pressed: tick now.
    poked: bool,
    /// The soonest repaint the app asked of the background context.
    repaint: Option<Instant>,
}

static STATE: Mutex<State> = Mutex::new(State {
    shown: true,
    poked: false,
    repaint: None,
});
static RING: Condvar = Condvar::new();

/// What [`nativeWindow`] works on: the app, its waker, and the background
/// context the waker repaints while there is no window.
///
/// [`nativeWindow`]: Java_io_github_numberenchantress_sirensong_MainActivity_nativeWindow
struct Runner {
    core: Shared,
    waker: Waker,
    ctx: egui::Context,
}

static RUNNER: OnceLock<Runner> = OnceLock::new();

/// Starts the thread that runs the app while there is no window.
pub fn start(core: Shared, waker: Waker) {
    let ctx = egui::Context::default();
    // The app's repaint requests and the backend's wakes (through the
    // waker, attached to this context while there is no window) bring the
    // next tick forward.
    ctx.set_request_repaint_callback(|info| {
        let at = Instant::now() + info.delay;
        let mut state = lock(&STATE);
        state.repaint = Some(state.repaint.map_or(at, |soonest| soonest.min(at)));
        RING.notify_all();
    });
    let runner = Runner { core, waker, ctx };
    let thread_core = Arc::clone(&runner.core);
    let thread_ctx = runner.ctx.clone();
    if RUNNER.set(runner).is_err() {
        return;
    }
    if let Err(error) = std::thread::Builder::new()
        .name("sirensong-background".into())
        .spawn(move || run(&thread_core, &thread_ctx))
    {
        log::error!("unable to start the background thread: {error}");
    }
}

/// A media button was pressed: the next frame or tick takes it at once.
pub fn wake() {
    lock(&STATE).poked = true;
    RING.notify_all();
    if let Some(ctx) = crate::bridge::context() {
        ctx.request_repaint();
    }
}

/// `MainActivity.nativeWindow(shown)`, on Android's UI thread: the window's
/// surface is about to come back, or eframe has just let it go.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_numberenchantress_sirensong_MainActivity_nativeWindow(
    _env: JNIEnv,
    _class: JClass,
    shown: jboolean,
) {
    let shown = shown != 0;
    lock(&STATE).shown = shown;
    RING.notify_all();
    let Some(runner) = RUNNER.get() else {
        return;
    };
    if shown {
        // Waits for a tick in progress, so the window's first frame comes
        // after it.
        lock(&runner.core).app.window_hidden = false;
        if let Some(ctx) = crate::bridge::context() {
            runner.waker.attach(ctx);
        }
        log::info!("window back: the app runs in its frames again");
    } else {
        runner.waker.attach(&runner.ctx);
    }
}

/// `MainActivity.nativeSave()`, on Android's UI thread: the process is about
/// to end, so what the app remembers goes to disk first.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_numberenchantress_sirensong_MainActivity_nativeSave(
    _env: JNIEnv,
    _class: JClass,
) {
    if let Some(runner) = RUNNER.get() {
        let mut core = lock(&runner.core);
        core.app.save_state();
        core.app.flush_files();
    }
}

fn run(core: &Shared, ctx: &egui::Context) {
    loop {
        {
            let mut state = lock(&STATE);
            while state.shown {
                state = RING
                    .wait(state)
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
            }
        }
        log::info!("no window: the app runs in the background");
        {
            let mut core = lock(core);
            core.app.window_hidden = true;
            // Android may end a background app at any time.
            core.app.save_state();
        }
        while let Some(wait) = tick(core, ctx) {
            let now = Instant::now();
            let until = now
                .checked_add(wait)
                .unwrap_or_else(|| now + Duration::from_secs(3_600));
            if !sleep(until) {
                break;
            }
        }
    }
}

/// One headless tick, unless the window is back. Returns how long the app
/// may sleep after it.
fn tick(core: &Shared, ctx: &egui::Context) -> Option<Duration> {
    {
        let mut state = lock(&STATE);
        if state.shown {
            return None;
        }
        state.poked = false;
        state.repaint = None;
    }
    let mut core = lock(core);
    // One egui pass per tick, so what the tick asks of the context (repaint
    // requests, viewport commands, textures) is let go when it ends.
    ctx.begin_pass(egui::RawInput::default());
    let answer = core.frame(ctx, |app| app.headless_frame(ctx));
    let mut output = ctx.end_pass();
    output.textures_delta.clear();
    match answer {
        // A phone has no way to open a window from the background: the
        // activity brings it back.
        Headless::Wait | Headless::Show => Some(HEADLESS_TICK),
        Headless::WaitFor(wait) => Some(wait),
        Headless::Quit => {
            log::info!("quitting from the background");
            core.app.shutdown();
            std::process::exit(0);
        }
    }
}

/// Sleeps until `until`, a repaint the app asked for, or a media button,
/// but at least [`HEADLESS_TICK`] unless a button was pressed. Returns
/// `false` when the window came back.
fn sleep(until: Instant) -> bool {
    let earliest = Instant::now() + HEADLESS_TICK;
    let mut state = lock(&STATE);
    loop {
        if state.shown {
            return false;
        }
        if state.poked {
            return true;
        }
        let due = state
            .repaint
            .map_or(until, |repaint| repaint.max(earliest).min(until));
        let now = Instant::now();
        if due <= now {
            return true;
        }
        state = RING
            .wait_timeout(state, due - now)
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .0;
    }
}
