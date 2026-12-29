//! Tangent handles of a spline: with Auswählen, a tap on a spline gives it a
//! handle at each of its points; dragging a handle's end bends the curve there.

use super::*;

/// A handle: its point's id, where its end is, and the spline point it turns about.
struct Handle {
    id: String,
    end: [f64; 2],
    at: [f64; 2],
}

impl FormPlyApp {
    /// The handles of the open sketch's splines.
    fn spline_handles(&self) -> Vec<Handle> {
        let Some(id) = self.session.active_sketch else { return Vec::new() };
        let Ok(state) = self.session.world_state() else { return Vec::new() };
        let Some(solved) = state.sketch(id) else { return Vec::new() };
        let sk = &solved.sketch;
        let pos = |i: usize| sk.points.get(i).map(|q| [q.pos.x, q.pos.y]);
        let mut out = Vec::new();
        for c in &sk.curves {
            if let cad_engine::sketch::CurveKind::Spline { pts, handles, control: false, .. } = &c.kind {
                for (p, h) in pts.iter().zip(handles) {
                    if let (Some(at), Some(end), Some(q)) = (pos(*p), pos(*h), sk.points.get(*h)) {
                        out.push(Handle { id: q.id.clone(), end, at });
                    }
                }
            }
        }
        out
    }

    /// The fit spline (without handles yet) under `p` (sketch coordinates), within `tol` mm.
    fn bare_spline_at(&self, p: [f64; 2], tol: f64) -> Option<String> {
        let id = self.session.active_sketch?;
        let state = self.session.world_state().ok()?;
        let sk = &state.sketch(id)?.sketch;
        let pos = |i: &usize| sk.points.get(*i).map(|q| [q.pos.x, q.pos.y]);
        sk.curves.iter().find_map(|c| match &c.kind {
            cad_engine::sketch::CurveKind::Spline { pts, handles, control: false, .. } if handles.is_empty() && c.link.is_none() => {
                let line: Vec<[f64; 2]> = sketch_tools::smooth(&pts.iter().filter_map(pos).collect::<Vec<_>>());
                line.windows(2).any(|w| crate::sketch_pick::seg_dist(p, w[0], w[1]) <= tol).then(|| c.id.clone())
            }
            _ => None,
        })
    }

    /// Before the view: a press on a handle's end grabs it (the view does not turn meanwhile).
    pub(super) fn handle_press(&mut self, ctx: &egui::Context) {
        if !self.sketching() || self.tool != Tool::Select {
            return;
        }
        let (pressed, pos) = ctx.input(|i| (i.pointer.primary_pressed(), i.pointer.interact_pos()));
        let (true, Some(pos), Some(frame)) = (pressed, pos, self.sketch_frame()) else { return };
        let grab = self.spline_handles().into_iter().find(|h| self.view.project(frame.at(h.end)).is_some_and(|s| s.distance(pos) <= direct_ui::GRAB));
        if let Some(h) = grab {
            self.handle_drag = Some(h.id);
            self.view.lock_orbit = true;
        }
    }

    /// After the view: the handles drawn; a handle let go moves there; a tap on a bare spline
    /// gives it handles.
    pub(super) fn handle_after(&mut self, ctx: &egui::Context, painter: &egui::Painter) {
        if !self.sketching() || self.tool != Tool::Select {
            self.handle_drag = None;
            return;
        }
        let Some(frame) = self.sketch_frame() else { return };
        let (down, pos) = ctx.input(|i| (i.pointer.primary_down(), i.pointer.interact_pos()));
        let under = pos.and_then(|p| self.view.on_sketch_plane(&self.session, p));
        for h in self.spline_handles() {
            let dragged = self.handle_drag.as_deref() == Some(h.id.as_str());
            let end = if dragged { under.unwrap_or(h.end) } else { h.end };
            if let (Some(a), Some(e)) = (self.view.project(frame.at(h.at)), self.view.project(frame.at(end))) {
                painter.line_segment([a, e], egui::Stroke::new(1.2, style::pal().accent));
                painter.circle_filled(e, 5.0, egui::Color32::WHITE);
                painter.circle_stroke(e, 5.0, egui::Stroke::new(1.8, style::pal().accent));
            }
        }
        if !down && let Some(id) = self.handle_drag.take() {
            if let Some(to) = under {
                self.run("sketch.move_point", json!({ "point": id, "to": to }), t!("Kurve gebogen", "Curve bent"));
            }
            self.view.clicked_at = None;
            return;
        }
        if self.handle_drag.is_none()
            && let Some(at) = self.view.clicked_at
            && let Some(p) = self.view.on_sketch_plane(&self.session, at)
            && let Some(curve) = self.bare_spline_at(p, 8.0 * self.view.mm_per_point())
        {
            self.view.clicked_at = None;
            self.run("sketch.spline.handles", json!({ "curve": curve }), t!("Griffe an der Kurve: Enden ziehen biegt sie", "Handles on the curve: drag their ends to bend it"));
        }
    }
}
