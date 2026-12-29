//! FormPly3D's window: the 3D view with the rails around it (tools left, view right), the
//! title, the Elemente and Verlauf cards, and the Projekte page.
//! Every model change is a kernel command (`Session::execute`), so the same actions work from
//! the UI, from scripts and later from the iPad app.

mod direct_bars;
mod direct_ui;
mod live_preview;
mod move_body;
mod sketch_tools;
mod body_list;
mod section;
mod reference;
mod touch;
mod gestures;
mod rename;
mod primitives;
mod spline_handles;
#[cfg(test)]
mod tool_tests;
mod keypad;
mod jobs;
mod projects;
mod menus;
mod build_volume;
mod print_check;
mod thread;
mod body_tools;
mod construct;
mod context_menu;
mod pictures;
mod mode;
mod ops;
mod format;
mod sketch;
mod files;
mod history;
mod bars;
mod windows;
mod art;
mod templates;
mod tips;
use mode::{FaceMode, Mode};
use format::{ago, feature_name, fmt_mm, parse_mm, plural, shape_label, shown_deg, step_label, with_deg, with_param_unit, with_unit};
#[cfg(test)]
pub(crate) use history::delete_shape_commands;
use history::InputEdit;
use sketch::dist;
use files::{Replace, recoverable};
use windows::combo;
pub(crate) use windows::{Btn, centered_buttons};
use ops::{OPERATIONS, Op};
use crate::i18n::Text;
use direct_ui::{Gesture, MoveSel, Push};
use serde_json::{Value, json};
use cad_engine::Session;
use cad_view::StandardView;

use crate::icons::{self, Icon};
use crate::style;
use crate::sketch_pick::{CurveHit, Shape};
use crate::viewport::{EdgePick, FacePick, SketchPoint, View};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Select,
    Line,
    Rectangle,
    Circle,
    Dimension,
    HorizVert,
    Parallel,
    Perpendicular,
    Equal,
    /// Three-point arc: start, end, then a point it passes through.
    Arc,
    Trim,
    /// Langloch: the two arc centres, then the width from the bar.
    Slot,
    /// Regular polygon: centre, then a corner.
    Polygon,
    /// Versatz: a curve (with its chain) at a distance.
    Offset,
    /// Rounds corners of the sketch.
    Corner,
    /// A smooth curve through the points clicked.
    Spline,
    /// Words, set at the point clicked.
    Text,
    /// Brings a body's edge or a face's outline into the sketch.
    Project,
    /// Lengthens a line (or arc) at the end tapped up to the next curve.
    Extend,
    /// Splits a curve at its crossings, keeping all pieces.
    Break,
    /// Makes a curve a guide line (or a normal one again).
    Construction,
    /// Fixes a curve where it is (or frees it again).
    Lock,
    /// Two curves touch smoothly.
    Tangent,
    /// Two lines on one line, two circles on one another.
    Coincident,
    /// Two lines meet at their middles.
    Midpoint,
    /// Two circles or arcs share their centre.
    Concentric,
}

impl Tool {
    /// Tools that act on existing sketch curves rather than drawing new ones.
    fn picks_curves(self) -> bool {
        matches!(self, Tool::Dimension | Tool::HorizVert | Tool::Parallel | Tool::Perpendicular | Tool::Equal | Tool::Trim | Tool::Extend | Tool::Break | Tool::Construction | Tool::Lock | Tool::Tangent | Tool::Coincident | Tool::Midpoint | Tool::Concentric)
    }

    /// Tools with which the sketch shows its sizes at the lines, to tap and change: not those
    /// that tap lines, corners or bodies for something else (a size label there would take the
    /// tap meant for the line under it).
    fn shows_sizes(self) -> bool {
        !self.picks_curves() && !matches!(self, Tool::Offset | Tool::Corner | Tool::Project)
    }
}

/// How long a status message (not an error) stays on screen, seconds.
const STATUS_SECONDS: f64 = 5.0;
/// How long the line with the mouse help stays after the start or a new sketch.
const HELP_SECONDS: f64 = 10.0;
/// The stack of a thread that runs kernel work: the kernel recurses deeply (threads, roundings)
/// and asks for 8 MiB, where Rust starts a thread with 2 MiB and the iPad with even less; too
/// little ends the app at once, without a message.
const KERNEL_STACK: usize = 8 << 20;

/// Runs `f` on a new thread with the kernel's stack ([`KERNEL_STACK`]); here and now if no
/// thread can be started.
fn kernel_thread(name: &str, f: impl FnOnce() + Send + 'static) {
    let f = std::sync::Arc::new(std::sync::Mutex::new(Some(f)));
    let g = f.clone();
    let started = std::thread::Builder::new().name(name.into()).stack_size(KERNEL_STACK).spawn(move || {
        if let Some(f) = g.lock().ok().and_then(|mut f| f.take()) {
            f();
        }
    });
    if let Err(e) = started {
        log::warn!("Thread {name} nicht gestartet ({e}): hier gerechnet");
        if let Some(f) = f.lock().ok().and_then(|mut f| f.take()) {
            f();
        }
    }
}

/// How long an error stays in the status line.
const ERROR_SECONDS: f64 = 10.0;

/// What the user is in the middle of.
#[derive(Clone, Debug, PartialEq)]
enum Pending {
    None,
    /// First corner / centre / start picked.
    From(SketchPoint),
    /// Line chain so far.
    Chain(Vec<SketchPoint>),
    /// First curve of a two-curve constraint.
    Curve(CurveHit),
}

/// The windows that open in the middle of the screen; one at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Panel {
    Settings,
    Shortcuts,
    About,
    Tips,
    Sync,
}

pub struct FormPlyApp {
    session: Session,
    view: View,
    tool: Tool,
    pending: Pending,
    /// What the window is in the middle of (one tool at a time).
    mode: Mode,
    /// The values typed in the operation bars, kept for the next use.
    values: ops::OpValues,
    status: (String, bool),
    history: Vec<String>,
    /// Elemente (right) shown; whether Verlauf (left) is, is kept in the prefs.
    show_bodies: bool,
    /// The Projekte page in place of the view (projects.rs).
    start_page: bool,
    /// Draw another frame (panels size themselves from the previous one).
    repaint: u8,
    /// Where a trim click landed (sketch mm).
    trim_at: Option<SketchPoint>,
    /// Langloch width and polygon sides, as typed.
    slot_width: String,
    poly_sides: String,
    /// The curve picked for Versatz, and the corners picked for rounding (and their radius).
    offset_sel: Option<sketch_tools::OffsetSel>,
    corners: Vec<sketch_tools::Corner>,
    corner_radius: String,
    /// Typed sizes while drawing: width and height of a rectangle, diameter of a circle.
    size_a: String,
    size_b: String,
    sync: crate::sync_ui::SyncPanel,
    prefs: crate::prefs::Prefs,
    autosaver: Option<cad_engine::recovery::Autosaver>,
    /// Designs autosaved by an earlier run that ended with unsaved changes.
    recovery: Vec<cad_engine::recovery::Entry>,
    /// Rendering the templates' pictures (FORMPLY_THUMBNAILS), else None.
    thumbs: Option<templates::Thumbnails>,
    /// The iPad's own list to open from, with the extensions it shows (None: closed).
    file_list: Option<Vec<String>>,
    tip: usize,
    /// The step of Erste Schritte on screen, if it runs.
    tour: Option<usize>,
    /// Something that would replace the open design while it has unsaved changes.
    confirm: Option<Replace>,
    /// The user answered the question about unsaved changes: the window may close.
    quitting: bool,
    /// The history entry opened for editing, and its inputs as the kernel reports them.
    selected_feature: Option<u64>,
    /// The steps picked in the history with Ctrl+click, to switch off or on together.
    steps_picked: std::collections::BTreeSet<u64>,
    /// Sketches unfolded in the history to list their shapes, and the shapes listed (per sketch
    /// and revision).
    unfolded: std::collections::HashSet<u64>,
    sketch_shapes: std::collections::HashMap<u64, (u64, std::rc::Rc<Vec<crate::direct::Shape>>)>,
    /// The graphics adapter in use (for the F3 overlay).
    adapter: String,
    /// F3: frame rate and timing overlay.
    show_perf: bool,
    /// Smoothed time between frames, ms.
    frame_ms: f32,
    /// Extra egui passes per frame (smoothed): each is a full second run of the UI.
    extra_passes: f32,
    last_counts: (u64, u64),
    /// The size labels of the open sketch on screen, for taps.
    dim_labels: Vec<(egui::Rect, CurveHit)>,
    /// Where each size label sits, by curve id, moved by dragging it (direct_ui.rs): a line's
    /// label as points out from its side, a circle's or arc's as how far round it (0 to 1).
    dim_offsets: std::collections::HashMap<String, f32>,
    /// How each size label drawn this frame can move: its line's middle and outward direction,
    /// or the curve on screen.
    dim_tracks: std::collections::HashMap<String, direct_ui::DimTrack>,
    /// The live preview of rounding and bevelling.
    live: live_preview::LivePreview,
    /// Drops the mouse clicks Windows makes up after a touch or pen tap.
    touch: crate::input_fix::TouchDedupe,
    /// The last sketch click (point and time), to drop the same click arriving twice.
    last_sketch_click: Option<([f64; 2], f64)>,
    /// The status message last seen and since when (for hiding it after a while).
    status_seen: (String, bool),
    status_since: f64,
    /// A group of tools shown in the left rail in place of the groups (none: the groups).
    open_group: Option<tips::Group>,
    /// When the mouse help line last appeared (on the way from the start page, and when a sketch
    /// begins).
    help_since: f64,
    /// Whether the help line last stood for a sketch; none on the start page.
    help_for: Option<bool>,
    /// The input time of the current frame (seconds).
    view_time: f64,
    /// A press on a handle (a shape's centre, the arrow), until released.
    gesture: Option<Gesture>,
    /// A shape picked by its centre, to move by typed values.
    move_sel: Option<MoveSel>,
    /// The arrow on a sketch region or face, to extrude or pull.
    push: Option<Push>,
    /// The slicers found on this computer (looked for once, in the background).
    slicers: std::sync::Arc<std::sync::OnceLock<Vec<crate::slicer::Slicer>>>,
    /// The section view, while on (and whether its slider is being dragged).
    section: Option<section::SectionUi>,
    section_dragging: bool,
    /// The revision the section bar last compared with the kernel's section.
    section_seen: u64,
    /// The Referenzbild window, while open; the plane the next picture is laid on (the ground when
    /// None); the revision the window last read the image at.
    reference: Option<reference::RefUi>,
    reference_plane: Option<Value>,
    reference_seen: u64,
    /// The one window open in the middle (settings, tips, templates, …): only ever one at a time.
    panel: Option<Panel>,
    /// The iPad's number keypad (keypad.rs).
    keypad: keypad::Keypad,
    /// A command being computed off the window thread (jobs.rs), and the window's context to
    /// wake it when it is done.
    job: Option<jobs::Job>,
    /// The pictures of the designs on the Projekte page (projects.rs).
    design_pictures: std::collections::HashMap<std::path::PathBuf, (std::time::SystemTime, Option<egui::TextureHandle>)>,
    ctx: Option<egui::Context>,
    /// The name being typed for the design (a tap on its name), and the name chosen for a
    /// design not saved yet (its first save is called so).
    rename: Option<String>,
    /// Why the name typed in the rename field was refused, shown under it; true when the name is
    /// another design's, which "Ersetzen" may replace.
    rename_error: Option<(String, bool)>,
    design_name: Option<String>,
    /// What pressed last (mouse, finger or stylus), whether a stylus was seen, and a finger's
    /// proposed sketch point with the one confirmed by Setzen (see touch.rs).
    input: touch::Input,
    pen_seen: bool,
    finger_point: Option<SketchPoint>,
    /// Where the shape being drawn was last shown to end: it stays there while fingers only
    /// move the view.
    preview_at: Option<SketchPoint>,
    finger_confirmed: Option<SketchPoint>,
    /// Bauraum anzeigen, and the model's size per design revision.
    show_volume: bool,
    /// Druckprüfung, while on: the revision it last checked and what it found.
    print_check: Option<(u64, print_check::Found)>,
    /// The text tool's words and height.
    text_words: String,
    text_height: String,
    model_size_cache: Option<(u64, Option<[f64; 3]>)>,
    /// The bodies listed in Elemente (per revision) and a body being renamed.
    bodies_cache: Option<(u64, Vec<body_list::BodyRow>)>,
    renaming: Option<(String, String)>,
    /// This frame's tap hit nothing in the view: it finishes the tool in use (Fertig), on a
    /// computer.
    empty_tap: bool,
    /// Measurements pinned to stay on screen.
    pinned: Vec<String>,
    /// The Grundkörper bar is open, with the size typed.
    primitives: Option<String>,
    /// The spline handle being dragged (its point's id).
    handle_drag: Option<String>,
    /// Body folders folded shut in the Körper tab (group ids).
    folded: std::collections::HashSet<u64>,
    /// A sketch started from a body tool (Prägen, by a tap on a face): Fertig returns to it.
    after_sketch: Option<body_tools::BodyTool>,
    /// The right-click menu, while open.
    context: Option<context_menu::ContextMenu>,
    /// A picture of the view on its way to a file.
    picture: Option<pictures::Picture>,
    /// File dialogs start from this: it knows the window, so Windows puts them in its middle.
    dialog_base: crate::platform::FileDialog,
    /// The open sketch's shapes and the sketches' regions, per design revision.
    shapes_cache: crate::direct::Cached<crate::direct::Shape>,
    /// The points of the other sketches, laid onto the open one.
    others_cache: crate::direct::Cached<[f64; 2]>,
    regions_cache: crate::direct::Cached<crate::direct::Region>,
    inputs: Vec<InputEdit>,
    inputs_for: Option<(u64, u64)>,
    /// Bumped by every command, so cached feature data is refreshed.
    revision: u64,
    /// Feature type by id, as timeline.inspect reports it.
    kinds: std::collections::HashMap<u64, String>,
}

impl FormPlyApp {
    pub fn new(cc: &eframe::CreationContext<'_>, open: Option<String>) -> Self {
        crate::startup::step(Text::new("Fenster und Grafik", "Window and graphics"));
        style::install(&cc.egui_ctx);
        let prefs = crate::prefs::Prefs::load();
        crate::i18n::set_english(prefs.language == "en");
        cc.egui_ctx.set_theme(prefs.theme);
        let (adapter, coming) = crate::viewport::install(cc, prefs.msaa).unzip();
        let mut app = FormPlyApp {
            session: Session::default(),
            view: View::new(coming),
            tool: Tool::Select,
            pending: Pending::None,
            mode: Mode::Idle,
            values: ops::OpValues::default(),
            status: (t!("Willkommen bei FormPly3D", "Welcome to FormPly3D").into(), false),
            history: Vec::new(),
            show_bodies: false,
            start_page: false,
            repaint: 3,
            trim_at: None,
            slot_width: fmt_mm(6.0),
            poly_sides: "6".into(),
            offset_sel: None,
            corners: Vec::new(),
            corner_radius: fmt_mm(2.0),
            size_a: String::new(),
            size_b: String::new(),
            sync: {
                let mut sync = crate::sync_ui::SyncPanel::new();
                sync.resume();
                sync
            },
            prefs,
            adapter: adapter.unwrap_or_else(|| t!("keine GPU", "no GPU").into()),
            show_perf: false,
            frame_ms: 0.0,
            extra_passes: 0.0,
            last_counts: (0, 0),
            touch: crate::input_fix::TouchDedupe::default(),
            live: live_preview::LivePreview::default(),
            dim_labels: Vec::new(),
            dim_offsets: std::collections::HashMap::new(),
            dim_tracks: std::collections::HashMap::new(),
            last_sketch_click: None,
            view_time: 0.0,
            status_seen: (String::new(), false),
            status_since: 0.0,
            open_group: None,
            help_since: 0.0,
            help_for: None,
            autosaver: None,
            recovery: crate::prefs::recovery_dir().map(|d| recoverable(&d)).unwrap_or_default(),
            thumbs: templates::Thumbnails::from_env(),
            file_list: None,
            tip: 0,
            tour: None,
            confirm: None,
            quitting: false,
            selected_feature: None,
            steps_picked: Default::default(),
            unfolded: std::collections::HashSet::new(),
            sketch_shapes: std::collections::HashMap::new(),
            gesture: None,
            move_sel: None,
            push: None,
            slicers: {
                let found = std::sync::Arc::new(std::sync::OnceLock::new());
                let f = found.clone();
                std::thread::spawn(move || {
                    let _ = f.set(crate::slicer::find());
                });
                found
            },
            section: None,
            section_dragging: false,
            section_seen: 0,
            reference: None,
            reference_plane: None,
            reference_seen: 0,
            panel: None,
            keypad: keypad::Keypad::default(),
            job: None,
            design_pictures: Default::default(),
            ctx: None,
            rename: None,
            rename_error: None,
            design_name: None,
            input: touch::Input::default(),
            pen_seen: false,
            finger_point: None,
            preview_at: None,
            finger_confirmed: None,
            show_volume: false,
            print_check: None,
            text_words: String::new(),
            text_height: fmt_mm(5.0),
            model_size_cache: None,
            bodies_cache: None,
            renaming: None,
            empty_tap: false,
            pinned: Vec::new(),
            primitives: None,
            handle_drag: None,
            folded: std::collections::HashSet::new(),
            after_sketch: None,
            context: None,
            picture: None,
            dialog_base: crate::platform::FileDialog::new(),
            shapes_cache: None,
            others_cache: None,
            regions_cache: None,
            inputs: Vec::new(),
            inputs_for: None,
            revision: 0,
            kinds: std::collections::HashMap::new(),
        };
        crate::prefs::set_units(&app.prefs.units);
        app.new_design_units();
        app.start_autosave();
        if app.thumbs.is_some() {
            app.load_template(&templates::TEMPLATES[0]);
        }
        match open.as_deref() {
            Some("--sample") => app.load_template(&templates::TEMPLATES[templates::TEMPLATES.len() - 1]),
            Some(path) => app.open_path(path),
            // started on its own: the Projekte page first, a design to recover is offered over it
            None => app.start_page = app.thumbs.is_none(),
        }
        crate::startup::step(Text::new("App einrichten", "Setting up the app"));
        app
    }

    /// Closes the window on top (Einstellungen, Tipps …), then the Projekte page: false when
    /// none is open.
    fn close_window(&mut self) -> bool {
        if self.rename.take().is_some() {
            return true;
        }
        if self.reference_escape() {
            return true;
        }
        self.panel.take().is_some() || std::mem::take(&mut self.start_page)
    }

    fn is_open(&self, p: Panel) -> bool {
        self.panel == Some(p)
    }

    /// Opens `p` in place of whatever window was open, or closes it when it is open.
    fn toggle_panel(&mut self, p: Panel) {
        self.panel = if self.is_open(p) { None } else { Some(p) };
    }

    fn close_panel(&mut self, p: Panel) {
        if self.is_open(p) {
            self.panel = None;
        }
    }

    fn sketching(&self) -> bool {
        self.session.active_sketch.is_some()
    }

    /// Runs one kernel command and reports the outcome in the status line.
    fn run(&mut self, cmd: &str, params: Value, ok: &str) -> bool {
        self.run_value(cmd, params, ok).is_some()
    }

    /// [`FormPlyApp::run`], returning the kernel's reply.
    fn run_value(&mut self, cmd: &str, params: Value, ok: &str) -> Option<Value> {
        self.repaint = 3;
        let start = std::time::Instant::now();
        let result = self.session.execute(cmd, &params);
        let ms = start.elapsed().as_millis();
        if ms > 50 {
            log::info!("{cmd}: {ms} ms gerechnet");
        }
        match result {
            Ok(r) => {
                self.revision += 1;
                self.status = (ok.to_string(), false);
                self.history.push(format!("{ok}  ·  {cmd}"));
                self.view.stale = true;
                Some(r)
            }
            Err(e) => {
                log::warn!("{cmd} fehlgeschlagen: {e}");
                let said = crate::messages::for_user_with(&e.to_string(), &|id| self.constraint_name(id));
                self.status = (tf!("Nicht möglich: {}", "Not possible: {}", said), true);
                None
            }
        }
    }

    /// Sets the size `kind` (radius, diameter, length) of `curve` in the open sketch to `value`
    /// (as typed): the dimension already on it changes, otherwise one is added.
    pub(super) fn set_size(&mut self, curve: &str, kind: &str, value: &str) -> bool {
        let done = t!("Bemaßt", "Dimensioned");
        match crate::direct::size_dimension(&self.session, curve, kind) {
            Some((param, factor)) => {
                let Some(mm) = parse_mm(value) else {
                    self.status = (t!("Bitte einen gültigen Wert eingeben", "Please enter a valid value").into(), true);
                    return false;
                };
                self.run("parameters.change", json!({ "name": param, "expression": format!("{} mm", mm * factor) }), done)
            }
            None => self.run("sketch.dimension", json!({ "entities": [curve], "value": with_unit(value), "type": kind }), done),
        }
    }

    /// What the constraint `id` of the open sketch is ("Abstand"), for the user's messages.
    fn constraint_name(&self, id: &str) -> Option<String> {
        let state = self.session.world_state().ok()?;
        let sketch = &state.sketch(self.session.active_sketch?)?.sketch;
        let c = sketch.constraints.iter().find(|c| c.id == id)?;
        let kind = serde_json::to_value(&c.kind).ok()?;
        crate::messages::constraint_name(kind.get("type")?.as_str()?).map(str::to_string)
    }

    /// The 3D view filling the window, with everything that floats over it. True when this
    /// frame only takes a picture of the view (nothing else is drawn then).
    fn design_view(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, cpu_ms: Option<f32>) -> bool {
        egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
            let rect = ui.available_rect_before_wrap();
            let view_only = self.finger_views_only();
            if !view_only {
                self.gizmo_press(ctx);
                self.handle_press(ctx);
            }
            // Projizieren only taps bodies: nothing in the sketch is dragged meanwhile
            if view_only {
                self.view.lock_orbit = false;
            } else if matches!(self.mode, Mode::Idle | Mode::Op(_) | Mode::PickFace(_)) && !(self.sketching() && self.tool == Tool::Project) && !self.reference_setting_scale() {
                self.direct_press(ctx);
            } else {
                let down = ctx.input(|i| i.pointer.primary_down());
                self.view.lock_orbit = self.gizmo_dragging() || (self.view.lock_orbit && down);
            }
            let mut clicked = self.view.show(ui, &self.session);
            if self.view_gesture(ctx) {
                clicked = None;
            }
            if view_only {
                clicked = None;
                self.view.clicked_at = None;
                self.view.context_at = None;
            }
            // on a tablet a stray tap of the Pencil or a finger finishes nothing: there only Fertig does
            self.empty_tap = !crate::platform::MOBILE && !self.sketching() && self.view.clicked_at.is_some_and(|p| self.view.face_at(p).is_none());
            if let Some(at) = self.view.clicked_at {
                log::info!("Klick in der Ansicht bei {at:?}: Skizzenpunkt {clicked:?}, Werkzeug {:?}, offen {:?}, Geste {}", self.tool, self.pending, self.gesture.is_some());
            }
            self.reference_after(&ui.painter_at(rect), &mut clicked);
            self.paint_build_volume(&ui.painter_at(rect));
            self.view.paint_world_axes(&ui.painter_at(rect));
            self.paint_construction(&ui.painter_at(rect));
            self.handle_after(ctx, &ui.painter_at(rect));
            match self.mode {
                Mode::Body(_) => self.body_tool_after(&ui.painter_at(rect)),
                Mode::Thread(_) => self.thread_after(&ui.painter_at(rect)),
                Mode::Move(_) => self.gizmo_after(ctx, &ui.painter_at(rect)),
                Mode::Idle | Mode::Op(_) | Mode::PickFace(_) => self.direct_after(ctx, &ui.painter_at(rect), &mut clicked),
            }
            if !self.sketching() {
                self.op_view(ctx, &ui.painter_at(rect));
            }
            self.sketch_view(ui, ctx, rect, clicked);
        });
        self.update_live_preview(ctx);
        self.thumbnail_step(ctx);
        // a picture of the view is taken without anything floating over it
        self.view.bare = self.picture.is_some();
        if self.picture_frame(ctx) {
            return true;
        }
        self.context_open();
        self.context_menu(ctx);
        if self.show_perf {
            self.perf_overlay(ctx, cpu_ms);
        }
        self.left_top(ctx);
        self.tool_rail(ctx);
        self.right_rail(ctx);
        self.title(ctx);
        self.op_bar(ctx);
        self.pinned_card(ctx);
        self.primitive_bar(ctx);
        self.size_bar(ctx);
        self.sketch_tool_bar(ctx);
        self.finger_point_ui(ctx);
        self.section_bar(ctx);
        self.reference_window(ctx);
        self.push_bar(ctx);
        self.move_bar(ctx);
        self.body_move_bar(ctx);
        self.thread_bar(ctx);
        self.body_tool_bar(ctx);
        self.text_bar(ctx);
        self.status(ctx);
        false
    }

    /// Every export format the kernel writes: (menu label, kernel format, file extension).
    const EXPORTS: &'static [(Text, &'static str, &'static str)] = &[
        (Text::new("STEP – für andere CAD-Programme", "STEP – for other CAD programs"), "step", "step"),
        (Text::new("3MF – für 3D-Druck (empfohlen)", "3MF – for 3D printing (recommended)"), "3mf", "3mf"),
        (Text::new("3MF mit Farben und Bauteil-Namen", "3MF with colours and part names"), "3mf-tagged", "3mf"),
        (Text::new("STL – für 3D-Druck (binär)", "STL – for 3D printing (binary)"), "stl", "stl"),
        (Text::new("STL – Textformat (ASCII)", "STL – text format (ASCII)"), "stla", "stl"),
        (Text::new("OBJ – für 3D-Grafik", "OBJ – for 3D graphics"), "obj", "obj"),
        (Text::new("GLB (glTF) – für Web, AR und Spiele-Engines", "GLB (glTF) – for web, AR and game engines"), "glb", "glb"),
        (Text::new("URDF – Robotermodell (ROS)", "URDF – robot model (ROS)"), "urdf", "urdf"),
        (Text::new("SDF – Simulationsmodell (Gazebo, Ordner)", "SDF – simulation model (Gazebo, folder)"), "sdf", "sdf"),
        (Text::new("JSON – Design als Klartext", "JSON – design as plain text"), "json", "json"),
    ];

}

impl eframe::App for FormPlyApp {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        if crate::platform::MOBILE {
            self.keypad.filter(ctx, raw_input);
        }
        // only Windows makes up mouse clicks from taps (see input_fix.rs)
        if cfg!(windows) {
            self.touch.filter(raw_input);
        }
        self.note_input(raw_input);
        // a tablet's look comes from its own entry (platform.rs), not from the window library
        if let Some(theme) = crate::platform::system_theme() {
            raw_input.system_theme = Some(theme);
        }
    }

    fn on_exit(&mut self) {
        // with unsaved changes the autosave stays, and the next start offers it
        if let Some(a) = self.autosaver.take() {
            a.close(&self.session);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.ctx = Some(ctx.clone());
        crate::startup::frame();
        self.view.adopt_ready();
        crate::platform::set_waker(&ctx);
        if crate::platform::MOBILE {
            style::fit(&ctx);
        }
        // the 3D view is drawn anew in the colours of a look just switched to
        if style::follow(&ctx) {
            self.view.stale = true;
        }
        self.poll_job(&ctx);
        // closing with unsaved changes asks first (Speichern / Nicht speichern / Abbrechen)
        if ctx.input(|i| i.viewport().close_requested()) && self.session.is_dirty() && !self.quitting {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.replace(Replace::Quit);
        }
        if let Some(path) = crate::platform::take_picked() {
            self.picked(&path);
        }
        crate::platform::flush_export();
        if let Some(saved) = crate::platform::take_photo() {
            self.status = if saved {
                (t!("Bild in Fotos gespeichert", "Picture saved to Photos").into(), false)
            } else {
                (t!("Bild nicht gespeichert: FormPly3D darf keine Fotos hinzufügen (in den Einstellungen erlauben)", "Picture not saved: FormPly3D may not add photos (allow it in the settings)").into(), true)
            };
        }
        if let Some(placed) = crate::platform::take_exported() {
            self.status = match placed {
                Some(name) => (tf!("{name} abgelegt", "{name} placed"), false),
                None => (t!("Nicht abgelegt", "Not placed").into(), false),
            };
        }
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        {
            self.dialog_base = crate::platform::FileDialog::over(rfd::FileDialog::new().set_parent(&*frame));
        }
        self.view_time = ctx.input(|i| i.time);
        let dt = ctx.input(|i| i.unstable_dt) * 1000.0;
        if dt.is_finite() && dt > 0.0 && dt < 1000.0 {
            self.frame_ms = if self.frame_ms <= 0.0 { dt } else { self.frame_ms * 0.9 + dt * 0.1 };
        }
        let cpu_ms = frame.info().cpu_usage.map(|c| c * 1000.0);
        let counts = (ctx.cumulative_frame_nr(), ctx.cumulative_pass_nr());
        if ctx.current_pass_index() == 0 && counts.0 > self.last_counts.0 {
            let frames = (counts.0 - self.last_counts.0) as f32;
            let extra = (counts.1 - self.last_counts.1) as f32 - frames;
            self.extra_passes = self.extra_passes * 0.9 + (extra / frames).max(0.0) * 0.1;
            self.last_counts = counts;
        }
        // keyboard shortcuts
        let (undo, redo, save, enter, esc) = ctx.input(|i| {
            let cmd = i.modifiers.command;
            (
                cmd && i.key_pressed(egui::Key::Z) && !i.modifiers.shift,
                cmd && (i.key_pressed(egui::Key::Y) || (i.modifiers.shift && i.key_pressed(egui::Key::Z))),
                cmd && i.key_pressed(egui::Key::S),
                i.key_pressed(egui::Key::Enter),
                i.key_pressed(egui::Key::Escape),
            )
        });
        // while a text field has the keyboard, Rückgängig/Wiederholen belong to that field, not
        // to the model
        let typing = ctx.egui_wants_keyboard_input();
        if undo && !typing {
            self.run("edit.undo", json!({}), t!("Rückgängig", "Undo"));
        }
        if redo && !typing {
            self.run("edit.redo", json!({}), t!("Wiederholt", "Redone"));
        }
        if save {
            self.save(false);
        }
        let (new, open_key, fit, help) = ctx.input(|i| {
            let cmd = i.modifiers.command;
            (cmd && i.key_pressed(egui::Key::N), cmd && i.key_pressed(egui::Key::O), !cmd && i.key_pressed(egui::Key::F), i.key_pressed(egui::Key::F1))
        });
        if ctx.input(|i| i.key_pressed(egui::Key::F3)) {
            self.show_perf = !self.show_perf;
        }
        if new {
            self.replace(Replace::New);
        }
        if open_key {
            self.open();
        }
        if fit && !typing {
            self.view.fit(&self.session);
        }
        if help {
            self.toggle_panel(Panel::Shortcuts);
        }
        // files dropped onto the window
        let dropped: Vec<String> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_string_lossy().to_string()).collect());
        if let Some(first) = dropped.first() {
            if cad_io::is_design_container_path(std::path::Path::new(first)) {
                self.replace(Replace::Open(first.clone()));
            } else {
                for p in &dropped {
                    self.open_path(p);
                }
            }
        }
        if enter && self.op().is_none() {
            self.flush_chain();
        }
        // Esc closes an open window first, then cancels what is being done
        if esc && !self.close_window() {
            // the segments already set stay; only the one being drawn goes
            if self.op().is_none() {
                self.flush_chain();
            }
            self.gesture = None;
            self.move_sel = None;
            self.push = None;
            self.pending = Pending::None;
            self.offset_sel = None;
            self.corners.clear();
            self.renaming = None;
            self.end_mode();
        }
        self.keep_mode_valid();

        if self.start_page {
            self.help_for = None;
            egui::CentralPanel::default().frame(egui::Frame::new().fill(style::pal().view_top)).show(ui, |ui| self.projects_page(ui));
        } else if self.design_view(ui, &ctx, cpu_ms) {
            return;
        }
        self.about(&ctx);
        let mut sync_open = self.is_open(Panel::Sync);
        self.sync.show(&ctx, &mut sync_open);
        if !sync_open {
            self.close_panel(Panel::Sync);
        }
        self.settings_window(&ctx);
        self.file_list_window(&ctx);
        self.tips_window(&ctx);
        self.tour(&ctx);
        self.shortcuts_window(&ctx);
        self.dialogs(&ctx);
        // egui remembers the stacking of windows that have closed; one that has just opened is
        // put on top, or its title bar stays pale until it is clicked
        let opened: Vec<egui::LayerId> = ctx.memory(|m| {
            let a = m.areas();
            a.visible_layer_ids().into_iter().filter(|l| l.order == egui::Order::Middle && !a.visible_last_frame(l)).collect()
        });
        for l in opened {
            ctx.move_to_top(l);
            self.repaint = self.repaint.max(1);
        }
        if crate::platform::MOBILE {
            self.keypad.show(&ctx);
            // after every field is laid out: a number field gets the keypad, not the system keyboard
            crate::platform::want_keyboard(ctx.egui_wants_keyboard_input() && !keypad::number_focused(&ctx));
        }
        if let Some(a) = self.autosaver.as_mut() {
            let _ = a.tick(&self.session, false);
            // an idle window draws no frames: wake it up for the next autosave
            if !a.caught_up(&self.session) && self.session.is_dirty() {
                ctx.request_repaint_after(a.interval);
            }
        }
        if self.sync.take_changed() {
            self.status = (t!("Neue oder geänderte Designs von anderen Geräten im Sync-Ordner", "New or changed designs from other devices in the sync folder").into(), false);
            self.repaint = 3;
        }
        if matches!(self.sync.phase(), crate::sync_ui::Phase::Connecting | crate::sync_ui::Phase::Syncing) {
            ctx.request_repaint_after(std::time::Duration::from_millis(400));
        } else if self.sync.busy() {
            ctx.request_repaint_after(std::time::Duration::from_secs(2));
        }
        let more = self.repaint > 0;
        self.repaint = self.repaint.saturating_sub(1);
        if more || ctx.input(|i| i.pointer.is_moving() || i.pointer.any_down()) {
            ctx.request_repaint();
        }
    }
}
