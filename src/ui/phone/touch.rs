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

/// How far around a text field a finger may land and still mean the
/// field, in points.
const FIELD_SLACK: f32 = 8.0;

/// Whether a finger put down at `presses` asks for the keyboard again for
/// the text field at `field`, after Back put the keyboard away and left the
/// field focused: only a touch on the field does, not one that scrolls the
/// results below it.
pub fn reopens_keyboard(presses: &[egui::Pos2], field: egui::Rect) -> bool {
    let field = field.expand(FIELD_SLACK);
    presses.iter().any(|press| field.contains(*press))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_touch_on_the_field_reopens_the_keyboard() {
        let field = egui::Rect::from_min_size(egui::pos2(16.0, 40.0), egui::vec2(300.0, 36.0));
        assert!(
            reopens_keyboard(&[egui::pos2(100.0, 58.0)], field),
            "on the field"
        );
        assert!(
            reopens_keyboard(&[egui::pos2(100.0, 80.0)], field),
            "just under its edge"
        );
        assert!(
            !reopens_keyboard(&[egui::pos2(100.0, 300.0)], field),
            "on the results"
        );
        assert!(!reopens_keyboard(&[], field), "no touch");
        assert!(
            reopens_keyboard(&[egui::pos2(100.0, 300.0), egui::pos2(20.0, 45.0)], field),
            "a second finger on the field"
        );
    }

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
