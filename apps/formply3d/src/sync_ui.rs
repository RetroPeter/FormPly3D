//! Sync in the app: the settings and the panel. Account, credential store and the background
//! worker that keeps the designs folder in step come from formply-sync (shared with the Vault).

use formply_sync::Scope;
use formply_sync::session::{Account, App, Job, PinOffer, Status, Worker, read_settings, write_settings};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub use formply_sync::session::Phase;

use crate::app::Btn;
use crate::icons::{self, Icon};
use crate::style;

/// What a button of the Sync window does: sign out, pause, or the window's main action (sync
/// now, join, unlock).
#[derive(Clone, Copy)]
enum Press {
    SignOut,
    Pause,
    Go,
}

const APP: App = App { name: "FormPly3D", channel: formply_sync::DESIGN, scope: Scope::Designs, needs_channels: false };

/// What is kept between starts (never the password or the sync passphrase).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Settings {
    #[serde(flatten)]
    pub account: Account,
    pub folder: String,
}

fn config_file() -> Option<PathBuf> {
    Some(crate::platform::config_dir()?.join("sync.json"))
}

/// The designs folder by default: Documents/FormPly3D (on the iPad: the app's Documents).
pub fn default_folder() -> String {
    crate::platform::documents_dir().to_string_lossy().to_string()
}

impl Settings {
    pub fn load() -> Settings {
        let mut s: Settings = config_file().and_then(|p| read_settings(&p)).unwrap_or_default();
        // a tablet has the one folder, and iPadOS moves it with every update of the app
        if s.folder.is_empty() || crate::platform::MOBILE {
            s.folder = default_folder();
        }
        if s.account.device.is_empty() {
            s.account.device = crate::platform::device_name();
        }
        s.account.load_token(APP);
        s
    }

    pub fn save(&self) {
        if let Some(p) = config_file() {
            let _ = write_settings(&p, &Settings { account: self.account.for_disk(APP), folder: self.folder.clone() });
        }
    }
}

pub struct SyncPanel {
    pub settings: Settings,
    password: String,
    passphrase: String,
    pub status: Arc<Mutex<Status>>,
    worker: Option<Worker>,
    /// Looks who answers at the address, before the form asks for the account.
    look: Option<Worker>,
    /// The passphrase could be kept in the credential store.
    vault_ok: bool,
}

impl SyncPanel {
    pub fn new() -> SyncPanel {
        SyncPanel {
            settings: Settings::load(),
            password: String::new(),
            passphrase: String::new(),
            status: Arc::new(Mutex::new(Status::new(t!("Nicht verbunden", "Not connected")))),
            worker: None,
            look: None,
            vault_ok: false,
        }
    }

    /// Resumes sync at start when this device is signed in and its passphrase was kept.
    pub fn resume(&mut self) {
        if self.settings.account.token.is_none() || !self.settings.account.remember {
            return;
        }
        if let Some(p) = self.settings.account.kept_passphrase() {
            self.passphrase = p;
            self.start(false);
        }
    }

    pub fn phase(&self) -> Phase {
        self.status.lock().map(|s| s.phase).unwrap_or(Phase::Error)
    }

    /// Sync is set up and its worker still runs (a failed sign-in ends it).
    pub fn running(&self) -> bool {
        self.worker.as_ref().is_some_and(Worker::running)
    }

    /// The designs folder while sync runs.
    pub fn folder(&self) -> Option<PathBuf> {
        self.running().then(|| PathBuf::from(&self.settings.folder))
    }

    /// Asks for a sync run now (after saving, say).
    pub fn sync_now(&self) {
        if let Some(w) = &self.worker {
            w.sync_now();
        }
    }

    /// Takes "the folder changed" (and stores the found address, a new token and salt) once.
    pub fn take_changed(&mut self) -> bool {
        let (changed, server, token, salt) = match self.status.lock() {
            Ok(mut s) => (std::mem::take(&mut s.changed), s.server.take(), s.token.take(), s.salt.take()),
            Err(_) => (false, None, None, None),
        };
        if let Some(server) = server {
            self.settings.account.found_at(server);
            self.settings.save();
        }
        if let Some(t) = token {
            self.settings.account.token = Some(t);
            self.password.clear(); // signed in: the token replaces it
            self.settings.save();
        }
        if let Some(salt) = salt.filter(|s| *s != self.settings.account.salt) {
            self.settings.account.salt = salt;
            self.settings.save();
        }
        changed
    }

    /// `asked`: the user started it (a missing folder is then made).
    fn start(&mut self, asked: bool) {
        self.vault_ok = self.settings.account.keep_passphrase(&self.passphrase);
        let job = Job {
            app: APP,
            account: self.settings.account.clone(),
            // kept in the form until the sign-in worked, so a trusted certificate can follow
            password: self.password.clone(),
            passphrase: self.passphrase.clone(),
            folder: Some(PathBuf::from(&self.settings.folder)),
            create_folder: asked,
        };
        self.worker = None; // the old one stops
        self.worker = Some(Worker::start(job, self.status.clone(), crate::i18n::english));
        self.settings.save();
    }

    fn set(&self, phase: Phase, msg: &str) {
        if let Ok(mut s) = self.status.lock() {
            s.set(phase, msg);
        }
    }

    /// The next step of the form: look at the address, or sign in and sync.
    fn go(&mut self) {
        if !self.asks_address() {
            return self.start(true);
        }
        let a = &self.settings.account;
        self.look = Some(Worker::look(APP, &a.server, &a.pin, self.status.clone(), crate::i18n::english));
    }

    /// Somebody works in the background: the window has to be drawn again for the result.
    pub fn busy(&self) -> bool {
        self.running() || self.looking()
    }

    fn looking(&self) -> bool {
        self.look.as_ref().is_some_and(Worker::running)
    }

    fn asks_address(&self) -> bool {
        let signed_in = self.settings.account.token.is_some();
        self.status.lock().is_ok_and(|s| s.asks_address(signed_in))
    }

    /// The rows for the server and its fingerprint: locked while a sign-in belongs to them.
    fn address_rows(&mut self, ui: &mut egui::Ui) {
        let account = &mut self.settings.account;
        let open = account.token.is_none() || self.status.lock().is_ok_and(|s| s.foreign);
        ui.label("Server");
        let server = ui.add_enabled(open, egui::TextEdit::singleline(&mut account.server).hint_text("nas.local:9090").desired_width(260.0));
        ui.end_row();
        ui.label(t!("Fingerabdruck", "Fingerprint"));
        let pin = ui.add_enabled(open, egui::TextEdit::singleline(&mut account.pin).hint_text(t!("sha256:… (bei eigenem Zertifikat)", "sha256:… (for a self-signed certificate)")).desired_width(260.0));
        ui.end_row();
        if (server.changed() || pin.changed())
            && let Ok(mut s) = self.status.lock()
        {
            s.address_changed();
        }
    }

    /// The form's first step: only the address, until a FormPly3D Sync server answers there.
    fn address_form(&mut self, ui: &mut egui::Ui) {
        ui.add_enabled_ui(!self.looking(), |ui| {
            egui::Grid::new("sync-form").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| self.address_rows(ui));
            ui.add_space(6.0);
            let next = Btn::main(t!("Weiter", "Next"), !self.settings.account.server.trim().is_empty(), Press::Go);
            let sign_out = Btn::plain(t!("Abmelden", "Sign out"), Press::SignOut);
            let buttons: &[Btn<Press>] = if self.settings.account.token.is_some() { &[sign_out, next] } else { &[next] };
            match crate::app::centered_buttons(ui, buttons) {
                Some(Press::Go) => self.go(),
                Some(_) => self.sign_out(),
                None => {}
            }
        });
    }

    fn sign_out(&mut self) {
        self.worker = None;
        self.settings.account.sign_out(APP);
        self.passphrase.clear();
        self.settings.save();
        if let Ok(mut s) = self.status.lock() {
            s.address_changed();
        }
        self.set(Phase::Off, t!("Abgemeldet", "Signed out"));
    }

    /// The panel (a window over the view).
    /// The Sync window while `open`; its close button clears `open`.
    pub fn show(&mut self, ctx: &egui::Context, open: &mut bool) {
        if !*open {
            return;
        }
        egui::Window::new("Sync").open(open).collapsible(false).resizable(false).default_width(420.0).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.set_width(420.0);
            if self.worker.as_ref().is_some_and(|w| !w.running()) {
                self.worker = None; // ended (sign-in failed): show the form again
            }
            let (phase, message) = self.status.lock().map(|s| (s.phase, s.message.clone())).unwrap_or((Phase::Error, String::new()));
            ui.horizontal_top(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(12.0, 18.0), egui::Sense::hover());
                ui.painter().circle_filled(r.center(), 5.0, phase_color(phase));
                ui.add(egui::Label::new(egui::RichText::new(&message).strong()).wrap());
            });
            ui.add_space(4.0);
            let offer = self.status.lock().ok().and_then(|s| s.offer.clone());
            if let Some(offer) = offer.filter(|_| !self.running()) {
                self.pin_offer(ui, &offer);
                ui.separator();
            }
            if self.running() {
                style::dim(ui, format!("{} @ {}", self.settings.account.user, self.settings.account.server));
                style::dim(ui, tf!("Ordner: {}", "Folder: {}", if crate::platform::MOBILE { crate::platform::folder_shown() } else { &self.settings.folder }));
                let (old_server, design_bytes) = self.status.lock().map(|s| (s.old_server, s.usage.as_ref().map(|u| u.channel_or_total()))).unwrap_or_default();
                if let Some(b) = design_bytes {
                    style::dim(ui, tf!("Designs: {}", "Designs: {}", megabytes(b)));
                }
                if old_server {
                    ui.label(egui::RichText::new(t!("Für FormPly3D Vault bitte FormPly3D Sync auf Version 1.0 oder neuer aktualisieren.", "For FormPly3D Vault please update FormPly3D Sync to version 1.0 or later.")).size(11.5).color(style::pal().text_dim));
                }
                if self.settings.account.remember && !self.vault_ok {
                    ui.label(egui::RichText::new(t!("Hinweis: Die Passphrase konnte nicht im Schlüsselbund gespeichert werden. Nach einem Neustart fragt die App erneut.", "Note: the passphrase could not be stored in the keychain. After a restart the app asks again.")).size(11.5).color(style::pal().text_dim));
                }
                ui.add_space(4.0);
                ui.separator();
                ui.add_space(4.0);
                match crate::app::centered_buttons(ui, &[Btn::plain(t!("Abmelden", "Sign out"), Press::SignOut), Btn::plain(t!("Pausieren", "Pause"), Press::Pause), Btn::main(t!("Jetzt abgleichen", "Sync now"), true, Press::Go)]) {
                    Some(Press::SignOut) => self.sign_out(),
                    Some(Press::Pause) => {
                        self.worker = None;
                        self.set(Phase::Off, t!("Pausiert", "Paused"));
                    }
                    Some(Press::Go) => self.sync_now(),
                    None => {}
                }
                if let Some((gone, tracked)) = self.status.lock().ok().and_then(|s| s.mass_delete) {
                    ui.separator();
                    self.mass_delete(ui, gone, tracked);
                }
                ui.separator();
                egui::ScrollArea::vertical().max_height(200.0).stick_to_bottom(true).show(ui, |ui| {
                    if let Ok(s) = self.status.lock() {
                        for l in &s.log {
                            ui.label(egui::RichText::new(l).size(12.0));
                        }
                    }
                });
                return;
            }
            if self.asks_address() {
                return self.address_form(ui);
            }
            let signed_in = self.settings.account.token.is_some();
            egui::Grid::new("sync-form").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
                self.address_rows(ui);
                ui.label(t!("Benutzer", "User"));
                ui.add_enabled(!signed_in, egui::TextEdit::singleline(&mut self.settings.account.user).desired_width(260.0));
                ui.end_row();
                if !signed_in {
                    ui.label(t!("Passwort", "Password"));
                    ui.add(egui::TextEdit::singleline(&mut self.password).password(true).desired_width(260.0));
                    ui.end_row();
                    ui.label(t!("Gerätename", "Device name"));
                    ui.add(egui::TextEdit::singleline(&mut self.settings.account.device).desired_width(260.0));
                    ui.end_row();
                }
                ui.label(t!("Sync-Passphrase", "Sync passphrase"));
                ui.add(egui::TextEdit::singleline(&mut self.passphrase).password(true).hint_text(t!("auf allen Geräten gleich", "the same on every device")).desired_width(260.0));
                ui.end_row();
                ui.label(t!("Ordner", "Folder"));
                if crate::platform::MOBILE {
                    // an app on the iPad may only keep its own folder in step: the one the Files
                    // app shows as "FormPly3D"
                    self.settings.folder = default_folder();
                    style::dim(ui, crate::platform::folder_shown());
                } else {
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut self.settings.folder).desired_width(200.0));
                        if ui.button("…").clicked()
                            && let Some(d) = crate::platform::FileDialog::new().pick_folder()
                        {
                            self.settings.folder = d.to_string_lossy().to_string();
                        }
                    });
                }
                ui.end_row();
            });
            ui.checkbox(&mut self.settings.account.remember, t!("Sync-Passphrase auf diesem Gerät sicher merken", "Remember the sync passphrase safely on this device"));
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(t!(
                    "Abgeglichen werden nur Dateien, die FormPly3D öffnet: Designs, 3D-Modelle (STEP, IGES, STL, 3MF, OBJ, glTF) und DXF. Bilder, PDFs und Archive im Ordner bleiben auf diesem Gerät.\n\nDie Designs werden auf diesem Gerät verschlüsselt. Ohne die Sync-Passphrase kann sie niemand lesen, auch nicht der Server. Bewahre sie gut auf.",
                    "Only files FormPly3D opens are synced: designs, 3D models (STEP, IGES, STL, 3MF, OBJ, glTF) and DXF. Pictures, PDFs and archives in the folder stay on this device.\n\nDesigns are encrypted on this device. Without the sync passphrase nobody can read them, not even the server. Keep it safe."
                ))
                    .size(11.5)
                    .color(style::pal().text_dim),
            );
            ui.add_space(6.0);
            {
                let ready = !self.settings.account.server.trim().is_empty() && !self.settings.account.user.trim().is_empty() && !self.passphrase.is_empty() && (signed_in || !self.password.is_empty());
                let label = if signed_in { t!("Entsperren und abgleichen", "Unlock and sync") } else { t!("Verbinden", "Join") };
                let buttons: &[Btn<Press>] = if signed_in { &[Btn::plain(t!("Abmelden", "Sign out"), Press::SignOut), Btn::main(label, ready, Press::Go)] } else { &[Btn::main(label, ready, Press::Go)] };
                match crate::app::centered_buttons(ui, buttons) {
                    Some(Press::Go) => self.start(true),
                    Some(_) => self.sign_out(),
                    None => {}
                }
            }
        });
    }

    /// Shows the fingerprint of an untrusted certificate and lets the user trust it.
    fn pin_offer(&mut self, ui: &mut egui::Ui, offer: &PinOffer) {
        egui::Frame::NONE.fill(style::pal().accent_soft).corner_radius(8.0).inner_margin(10.0).show(ui, |ui| {
            let title = if offer.changed { t!("Der Server zeigt ein anderes Zertifikat", "The server shows a different certificate") } else { t!("Diesem Server noch nicht vertraut", "This server is not trusted yet") };
            ui.label(egui::RichText::new(title).strong());
            ui.add_space(4.0);
            let text = if offer.changed {
                t!(
                    "Das kommt vor, wenn das Zertifikat auf dem Server neu erstellt wurde. Es kann aber auch heißen, dass sich jemand dazwischen geschaltet hat. Vergleiche den Fingerabdruck mit der Statusseite des Servers (Übersicht, Karte „In der App verbinden“):",
                    "This happens when the certificate on the server was created anew. It can also mean that someone sits in between. Compare the fingerprint with the server's status page (Overview, card “Connect the app”):"
                )
            } else {
                t!(
                    "Der Server nutzt ein eigenes Zertifikat. Vergleiche diesen Fingerabdruck mit der Statusseite des Servers (Übersicht, Karte „In der App verbinden“):",
                    "The server uses its own certificate. Compare this fingerprint with the server's status page (Overview, card “Connect the app”):"
                )
            };
            ui.label(egui::RichText::new(text).size(12.5));
            ui.add_space(4.0);
            ui.add(egui::Label::new(egui::RichText::new(offer.grouped()).monospace().size(12.0)).wrap());
            ui.add_space(6.0);
            match crate::app::centered_buttons(ui, &[Btn::plain(t!("Abbrechen", "Cancel"), false), Btn::main(t!("Stimmt überein: vertrauen und verbinden", "It matches: trust and connect"), true, true)]) {
                Some(false) => self.clear_offer(),
                Some(true) => {
                    self.settings.account.pin = offer.pin.clone();
                    self.clear_offer();
                    self.go();
                }
                None => {}
            }
        });
    }

    /// Most of the synced files are gone from the folder: delete them everywhere, or not.
    fn mass_delete(&mut self, ui: &mut egui::Ui, gone: usize, tracked: usize) {
        egui::Frame::NONE.fill(style::pal().accent_soft).corner_radius(8.0).inner_margin(10.0).show(ui, |ui| {
            ui.label(egui::RichText::new(tf!("{gone} von {tracked} Dateien fehlen im Ordner", "{gone} of {tracked} files are missing from the folder")).strong());
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(t!(
                    "Wurden sie mit Absicht gelöscht? Dann verschwinden sie auch auf dem Server und auf allen anderen Geräten. Sonst holt FormPly3D sie vom Server zurück.",
                    "Were they deleted on purpose? Then they also go from the server and every other device. Otherwise FormPly3D brings them back from the server."
                ))
                .size(12.5),
            );
            ui.add_space(6.0);
            let Some(w) = &self.worker else { return };
            match crate::app::centered_buttons(ui, &[Btn::plain(t!("Trotzdem löschen", "Delete anyway"), false), Btn::main(t!("Vom Server zurückholen", "Bring back from the server"), true, true)]) {
                // brought back, or deleted all the same
                Some(false) => w.delete_many(),
                Some(true) => w.restore_gone(),
                None => {}
            }
        });
    }

    fn clear_offer(&mut self) {
        if let Ok(mut s) = self.status.lock() {
            s.offer = None;
        }
    }

    /// The state in two words and its colour, for the start page.
    pub fn state(&self) -> (&'static str, egui::Color32) {
        let phase = self.phase();
        let text = match phase {
            _ if !self.running() => return (t!("Sync einrichten", "Set up sync"), style::pal().icon),
            Phase::Ok => t!("Synchronisiert", "Synced"),
            Phase::Error => t!("Sync-Fehler", "Sync error"),
            Phase::Off | Phase::Connecting | Phase::Syncing => t!("Gleicht ab …", "Syncing …"),
        };
        (text, phase_color(phase))
    }

    /// The cloud button for the top bar, with a dot for the state.
    /// The toolbar's cloud: its colour tells the sync's state; true when clicked.
    pub fn button(&mut self, ui: &mut egui::Ui, open: bool) -> bool {
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(36.0, 36.0), egui::Sense::click());
        if open {
            ui.painter().rect_filled(rect, 10.0, style::pal().accent_soft);
        } else if resp.hovered() {
            ui.painter().rect_filled(rect, 10.0, style::pal().panel_soft);
        }
        icons::paint(ui.painter(), rect.shrink(8.0), Icon::Cloud, if open { style::pal().accent } else { style::pal().icon });
        let phase = self.phase();
        if phase != Phase::Off {
            ui.painter().circle_filled(rect.right_bottom() - egui::vec2(9.0, 9.0), 4.0, phase_color(phase));
        }
        let msg = self.status.lock().map(|s| s.message.clone()).unwrap_or_default();
        resp.on_hover_text(tf!("Sync: {msg}", "Sync: {msg}")).clicked()
    }
}

fn phase_color(p: Phase) -> egui::Color32 {
    match p {
        Phase::Off => style::pal().line,
        Phase::Connecting | Phase::Syncing => egui::Color32::from_rgb(0xE0, 0x9A, 0x1F),
        Phase::Ok => style::pal().ok,
        Phase::Error => style::pal().accent,
    }
}

/// "12,3 MB" (at least 0,1 MB for anything stored).
fn megabytes(bytes: i64) -> String {
    let mb = bytes.max(0) as f64 / 1_000_000.0;
    let mb = if bytes > 0 { mb.max(0.1) } else { 0.0 };
    format!("{mb:.1} MB").replace('.', if crate::i18n::english() { "." } else { "," })
}
