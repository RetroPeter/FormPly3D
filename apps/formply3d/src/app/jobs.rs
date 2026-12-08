//! Rechnet …: a command that may take seconds (rounding, pulling a face of a threaded part,
//! changing a step in the history) runs on a copy of the design off the window thread, and its
//! result is taken over in one step, undo included. Meanwhile the view can still be turned and
//! a pill says that it is computing; on the iPad the system would otherwise end an app that
//! does not answer.

use std::sync::mpsc::{Receiver, TryRecvError, channel};

use cad_engine::ComputedCommands;

use super::*;

/// What runs after the command worked (it sees the design with the change).
type Then = Box<dyn FnOnce(&mut FormPlyApp)>;

/// The command being computed.
pub(super) struct Job {
    cmd: String,
    ok: String,
    rx: Receiver<Result<ComputedCommands, String>>,
    then: Then,
    started: std::time::Instant,
}

impl FormPlyApp {
    /// Runs `cmd` off the window thread; `then` follows once it worked. One at a time: while one
    /// runs, another is refused with a note.
    pub(super) fn run_heavy(&mut self, cmd: &str, params: Value, ok: &str, then: impl FnOnce(&mut FormPlyApp) + 'static) {
        self.run_heavy_steps(vec![(cmd.to_string(), params)], ok, then);
    }

    /// [`Self::run_heavy`] for several commands as one step (one Undo takes them all back).
    pub(super) fn run_heavy_steps(&mut self, steps: Vec<(String, Value)>, ok: &str, then: impl FnOnce(&mut FormPlyApp) + 'static) {
        if self.job.is_some() {
            self.status = (t!("Einen Moment, es wird noch gerechnet", "One moment, still computing").into(), true);
            return;
        }
        let scratch = self.session.scratch();
        let (tx, rx) = channel();
        let cmd = steps.iter().map(|(c, _)| c.as_str()).collect::<Vec<_>>().join(" + ");
        let waker = self.ctx.clone();
        kernel_thread("formply-job", move || {
            let result = scratch.compute_commands(&steps, None).and_then(|prepared| {
                // the view's triangles too, so taking it over does not stall the window
                prepared.warm_meshes(|| true)?;
                Ok(prepared)
            });
            let _ = tx.send(result.map_err(|e| e.to_string()));
            if let Some(ctx) = waker {
                ctx.request_repaint();
            }
        });
        self.job = Some(Job { cmd, ok: ok.to_string(), rx, then: Box::new(then), started: std::time::Instant::now() });
        self.repaint = 3;
    }

    /// Once a frame: takes a finished job over, or shows that one is running.
    pub(super) fn poll_job(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.job else { return };
        match job.rx.try_recv() {
            Err(TryRecvError::Empty) => {
                let secs = job.started.elapsed().as_secs_f32();
                egui::Area::new(egui::Id::unique("job")).anchor(egui::Align2::CENTER_TOP, [0.0, 64.0]).interactable(false).show(ctx, |ui| {
                    style::pill().inner_margin(egui::Margin::symmetric(14, 6)).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.add(egui::Spinner::new().size(14.0).color(style::ACCENT));
                            let text = if secs < 2.0 { t!("Rechnet …", "Computing …").to_string() } else { tf!("Rechnet … {} s", "Computing … {} s", secs as u32) };
                            ui.label(text);
                        });
                    });
                });
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
            Err(TryRecvError::Disconnected) => {
                self.job = None;
                self.status = (t!("Die Berechnung ist abgebrochen", "The computation broke off").into(), true);
            }
            Ok(result) => {
                let Some(job) = self.job.take() else { return };
                let ms = job.started.elapsed().as_millis();
                log::info!("{}: {ms} ms gerechnet (im Hintergrund)", job.cmd);
                let taken = result.and_then(|prepared| self.session.accept_commands(prepared).map_err(|e| e.to_string()));
                self.repaint = 3;
                match taken {
                    Ok(_) => {
                        self.revision += 1;
                        self.status = (job.ok.clone(), false);
                        self.history.push(format!("{}  ·  {}", job.ok, job.cmd));
                        self.view.stale = true;
                        (job.then)(self);
                    }
                    Err(e) => {
                        log::warn!("{} fehlgeschlagen: {e}", job.cmd);
                        self.status = (tf!("Nicht möglich: {}", "Not possible: {}", crate::messages::for_user(&e)), true);
                    }
                }
            }
        }
    }
}
