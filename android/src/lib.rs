//! Sirensong on Android: the native library NativeActivity loads.
//!
//! It runs the desktop app's [`App`](spotifast::app::App) in the activity's
//! window, with its folders in the app's private storage. The layout is
//! still the desktop's. Built with the `demo` feature, it starts signed in
//! to invented data instead, in a folder of its own, so the library and
//! playlist views can be tried without an account.
//!
//! Music plays on with the app in the background or the screen off:
//! `PlaybackService.java` keeps the process in the foreground while this
//! phone plays, with the media notification ([`media`]), and
//! [`background`] runs the app while the activity has no window.

#[cfg(target_os = "android")]
mod background;
#[cfg(target_os = "android")]
mod bridge;
#[cfg(all(target_os = "android", feature = "demo"))]
mod demo_engine;
#[cfg(target_os = "android")]
mod lifecycle;
#[cfg(target_os = "android")]
mod logcat;
#[cfg(target_os = "android")]
mod media;
#[cfg(all(target_os = "android", feature = "demo"))]
mod tone;

#[cfg(target_os = "android")]
mod android {
    use std::sync::{Arc, Mutex};

    use eframe::egui;
    use spotifast::app::{App, AppOptions};
    use spotifast::backend::Waker;
    use spotifast::crash_report;
    use spotifast::model::Dialog;
    use spotifast::paths::AppDirs;
    use spotifast::settings::Settings;
    use winit::platform::android::activity::AndroidApp;

    use crate::background::{self, Core, Shared, lock};
    use crate::bridge;
    use crate::media::Media;

    /// Called by android-activity on its own thread once the activity starts.
    ///
    /// It never returns nor unwinds: android-activity would then pass its
    /// activity, which is not Android's, to `ANativeActivity_finish`
    /// (lifecycle.rs).
    #[unsafe(no_mangle)]
    fn android_main(android: AndroidApp) {
        let ended = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(android)));
        // `_exit`, not `exit`: `exit` runs the C++ libraries' destructors
        // while Android's render threads still use what they destroy, and
        // one aborting made an ordinary end look like a crash, with a crash
        // notice at the next start. The app has saved what it keeps
        // (`Shell::on_exit`), and the log goes straight to logcat.
        unsafe extern "C" {
            fn _exit(status: std::ffi::c_int) -> !;
        }
        // SAFETY: bionic's `_exit`, which ends the process at once.
        unsafe { _exit(i32::from(ended.is_err())) }
    }

    /// Runs the app until eframe ends, which winit 0.30 does not let happen
    /// when an activity is destroyed.
    fn run(android: AndroidApp) {
        crate::logcat::init();
        bridge::set_class(android.activity_as_ptr());
        let dirs = app_dirs(&android);
        if let Err(error) = dirs.ensure() {
            log::warn!("unable to create the application directories: {error}");
        }
        // A panic would otherwise vanish with stderr, and a release build
        // ends at the first one: it goes to logcat, and to a file the next
        // start shows with a button that copies it.
        let panic_file = dirs.state.join(crash_report::PANIC_FILE);
        std::panic::set_hook(Box::new(move |info| {
            log::error!("panic: {info}");
            let thread = std::thread::current();
            let report = crash_report::panic_report(
                env!("CARGO_PKG_VERSION"),
                thread.name(),
                &crash_report::panic_message(info),
                info.location().map(ToString::to_string),
            );
            crash_report::keep(&panic_file, &report);
        }));
        // What the last run left: its panic, and what Android recorded of
        // its end (MainActivity.recordLastExit, before this thread started).
        let files = android.internal_data_path().unwrap_or_default();
        let last_crash = crash_report::take(&[
            dirs.state.join(crash_report::PANIC_FILE),
            files.join("last-java-crash.txt"),
            files.join("last-exit.txt"),
        ]);
        let mut settings = Settings::load(&dirs.settings_file());
        // One window, the main one: no mini player in its place or beside it.
        settings.winamp_window = false;
        settings.mini_player_beside = false;
        // The Library is a pane of its own: nothing hides it on a phone.
        settings.sidebar_visible = true;
        // The Connect device id is made from the name, so a phone called what
        // the computer is called would claim to be the same device.
        if settings.device_name == Settings::default().device_name {
            settings.device_name = "Sirensong phone".to_owned();
        }
        log::info!(
            "Sirensong {} with settings at {}",
            env!("CARGO_PKG_VERSION"),
            dirs.settings_file().display()
        );
        // Colour emoji, from the system's fonts, found off this thread.
        spotifast::emoji::install(false);

        // No tray, login item or desktop media controls on a phone.
        let options = AppOptions {
            restore_sign_in: !cfg!(feature = "demo"),
            media_controls: false,
            tray: false,
            autostart: false,
        };
        // A demo build takes `--demo-show` surfaces from a file beside the
        // settings, since an app on a phone gets no command line.
        #[cfg(feature = "demo")]
        let demo_show = std::fs::read_to_string(dirs.settings_file().with_file_name("demo-show"))
            .ok()
            .map(|text| text.trim().to_owned())
            .filter(|text| !text.is_empty());
        let waker = Waker::default();
        let mut app = App::new(&waker, dirs, settings, options);
        if let Some(report) = last_crash {
            log::info!("the last run ended in a crash; showing its report");
            app.dialog = Some(Dialog::LastCrash { report });
        }
        app.install_fork_themes();
        app.load_custom_themes(&waker);
        #[cfg(feature = "demo")]
        {
            spotifast::demo::populate(&mut app);
            spotifast::demo::apply_flags(&mut app, None, demo_show.as_deref());
            crate::demo_engine::start(&mut app);
        }
        let core: Shared = Arc::new(Mutex::new(Core {
            app,
            media: Media::default(),
            #[cfg(feature = "demo")]
            demo: crate::demo_engine::Engine::default(),
            #[cfg(feature = "demo")]
            tone: crate::tone::Tone::default(),
        }));
        background::start(Arc::clone(&core), waker.clone());
        let shell = Shell {
            core,
            keyboard: bridge::Keyboard::default(),
            back: bridge::Back::default(),
        };

        let options = eframe::NativeOptions {
            android_app: Some(android),
            ..Default::default()
        };
        let result = eframe::run_native(
            "Sirensong",
            options,
            Box::new(move |cc| {
                crate::lifecycle::app_made();
                waker.attach(&cc.egui_ctx);
                bridge::attach(&cc.egui_ctx);
                lock(&shell.core).app.attach(&cc.egui_ctx);
                Ok(Box::new(shell))
            }),
        );
        if let Err(err) = result {
            log::error!("eframe stopped: {err}");
        }
        // winit allows one event loop per process, so a later launch could
        // not open a window in this one again: the process ends.
        log::info!("the app ended, exiting");
    }

    /// The app's folders in its private storage: settings and state under
    /// `files/`, caches in `cache/` beside it, which Android may clear when
    /// space runs low. The per-user folders the desktop finds do not exist
    /// on Android, so [`AppDirs::discover`] is never called here. A demo
    /// build keeps its invented account in `files/demo` instead, away from
    /// a real one.
    fn app_dirs(app: &AndroidApp) -> AppDirs {
        // `/data/user/0/<application id>/files`; always set for an app.
        let files = app.internal_data_path().unwrap_or_default();
        if cfg!(feature = "demo") {
            let demo = files.join("demo");
            return AppDirs {
                config: demo.join("config"),
                state: demo.join("state"),
                cache: demo.join("cache"),
            };
        }
        let cache = files
            .parent()
            .map_or_else(|| files.join("cache"), |data| data.join("cache"));
        AppDirs {
            config: files.join("config"),
            state: files.join("state"),
            cache,
        }
    }

    /// The activity's window: the app, as the desktop's window shell runs
    /// it, plus the soft keyboard, the window's insets and the media
    /// notification. The background thread runs the same app while there
    /// is no window.
    struct Shell {
        core: Shared,
        keyboard: bridge::Keyboard,
        back: bridge::Back,
    }

    impl eframe::App for Shell {
        /// As on the desktop: egui's memory carries a zoom, which would be
        /// restored over the app's own.
        fn persist_egui_memory(&self) -> bool {
            false
        }

        fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
            self.keyboard.note_input(raw_input);
            bridge::take_input(ctx, raw_input);
        }

        fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
            lock(&self.core).frame(ctx, |app| {
                // A Spotify link shared with the app (MainActivity).
                if let Some(uri) = spotifast::ui::phone::share::take() {
                    log::info!("opening a shared link");
                    app.open_link(uri);
                }
                app.background_frame(ctx);
            });
        }

        fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
            // eframe's root Ui spans the whole window, under the status
            // bar, the cutout and the navigation bar; the app's panels go
            // in the part they leave free (`MainActivity` reports them).
            let free = ui.ctx().content_rect();
            let mut core = lock(&self.core);
            ui.scope_builder(egui::UiBuilder::new().max_rect(free), |ui| {
                core.app.frame_ui(ui);
            });
            drop(core);
            self.keyboard.sync(ui.ctx());
            self.back.sync(ui.ctx());
        }

        /// The app paints its own ground; this only shows before it does.
        fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
            egui::Color32::from_rgb(12, 12, 12).to_normalized_gamma_f32()
        }

        fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
            let mut core = lock(&self.core);
            core.app.save_state();
            core.app.flush_files();
        }
    }
}
