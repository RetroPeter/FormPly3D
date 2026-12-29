//! Pen and finger: on a touch screen a finger hides the spot it taps, so in a sketch a finger's
//! tap only proposes a point (shown with a cross and the shape so far); a second tap on it, or
//! “Setzen”, places it, a tap elsewhere moves it. A stylus (Apple Pencil) and a mouse place points
//! at once. The setting is in the settings window (on by default on the iPad).

use super::*;

/// The device id egui-winit gives touches made with a stylus (its `PEN_DEVICE`, set where winit
/// reports a pencil's altitude).
const PEN_DEVICE: egui::TouchDeviceId = egui::TouchDeviceId(u64::MAX);

/// How near a second tap must be to the proposed point to place it (screen points).
const SAME_SPOT: f32 = 28.0;

/// What pressed last.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Input {
    #[default]
    Mouse,
    Finger,
    Pen,
}

/// The kind of input of the last press in `raw`, or `before` when nothing was pressed.
pub(crate) fn last_press(raw: &egui::RawInput, before: Input) -> Input {
    let mut kind = before;
    let mut touch = false;
    for ev in &raw.events {
        match ev {
            egui::Event::Touch { device_id, phase: egui::TouchPhase::Start, .. } => {
                kind = if *device_id == PEN_DEVICE { Input::Pen } else { Input::Finger };
                touch = true;
            }
            // egui-winit's own press for a touch follows the touch: that is no mouse
            egui::Event::PointerButton { pressed: true, .. } if !touch => kind = Input::Mouse,
            _ => {}
        }
    }
    kind
}

impl FormPlyApp {
    /// In the Pencil mode, and in a sketch once the Pencil has drawn, a finger only turns,
    /// moves and zooms the view: its taps and drags neither draw nor pick (buttons and fields
    /// work as ever).
    pub(super) fn finger_views_only(&self) -> bool {
        self.input == Input::Finger && (self.prefs.finger == crate::prefs::Finger::Pencil || (self.pen_seen && self.sketching()))
    }

    /// A tap in the sketch, passed on to the drawing tools when it places a point: at once for
    /// a stylus or a mouse, on the second tap (or “Setzen”) for a finger.
    pub(super) fn finger_gate(&mut self, clicked: Option<SketchPoint>) -> Option<SketchPoint> {
        if let Some(p) = self.finger_confirmed.take() {
            self.finger_point = None;
            return Some(p);
        }
        let p = clicked?;
        let draws = !matches!(self.tool, Tool::Select | Tool::Project) && !self.tool.picks_curves();
        if !(self.prefs.finger == crate::prefs::Finger::Confirm && self.input == Input::Finger && draws) {
            self.finger_point = None;
            return Some(p);
        }
        let near = |a: SketchPoint, b: SketchPoint| {
            let f = self.sketch_frame();
            match f.and_then(|f| Some((self.view.project(f.at(a))?, self.view.project(f.at(b))?))) {
                Some((a, b)) => a.distance(b) <= SAME_SPOT,
                None => false,
            }
        };
        match self.finger_point {
            Some(q) if near(p, q) => {
                self.finger_point = None;
                Some(q)
            }
            _ => {
                self.finger_point = Some(p);
                None
            }
        }
    }

    /// Whether the drawing tool's step has begun: a first point set or proposed, or a drag.
    pub(super) fn step_begun(&self) -> bool {
        !matches!(self.pending, Pending::None) || self.finger_point.is_some() || matches!(self.gesture, Some(super::direct_ui::Gesture::Draw { .. }))
    }

    /// A right click, a two-finger tap or the ✕ of the hint: the step begun goes (lines already
    /// set stay); with none begun, the tool goes back to Auswählen.
    pub(super) fn cancel_step(&mut self) {
        if self.step_begun() {
            self.flush_chain();
            self.pending = Pending::None;
            self.finger_point = None;
            self.gesture = None;
        } else if self.tool != Tool::Select {
            self.set_tool(Tool::Select);
        }
    }

    /// The proposed point: a cross on it and, beside it, Setzen and Verwerfen.
    pub(super) fn finger_point_ui(&mut self, ctx: &egui::Context) {
        if !self.sketching() {
            self.finger_point = None;
        }
        let Some(p) = self.finger_point else { return };
        let Some(at) = self.sketch_frame().and_then(|f| self.view.project(f.at(p))) else { return };
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("finger_point")));
        let s = egui::Stroke::new(2.0, style::pal().accent);
        painter.circle_stroke(at, 11.0, s);
        for d in [egui::vec2(1.0, 0.0), egui::vec2(0.0, 1.0)] {
            painter.line_segment([at - d * 18.0, at - d * 5.0], s);
            painter.line_segment([at + d * 5.0, at + d * 18.0], s);
        }
        let (mut place, mut drop) = (false, false);
        egui::Area::new(egui::Id::unique("finger_point_bar")).order(egui::Order::Foreground).fixed_pos(at + egui::vec2(26.0, -54.0)).constrain(true).show(ctx, |ui| {
            style::pill().inner_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    drop = ui.button(t!("Verwerfen", "Discard")).clicked();
                    place = style::main_button(ui, t!("Setzen", "Place"), true);
                });
            });
        });
        if place {
            self.finger_confirmed = Some(p);
            self.repaint = 3;
        } else if drop {
            self.finger_point = None;
        }
    }

    /// Notes the input of this frame's press; the first stylus says how points are placed.
    pub(super) fn note_input(&mut self, raw: &egui::RawInput) {
        self.input = last_press(raw, self.input);
        crate::platform::note_keys(raw);
        if self.input == Input::Pen && !self.pen_seen {
            self.pen_seen = true;
            if self.prefs.finger != crate::prefs::Finger::Pencil {
                self.status = (t!("Stift erkannt: In Skizzen zeichnet jetzt der Stift, der Finger bewegt die Ansicht", "Pencil found: in sketches the Pencil draws now, a finger moves the view").into(), false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(device: u64) -> egui::Event {
        egui::Event::Touch { device_id: egui::TouchDeviceId(device), id: egui::TouchId(0), phase: egui::TouchPhase::Start, pos: egui::pos2(1.0, 1.0), force: None }
    }

    fn press() -> egui::Event {
        egui::Event::PointerButton { pos: egui::pos2(1.0, 1.0), button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE }
    }

    #[test]
    fn tells_pen_finger_and_mouse_apart() {
        let raw = |events| egui::RawInput { events, ..Default::default() };
        assert_eq!(last_press(&raw(vec![touch(u64::MAX), press()]), Input::Mouse), Input::Pen);
        assert_eq!(last_press(&raw(vec![touch(7), press()]), Input::Pen), Input::Finger);
        assert_eq!(last_press(&raw(vec![press()]), Input::Finger), Input::Mouse);
        assert_eq!(last_press(&raw(vec![]), Input::Pen), Input::Pen);
    }
}
