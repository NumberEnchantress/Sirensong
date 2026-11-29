# Sirensong on Android

The Android shell is two pieces in this folder:

- `sirensong-android`, a Rust `cdylib` (`Cargo.toml`, `src/lib.rs`). Android
  loads it as `libsirensong_android.so`, and `android_main` runs eframe on
  the NativeActivity's window. It is a member of the root workspace, so it
  shares `Cargo.lock` and the `[patch.crates-io]` forks; the root's
  `default-members` keeps a plain `cargo build` to the desktop app.
- A small Gradle project (`settings.gradle.kts`, `build.gradle.kts`, `app/`)
  that packages the library into an APK. Its only Java is
  `MainActivity`, a `NativeActivity` with the lifecycle workaround below;
  the manifest names it and the library.

For now the app is a window with a tap counter that reads the settings
through the desktop app's library (`spotifast`, built without its default
features) and shows where they are. It proves the link to the library, the
build, the packaging and the activity lifecycle; the real app comes next.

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

The library logs under the tag `sirensong`, panics included.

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

## Open items

- The application id is `io.github.numberenchantress.sirensong`; it cannot
  change once an APK is shared.
- No icon: Android's default.
- No safe-area handling yet: the window keeps a fixed gap at the top for the
  status bar.
- No accessibility: eframe's `accesskit` works only with GameActivity on
  Android.
