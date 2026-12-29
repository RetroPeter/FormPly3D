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
    /// The steps that could not be computed before the command ran: one failing after it is
    /// then the command's doing.
    failed: Vec<u64>,
    /// The tool whose "Fertig" started the command, with what it had picked: it closed as the
    /// computing began, and comes back should that fail.
    tool: Option<ops::Op>,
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
        self.job = Some(Job { cmd, ok: ok.to_string(), rx, then: Box::new(then), started: std::time::Instant::now(), failed: self.failed_steps(), tool: None });
        self.repaint = 3;
    }

    /// The steps of the history the kernel could not compute, in their order.
    fn failed_steps(&self) -> Vec<u64> {
        self.session.design().features.iter().map(|f| f.id).filter(|id| self.step_error(*id).is_some()).collect()
    }

    /// Step `id` and why it could not be computed: "Abrundung 1: Rundung zu groß …".
    fn step_failure(&self, id: u64) -> Option<String> {
        let why = crate::messages::step_failed(self.step_error(id)?);
        let label = self.session.design().features.iter().find(|f| f.id == id).map(step_label)?;
        Some(format!("{label}: {why}"))
    }

    /// Notes that the running job was started by `op`'s "Fertig" (nothing, if none is running).
    pub(super) fn job_from_tool(&mut self, op: &ops::Op) {
        if let Some(job) = &mut self.job {
            job.tool = Some(op.clone());
        }
    }

    /// After a job that failed: its tool open again with its picks and values, so the value can
    /// be put right instead of everything being picked anew. Not over something started since.
    fn back_to_tool(&mut self, tool: Option<ops::Op>) {
        if let (Some(op), Mode::Idle) = (tool, &self.mode) {
            self.mode = Mode::Op(op);
        }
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
                            ui.add(egui::Spinner::new().size(14.0).color(style::pal().accent));
                            let text = if secs < 2.0 { t!("Rechnet …", "Computing …").to_string() } else { tf!("Rechnet … {} s", "Computing … {} s", secs as u32) };
                            ui.label(text);
                        });
                    });
                });
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
            Err(TryRecvError::Disconnected) => {
                let tool = self.job.take().and_then(|job| job.tool);
                self.back_to_tool(tool);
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
                        // a step that no longer computes with the change (a round whose new
                        // radius is too large for its edges): the model goes on without it, so
                        // that is said instead of the command's "done"
                        let broke = self.failed_steps().into_iter().find(|id| !job.failed.contains(id)).and_then(|id| self.step_failure(id));
                        self.status = broke.map_or((job.ok.clone(), false), |why| (why, true));
                        self.history.push(format!("{}  ·  {}", job.ok, job.cmd));
                        self.view.stale = true;
                        (job.then)(self);
                    }
                    Err(e) => {
                        log::warn!("{} fehlgeschlagen: {e}", job.cmd);
                        self.back_to_tool(job.tool);
                        self.status = (tf!("Nicht möglich: {}", "Not possible: {}", crate::messages::for_user(&e)), true);
                    }
                }
            }
        }
    }
}
