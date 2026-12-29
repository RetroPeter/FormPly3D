//! Designs as files: new, open, import, save, autosave and recovery, export, and sending to a
//! slicer.

use super::*;

/// What replaces the open design (after asking, when it has unsaved changes).
#[derive(Clone, Debug)]
pub(super) enum Replace {
    New,
    /// One of the templates (index into TEMPLATES).
    Template(usize),
    Open(String),
    Pick,
    Recover(String),
    /// The window closes (asked first when there are unsaved changes).
    Quit,
}

impl FormPlyApp {
    /// Öffnen (menu, Strg+O): on the iPad the Projekte page, whose list is where its designs
    /// live (projects.rs); elsewhere the system's dialog, after asking about unsaved changes.
    pub(super) fn open(&mut self) {
        if crate::platform::MOBILE {
            self.start_page = true;
        } else {
            self.replace(Replace::Pick);
        }
    }

    /// A file from anywhere: the system's dialog (the Files picker on the iPad).
    pub(super) fn open_from_files(&mut self) {
        if let Some(path) = self
            .file_dialog()
            .add_filter(t!("Designs und Modelle", "Designs and models"), &["formply", "step", "stp", "iges", "igs", "stl", "3mf", "obj", "gltf", "glb"])
            .pick_file()
        {
            self.open_chosen(&path.to_string_lossy());
        }
    }

    /// Opens a file the user chose to open: a design replaces the open one (whose changes the
    /// user already chose to leave), a model is added to it.
    pub(super) fn open_chosen(&mut self, path: &str) {
        self.start_page = false;
        if super::reference::is_image(path) {
            self.insert_reference(path);
            return;
        }
        if cad_io::is_design_container_path(std::path::Path::new(path)) {
            self.session.mark_saved();
            if let Some(a) = self.autosaver.take() {
                a.discard();
            }
        }
        self.open_path(path);
    }

    /// Adds a model from a file to the open design.
    pub(super) fn import(&mut self) {
        if let Some(path) = self.file_dialog().add_filter(t!("Modelle", "Models"), &["step", "stp", "stl", "3mf", "obj", "iges", "igs"]).pick_file() {
            self.open_path(&path.to_string_lossy());
        }
    }

    /// A file chosen in the iPad's Files picker. It arrives as a copy in the app's temporary
    /// storage: a design is moved into the app's own folder first, so saving it keeps it (and
    /// sync sees it); a model or a picture is read from where it is.
    pub(super) fn picked(&mut self, path: &str) {
        let src = std::path::Path::new(path);
        if !src.extension().is_some_and(|e| e.eq_ignore_ascii_case("formply")) {
            self.open_chosen(path);
            return;
        }
        let dir = crate::platform::documents_dir();
        let name = src.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Design.formply".into());
        let stem = name.trim_end_matches(".formply").trim_end_matches(".FORMPLY").to_string();
        let free = std::iter::once(dir.join(&name)).chain((2..1000).map(|n| dir.join(format!("{stem} {n}.formply")))).find(|p| !p.exists());
        let moved = free.and_then(|to| {
            std::fs::create_dir_all(&dir).ok()?;
            std::fs::rename(src, &to).or_else(|_| std::fs::copy(src, &to).map(|_| ())).ok()?;
            Some(to)
        });
        match moved {
            Some(to) => self.open_chosen(&to.to_string_lossy()),
            None => self.open_chosen(path),
        }
    }

    /// The iPad preview's stand-in for the Files picker (see platform.rs): the designs and
    /// models in the app's folder, newest first.
    pub(super) fn file_list_window(&mut self, ctx: &egui::Context) {
        if let Some(exts) = crate::platform::take_open_request() {
            self.file_list = Some(exts);
        }
        let Some(exts) = self.file_list.clone() else { return };
        let dir = crate::platform::documents_dir();
        let files = crate::platform::list_files(&dir, &exts);
        let mut open = true;
        let mut chosen = None;
        let pictures = exts.iter().all(|e| super::reference::IMAGE_EXTS.contains(&e.as_str()));
        let title = if pictures { t!("Referenzbild wählen", "Choose a reference picture") } else { t!("Öffnen", "Open") };
        egui::Window::new(title).id(egui::Id::unique("file_list")).open(&mut open).collapsible(false).resizable(false).default_width(460.0).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            if files.is_empty() && pictures {
                ui.label(t!("Hier ist noch kein Bild.", "No picture here yet."));
                style::dim(ui, t!(
                    "Bilder (PNG, JPEG, SVG) legst du in der Dateien-App unter „Auf meinem iPad › FormPly3D“ ab. Ein Foto kommt aus der Fotos-App mit „Teilen › In Dateien sichern“ dorthin.",
                    "Put pictures (PNG, JPEG, SVG) into “On My iPad › FormPly3D” in the Files app. A photo gets there from the Photos app with “Share › Save to Files”."
                ));
                return;
            }
            if files.is_empty() {
                ui.label(t!("Hier ist noch nichts zum Öffnen.", "Nothing to open here yet."));
                style::dim(ui, t!(
                    "Designs und Modelle (STEP, STL, 3MF …) legst du in der Dateien-App unter „Auf meinem iPad › FormPly3D“ ab. Mit Sync kommen sie von selbst dorthin.",
                    "Put designs and models (STEP, STL, 3MF …) into “On My iPad › FormPly3D” in the Files app. With sync they arrive there by themselves."
                ));
                return;
            }
            egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                for f in &files {
                    let rel = f.strip_prefix(&dir).unwrap_or(f).to_string_lossy().to_string();
                    let when = std::fs::metadata(f).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| tf!("vor {}", "{} ago", ago(d.as_secs()))).unwrap_or_default();
                    let row = ui.add(egui::Button::new(egui::RichText::new(&rel).size(15.0)).right_text(egui::RichText::new(when).color(style::pal().text_dim)).min_size(egui::vec2(ui.available_width(), 40.0)));
                    if row.clicked() {
                        chosen = Some(f.to_string_lossy().to_string());
                    }
                }
            });
        });
        if let Some(path) = chosen {
            self.file_list = None;
            self.open_chosen(&path);
        } else if !open {
            self.file_list = None;
        }
    }

    /// Opens a design (or imports a model into the open one) and remembers it.
    pub(super) fn open_path(&mut self, path: &str) {
        let lower = path.to_lowercase();
        let design = cad_io::is_design_container_path(std::path::Path::new(path));
        let ext = lower.rsplit('.').next().unwrap_or_default();
        let (cmd, params) = if design {
            ("doc.open", json!({ "path": path }))
        } else if matches!(ext, "step" | "stp" | "iges" | "igs") {
            // every solid as a body of its own (no assembly structure to unlock first)
            ("file.insert_step", json!({ "path": path, "flatten": true }))
        } else if matches!(ext, "stl" | "3mf" | "obj" | "ply" | "glb" | "gltf") {
            ("file.insert_mesh", json!({ "path": path }))
        } else {
            ("file.import", json!({ "path": path }))
        };
        let into_empty = !design && self.all_bodies_box().is_none();
        if self.run(cmd, params, if design { t!("Geöffnet", "Opened") } else { t!("Importiert", "Imported") }) {
            if into_empty {
                self.onto_plate();
            }
            self.view.request_fit();
            self.selected_feature = None;
            if design {
                self.design_name = None;
                self.history.clear();
                self.start_autosave();
            }
            self.prefs.add_recent(path);
        }
    }

    /// The bodies of the design and the box round all of them (lowest and highest corner).
    fn all_bodies_box(&mut self) -> Option<(Vec<String>, [f64; 3], [f64; 3])> {
        let m = self.session.execute("inspect.measure", &json!({})).ok()?;
        let (mut lo, mut hi, mut names) = ([f64::MAX; 3], [f64::MIN; 3], Vec::new());
        for b in m["bodies"].as_array()? {
            for i in 0..3 {
                lo[i] = lo[i].min(b["bbox"]["min"][i].as_f64()?);
                hi[i] = hi[i].max(b["bbox"]["max"][i].as_f64()?);
            }
            names.push(b["name"].as_str()?.to_string());
        }
        (!names.is_empty()).then_some((names, lo, hi))
    }

    /// A model imported into an empty design is set onto the middle of the printer's plate.
    fn onto_plate(&mut self) {
        let Some((bodies, lo, hi)) = self.all_bodies_box() else { return };
        let shift = [-(lo[0] + hi[0]) / 2.0, -(lo[1] + hi[1]) / 2.0, -lo[2]];
        let (_, v) = super::build_volume::printer(&self.prefs);
        let too_big = (0..3).any(|i| hi[i] - lo[i] > v[i] + 1e-6);
        let msg = if too_big { t!("Importiert und auf die Druckplatte gesetzt – größer als der Bauraum", "Imported and set onto the plate – larger than the build volume") } else { t!("Importiert und auf die Druckplatte gesetzt", "Imported and set onto the plate") };
        if shift.iter().any(|d| d.abs() > 1e-6) {
            self.run("solid.move", json!({ "bodies": bodies, "translate": shift }), msg);
        } else {
            self.status = (msg.into(), too_big);
        }
    }

    /// Carries out a replacement of the open design, asking first when it has unsaved changes.
    pub(super) fn replace(&mut self, what: Replace) {
        // while there are unsaved changes, always stop at the dialog: a second trigger (Strg+N
        // held down, a file dropped into the window) must not get past the open question
        if self.session.is_dirty() {
            if self.confirm.is_none() {
                self.confirm = Some(what);
            }
            return;
        }
        self.confirm = None;
        if matches!(what, Replace::Quit) {
            self.quitting = true;
            if let Some(ctx) = &self.ctx {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            return;
        }
        // a tool left open must not carry the old design's picks over
        self.end_mode();
        if self.print_check.is_some() {
            self.toggle_print_check();
        }
        // the old design's autosave is no longer wanted: the user chose to leave it (for Öffnen
        // only once a design is picked; a cancelled dialog or an import keeps it)
        if !matches!(what, Replace::Pick) {
            self.start_page = false;
            self.design_name = None;
            if let Some(a) = self.autosaver.take() {
                a.discard();
            }
        }
        match what {
            // closed above, before anything of the design is touched
            Replace::Quit => {}
            Replace::New => {
                self.session = Session::default();
                self.revision += 1;
                self.history.clear();
                self.selected_feature = None;
                self.new_design_units();
                self.view.stale = true;
                self.view.request_fit();
                self.status = (t!("Neues Design", "New design").into(), false);
                self.start_autosave();
            }
            Replace::Template(i) => {
                if let Some(t) = templates::TEMPLATES.get(i) {
                    self.load_template(t);
                    self.history.clear();
                    self.selected_feature = None;
                    self.start_autosave();
                }
            }
            Replace::Open(path) => {
                self.session = Session::default();
                self.revision += 1;
                self.open_path(&path);
            }
            Replace::Pick => self.open_from_files(),
            Replace::Recover(id) => {
                if let Some(dir) = crate::prefs::recovery_dir() {
                    self.session = Session::default();
                    self.revision += 1;
                    if self.run("doc.recover", json!({ "id": id, "dir": dir, "discard": true }), t!("Wiederhergestellt", "Recovered")) {
                        // or "Save" would write into a folder that is gone since an update
                        if crate::platform::MOBILE && let Some(p) = &mut self.session.path {
                            *p = crate::platform::own_path(p);
                        }
                        self.view.request_fit();
                    }
                    self.recovery.retain(|e| e.id != id);
                }
                self.start_autosave();
            }
        }
    }

    /// New designs start in the chosen units.
    pub(super) fn new_design_units(&mut self) {
        let u = self.prefs.units.clone();
        let _ = self.session.execute("document.units", &json!({ "units": u }));
        self.session.mark_saved();
    }

    pub(super) fn start_autosave(&mut self) {
        if let Some(a) = self.autosaver.take() {
            a.discard();
        }
        if self.prefs.autosave
            && let Some(dir) = crate::prefs::recovery_dir()
        {
            self.autosaver = cad_engine::recovery::Autosaver::new(&dir, std::time::Duration::from_secs(60)).ok();
        }
    }

    /// The name a save or export dialog suggests: the design's file name, else its name.
    pub(super) fn file_stem(&self) -> String {
        if self.session.path.is_none()
            && let Some(name) = &self.design_name
        {
            return name.clone();
        }
        match self.session.save_as_name() {
            n if n.trim().is_empty() || n == "Untitled" => t!("Unbenannt", "Untitled").to_string(),
            n => n,
        }
    }

    pub(super) fn save(&mut self, save_as: bool) {
        let path = match (&self.session.path, save_as) {
            (Some(p), false) => Some(p.clone()),
            _ => self
                .file_dialog()
                .add_filter("FormPly3D Design", &["formply"])
                .set_file_name(format!("{}.formply", self.file_stem()))
                .save_file()
                .map(|p| p.to_string_lossy().to_string()),
        };
        if let Some(path) = path
            // with the display mesh, so FormPly3D Vault can show the design turnable
            && self.run("file.save", json!({ "path": path.clone(), "preview": true }), t!("Gespeichert", "Saved"))
        {
            self.prefs.add_recent(&path);
            self.sync.sync_now();
            // the iPad: the design stays on the Projekte page; Speichern unter also places a copy
            if save_as {
                crate::platform::offer_export(std::path::Path::new(&path));
            }
        }
    }

    /// A file dialog that starts in the synced designs folder when sync runs.
    pub(super) fn file_dialog(&self) -> crate::platform::FileDialog {
        match self.sync.folder() {
            Some(dir) => {
                let _ = std::fs::create_dir_all(&dir);
                self.dialog_base.clone().set_directory(dir)
            }
            None => self.dialog_base.clone(),
        }
    }

    pub(super) fn export(&mut self, label: &str, format: &str, ext: &str) {
        let name = self.file_stem();
        let name = if name.is_empty() { "Design".to_string() } else { name };
        if let Some(path) = self.dialog_base.clone().add_filter(ext.to_uppercase(), &[ext]).set_file_name(format!("{name}.{ext}")).save_file() {
            let path = path.to_string_lossy().to_string();
            let short = label.split(" – ").next().unwrap_or(label);
            let done = if crate::platform::MOBILE { tf!("Als {short} exportiert: {}", "Exported as {short}: {}", crate::platform::shown(std::path::Path::new(&path))) } else { tf!("Als {short} exportiert", "Exported as {short}") };
            self.run("file.export", json!({ "path": path, "format": format }), &done);
        }
    }

    /// DXF: the open sketch, or else the outline of a flat face to tap.
    pub(super) fn start_dxf(&mut self) {
        if self.sketching() {
            let Some(path) = self.dxf_path() else { return };
            let p = json!({ "path": path, "units": "mm", "join": true });
            match self.session.execute("sketch.export_dxf", &p) {
                Ok(_) => self.status = (t!("Skizze als DXF gespeichert", "Sketch saved as DXF").into(), false),
                Err(e) => self.status = (tf!("Nicht möglich: {}", "Not possible: {}", crate::messages::for_user(&e.to_string())), true),
            }
        } else {
            self.set_mode(Mode::PickFace(FaceMode::Dxf));
        }
    }

    /// Saves the outline of the flat `face` (holes too) as DXF, in mm: through a sketch on it
    /// in a copy of the design, so the design itself stays as it is.
    pub(super) fn face_dxf(&mut self, face: &FacePick) {
        let Some(path) = self.dxf_path() else { return };
        let mut copy = self.session.scratch();
        let done = copy
            .execute("sketch.create", &json!({ "plane": { "face": face.point } }))
            .and_then(|_| copy.execute("sketch.export_dxf", &json!({ "path": path, "units": "mm", "join": true })));
        self.status = match done {
            Ok(_) => (t!("Fläche als DXF gespeichert", "Face saved as DXF").into(), false),
            Err(e) => (tf!("Nicht möglich: {}", "Not possible: {}", crate::messages::for_user(&e.to_string())), true),
        };
    }

    fn dxf_path(&self) -> Option<String> {
        let name = self.file_stem();
        let name = if name.is_empty() { "Design".to_string() } else { name };
        let path = self.dialog_base.clone().add_filter("DXF", &["dxf"]).set_file_name(format!("{name}.dxf")).save_file()?;
        Some(path.to_string_lossy().to_string())
    }

    /// "An Slicer senden": the slicers found, the program for 3MF files, or another (a submenu
    /// of the design's menu). The iPad starts no app this way: see [`FormPlyApp::print_file`].
    pub(super) fn slicer_menu(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(260.0);
        ui.label(egui::RichText::new(t!("An Slicer senden", "Send to slicer")).size(11.0).color(style::pal().text_dim));
        let mut send: Option<(Option<std::path::PathBuf>, String)> = None;
        match self.slicers.get() {
            None => {
                style::dim(ui, t!("Suche Slicer …", "Looking for slicers …"));
            }
            Some(found) => {
                for s in found {
                    let last = self.prefs.slicer == s.exe.to_string_lossy();
                    let text = if last { egui::RichText::new(tf!("{}  (zuletzt)", "{}  (last used)", s.name)).strong() } else { egui::RichText::new(&s.name) };
                    if ui.button(text).on_hover_text(s.exe.to_string_lossy()).clicked() {
                        send = Some((Some(s.exe.clone()), s.name.clone()));
                    }
                }
                if found.is_empty() {
                    style::dim(ui, t!("Kein bekannter Slicer gefunden", "No known slicer found"));
                }
            }
        }
        // a program picked earlier that the search does not know
        let own = std::path::PathBuf::from(&self.prefs.slicer);
        if !self.prefs.slicer.is_empty() && self.prefs.slicer != "default" && self.slicers.get().is_some_and(|f| !f.iter().any(|s| s.exe == own)) && own.is_file() {
            let name = crate::slicer::name_of(&own);
            if ui.button(egui::RichText::new(tf!("{name}  (zuletzt)", "{name}  (last used)")).strong()).clicked() {
                send = Some((Some(own.clone()), name));
            }
        }
        ui.separator();
        if ui.button(t!("Mit dem Programm für 3MF-Dateien öffnen", "Open with the program for 3MF files")).clicked() {
            send = Some((None, t!("Standardprogramm", "Default program").into()));
        }
        if ui.button(t!("Anderes Programm wählen …", "Choose another program …")).clicked()
            && let Some(exe) = self.dialog_base.clone().add_filter(t!("Programme", "Programs"), &["exe"]).pick_file()
        {
            let name = crate::slicer::name_of(&exe);
            send = Some((Some(exe), name));
        }
        if let Some((exe, name)) = send {
            ui.close();
            self.send_to_slicer(exe.as_deref(), &name);
        }
    }

    /// Writes the design as 3MF next to the app's other temporary files and opens it in the slicer.
    pub(super) fn send_to_slicer(&mut self, exe: Option<&std::path::Path>, name: &str) {
        let file = crate::slicer::handoff_path(&self.file_name());
        if let Err(e) = self.session.execute("file.export", &json!({ "path": file.to_string_lossy(), "format": "3mf" })) {
            self.status = (tf!("3MF für den Slicer fehlgeschlagen: {e}", "3MF for the slicer failed: {e}"), true);
            return;
        }
        match crate::slicer::open(exe, &file) {
            Ok(()) => {
                self.prefs.slicer = exe.map_or_else(|| "default".to_string(), |p| p.to_string_lossy().to_string());
                self.prefs.save();
                self.status = (tf!("An {name} gesendet", "Sent to {name}"), false);
                log::info!("An Slicer gesendet: {file:?} mit {exe:?}");
            }
            Err(e) => self.status = (tf!("{name} ließ sich nicht starten: {e}", "{name} could not be started: {e}"), true),
        }
    }

    /// The design as 3MF in the app's folder, to share from the Files app with the slicer app.
    pub(super) fn print_file(&mut self) {
        let name = self.file_name();
        let Some(path) = self.file_dialog().set_file_name(format!("{name}.3mf")).save_file() else { return };
        self.status = match self.session.execute("file.export", &json!({ "path": path.to_string_lossy(), "format": "3mf" })) {
            Ok(_) => (tf!("3MF gespeichert: {} – in der Dateien-App teilen", "3MF saved: {} – share it from the Files app", crate::platform::shown(&path)), false),
            Err(e) => (tf!("3MF nicht möglich: {}", "3MF not possible: {}", crate::messages::for_user(&e.to_string())), true),
        };
    }

    pub(super) fn file_name(&self) -> String {
        if self.session.path.is_none()
            && let Some(name) = &self.design_name
        {
            return name.clone();
        }
        self.session.path.as_deref().and_then(|p| std::path::Path::new(p).file_stem()).map_or(t!("Unbenannt", "Untitled").to_string(), |n| n.to_string_lossy().to_string())
    }
}

/// Designs left behind by a crash; empty ones are removed instead of offered.
pub(super) fn recoverable(dir: &std::path::Path) -> Vec<cad_engine::recovery::Entry> {
    let (empty, found): (Vec<_>, Vec<_>) = cad_engine::recovery::orphans(dir).into_iter().partition(|e| e.features == 0);
    for e in empty {
        let _ = cad_engine::recovery::remove(dir, &e.id);
    }
    found
}
