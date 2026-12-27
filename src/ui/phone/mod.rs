//! The phone app's own interface: its swiping panes and what a touch
//! screen changes in the shared lists. The desktop app never draws any of
//! it. `panes::enabled()` and `touch_screen()` are false on every build
//! but Android's, and the shared code reaches the phone only through them.

pub mod network;
pub mod now_playing;
pub mod pager;
pub mod panes;
pub mod share;
mod touch;

pub(crate) use touch::selecting;
pub use touch::{play_gesture, reopens_keyboard, touch_screen};
