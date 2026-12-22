# Sirensong on Android

The Android shell is two pieces in this folder:

- `sirensong-android`, a Rust `cdylib` (`Cargo.toml`, `src/lib.rs`). Android
  loads it as `libsirensong_android.so`, and `android_main` runs eframe on
  the NativeActivity's window. It is a member of the root workspace, so it
  shares `Cargo.lock` and the `[patch.crates-io]` forks; the root's
  `default-members` keeps a plain `cargo build` to the desktop app.
- A small Gradle project (`settings.gradle.kts`, `build.gradle.kts`, `app/`)
  that packages the library into an APK. Its Java is `MainActivity`, a
  `NativeActivity` with the soft keyboard, window insets and lifecycle
  workarounds below, and `PlaybackService`, which keeps the music playing
  in the background (Playback, below); the manifest names them and the
  library.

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

### A release for a phone

```
cargo ndk -t arm64-v8a -P 34 -o android/app/src/main/jniLibs build --release --locked -p sirensong-android
cd android
gradle assembleRelease
```

The APK is `android/app/build/outputs/apk/release/app-arm64-v8a-release.apk`.
Before sharing one:

- Keep only `libsirensong_android.so` in `jniLibs`. cargo-ndk also copies the
  keyring store's own library, which the app already has built in.
- Pass `--remap-path-prefix` (in `CARGO_ENCODED_RUSTFLAGS`) and, for the C
  code, `-ffile-prefix-map`, for the home folder, the Cargo folder and the
  checkout. Panic messages otherwise carry the building machine's paths.
  Then search the library for them.
- Raise `versionCode` with each release; it follows the round in
  `FORK_VERSION`. Android refuses a lower one.
- It is signed with the building machine's debug key until there is a release
  key. Every update has to carry the same key, so keep that file.

## Install and run

```
adb install -r android/app/build/outputs/apk/debug/app-x86_64-debug.apk
adb shell am start -n io.github.numberenchantress.sirensong/.MainActivity
adb logcat -s sirensong RustStdoutStderr
```

The library logs under the tag `sirensong`, panics included. For
librespot's crates it shows only that a warning or error came, and from
where; every other line has its Spotify URIs and the paths of its web
addresses cut out (`src/logcat.rs`). It cannot recognise a song title or a
name in free text, so do not log one.

## Lifecycle

- Rotation and most other configuration changes resize the window rather
  than recreate the activity (`android:configChanges` in the manifest). For
  one the manifest does not list, such as the system's bold text, Android
  recreates it: the process stays, and the app goes on in the new one.
- Leaving with Home keeps the activity. eframe drops the GL surface when the
  app is suspended and makes a new one when it resumes. Between the two it
  runs no frames, so the library runs the app itself meanwhile (Playback,
  below).
- Back moves the app to the background, as Android does for a root
  activity, rather than finishing the activity (`MainActivity`).
- When the activity is destroyed while a song plays (swiped away from the
  recent apps, say), the process and the music go on without it, as they do
  while a call has paused the song. The next launch, from the launcher or
  the notification, gives the running app a new activity: same process, and
  the music is not touched. With nothing playing, `MainActivity` saves and
  ends the process instead, and so does the service when it ends without an
  activity (Playback, below).
- winit 0.30 allows one event loop per process and ignores the activity's
  destruction, and android-activity allows one activity per `android_main`
  and keeps its native pointer, which Android frees. The manifest therefore
  names `sirensong_on_create` (`src/lifecycle.rs`) as NativeActivity's entry
  point. It starts android-activity once, on an `ANativeActivity` of its own
  that lives as long as the process, and passes on the events of whichever
  activity is the current one. To the event loop a new activity looks like a
  return from the background. `src/lifecycle.rs` lists what that rests on.
- What each reopening must not depend on: the Rust side keeps the
  `MainActivity` class, not an activity, and its static methods find the
  current one; the opener, the credential store and the audio output use the
  application. android-activity keeps the process's first Java activity for
  good, destroyed or not.
- `android_main` never returns and never unwinds: a panic, or eframe ending,
  ends the process.

Tested on an Android 16 emulator (x86_64, demo build, CheckJNI on), not yet
on a phone:

- 29 reopenings in one process, nine after a real swipe in the recent apps
  and twenty up to 0.9 s after the task was removed, eight of them before
  the old activity was gone: no crash, ANR or JNI error, and threads, file
  descriptors and memory level. AudioFlinger's count of frames played went
  on throughout.
- After a reopening: touch, the keyboard and search, rotation, a density
  change, Back, Home, the media controls. Reopened while paused, from the
  notification, and after 11 minutes away in forced deep idle.
- With malloc_debug filling and watching freed memory, three reopenings with
  rotations and density changes. Handing android-activity the real
  activities instead crashed in that test at the first configuration change.
- Each reopening that overlaps the old activity's destruction can leave one
  small object (`ViewRootImpl$W`) that Android's system process refers to
  until the app ends.
- With the keyboard up, a density change can leave the keyboard's space
  empty until the next return to the app, reopened or not.

## Playback

librespot plays through the app's own sink (`src/sink.rs`), fastframe-audio
and cpal, whose Android host is AAudio. Spotify Connect lists the phone as
a smartphone (`src/player.rs`).

Music plays on with the app in the background or the screen off:

- `PlaybackService` is a foreground service of type `mediaPlayback`. It
  starts with the first song played on the phone and stays in the
  foreground while a song plays or is paused here, so Android keeps the
  process, its network and its audio. After ten minutes paused, when
  playback moves to another device, or when the notification is swiped
  away while paused, it ends. Nothing restarts it, and it runs only in a
  process the activity started. While a call has paused the song, the ten
  minutes wait for its end.
- A `MediaSession` and a `Notification.MediaStyle` notification show the
  song's title, artist and cover (from `App::now_playing_shown`, the large
  cover fetched once per song, on metered connections too) in the notification shade,
  on the lock screen and in the system's media controls. Their Play, Pause,
  Next, Previous and seek bar, and a headset's buttons, become the player
  bar's own actions (`src/media.rs`). A wired headset's or a keyboard's
  media keys do nothing while the app is on the screen: they reach its
  window first, and winit's Android backend reports every key but the
  volume keys as handled.
- The service holds audio focus while playing. A call or another app's
  music pauses Sirensong; after a call or another short interruption it goes
  on, if it was playing before. Play pressed meanwhile takes the focus from
  another app, or waits for the end of a call; Pause pressed meanwhile keeps
  it paused. Unplugging headphones pauses it, and keeps it paused after a
  call.
- A navigation prompt or a notification sound does not lower the music:
  Android lowers no AAudio stream by itself, and the app's sink
  (`src/sink.rs`) has no way to play softer for a while.
- eframe runs no frames while the activity has no window (its surface goes
  when the app is in the background or the screen is off), so
  `src/background.rs` runs the app meanwhile, as the desktop's tray does:
  headless ticks on an egui context of its own, as often as the app asks
  (four a second while playing, at most two seconds apart otherwise).
  `MainActivity` reports the surface going (after eframe let it go) and
  coming back (before eframe gets it), and the app sits behind one lock,
  so eframe and the ticks never run it at the same time.
- No wake lock of the app's own; Android's audio server holds one while a
  stream plays. With the screen off, unplugged, deep idle forced and the app
  in the restricted standby bucket, 11 minutes played through on an
  emulator, song changes included, with and without an activity. The
  emulator's processor never sleeps and the demo needs no network, which
  deep idle cuts for apps without a foreground service: check both on a
  phone.
- Tried on that emulator with the demo build: focus taken by a shell
  program, a simulated call, the headphones' broadcast sent by hand as root,
  the notification dismissed, and seeking from the notification and by
  session command. Not tried: real headphones, Bluetooth, a real call, and
  any of it with librespot's player, whose pause and seek take time.
- Notifications are asked for once, at the first song played. Refused,
  the music plays all the same, and Android still shows the media controls
  in the shade and on the lock screen.

The demo build has no Spotify session, so `src/demo_engine.rs` plays the
demo playlist's songs in place of librespot, and `src/tone.rs` plays a
quiet beep each second through the app's sink while one plays. That tries
the notification, the lock screen, background playback and the output
without an account, but not librespot's player, the equalizer or the
volume.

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

- Permissions: `INTERNET`; `FOREGROUND_SERVICE`,
  `FOREGROUND_SERVICE_MEDIA_PLAYBACK` and `POST_NOTIFICATIONS` for
  playback. No wake lock, location, Bluetooth, nearby devices or package
  queries.
- No backup: `allowBackup` is off and `res/xml/data_extraction_rules.xml`
  excludes everything from cloud backup and device-to-device transfer, so
  settings, the sign-in store and caches stay on the phone.
- No update check: the desktop's check asks GitHub for desktop releases,
  which an APK cannot install, so it is off on Android (`src/updates.rs`).
- No Google Play services, Firebase, analytics or crash reporting. The
  Gradle project adds no libraries of its own; the media session and
  notification are the platform's own (`android.media.session`,
  `Notification.MediaStyle`), not AndroidX. The Android Gradle Plugin puts
  the Kotlin standard library on the runtime classpath.
- logcat: see Install and run.
- What librespot tells Spotify about the phone, read from its source and
  not yet captured: the client-token request (`clienttoken.spotify.com`)
  carries the device id, the Android release (`ro.build.version.release`)
  and fixed stand-ins (API level 31, "Pixel", "GF5KQ", "Google"). Its user
  agent names the release too. The access point hello says Linux; the login
  after it says Android, with the CPU family, librespot's build and the
  device id. No screen, real model, brand or installer. The device id is a
  hash of the device name, "Sirensong" unless changed.
- Spotify Connect discovery: the app never announces itself on the local
  network (librespot's zeroconf is not built). It looks for Cast, Sonos
  and Connect receivers by mDNS when the device list is opened or refreshed, with no setting to
  turn that off.

## Open items

- The application id is `io.github.numberenchantress.sirensong`; it cannot
  change once an APK is shared.
- No icon: Android's default.
- No accessibility: eframe's `accesskit` works only with GameActivity on
  Android.
