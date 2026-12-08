//! Input clean-up before egui sees it.
//!
//! On Windows a tap with a finger or pen arrives twice: as a touch (which egui-winit turns into
//! a press and release of its own) and, a moment later, as a mouse click Windows makes up from
//! the same tap. Every tap would then count as two clicks: a rectangle's two corners land on
//! the same spot, Undo undoes two steps. The made-up mouse events are dropped here: a pointer
//! event shortly after a touch, near where the touch was, that is not egui-winit's own
//! translation of that touch.

use egui::{Event, Pos2, RawInput};

/// How long after a touch made-up mouse events can still arrive (seconds), and how near.
const WINDOW: f64 = 0.6;
const NEAR: f32 = 12.0;

#[derive(Default)]
pub struct TouchDedupe {
    last_touch: Option<(f64, Pos2)>,
    seen_touch: bool,
    dropped: u64,
}

impl TouchDedupe {
    pub fn filter(&mut self, raw: &mut RawInput) {
        let now = raw.time.unwrap_or(0.0);
        let events = std::mem::take(&mut raw.events);
        let mut out = Vec::with_capacity(events.len());
        // the events right after a touch are egui-winit's own translation of it: keep them
        let mut after_touch = false;
        for ev in events {
            match &ev {
                Event::Touch { pos, .. } => {
                    if !self.seen_touch {
                        self.seen_touch = true;
                        log::info!("Touch- oder Stifteingabe erkannt");
                    }
                    self.last_touch = Some((now, *pos));
                    after_touch = true;
                    out.push(ev);
                    continue;
                }
                Event::PointerMoved(_) | Event::PointerButton { .. } | Event::PointerGone if after_touch => {
                    out.push(ev);
                    continue;
                }
                Event::PointerMoved(p) | Event::PointerButton { pos: p, .. } if self.made_up(now, *p) => {
                    self.dropped += 1;
                    if matches!(ev, Event::PointerButton { .. }) {
                        log::info!("Von Windows nachgeschobenen Mausklick nach Berührung verworfen ({} bisher)", self.dropped);
                    }
                    after_touch = false;
                    continue;
                }
                _ => {}
            }
            after_touch = false;
            out.push(ev);
        }
        raw.events = out;
    }

    fn made_up(&self, now: f64, p: Pos2) -> bool {
        self.last_touch.is_some_and(|(t, at)| now - t <= WINDOW && at.distance(p) <= NEAR)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(x: f32, pressed: bool) -> Event {
        Event::PointerButton { pos: Pos2::new(x, 10.0), button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }
    }

    fn touch(x: f32, phase: egui::TouchPhase) -> Event {
        Event::Touch { device_id: egui::TouchDeviceId(1), id: egui::TouchId(1), phase, pos: Pos2::new(x, 10.0), force: None }
    }

    fn run(f: &mut TouchDedupe, t: f64, events: Vec<Event>) -> Vec<Event> {
        let mut raw = RawInput { time: Some(t), events, ..Default::default() };
        f.filter(&mut raw);
        raw.events
    }

    fn presses(evs: &[Event]) -> usize {
        evs.iter().filter(|e| matches!(e, Event::PointerButton { pressed: true, .. })).count()
    }

    #[test]
    fn a_tap_counts_once() {
        let mut f = TouchDedupe::default();
        // egui-winit's translation of the tap
        let a = run(&mut f, 1.0, vec![touch(100.0, egui::TouchPhase::Start), Event::PointerMoved(Pos2::new(100.0, 10.0)), press(100.0, true)]);
        let b = run(&mut f, 1.1, vec![touch(100.0, egui::TouchPhase::End), press(100.0, false), Event::PointerGone]);
        // the mouse click Windows makes up from the same tap
        let c = run(&mut f, 1.15, vec![Event::PointerMoved(Pos2::new(100.0, 10.0)), press(100.0, true), press(100.0, false)]);
        assert_eq!(presses(&a) + presses(&b) + presses(&c), 1);
    }

    #[test]
    fn mouse_clicks_without_touch_stay() {
        let mut f = TouchDedupe::default();
        let a = run(&mut f, 1.0, vec![press(100.0, true), press(100.0, false), press(100.0, true), press(100.0, false)]);
        assert_eq!(presses(&a), 2);
        // and a mouse click well after a touch, or elsewhere, stays too
        run(&mut f, 2.0, vec![touch(100.0, egui::TouchPhase::Start), press(100.0, true)]);
        assert_eq!(presses(&run(&mut f, 3.0, vec![press(100.0, true)])), 1);
        run(&mut f, 4.0, vec![touch(100.0, egui::TouchPhase::Start), press(100.0, true)]);
        assert_eq!(presses(&run(&mut f, 4.1, vec![press(400.0, true)])), 1);
    }
}
