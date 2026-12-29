//! Live preview of the tool in use (rounding, bevelling, extruding, a body tool …): as soon as
//! it has its picks and a size is typed, the kernel works the result out on a scratch copy of
//! the design, off the window thread, and the view shows it. The design itself changes only on
//! Apply.

use std::sync::mpsc::{Receiver, TryRecvError, channel};

use super::*;

/// How long the input must stay the same before the preview is worked out (seconds): typing
/// "12" does not first compute "1".
const SETTLE: f64 = 0.25;

/// What the view shows for the open tool.
#[derive(Default)]
pub(super) struct LivePreview {
    /// The command and parameters wanted now, and since when.
    wanted: Option<(String, f64)>,
    /// The one being worked out.
    job: Option<(String, Receiver<Result<cad_view::Scene, String>>)>,
    /// The one on screen.
    shown: Option<String>,
    /// Why the wanted one cannot be made (e.g. the radius is too large for an edge).
    pub error: Option<String>,
}

impl LivePreview {
    pub fn busy(&self) -> bool {
        self.job.is_some() || self.wanted.as_ref().is_some_and(|(k, _)| self.shown.as_ref() != Some(k) && self.error.is_none())
    }

    pub fn showing(&self) -> bool {
        self.shown.is_some()
    }
}

impl FormPlyApp {
    /// The command the open tool would run on Apply, when it has what it needs.
    fn preview_command(&self) -> Option<(&'static str, Value)> {
        match &self.mode {
            Mode::Body(b) => self.body_preview(b),
            Mode::Thread(_) => self.thread_command(),
            Mode::Move(_) => self.body_move().and_then(|m| m.command()).map(|p| ("solid.move", p)),
            Mode::Op(op) => self.op_preview(op),
            Mode::Idle | Mode::PickFace(_) => self.sketch_tool_command(),
        }
    }

    /// What identifies the preview wanted now: its command, its values and the design revision.
    fn preview_key(&self) -> Option<String> {
        self.preview_command().map(|(cmd, params)| format!("{cmd} {params} @{}", self.revision))
    }

    /// Whether the preview's error (when there is one) is about the values as they are now, not
    /// one left from just before a value was changed. The error is always set for the wanted
    /// key, so it is current exactly while that key still matches the values.
    pub(super) fn error_is_current(&self) -> bool {
        matches!((self.preview_key(), self.live.wanted.as_ref()), (Some(key), Some((wanted, _))) if *wanted == key)
    }

    /// Once a frame: start, collect or drop the preview for the open tool.
    pub(super) fn update_live_preview(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let Some((cmd, params)) = self.preview_command() else {
            if self.live.shown.is_some() || self.live.wanted.is_some() || self.live.job.is_some() {
                self.live = LivePreview::default();
                self.view.clear_preview();
                ctx.request_repaint();
            }
            return;
        };
        let key = self.preview_key().unwrap_or_default();
        if self.live.wanted.as_ref().is_none_or(|(k, _)| *k != key) {
            self.live.wanted = Some((key.clone(), now));
            self.live.error = None;
        }
        // a finished job: show it, if it is still the one wanted
        if let Some((k, rx)) = &self.live.job {
            match rx.try_recv() {
                Ok(result) => {
                    let k = k.clone();
                    self.live.job = None;
                    if self.live.wanted.as_ref().is_some_and(|(w, _)| *w == k) {
                        // the view has drawn this frame already: one more shows the new picture
                        ctx.request_repaint();
                        match result {
                            Ok(scene) => {
                                self.view.show_preview(&scene);
                                self.live.shown = Some(k);
                                self.live.error = None;
                            }
                            Err(e) => {
                                self.view.clear_preview();
                                self.live.shown = None;
                                self.live.error = Some(e);
                            }
                        }
                    }
                }
                Err(TryRecvError::Disconnected) => self.live.job = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        // start the wanted one once the input has settled and nothing else is running
        let settled = self.live.wanted.as_ref().is_some_and(|(_, since)| now - since >= SETTLE);
        let done = self.live.shown.as_ref() == Some(&key) || self.live.error.is_some();
        if settled && !done && self.live.job.is_none() {
            let copied = std::time::Instant::now();
            let mut scratch = self.session.scratch();
            if copied.elapsed().as_millis() > 20 {
                log::info!("Vorschau: Kopie des Designs {} ms", copied.elapsed().as_millis());
            }
            let cam = self.view.cam;
            // a preview shows solid bodies, whatever look the model is in
            let palette = style::scene_palette(false);
            let (tx, rx) = channel();
            let cmd = cmd.to_string();
            let waker = ctx.clone();
            kernel_thread("formply-preview", move || {
                let start = std::time::Instant::now();
                // a round that does not fit: how large one may be, worked out on the same copy
                let result = scratch.execute(&cmd, &params).map_err(|e| largest_round(&mut scratch, &cmd, &params).map_or(e.to_string(), too_large));
                let worked = start.elapsed();
                let result = result.and_then(|_| cad_engine::view::scene_with_palette(&scratch, &cam, &scratch.section, cad_engine::view::world_curve_parts, &palette).map_err(|e| e.to_string()));
                log::info!("Vorschau {cmd}: {} ms gerechnet, {} ms Bild", worked.as_millis(), (start.elapsed() - worked).as_millis());
                let _ = tx.send(result);
                // wake the window: it may be idle (no pointer moving) while this ran
                waker.request_repaint();
            });
            self.live.job = Some((key, rx));
        }
        if self.live.busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
    }

    /// The preview's state for the tool bar.
    pub(super) fn live_preview_label(&self, ui: &mut egui::Ui) {
        if self.preview_command().is_none() {
            return;
        }
        let (text, color) = if let Some(e) = &self.live.error {
            (tf!("geht so nicht: {}", "won't work: {}", short_error(e)), style::pal().accent)
        } else if self.live.busy() {
            (t!("Vorschau wird berechnet …", "Working out the preview …").to_string(), style::pal().text_dim)
        } else if self.live.showing() {
            (t!("Vorschau · erst mit Fertig übernommen", "Preview · taken only with Done").to_string(), style::pal().ok)
        } else {
            (String::new(), style::pal().text_dim)
        };
        // a slot of steady width: the bar is centred, and a label growing or shrinking would
        // move the buttons next to it away under the pointer
        ui.allocate_ui_with_layout(egui::vec2(PREVIEW_LABEL_WIDTH, ui.spacing().interact_size.y), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(PREVIEW_LABEL_WIDTH);
            ui.add(egui::Label::new(egui::RichText::new(text).size(11.5).color(color)).extend());
        });
    }
}

/// Room for the preview's state in a tool bar (its usual texts fit).
const PREVIEW_LABEL_WIDTH: f32 = 220.0;

/// The kernel's reason, without its command prefix.
/// For a rounding that failed: the largest radius that fits the picked edges, from the kernel
/// rounding them as large as fits instead. (No colon in what it becomes: see short_error.)
fn largest_round(scratch: &mut cad_engine::Session, cmd: &str, params: &Value) -> Option<f64> {
    if cmd != "solid.fillet" {
        return None;
    }
    let mut reduced = params.clone();
    reduced["fit"] = json!("reduce");
    let r = scratch.execute(cmd, &reduced).ok()?["radius_applied"].as_f64()?;
    // down to the hundredth below, so the radius shown does fit
    Some((r * 100.0).floor() / 100.0).filter(|r| *r > 0.0)
}

fn too_large(r: f64) -> String {
    tf!("Rundung zu groß für diese Kanten, höchstens {}", "Round too large for these edges, at most {}", fmt_mm(r))
}

pub(super) fn short_error(e: &str) -> String {
    // a message known in German is shown whole; others lose their technical prefix
    let german = crate::messages::for_user(e);
    let e = if german != e.trim() { german.as_str() } else { e.rsplit_once(": ").map_or(e, |(_, r)| r) };
    let mut s: String = e.chars().take(120).collect();
    if e.chars().count() > 120 {
        s.push('…');
    }
    s
}
