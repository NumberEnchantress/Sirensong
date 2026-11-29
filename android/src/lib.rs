//! Sirensong on Android: the native library NativeActivity loads.
//!
//! For now this is a window that reads the desktop app's settings from the
//! app's own folders and shows where they are, with a tap counter, to prove
//! the link to the `spotifast` library alongside the build, the packaging
//! and the activity lifecycle (Home and back, and a rotation). The real app
//! comes in later.

#[cfg(target_os = "android")]
mod android {
    use eframe::egui;
    use spotifast::paths::AppDirs;
    use spotifast::settings::Settings;
    use winit::platform::android::activity::AndroidApp;

    /// Called by android-activity on its own thread once the activity starts.
    #[unsafe(no_mangle)]
    fn android_main(app: AndroidApp) {
        android_logger::init_once(
            android_logger::Config::default()
                .with_max_level(log::LevelFilter::Info)
                .with_tag("sirensong"),
        );
        // A panic would otherwise vanish with stderr.
        std::panic::set_hook(Box::new(|info| {
            log::error!("panic: {info}");
        }));

        let dirs = app_dirs(&app);
        if let Err(error) = dirs.ensure() {
            log::warn!("unable to create the application directories: {error}");
        }
        let settings = Settings::load(&dirs.settings_file());
        log::info!(
            "Sirensong {} with settings at {}",
            env!("CARGO_PKG_VERSION"),
            dirs.settings_file().display()
        );
        let hello = Hello {
            taps: 0,
            settings_file: dirs.settings_file().display().to_string(),
            device_name: settings.device_name,
        };

        let options = eframe::NativeOptions {
            android_app: Some(app),
            ..Default::default()
        };
        if let Err(err) =
            eframe::run_native("Sirensong", options, Box::new(|_cc| Ok(Box::new(hello))))
        {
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
    /// on Android, so [`AppDirs::discover`] is never called here.
    fn app_dirs(app: &AndroidApp) -> AppDirs {
        // `/data/user/0/<application id>/files`; always set for an app.
        let files = app.internal_data_path().unwrap_or_default();
        let cache = files
            .parent()
            .map_or_else(|| files.join("cache"), |data| data.join("cache"));
        AppDirs {
            config: files.join("config"),
            state: files.join("state"),
            cache,
        }
    }

    struct Hello {
        taps: u32,
        settings_file: String,
        device_name: String,
    }

    impl eframe::App for Hello {
        fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
            egui::CentralPanel::default().show(ui, |ui| {
                // Keep clear of the status bar until safe areas are read.
                ui.add_space(48.0);
                ui.vertical_centered(|ui| {
                    ui.heading("Sirensong");
                    ui.label(env!("CARGO_PKG_VERSION"));
                    ui.add_space(16.0);
                    ui.label(format!("Device name: {}", self.device_name));
                    ui.label(format!("Settings: {}", self.settings_file));
                    ui.add_space(24.0);
                    let label = format!("Tapped {} times", self.taps);
                    if ui
                        .add(egui::Button::new(label).min_size(egui::vec2(200.0, 56.0)))
                        .clicked()
                    {
                        self.taps += 1;
                        log::info!("tap {}", self.taps);
                    }
                });
            });
        }
    }
}
