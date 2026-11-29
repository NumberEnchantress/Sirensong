//! Sirensong on Android: the native library NativeActivity loads.
//!
//! For now this is only a window with a label and a tap counter, to prove
//! the build, the packaging and the activity lifecycle (Home and back, and a
//! rotation). The real app comes in later.

#[cfg(target_os = "android")]
mod android {
    use eframe::egui;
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

        let options = eframe::NativeOptions {
            android_app: Some(app),
            ..Default::default()
        };
        if let Err(err) = eframe::run_native(
            "Sirensong",
            options,
            Box::new(|_cc| Ok(Box::<Hello>::default())),
        ) {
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

    #[derive(Default)]
    struct Hello {
        taps: u32,
    }

    impl eframe::App for Hello {
        fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
            egui::CentralPanel::default().show(ui, |ui| {
                // Keep clear of the status bar until safe areas are read.
                ui.add_space(48.0);
                ui.vertical_centered(|ui| {
                    ui.heading("Sirensong");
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
