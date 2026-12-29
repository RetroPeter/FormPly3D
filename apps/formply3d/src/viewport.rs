//! The 3D view: the kernel's GPU renderer drawn in
//! an egui paint callback, with FormPly3D's own navigation (mouse, pen and touch).

use std::sync::{Arc, Mutex};

use cad_engine::Session;
use cad_view::vec::{Bounds, Vec3Ops};
use cad_view::{Camera, CameraAnim, SECTION_CAP, Scene, StandardView};
use cad_view_egui::ViewportCallback;
use cad_view_gpu::capture::scene_geometry;
use cad_view_gpu::view::{AO_SAMPLES, Frame, GpuTarget, SceneSlot, analysis_colors, analysis_uniform, clip_hatches, clip_planes};

use crate::style;

mod picking;
use picking::{AxisPieces, FaceTint, PickTree, Recent, ViewKey};

/// The view's pipelines, compiling on a thread of their own while the start page already shows
/// (the compile takes most of a second or more on a phone). [`View::adopt_ready`] puts them in use.
pub struct Coming {
    rs: egui_wgpu::RenderState,
    built: std::sync::mpsc::Receiver<cad_view_egui::Built>,
}

/// Starts building the GPU pipelines on the window's device: those of the view, then those of
/// the pictures saved in every design. Returns the adapter's name and the pipelines to come, or
/// None when there is no wgpu render state (then the view shows a notice instead of the model).
pub fn install(cc: &eframe::CreationContext<'_>, samples: u32) -> Option<(String, Coming)> {
    let rs = cc.wgpu_render_state.as_ref()?;
    let info = rs.adapter.get_info();
    let adapter = format!("{} ({:?}, {:?})", info.name, info.backend, info.device_type);
    log::info!("Grafik: {adapter}, Kantenglättung {samples}x");
    if info.device_type == wgpu::DeviceType::Cpu {
        log::warn!("Grafik läuft in Software (kein Grafiktreiber genutzt): die Ansicht wird langsam sein");
    }
    let format = rs.target_format;
    let samples = if samples >= 4 { 4 } else { 1 };
    let scene = GpuTarget { format, depth: Some(wgpu::TextureFormat::Depth32Float), samples, tess: false, oit: false, edges: false };
    let window = GpuTarget { format, depth: None, samples: 1, tess: false, oit: false, edges: false };
    let (send, built) = std::sync::mpsc::channel();
    let (rs_beside, ctx) = (rs.clone(), cc.egui_ctx.clone());
    let compile = move || {
        let started = std::time::Instant::now();
        // a closed channel only means the app is already closing
        let _ = send.send(cad_view_egui::build(&rs_beside, scene, window, true, false, |e| log::error!("GPU: {e}")));
        ctx.request_repaint();
        crate::startup::beside(crate::i18n::Text::new("Shader der 3D-Ansicht", "Shaders of the 3D view"), started);
        // pictures drawn off screen: the one saved in every design (Meine Designs shows it).
        // shortcut: a design saved before this is done (a second or two after the start) is saved
        // without its picture; it gets one with its next save
        let started = std::time::Instant::now();
        match cad_view_gpu::capture::Capturer::new(&rs_beside.adapter, rs_beside.device.clone(), rs_beside.queue.clone()) {
            Ok(capturer) => {
                let capturer = std::sync::Arc::new(capturer);
                cad_engine::capture::install(std::sync::Arc::new(move |scene, cam, w, h| {
                    capturer.rgba(scene, cam, w, h).map(|rgba| cad_engine::capture::Picture { rgba, renderer: "gpu" }).map_err(|e| e.to_string())
                }));
            }
            Err(e) => log::warn!("Bilder für gespeicherte Designs nicht möglich: {e}"),
        }
        crate::startup::beside(crate::i18n::Text::new("Shader der Vorschaubilder", "Shaders of the preview pictures"), started);
    };
    if let Err(e) = std::thread::Builder::new().name("shaders".into()).spawn(compile) {
        // the view then shows its notice: no thread, no pipelines
        log::error!("Shader-Thread nicht gestartet: {e}");
    }
    Some((adapter, Coming { rs: rs.clone(), built }))
}

/// A world point picked on the open sketch's plane, in sketch coordinates (mm).
pub type SketchPoint = [f64; 2];

pub struct View {
    pub cam: Camera,
    scene: Option<Scene>,
    key: u64,
    slot: SceneSlot,
    pub gpu: bool,
    /// The pipelines still compiling ([`View::adopt_ready`]).
    coming: Option<Coming>,
    /// The model changed: rebuild the scene before the next paint.
    pub stale: bool,
    fit_pending: bool,
    pub last_error: Option<String>,
    /// Where the view was drawn last frame (screen points).
    pub rect: egui::Rect,
    /// A click (not a drag) in the view this frame.
    pub clicked_at: Option<egui::Pos2>,
    /// A right click (no drag) in the view this frame: where the context menu opens.
    pub context_at: Option<egui::Pos2>,
    /// Only the model, no view cube (for a picture of the view).
    pub bare: bool,
    /// The pointer is over the 3D view itself (not over a floating panel above it).
    pub hovered: bool,
    /// A handle is being dragged: left-dragging must not turn the view.
    pub lock_orbit: bool,
    /// A drag ends as a tap where it is let go (the Pencil finishing a shape it started).
    pub drag_is_tap: bool,
    /// A preview scene is on screen instead of the model.
    previewing: bool,
    /// The reference images, as drawn this frame.
    images: Vec<cad_view_gpu::view::GpuImage>,
    /// Visible triangles of recently highlighted faces, per face and view.
    face_cache: Recent<(usize, u32, ViewKey), FaceTint>,
    /// Which of a few points in space are in sight (not behind the model), per question and view.
    sight_cache: Recent<(u64, ViewKey), std::rc::Rc<Vec<bool>>>,
    /// The visible pieces of the origin's axes (in space, with their axis), per view.
    axes_cache: Recent<ViewKey, AxisPieces>,
    /// The model's triangles for fast picking, made on the first pick after a rebuild.
    bvh: std::cell::RefCell<Option<PickTree>>,
    /// The camera as it was at the last frame, and whether it moved since: while the view turns,
    /// a face's highlight is not worked out anew every frame.
    last_cam: ViewKey,
    moving: bool,
    /// The view's half height and centre the drawn grid was built for: snapping uses that very
    /// grid, and a settled zoom or pan to another grid level rebuilds it.
    grid_at: (f64, cad_record::Vec3),
    /// How far three fingers have moved together so far.
    swipe: Option<egui::Vec2>,
    /// Two fingers down: since when, and how far they have moved or pinched (screen points).
    two_tap: Option<(f64, f32)>,
    /// How far two fingers have twisted since they came down (radians), and whether the twist
    /// has passed the threshold and now turns the view.
    twist: (f32, bool),
    /// A glide of the camera to a new view, in progress.
    anim: Option<CameraAnim>,
    /// A touch gesture of this frame for the app: undo, redo, a double tap.
    pub gesture: Option<ViewGesture>,
    /// How the bodies are drawn.
    pub style: Look,
    /// The colour the model's edges were last built in: what tells them from the other lines.
    edge: cad_view::Rgb,
}

/// How the bodies are drawn: solid, as see-through glass, or only their edges.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    #[default]
    Shaded,
    XRay,
    Wire,
}

/// Touch gestures the view recognises and the app acts on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ViewGesture {
    /// Three fingers swiped to the left.
    Undo,
    /// Three fingers swiped to the right.
    Redo,
    /// A double tap (or double click) on the model or empty space, not on the view cube.
    DoubleTap(egui::Pos2),
    /// Two fingers tapped at once (as a right click).
    TwoFingerTap,
}

/// A body face picked on screen: the hit point on it, and which mesh/face it is (for highlighting).
#[derive(Clone, Debug, PartialEq)]
pub struct FacePick {
    pub point: [f64; 3],
    pub normal: [f64; 3],
    pub mesh: usize,
    pub face: u32,
}

/// An edge picked on screen: a world point on it (the kernel finds the exact edge from it) and
/// the polyline it belongs to in the current scene (for highlighting).
#[derive(Clone, Debug, PartialEq)]
pub struct EdgePick {
    pub point: [f64; 3],
    pub line: usize,
}

impl View {
    pub fn new(coming: Option<Coming>) -> View {
        View { cam: Camera::default(), scene: None, key: 1, slot: Arc::new(Mutex::new(None)), gpu: coming.is_some(), coming, stale: true, fit_pending: true, last_error: None, rect: egui::Rect::NOTHING, clicked_at: None, context_at: None, bare: false, hovered: false, lock_orbit: false, drag_is_tap: false, previewing: false, images: Vec::new(), face_cache: Recent::default(), sight_cache: Recent::default(), axes_cache: Recent::default(), bvh: std::cell::RefCell::new(None), last_cam: [0; 14], moving: false, grid_at: (0.0, vec3(0.0, 0.0, 0.0)), swipe: None, two_tap: None, twist: (0.0, false), anim: None, gesture: None, style: Look::Shaded, edge: cad_engine::view::colors::EDGE }
    }

    /// Puts the view's pipelines in use once their thread has built them: here, on the window's
    /// thread, between two frames (egui draws with them). Until then the view shows its
    /// background, and the model it holds is drawn as soon as they are there.
    pub fn adopt_ready(&mut self) {
        let Some(coming) = &self.coming else { return };
        match coming.built.try_recv() {
            Ok(built) => {
                cad_view_egui::adopt(&coming.rs, built);
                self.coming = None;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                log::error!("Shader der 3D-Ansicht nicht gebaut");
                self.coming = None;
                self.gpu = false;
            }
        }
    }

    pub fn request_fit(&mut self) {
        self.fit_pending = true;
    }

    pub fn set_standard(&mut self, v: StandardView) {
        let (yaw, pitch) = v.angles();
        self.cam.yaw = yaw;
        self.cam.pitch = pitch;
        self.cam.roll = 0.0;
    }

    /// Shows another scene (a live preview) in place of the model. Picking still works on the
    /// model itself.
    pub fn show_preview(&mut self, scene: &Scene) {
        self.key = self.key.wrapping_add(1);
        if let Ok(mut slot) = self.slot.lock() {
            *slot = Some(scene_geometry(scene));
        }
        self.previewing = true;
    }

    /// Back to the model after a preview.
    pub fn clear_preview(&mut self) {
        if !self.previewing {
            return;
        }
        self.previewing = false;
        self.key = self.key.wrapping_add(1);
        if let (Ok(mut slot), Some(scene)) = (self.slot.lock(), self.scene.as_ref()) {
            *slot = Some(scene_geometry(scene));
        }
    }

    fn rebuild(&mut self, s: &Session) {
        self.previewing = false;
        let palette = style::scene_palette(self.style != Look::Shaded);
        match cad_engine::view::scene_with_palette(s, &self.cam, &s.section, cad_engine::view::world_curve_parts, &palette) {
            Ok(mut scene) => {
                self.edge = palette.edge;
                // x-ray: the bodies as faint glass, all edges seen; wire: only the edges
                let opacity = match self.style {
                    Look::Shaded => None,
                    Look::XRay => Some(0.25),
                    Look::Wire => Some(0.0),
                };
                if let Some(o) = opacity {
                    for m in &mut scene.meshes {
                        m.opacity = m.opacity.min(o);
                    }
                }
                self.grid_at = (self.cam.half_height(), self.cam.target);
                self.key = self.key.wrapping_add(1);
                if let Ok(mut slot) = self.slot.lock() {
                    *slot = Some(scene_geometry(&scene));
                }
                self.scene = Some(scene);
                self.bvh.replace(None);
                self.last_error = None;
            }
            Err(e) => self.last_error = Some(e.to_string()),
        }
        self.stale = false;
        if self.fit_pending {
            self.fit(s);
        }
    }

    /// Frames a box (for the build volume), together with the model.
    pub fn fit_box(&mut self, s: &Session, min: [f64; 3], max: [f64; 3]) {
        let (mut lo, mut hi) = (min, max);
        if let Ok(b) = cad_engine::view::bounds(s) {
            let (bl, bh) = ([b.min.x, b.min.y, b.min.z], [b.max.x, b.max.y, b.max.z]);
            for i in 0..3 {
                lo[i] = lo[i].min(bl[i]);
                hi[i] = hi[i].max(bh[i]);
            }
        }
        let b = Bounds { min: vec3(lo[0], lo[1], lo[2]), max: vec3(hi[0], hi[1], hi[2]) };
        self.cam.fit(&b);
    }

    pub fn fit(&mut self, s: &Session) {
        self.fit_pending = false;
        if let Ok(b) = cad_engine::view::bounds(s) {
            let b = Bounds { min: b.min, max: b.max };
            if !b.is_empty() {
                self.cam.fit(&b);
                return;
            }
        }
        self.cam.target = vec3(0.0, 0.0, 0.0);
        self.cam.distance = 200.0;
    }

    fn frame(&self, scene: &Scene, size: [f32; 2]) -> Frame {
        let empty = || Arc::new(Mutex::new(None));
        let eye = self.cam.eye().to_f32();
        let cap = scene.cap.unwrap_or(SECTION_CAP);
        let mode = scene.analysis.map(|a| a.mode);
        let aspect = f64::from(size[0]) / f64::from(size[1].max(1.0));
        Frame {
            product_lights: None,
            product: false,
            upload_error: None,
            key: self.key,
            slot: self.slot.clone(),
            sketch_key: 0,
            sketch_slot: empty(),
            hl_key: 0,
            hl_slot: empty(),
            pv_key: 0,
            pv_slot: empty(),
            pv_hide: false,
            preview_bounds: None,
            view_proj: self.cam.view_proj(aspect, scene.radius.max(1.0)).to_f32(),
            turned_depth: None,
            back: self.cam.back().to_f32(),
            size_px: size,
            clip: clip_planes(&scene.clip),
            clip_hatch: clip_hatches(&(0..scene.clip.len()).map(|k| scene.clip_hatch.get(k).copied().unwrap_or(k)).collect::<Vec<_>>()),
            cap: [f32::from(cap.0) / 255.0, f32::from(cap.1) / 255.0, f32::from(cap.2) / 255.0, if scene.plain_cap { 0.0 } else { 1.0 }],
            images: self.images.clone(),
            clouds: Vec::new(),
            analysis: analysis_uniform(mode, None),
            analysis_colors: scene.analysis.map_or([0.0; 36], |a| analysis_colors(&a.colors)),
            access: None,
            outline: true,
            eye: [eye[0], eye[1], eye[2], if self.cam.fov > 0.0 { 1.0 } else { 0.0 }],
            ao_radius: 0.0,
            ao_samples: AO_SAMPLES,
            sky: [0.0; 4],
            ssaa: 1.0,
            hover_tint: [0.0; 3],
            selection_tint: [0.0; 3],
            hatch: scene.part_hatch.map_or_else(Default::default, |c| c.map(|cad_view::Rgb(r, g, b)| [r, g, b].map(|x| f32::from(x) / 255.0))),
            moving: None,
        }
    }

    /// Draws the view into `ui`'s remaining space and handles navigation. Returns a click on
    /// the open sketch's plane (sketch coordinates) when there is one.
    pub fn show(&mut self, ui: &mut egui::Ui, s: &Session) -> Option<SketchPoint> {
        if self.stale {
            let start = std::time::Instant::now();
            self.rebuild(s);
            slow("Ansicht neu aufgebaut", start);
        }
        let cam = self.view_key();
        self.moving = cam != self.last_cam;
        self.last_cam = cam;
        // once the view settles, a grid of another spacing (or panned off) is drawn anew
        let (hh, at) = self.grid_at;
        let off = (self.cam.target - at).dot(self.cam.target - at).sqrt() > self.cam.half_height();
        if !self.moving && self.scene.is_some() && (cad_engine::view::grid_step(self.cam.half_height()) != cad_engine::view::grid_step(hh) || off) {
            self.stale = true;
            ui.ctx().request_repaint();
        }
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        self.rect = rect;
        // a click on a dialog, menu or bar floating over the view is theirs, not the view's
        let own = ui.layer_id();
        let over_ui = ui.ctx().input(|i| i.pointer.interact_pos()).and_then(|p| ui.ctx().layer_id_at(p)).is_some_and(|l| l != own);
        let tap = resp.clicked() || (self.drag_is_tap && resp.drag_stopped());
        self.clicked_at = if tap && !over_ui { resp.interact_pointer_pos().or_else(|| ui.ctx().input(|i| i.pointer.latest_pos())) } else { None };
        // the menu: right click, or a long press with a finger
        self.context_at = if (resp.secondary_clicked() || resp.long_touched()) && !over_ui { resp.interact_pointer_pos().filter(|p| crate::viewcube::hit(&self.cam, rect, *p).is_none()) } else { None };
        // a click on the view cube turns the view and is no click on the model
        let mut on_cube = false;
        if let Some(p) = self.clicked_at
            && let Some(dir) = crate::viewcube::hit(&self.cam, rect, p)
        {
            on_cube = true;
            self.clicked_at = None;
            let mut to = self.cam;
            std::mem::swap(&mut self.cam, &mut to);
            match crate::viewcube::standard(dir) {
                Some(v) => self.set_standard(v),
                None => self.look_along(dir),
            }
            std::mem::swap(&mut self.cam, &mut to);
            self.glide(ui.ctx(), to);
        }
        self.hovered = resp.hovered();
        self.step_glide(ui.ctx());
        let painter = ui.painter_at(rect);
        cad_view_egui::paint_background(&painter, rect, style::pal().view_top, style::pal().view_bottom);

        self.navigate(ui, &resp, rect, over_ui, on_cube, s);

        self.images = crate::ref_images::gpu_images(s);
        match (&self.scene, self.gpu) {
            (Some(scene), true) => {
                let ppp = ui.ctx().pixels_per_point();
                let frame = self.frame(scene, [rect.width() * ppp, rect.height() * ppp]);
                painter.add(egui_wgpu::Callback::new_paint_callback(rect, ViewportCallback(frame)));
            }
            (_, false) => {
                painter.text(rect.center(), egui::Align2::CENTER_CENTER, t!("Keine GPU-Ausgabe verfügbar (wgpu)", "No GPU output available (wgpu)"), egui::FontId::proportional(16.0), style::pal().text_dim);
            }
            _ => {}
        }
        if let Some(e) = &self.last_error {
            painter.text(rect.left_bottom() + egui::vec2(12.0, -12.0), egui::Align2::LEFT_BOTTOM, e, egui::FontId::proportional(13.0), style::pal().accent);
        }
        if !self.bare {
            crate::viewcube::paint(&painter, &self.cam, rect, resp.hover_pos());
        }

        // a click (or a drag that ends as one) on the open sketch's plane
        if !on_cube
            && let Some(pos) = self.clicked_at
            && let Ok(Some(plane)) = cad_engine::view::open_sketch_plane(s)
        {
            let (o, dir) = self.cam.ray(f64::from(pos.x - rect.left()), f64::from(pos.y - rect.top()), f64::from(rect.width()), f64::from(rect.height()));
            let n = plane.x.cross(plane.y);
            let denom = dir.dot(n);
            if denom.abs() > 1e-9 {
                let t = (plane.origin - o).dot(n) / denom;
                let p = o + dir * t;
                let rel = p - plane.origin;
                return Some([rel.dot(plane.x), rel.dot(plane.y)]);
            }
        }
        None
    }

    /// Navigation: one finger (or the left button) turns the view about its centre, two fingers
    /// pan and pinch-zoom, the wheel zooms, three fingers swiped left or right undo or redo, a double tap on the view cube
    /// goes back to the home view.
    fn navigate(&mut self, ui: &egui::Ui, resp: &egui::Response, rect: egui::Rect, over_ui: bool, on_cube: bool, s: &Session) {
        let (shift, touch, mut scroll, pinch) = ui.input(|i| (i.modifiers.shift, i.multi_touch(), i.smooth_scroll_delta.y, i.zoom_delta()));
        // on the Mac two fingers on the trackpad pan (they come as scrolling in points, a mouse
        // wheel in lines); pinching zooms
        let trackpad: egui::Vec2 = if cfg!(target_os = "macos") {
            ui.input(|i| {
                i.events.iter().fold(egui::Vec2::ZERO, |a, e| match e {
                    egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta, modifiers, .. } if !modifiers.command => a + *delta,
                    _ => a,
                })
            })
        } else {
            egui::Vec2::ZERO
        };
        if trackpad != egui::Vec2::ZERO {
            scroll = 0.0;
        }
        let fingers = touch.map_or(0, |t| t.num_touches);
        let d = resp.drag_delta();
        // only one finger turns the view; two pan and zoom, three swipe
        let primary = resp.dragged_by(egui::PointerButton::Primary) && !self.lock_orbit && fingers < 2;
        if resp.dragged() || fingers >= 2 || scroll.abs() > 0.0 {
            self.anim = None; // the hand takes over from a glide
        }
        if primary && !shift {
            self.cam.orbit(f64::from(d.x), f64::from(d.y));
        } else if resp.dragged_by(egui::PointerButton::Secondary) || resp.dragged_by(egui::PointerButton::Middle) || (primary && shift) {
            self.cam.pan(f64::from(d.x), f64::from(d.y), f64::from(rect.height()));
        }
        if resp.hovered() {
            if trackpad != egui::Vec2::ZERO {
                self.anim = None;
                self.cam.pan(f64::from(trackpad.x), f64::from(trackpad.y), f64::from(rect.height()));
            }
            if scroll.abs() > 0.0 {
                self.cam.zoom_at((-f64::from(scroll) * 0.0015).exp(), None);
            }
            if fingers < 3 && (pinch - 1.0).abs() > 1e-4 {
                self.cam.zoom_at(1.0 / f64::from(pinch), None);
            }
            if let Some(t) = touch
                && t.num_touches == 2
            {
                self.cam.pan(f64::from(t.translation_delta.x), f64::from(t.translation_delta.y), f64::from(rect.height()));
                // twisting two fingers turns the model about the upright, as on a turntable;
                // only past a few degrees, so a pan or pinch does not turn it by the way
                self.twist.0 += t.rotation_delta;
                if !self.twist.1 && self.twist.0.abs() > 0.12 {
                    self.twist = (self.twist.0, true);
                    self.cam.orbit(-f64::from(self.twist.0) / 0.008, 0.0);
                } else if self.twist.1 {
                    self.cam.orbit(-f64::from(t.rotation_delta) / 0.008, 0.0);
                }
            }
        }
        if fingers < 2 {
            self.twist = (0.0, false);
        }
        // two fingers down and up again quickly, without moving: a tap
        let now = ui.input(|i| i.time);
        match (touch.map_or(0, |t| t.num_touches), self.two_tap.as_mut()) {
            (2, None) => self.two_tap = Some((now, 0.0)),
            (2, Some((_, moved))) => *moved += touch.map_or(0.0, |t| t.translation_delta.length() + (t.zoom_delta - 1.0).abs() * 200.0),
            (n, Some(_)) if n > 2 => self.two_tap = Some((f64::NEG_INFINITY, f32::INFINITY)),
            (_, Some((since, moved))) => {
                if now - *since < 0.35 && *moved < 12.0 {
                    self.gesture = Some(ViewGesture::TwoFingerTap);
                }
                self.two_tap = None;
            }
            _ => {}
        }
        // three fingers: the swipe is judged when they lift
        match touch {
            Some(t) if t.num_touches >= 3 => *self.swipe.get_or_insert(egui::Vec2::ZERO) += t.translation_delta,
            _ => {
                if let Some(sum) = self.swipe.take() {
                    self.gesture = swipe_gesture(sum);
                }
            }
        }
        if resp.double_clicked() && !over_ui && let Some(at) = resp.interact_pointer_pos() {
            if on_cube || crate::viewcube::hit(&self.cam, rect, at).is_some() {
                // the home view, with the whole model in it
                let mut to = self.cam;
                std::mem::swap(&mut self.cam, &mut to);
                self.set_standard(StandardView::Iso);
                self.fit(s);
                std::mem::swap(&mut self.cam, &mut to);
                self.glide(ui.ctx(), to);
            } else {
                self.gesture = Some(ViewGesture::DoubleTap(at));
            }
        }
    }

    /// Glides the camera to `to` (half a second).
    pub fn glide(&mut self, ctx: &egui::Context, to: Camera) {
        let now = ctx.input(|i| i.time);
        self.anim = Some(CameraAnim::new(self.cam, to, now));
        ctx.request_repaint();
    }

    fn step_glide(&mut self, ctx: &egui::Context) {
        let Some(anim) = self.anim else { return };
        let (cam, done) = anim.sample(ctx.input(|i| i.time));
        self.cam = cam;
        if done {
            self.anim = None;
        } else {
            ctx.request_repaint();
        }
    }

    /// Glides in on one face so it fills the view (a double tap on it).
    pub fn zoom_to_face(&mut self, ctx: &egui::Context, pick: &FacePick) {
        let mut b = Bounds::EMPTY;
        for p in self.face_triangles(pick).into_iter().flatten() {
            b.add(p);
        }
        self.glide_to(ctx, &b);
    }

    /// Glides the view to show the box `b` whole (nothing for an empty one).
    pub fn glide_to(&mut self, ctx: &egui::Context, b: &Bounds) {
        if b.is_empty() {
            return;
        }
        let mut to = self.cam;
        to.fit(b);
        self.glide(ctx, to);
    }

    /// A point of the open sketch's plane under the pointer (for rubber-band previews).
    pub fn hover_on_plane(&self, ui: &egui::Ui, rect: egui::Rect, s: &Session) -> Option<SketchPoint> {
        let pos = ui.input(|i| i.pointer.hover_pos())?;
        if !self.hovered || !rect.contains(pos) {
            return None;
        }
        let plane = cad_engine::view::open_sketch_plane(s).ok()??;
        let (o, dir) = self.cam.ray(f64::from(pos.x - rect.left()), f64::from(pos.y - rect.top()), f64::from(rect.width()), f64::from(rect.height()));
        let n = plane.x.cross(plane.y);
        let denom = dir.dot(n);
        (denom.abs() > 1e-9).then(|| {
            let p = o + dir * ((plane.origin - o).dot(n) / denom);
            let rel = p - plane.origin;
            [rel.dot(plane.x), rel.dot(plane.y)]
        })
    }
}


fn vec3(x: f64, y: f64, z: f64) -> cad_record::Vec3 {
    cad_record::Vec3::new(x, y, z)
}

/// Three fingers moved far enough sideways, and more sideways than up or down: left undoes,
/// right redoes.
fn swipe_gesture(sum: egui::Vec2) -> Option<ViewGesture> {
    (sum.x.abs() >= 60.0 && sum.x.abs() > 2.0 * sum.y.abs()).then_some(if sum.x < 0.0 { ViewGesture::Undo } else { ViewGesture::Redo })
}

/// Logs `what` with its time when it took long enough to be felt (a frame is 16 ms).
fn slow(what: &str, start: std::time::Instant) {
    let ms = start.elapsed().as_secs_f64() * 1000.0;
    if ms > 12.0 {
        log::info!("{what}: {ms:.0} ms");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_fingers_swiped_sideways_undo_or_redo() {
        assert_eq!(swipe_gesture(egui::vec2(-120.0, 10.0)), Some(ViewGesture::Undo));
        assert_eq!(swipe_gesture(egui::vec2(90.0, -20.0)), Some(ViewGesture::Redo));
        // too short, or more up and down than sideways: nothing
        assert_eq!(swipe_gesture(egui::vec2(30.0, 0.0)), None);
        assert_eq!(swipe_gesture(egui::vec2(80.0, 60.0)), None);
    }
}
