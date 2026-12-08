//! The view's touch gestures: three fingers swiped left undo, swiped right redo,
//! and a double tap on a body picks it to move (on empty space it fits the view). They work in every finger mode, the Pencil mode
//! too: they only change the view or step through the history.

use super::*;
use crate::viewport::ViewGesture;

impl FormPlyApp {
    /// Acts on the gesture the view saw this frame. Runs right after the view, before its taps
    /// are used: the second tap of a double tap picks nothing (true when it took the tap).
    pub(super) fn view_gesture(&mut self, ctx: &egui::Context) -> bool {
        match self.view.gesture.take() {
            Some(ViewGesture::Undo) => {
                self.run("edit.undo", json!({}), t!("Rückgängig", "Undo"));
            }
            Some(ViewGesture::Redo) => {
                self.run("edit.redo", json!({}), t!("Wiederholt", "Redone"));
            }
            // in a sketch two quick taps are two points; with a tool open, two picks. Otherwise a
            // double tap on a body picks all of it to move; on empty space it fits the view.
            Some(ViewGesture::TwoFingerTap) if self.sketching() => {
                self.cancel_step();
                return true;
            }
            Some(ViewGesture::DoubleTap(at)) if matches!(self.mode, Mode::Idle) && !self.sketching() => {
                self.view.clicked_at = None;
                if self.view.face_at(at).is_some() {
                    self.move_body_at(at);
                    // the history shows the step that made it
                    self.show_history = true;
                } else {
                    self.view.fit(&self.session);
                    ctx.request_repaint();
                }
                return true;
            }
            _ => {}
        }
        false
    }
}
