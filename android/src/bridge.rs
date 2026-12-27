//! The Java side of the activity (`MainActivity.java`) and the Rust side
//! talking to each other.
//!
//! winit's NativeActivity backend shows the soft keyboard but hands the app
//! no text from it: NativeActivity's view offers the keyboard no input
//! connection, so Gboard's composed words, autocorrections and suggestions
//! go nowhere. `MainActivity` adds a view that does offer one and reports
//! what the keyboard does through [`nativeIme`]; [`take_input`] turns that
//! into egui's IME events for the focused text field. The activity also
//! reports the window's insets (status bar, navigation bar, display cutout
//! and keyboard) through [`nativeInsets`], which become egui's safe area.
//!
//! The other way, [`Keyboard`] shows and hides the keyboard for egui's
//! focused text field by calling `MainActivity.showKeyboard`.
//!
//! Back backgrounds the app, unless [`Back`] has told the activity the app
//! has a use for it (a phone pane other than the page on screen, picked
//! rows, or a page before this one); then it comes through [`nativeBack`] as egui's `BrowserBack` key.
//!
//! [`nativeIme`]: Java_io_github_numberenchantress_sirensong_MainActivity_nativeIme
//! [`nativeInsets`]: Java_io_github_numberenchantress_sirensong_MainActivity_nativeInsets
//! [`nativeBack`]: Java_io_github_numberenchantress_sirensong_MainActivity_nativeBack

use std::sync::{Mutex, OnceLock};

use eframe::egui;
use jni::JNIEnv;
use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use jni::sys::jint;

/// What the keyboard did, as `MainActivity` reports it.
enum ImeInput {
    /// Text to insert in place of the word being composed, if any.
    Commit(String),
    /// The word being composed, shown underlined in place of the last one.
    Preedit(String),
    /// Characters to delete before and after the cursor.
    Delete { before: usize, after: usize },
    /// A key the keyboard sent as a key press, such as Backspace on an
    /// empty word or Enter.
    Key { code: i32, down: bool, unicode: u32 },
}

/// Input from the Java side waiting for the next frame.
struct Pending {
    ime: Vec<ImeInput>,
    /// The window's insets in pixels: left, top, right, bottom.
    insets: Option<[i32; 4]>,
    /// Back presses for the app.
    back: usize,
}

static PENDING: Mutex<Pending> = Mutex::new(Pending {
    ime: Vec::new(),
    insets: None,
    back: 0,
});

/// The window's context, so input arriving on Android's UI thread wakes the
/// event loop.
static CONTEXT: OnceLock<egui::Context> = OnceLock::new();

/// The `MainActivity` class, for its static methods. They find the activity
/// there is now, if any: it can go and come back while the process lives.
static CLASS: OnceLock<GlobalRef> = OnceLock::new();

/// Called from `android_main` with `AndroidApp::activity_as_ptr`.
pub fn set_class(activity: *mut std::ffi::c_void) {
    let class = with_env(|env| {
        // SAFETY: android-activity's own global reference, which it keeps.
        let activity = unsafe { JObject::from_raw(activity.cast()) };
        let class = env.get_object_class(&activity)?;
        env.new_global_ref(class)
    });
    match class {
        Ok(class) => {
            let _ = CLASS.set(class);
        }
        Err(error) => log::error!("MainActivity's class: {error}"),
    }
}

/// Called once the window's context exists.
pub fn attach(ctx: &egui::Context) {
    let _ = CONTEXT.set(ctx.clone());
}

/// The window's context, once eframe made it.
pub fn context() -> Option<&'static egui::Context> {
    CONTEXT.get()
}

fn push(change: impl FnOnce(&mut Pending)) {
    if let Ok(mut pending) = PENDING.lock() {
        change(&mut pending);
    }
    if let Some(ctx) = CONTEXT.get() {
        ctx.request_repaint();
    }
}

/// `MainActivity.nativeIme(kind, text, a, b)`, on Android's UI thread.
///
/// `kind` 0 commits `text`, 1 sets the word being composed to `text`, 2
/// deletes `a` characters before the cursor and `b` after it, 3 is a key
/// press: key code `a`, with `b` the character it types (0 for none) or -1
/// for a release.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_numberenchantress_sirensong_MainActivity_nativeIme(
    mut env: JNIEnv,
    _class: JClass,
    kind: jint,
    text: JString,
    a: jint,
    b: jint,
) {
    let text: String = if text.is_null() {
        String::new()
    } else {
        env.get_string(&text).map(Into::into).unwrap_or_default()
    };
    let input = match kind {
        0 => ImeInput::Commit(text),
        1 => ImeInput::Preedit(text),
        2 => ImeInput::Delete {
            before: usize::try_from(a).unwrap_or(0),
            after: usize::try_from(b).unwrap_or(0),
        },
        3 => ImeInput::Key {
            code: a,
            down: b >= 0,
            unicode: u32::try_from(b).unwrap_or(0),
        },
        _ => return,
    };
    push(|pending| pending.ime.push(input));
}

/// `MainActivity.nativeShared(text)`, on Android's UI thread: text shared
/// with the app, or a link it was asked to open. Whatever Spotify link is
/// in it opens at the next frame.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_numberenchantress_sirensong_MainActivity_nativeShared(
    mut env: JNIEnv,
    _class: JClass,
    text: JString,
) {
    if text.is_null() {
        return;
    }
    let text: String = env.get_string(&text).map(Into::into).unwrap_or_default();
    if spotifast::ui::phone::share::receive(&text) {
        if let Some(ctx) = CONTEXT.get() {
            ctx.request_repaint();
        }
    } else {
        log::info!("shared text holds no Spotify link");
    }
}

/// `MainActivity.nativeNetwork(connection)`, from Android's network
/// callback: 1 no connection, 2 a free one (Wi-Fi), 3 a metered one.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_numberenchantress_sirensong_MainActivity_nativeNetwork(
    _env: JNIEnv,
    _class: JClass,
    connection: jint,
) {
    use spotifast::ui::phone::network::{self, Connection};
    let connection = match connection {
        1 => Connection::None,
        2 => Connection::Unmetered,
        3 => Connection::Metered,
        _ => Connection::Unknown,
    };
    // Android calls again for every change in signal strength.
    if network::connection() != connection {
        log::info!("the network: {connection:?}");
        network::set(connection);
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

/// `MainActivity.nativeBack()`, on Android's UI thread: Back, while [`Back`]
/// has said the app takes it.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_numberenchantress_sirensong_MainActivity_nativeBack(
    _env: JNIEnv,
    _class: JClass,
) {
    push(|pending| pending.back += 1);
}

/// Hands egui the keyboard's text and the window's insets since the last
/// frame.
pub fn take_input(ctx: &egui::Context, raw_input: &mut egui::RawInput) {
    // A Back key (three-button navigation, a hardware key) also reaches
    // winit, which passes it on as `BrowserBack`; the activity's callback
    // sends the same press through `nativeBack`. Only that one counts, or
    // one Back would go back twice.
    raw_input.events.retain(|event| {
        !matches!(
            event,
            egui::Event::Key {
                key: egui::Key::BrowserBack,
                ..
            }
        )
    });
    let (ime, insets, back) = match PENDING.lock() {
        Ok(mut pending) => (
            std::mem::take(&mut pending.ime),
            pending.insets.take(),
            std::mem::take(&mut pending.back),
        ),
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
    let modifiers = ctx.input(|input| input.modifiers);
    for _ in 0..back {
        press(raw_input, egui::Key::BrowserBack, egui::Modifiers::NONE);
    }
    for input in ime {
        match input {
            // egui leaves a committed or composed line break alone; it is
            // the keyboard's Enter.
            ImeInput::Commit(text) if text == "\n" => {
                press(raw_input, egui::Key::Enter, modifiers);
            }
            ImeInput::Commit(text) => raw_input
                .events
                .push(egui::Event::Ime(egui::ImeEvent::Commit(text))),
            ImeInput::Preedit(text) => {
                raw_input
                    .events
                    .push(egui::Event::Ime(egui::ImeEvent::Preedit {
                        text,
                        active_range_chars: None,
                    }))
            }
            ImeInput::Delete { before, after } => {
                raw_input
                    .events
                    .push(egui::Event::Ime(egui::ImeEvent::DeleteSurrounding {
                        before_chars: before,
                        after_chars: after,
                    }))
            }
            ImeInput::Key {
                code,
                down,
                unicode,
            } => {
                if let Some(key) = key_for(code) {
                    raw_input.events.push(egui::Event::Key {
                        key,
                        physical_key: None,
                        pressed: down,
                        repeat: false,
                        modifiers,
                    });
                } else if down
                    && let Some(character) = char::from_u32(unicode)
                    && !character.is_control()
                {
                    raw_input.events.push(egui::Event::Text(character.into()));
                }
            }
        }
    }
}

fn press(raw_input: &mut egui::RawInput, key: egui::Key, modifiers: egui::Modifiers) {
    for pressed in [true, false] {
        raw_input.events.push(egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        });
    }
}

/// The egui key for an Android key code the keyboard sends as a key press.
fn key_for(code: i32) -> Option<egui::Key> {
    // android.view.KeyEvent's KEYCODE_ constants.
    Some(match code {
        67 => egui::Key::Backspace,
        112 => egui::Key::Delete,
        66 | 160 => egui::Key::Enter,
        61 => egui::Key::Tab,
        111 => egui::Key::Escape,
        19 => egui::Key::ArrowUp,
        20 => egui::Key::ArrowDown,
        21 => egui::Key::ArrowLeft,
        22 => egui::Key::ArrowRight,
        122 => egui::Key::Home,
        123 => egui::Key::End,
        _ => return None,
    })
}

/// Shows the soft keyboard while egui has a text field focused, and hides
/// it when the field lets go.
#[derive(Default)]
pub struct Keyboard {
    /// The text field the keyboard is shown for.
    shown_for: Option<egui::Id>,
    /// Where fingers went down since the last frame, in points.
    presses: Vec<egui::Pos2>,
}

impl Keyboard {
    /// Notes the touches in this frame's input: tapping a field that still
    /// has the focus shows the keyboard again after the user put it away.
    pub fn note_input(&mut self, raw_input: &egui::RawInput) {
        self.presses
            .extend(raw_input.events.iter().filter_map(|event| match event {
                egui::Event::PointerButton {
                    pos, pressed: true, ..
                }
                | egui::Event::Touch {
                    pos,
                    phase: egui::TouchPhase::Start,
                    ..
                } => Some(*pos),
                _ => None,
            }));
    }

    /// After the frame is drawn: what egui asked of the keyboard.
    pub fn sync(&mut self, ctx: &egui::Context) {
        let ime = ctx.output(|output| output.ime);
        let focused = ctx.memory(|memory| memory.focused());
        let presses = std::mem::take(&mut self.presses);
        match (ime, focused) {
            (Some(ime), Some(field)) => {
                // Only a touch on the field: one that scrolls the results
                // leaves the keyboard put away.
                let touched = spotifast::ui::phone::reopens_keyboard(&presses, ime.rect);
                // A new field, a tap in the field (which may move the
                // cursor, or ask for the keyboard back after Back put it
                // away), or egui ending the word in progress: the keyboard
                // starts over.
                if self.shown_for != Some(field) || touched || ime.should_interrupt_composition {
                    self.shown_for = Some(field);
                    show_keyboard(true, ime.purpose == egui::IMEPurpose::Password);
                }
            }
            _ => {
                if self.shown_for.take().is_some() {
                    show_keyboard(false, false);
                }
            }
        }
    }
}

/// `MainActivity.showKeyboard(show, password)`.
/// Tells the activity whether Back is the app's: true while a phone pane
/// other than the page is on screen, or the page has picked rows or one
/// before it.
#[derive(Default)]
pub struct Back {
    /// What the activity was last told.
    in_app: bool,
}

impl Back {
    /// After the frame is drawn.
    pub fn sync(&mut self, ctx: &egui::Context) {
        let in_app = spotifast::ui::phone::panes::back_stays_in_app(ctx);
        if in_app == self.in_app {
            return;
        }
        if let Err(error) = with_env(|env| {
            call_main_activity(env, "setBackInApp", "(Z)V", &[JValue::Bool(in_app.into())])
        }) {
            log::warn!("unable to hand Back to the app: {error}");
            return;
        }
        self.in_app = in_app;
    }
}

fn show_keyboard(show: bool, password: bool) {
    if let Err(error) = with_env(|env| {
        call_main_activity(
            env,
            "showKeyboard",
            "(ZZ)V",
            &[JValue::Bool(show.into()), JValue::Bool(password.into())],
        )
    }) {
        log::warn!("unable to show or hide the keyboard: {error}");
    }
}

/// Runs `call` on this thread's JNI environment. The local references it
/// makes are let go when it is done.
pub fn with_env<T>(
    call: impl FnOnce(&mut JNIEnv) -> jni::errors::Result<T>,
) -> jni::errors::Result<T> {
    // SAFETY: android-activity recorded the process's VM before
    // android_main ran.
    let vm = unsafe { jni::JavaVM::from_raw(ndk_context::android_context().vm().cast()) }?;
    let mut env = vm.attach_current_thread_permanently()?;
    env.with_local_frame(16, call)
}

/// Calls a static method of `MainActivity` that returns nothing.
pub fn call_main_activity(
    env: &mut JNIEnv,
    name: &str,
    signature: &str,
    arguments: &[JValue],
) -> jni::errors::Result<()> {
    let Some(class) = CLASS.get() else {
        return Err(jni::errors::Error::NullPtr("MainActivity"));
    };
    let class: &JClass = class.as_obj().into();
    let result = env
        .call_static_method(class, name, signature, arguments)
        .map(drop);
    if let Ok(thrown) = env.exception_occurred()
        && !thrown.is_null()
    {
        let _ = env.exception_clear();
        let text = env
            .call_method(&thrown, "toString", "()Ljava/lang/String;", &[])
            .and_then(|text| text.l())
            .and_then(|text| env.get_string(&text.into()).map(String::from))
            .unwrap_or_default();
        log::warn!("MainActivity threw {text}");
        let _ = env.exception_clear();
    }
    result
}
