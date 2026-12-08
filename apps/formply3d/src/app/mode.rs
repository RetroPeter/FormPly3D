//! What the window is in the middle of. Exactly one mode at a time: starting one ends the one
//! before, so no tool has to know about the others. Drawing in an open sketch is the kernel's
//! state (an active sketch); while it is open only [`Mode::Idle`] and a sketch dimension are
//! possible, which [`FormPlyApp::keep_mode_valid`] sees to.

use super::*;

pub(super) enum Mode {
    /// Nothing started: taps select, and the handles and arrows of direct editing are live.
    Idle,
    /// An operation with what it has picked, waiting for its value in the bottom bar.
    Op(ops::Op),
    /// Waiting for a face to be tapped.
    PickFace(FaceMode),
    /// A body tool and what it has picked and typed.
    Body(body_tools::BodyState),
    /// Bewegen: the body picked (with its gizmo) and a drag on the gizmo.
    Move(move_body::MoveState),
    /// Gewinde: the round face picked.
    Thread(Option<thread::ThreadSel>),
}

/// What a tapped face is for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum FaceMode {
    Sketch,
    Pull,
    /// Its outline saved as DXF.
    Dxf,
}

impl FormPlyApp {
    /// Starts `mode`; whatever was on ends (direct editing's arrow too). A new tool also clears
    /// an error the last one left on screen.
    pub(super) fn set_mode(&mut self, mode: Mode) {
        if self.status.1 && !matches!(mode, Mode::Idle) {
            self.status = (String::new(), false);
        }
        self.mode = mode;
        self.push = None;
    }

    /// Back to nothing started (an error stays readable).
    pub(super) fn end_mode(&mut self) {
        self.set_mode(Mode::Idle);
    }

    /// The operation in progress, if one is.
    pub(super) fn op(&self) -> Option<&ops::Op> {
        match &self.mode {
            Mode::Op(op) => Some(op),
            _ => None,
        }
    }

    /// What to do next in the mode, for the hint line.
    pub(super) fn mode_hint(&self) -> Option<&'static str> {
        Some(match &self.mode {
            Mode::Idle => return None,
            Mode::Op(op) => return op.hint(),
            Mode::Body(b) => b.setup.tool().hint(),
            Mode::Thread(_) => t!("Gewinde: Welle oder Bohrung antippen, Größe wählen, Vorschau prüfen, Fertig", "Thread: tap a shaft or hole, choose the size, check the preview, Done"),
            Mode::Move(_) => t!("Bewegen/Drehen: Körper antippen, Pfeile ziehen zum Schieben, Ringe zum Drehen", "Move: tap a body, drag the arrows to move, the rings to turn"),
            Mode::PickFace(FaceMode::Sketch) => t!("Fläche antippen, auf der du skizzieren willst", "Tap the face you want to sketch on"),
            Mode::PickFace(FaceMode::Pull) => t!("Fläche antippen, die du herausziehen oder hineindrücken willst", "Tap the face you want to pull out or push in"),
            Mode::PickFace(FaceMode::Dxf) => t!("Flache Fläche antippen: ihr Umriss wird als DXF gespeichert", "Tap a flat face: its outline is saved as DXF"),
        })
    }

    /// A sketch opened (by a tap, an undo, a file) ends any tool for bodies.
    pub(super) fn keep_mode_valid(&mut self) {
        if self.sketching() && !matches!(self.mode, Mode::Idle | Mode::Op(ops::Op::Dimension(_))) {
            self.end_mode();
        }
        if !self.sketching() && matches!(self.mode, Mode::Op(ops::Op::Dimension(_))) {
            self.end_mode();
        }
    }
}
