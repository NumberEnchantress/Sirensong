//! Sirensong on Android: the native library NativeActivity loads.
//!
//! It runs the desktop app's [`App`](spotifast::app::App) in the activity's
//! window, with its folders in the app's private storage. The layout is
//! still the desktop's. Built with the `demo` feature, it starts signed in
//! to invented data instead, in a folder of its own, so the library and
//! playlist views can be tried without an account.

#[cfg(target_os = "android")]
mod bridge;

#[cfg(target_os = "android")]
mod android {
    use eframe::egui;
    use spotifast::app::{App, AppOptions};
    use spotifast::backend::Waker;
    use spotifast::paths::AppDirs;
    use spotifast::settings::Settings;
    use winit::platform::android::activity::AndroidApp;

    use crate::bridge;

    /// Called by android-activity on its own thread once the activity starts.
    #[unsafe(no_mangle)]
    fn android_main(android: AndroidApp) {
        android_logger::init_once(
            android_logger::Config::default()
                .with_max_level(log::LevelFilter::Info)
                .with_tag("sirensong"),
        );
        // A panic would otherwise vanish with stderr.
        std::panic::set_hook(Box::new(|info| {
            log::error!("panic: {info}");
        }));

        bridge::set_activity(android.activity_as_ptr());
        let dirs = app_dirs(&android);
        if let Err(error) = dirs.ensure() {
            log::warn!("unable to create the application directories: {error}");
        }
        let settings = Settings::load(&dirs.settings_file());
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
        let waker = Waker::default();
        let mut app = App::new(&waker, dirs, settings, options);
        app.install_fork_themes();
        app.load_custom_themes(&waker);
        #[cfg(feature = "demo")]
        {
            spotifast::demo::populate(&mut app);
            spotifast::demo::apply_flags(&mut app, None, None);
        }
        let shell = Shell {
            app: Box::new(app),
            keyboard: bridge::Keyboard::default(),
        };

        let options = eframe::NativeOptions {
            android_app: Some(android),
            ..Default::default()
        };
        let result = eframe::run_native(
            "Sirensong",
            options,
            Box::new(move |cc| {
                let mut shell = shell;
                waker.attach(&cc.egui_ctx);
                bridge::attach(&cc.egui_ctx);
                shell.app.attach(&cc.egui_ctx);
                Ok(Box::new(shell))
            }),
        );
        if let Err(err) = result {
            log::error!("eframe stopped: {err}");
        }
        // winit 0.30 does not end the loop when the activity is destroyed
        // (MainActivity.java ends the process then), but if eframe ever
        // returns: winit allows one event loop per process, so a later
        // launch into this process could not open a window again. End the
        // process and let the next launch start a fresh one.
        log::info!("activity finished, exiting");
        std::process::exit(0);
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
    /// it, plus the soft keyboard and the window's insets.
    struct Shell {
        app: Box<App>,
        keyboard: bridge::Keyboard,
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
            self.app.background_frame(ctx);
        }

        fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
            // eframe's root Ui spans the whole window, under the status
            // bar, the cutout and the navigation bar; the app's panels go
            // in the part they leave free (`MainActivity` reports them).
            let free = ui.ctx().content_rect();
            ui.scope_builder(egui::UiBuilder::new().max_rect(free), |ui| {
                self.app.frame_ui(ui);
            });
            self.keyboard.sync(ui.ctx());
        }

        /// The app paints its own ground; this only shows before it does.
        fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
            egui::Color32::from_rgb(12, 12, 12).to_normalized_gamma_f32()
        }

        fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
            self.app.save_state();
            self.app.flush_files();
        }
    }
}
