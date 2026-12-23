//! What a touch screen changes in the shared lists and cards: nothing
//! hovers there, so one tap does what a double-click does with a mouse.
//! On every other build these answer as a mouse does.

/// Whether the app runs on a touch screen, where nothing hovers: controls
/// that a pointer reveals stay shown, and one tap does what a double-click
/// does with a mouse.
pub fn touch_screen() -> bool {
    cfg!(target_os = "android")
}

/// Whether a tap on a row picks or unpicks it rather than playing it: on a
/// touch screen, in a list that offers picking, while any row is picked.
pub(crate) fn selecting(touch: bool, pickable: bool, any_picked: bool) -> bool {
    touch && pickable && any_picked
}

/// Whether `response` asks to play what it shows: a double-click with a
/// mouse, a single tap on a touch screen. The second tap of a double tap
/// does not play again.
pub fn play_gesture(response: &egui::Response) -> bool {
    play_gesture_for(
        touch_screen(),
        response.clicked(),
        response.double_clicked(),
    )
}

fn play_gesture_for(touch: bool, clicked: bool, double_clicked: bool) -> bool {
    if touch {
        clicked && !double_clicked
    } else {
        double_clicked
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tap_plays_on_a_touch_screen_and_a_double_click_with_a_mouse() {
        // With a mouse one click picks the row and the double-click plays.
        assert!(!play_gesture_for(false, true, false));
        assert!(play_gesture_for(false, true, true));
        // On a touch screen the first tap plays; the second tap of a
        // double tap must not play it again.
        assert!(play_gesture_for(true, true, false));
        assert!(!play_gesture_for(true, true, true));
        assert!(!play_gesture_for(true, false, false));
    }

    #[test]
    fn a_tap_picks_rows_on_a_touch_screen_once_one_is_picked() {
        // Nothing picked yet: a tap plays, and Select starts picking.
        assert!(!selecting(true, true, false));
        // Once a row is picked, taps pick and unpick.
        assert!(selecting(true, true, true));
        // A list without picking, and a mouse, keep their clicks.
        assert!(!selecting(true, false, true));
        assert!(!selecting(false, true, true));
    }
}
