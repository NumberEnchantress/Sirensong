# Sirensong on Android

The Android shell is two pieces in this folder:

- `sirensong-android`, a Rust `cdylib` (`Cargo.toml`, `src/lib.rs`). Android
  loads it as `libsirensong_android.so`, and `android_main` runs eframe on
  the NativeActivity's window. It is a member of the root workspace, so it
  shares `Cargo.lock` and the `[patch.crates-io]` forks; the root's
  `default-members` keeps a plain `cargo build` to the desktop app.
- A small Gradle project (`settings.gradle.kts`, `build.gradle.kts`, `app/`)
  that packages the library into an APK. Its only Java is
  `MainActivity`, a `NativeActivity` with the soft keyboard, window insets
  and lifecycle workarounds below; the manifest names it and the library.

The library runs the desktop app (`spotifast`, built without its default
features) in the activity's window, with the desktop layout for now. Built
with the `demo` feature, it starts signed in to the desktop app's invented
demo data, in `files/demo`, so the views can be tried without an account.

The app's folders are in its private storage: settings and state under
`files/config` and `files/state`, caches in `cache/`, which Android may
clear when space runs low. `adb shell run-as
io.github.numberenchantress.sirensong ls files` lists them on a debug build.

## Toolchain

| Piece | Version used | Notes |
|---|---|---|
| Rust | as `rust-toolchain.toml` | with targets `x86_64-linux-android` (emulator) and `aarch64-linux-android` (phones) |
| cargo-ndk | 4.1.2 | `cargo install cargo-ndk` |
| Android NDK | r29 (29.0.14206865) | `ndkVersion` in `app/build.gradle.kts` must match |
| Android SDK | platform 36, build-tools 36 | the app needs Android 14 (API 34) or newer |
| JDK | 21 | |
| Gradle | 9.8.1 | a local installation; the project has no wrapper |
| Android Gradle Plugin | 9.4.1 | Gradle downloads it on the first build |

Every command below needs `ANDROID_HOME` (the SDK), `ANDROID_NDK_HOME` (the
NDK folder inside it, `ndk/29.0.14206865`) and `JAVA_HOME` (the JDK) in the
environment, or the SDK as `sdk.dir` in an untracked `android/local.properties`.

## Build

From the repository root, the library for both ABIs, copied into
`android/app/src/main/jniLibs/` (ignored by git):

```
cargo ndk -t x86_64 -t arm64-v8a -P 34 -o android/app/src/main/jniLibs build -p sirensong-android
```

For the demo build, add `--features demo` after `-p sirensong-android`.
Never share a demo APK as the app.

Then the APKs, from `android/`:

```
gradle assembleDebug
```

Gradle writes one debug-signed APK per ABI to
`android/app/build/outputs/apk/debug/`: `app-x86_64-debug.apk` for the
emulator and `app-arm64-v8a-debug.apk` for a phone. Gradle does not run
cargo, so build the library again after a Rust change.

## Install and run

```
adb install -r android/app/build/outputs/apk/debug/app-x86_64-debug.apk
adb shell am start -n io.github.numberenchantress.sirensong/.MainActivity
adb logcat -s sirensong RustStdoutStderr
```

The library logs under the tag `sirensong`, panics included. librespot's
crates log only warnings and errors there, and every line has its Spotify
URIs and the paths of its web addresses cut out (`src/logcat.rs`): logcat
never shows what is playing, the account, or a token.

## Lifecycle

- Rotation and other configuration changes resize the window rather than
  recreate the activity (`android:configChanges` in the manifest). winit
  allows one event loop per process, so a recreated activity could not open
  a window again.
- Leaving with Home keeps the activity. eframe drops the GL surface when the
  app is suspended and makes a new one when it resumes.
- Back moves the app to the background, as Android does for a root
  activity, rather than finishing the activity (`MainActivity`).
- winit 0.30 ignores the activity's destruction, so `android_main` never
  returns and `NativeActivity`'s `onDestroy`, which waits for it, would hang
  and leave the next launch stuck on the splash screen. `MainActivity` ends
  the process in `onDestroy` instead. If a new activity starts in the old
  process first, eframe fails to make a second event loop and
  `android_main` ends the process; Android then starts the activity again
  in a fresh one. Once playback runs in a service, ending the process here
  has to change.

## Soft keyboard

winit's NativeActivity backend shows the keyboard but delivers no text from
it: NativeActivity's view offers the keyboard no input connection, so
Gboard's composed words, autocorrections and suggestions go nowhere.
`MainActivity` adds an invisible view that offers one; it reports each
commit, composing text, deletion and key press to the library
(`nativeIme`), and `src/bridge.rs` hands them to egui as IME events for the
focused text field. The library shows and hides the keyboard through
`MainActivity.showKeyboard` as egui focuses and leaves a text field. The
view tells the keyboard nothing of the text around the cursor, so Gboard
cannot reopen an earlier word for correction; typing, autocorrection on
space, suggestions and Backspace work.

A tap in a focused field makes egui end the word in progress, which
egui-winit does by asking winit to hide the keyboard and show it again.
winit's hide covers the whole window, so `MainActivity` asks for the
keyboard once more after a short delay. A fix in winit's Android backend
would remove the flicker.

## Window insets

The app draws edge to edge (Android 15 and newer always do). `MainActivity`
reports the status bar, navigation bar, display cutout and keyboard insets
(`nativeInsets`); they become egui's safe area, and the app is drawn in the
rest of the window, so the layout also shrinks above the keyboard.

## Sign-in

Links open through `src/opener.rs`, which sends an `ACTION_VIEW` intent on
Android. Sign-in opens Spotify's page in the browser; Spotify then sends
the browser to the app's listener on `127.0.0.1`. While the app is the
previous app, the listener answers at once. If Android has frozen the app
in the meantime (it does so to cached apps after switching through others),
the browser waits until Sirensong is opened again, and the sign-in then
completes.

## Privacy

- The only permission is `INTERNET`.
- No backup: `allowBackup` is off and `res/xml/data_extraction_rules.xml`
  excludes everything from cloud backup and device-to-device transfer, so
  settings, the sign-in store and caches stay on the phone.
- No update check: the desktop's check asks GitHub for desktop releases,
  which an APK cannot install, so it is off on Android (`src/updates.rs`).
- No Google Play services, Firebase, analytics or crash reporting. The
  Gradle project adds no libraries of its own; the Android Gradle Plugin
  puts the Kotlin standard library on the runtime classpath.
- logcat: see Install and run.

## Open items

- The application id is `io.github.numberenchantress.sirensong`; it cannot
  change once an APK is shared.
- No icon: Android's default.
- No accessibility: eframe's `accesskit` works only with GameActivity on
  Android.
