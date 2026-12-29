//! What differs between the desktop and the tablets (iPad, Android): where files and settings
//! live, and how a file is chosen. On the desktop the system's file dialogs are used. A tablet
//! has none that an app can call this way, so there the app keeps its designs in its own
//! Documents folder and offers its own list to open from; the system's picker (Files on the
//! iPad, the document picker on Android) brings files in and takes exports out.
//!
//! The feature "mobile-preview" makes a desktop build behave like a tablet, to try it out.

use std::path::PathBuf;
use std::sync::Mutex;

/// The iPad or Android build, or a desktop build that behaves like them.
pub const MOBILE: bool = cfg!(any(target_os = "ios", target_os = "android", feature = "mobile-preview"));

/// A tablet's own build: no system file dialogs, the system's picker instead.
const TABLET: bool = cfg!(any(target_os = "ios", target_os = "android"));

/// How this device shows in the sync's device list.
pub fn device_name() -> String {
    if cfg!(target_os = "ios") {
        return "iPad".into();
    }
    if cfg!(target_os = "android") {
        return DEVICE.get().cloned().unwrap_or_else(|| "Android".into());
    }
    if MOBILE {
        return "iPad".into();
    }
    formply_sync::session::computer_name()
}

/// Android: the device's model, as the system names it (set by the Android entry).
static DEVICE: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Android: where the sync keeps its secrets (the app's private storage).
#[cfg(target_os = "android")]
pub use formply_sync::session::keep_secrets_in;

/// Called once by the Android entry with the device's model.
pub fn set_device_name(name: String) {
    let _ = DEVICE.set(name);
}

/// The height of the iPad's on-screen keyboard (UIKit points), as main.m hears it from the
/// system; 0 while it is down.
static KEYBOARD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Called from the iPad's main.m whenever the keyboard moves.
pub fn set_keyboard_height(points: f32) {
    KEYBOARD.store(points.max(0.0).to_bits(), std::sync::atomic::Ordering::Relaxed);
}

/// The system's look on Android and the iPad, where the window library does not tell it:
/// 0 not heard yet, 1 light, 2 dark.
static SYSTEM_LOOK: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Called from MainActivity and the iPad's main.m with the system's look, at the start and
/// whenever it changes.
pub fn set_system_dark(dark: bool) {
    SYSTEM_LOOK.store(if dark { 2 } else { 1 }, std::sync::atomic::Ordering::Relaxed);
    wake();
}

/// The system's look as the tablet told it, if it did.
pub fn system_theme() -> Option<egui::Theme> {
    match SYSTEM_LOOK.load(std::sync::atomic::Ordering::Relaxed) {
        1 => Some(egui::Theme::Light),
        2 => Some(egui::Theme::Dark),
        _ => None,
    }
}

/// Called from MainActivity: the milliseconds from the start of the process to the activity,
/// for the start's times (startup.rs).
pub fn set_launch_ms(ms: u64) {
    crate::startup::before(ms);
}

/// Android: brings the on-screen keyboard up or down (the system does not, for this activity).
static KEYBOARD_SWITCH: std::sync::OnceLock<fn(bool)> = std::sync::OnceLock::new();
/// Whether the keyboard was last asked up.
static KEYBOARD_ASKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Called once by the Android entry.
pub fn set_keyboard_switch(switch: fn(bool)) {
    let _ = KEYBOARD_SWITCH.set(switch);
}

/// Once a frame: the keyboard follows whether a text field wants typing.
pub fn want_keyboard(typing: bool) {
    if let Some(switch) = KEYBOARD_SWITCH.get()
        && KEYBOARD_ASKED.swap(typing, std::sync::atomic::Ordering::Relaxed) != typing
    {
        switch(typing);
    }
}

/// A keyboard to type shortcuts on: a computer's, or a tablet's own once one of its keys was
/// pressed while the on-screen keyboard was down.
static KEYS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(!MOBILE);

/// Whether shortcuts (F1, Strg+Z …) can be typed here: their hints are left out otherwise.
pub fn has_keyboard() -> bool {
    KEYS.load(std::sync::atomic::Ordering::Relaxed)
}

/// Notes a key pressed on a tablet's own keyboard (not the one on screen).
pub fn note_keys(raw: &egui::RawInput) {
    if keyboard_height(false) == 0.0 && raw.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, .. })) {
        KEYS.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// How much of the screen's bottom the on-screen keyboard covers, in UIKit points. The preview
/// pretends one is up while a field wants typing.
pub fn keyboard_height(typing: bool) -> f32 {
    if cfg!(all(feature = "mobile-preview", not(any(target_os = "ios", target_os = "android")))) {
        return if typing { 320.0 } else { 0.0 };
    }
    f32::from_bits(KEYBOARD.load(std::sync::atomic::Ordering::Relaxed))
}

/// Key names as the keyboard shows them: on the Mac and the iPad (whose shortcuts take ⌘ as
/// well) ⌘ and ⇧ for Strg/Ctrl and Umschalt/Shift.
pub fn keys(text: &str) -> std::borrow::Cow<'_, str> {
    if cfg!(any(target_os = "macos", target_os = "ios")) && (text.contains("Strg") || text.contains("Ctrl") || text.contains("Umschalt+") || text.contains("Shift+")) {
        return text.replace("Strg+", "⌘").replace("Ctrl+", "⌘").replace("Umschalt+", "⇧").replace("Shift+", "⇧").into();
    }
    text.into()
}

/// The user's home folder (on a tablet: the app's own storage; the Android entry sets HOME).
fn home() -> PathBuf {
    std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}

/// Where designs are kept: the app's Documents folder on the iPad, "Documents/FormPly 3D" on the
/// desktop (the home folder itself when there is no Documents folder).
pub fn documents_dir() -> PathBuf {
    let docs = home().join("Documents");
    if TABLET {
        return docs;
    }
    if MOBILE {
        // the preview keeps its "iPad" files apart from the real ones
        return std::env::temp_dir().join("FormPly3D-iPad").join("Documents");
    }
    let base = if docs.is_dir() { docs } else { home() };
    base.join("FormPly 3D")
}

/// A kept path to a design as it is now: iPadOS moves the app's folder with every update of the
/// app, so a path kept before leads nowhere.
pub fn own_path(path: &str) -> String {
    moved_to(path, &documents_dir())
}

/// `path` under `docs` when it lies in the app's Documents folder of any install.
fn moved_to(path: &str, docs: &std::path::Path) -> String {
    let own = path.split_once("/Containers/Data/Application/").and_then(|(_, rest)| rest.split_once("/Documents/"));
    match own {
        Some((id, rest)) if !id.contains('/') => docs.join(rest).to_string_lossy().into_owned(),
        _ => path.to_string(),
    }
}

/// The designs folder of a tablet in the user's words: its real path says nothing.
pub fn folder_shown() -> &'static str {
    if cfg!(target_os = "android") {
        t!("Speicher der App", "The app's storage")
    } else {
        t!("Auf meinem iPad › FormPly3D (in der Dateien-App)", "On My iPad › FormPly3D (in the Files app)")
    }
}

/// The folder for settings, sync state and recovery data.
pub fn config_dir() -> Option<PathBuf> {
    if cfg!(target_os = "ios") {
        // the container's root is read-only; Library/Application Support is the app's own
        return Some(home().join("Library").join("Application Support").join("FormPly 3D"));
    }
    if cfg!(target_os = "macos") {
        return Some(home().join("Library").join("Application Support").join("FormPly 3D"));
    }
    if cfg!(target_os = "android") {
        return Some(home().join("FormPly 3D"));
    }
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("FormPly 3D"))
}

/// A saved file as the user finds it: on the iPad "Dateien › FormPly3D › Teil.stl", on the
/// desktop its path.
pub fn shown(path: &std::path::Path) -> String {
    // an export about to be placed with the system's picker: its name only
    if TABLET && path.starts_with(std::env::temp_dir()) {
        return path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    }
    if MOBILE {
        let rel = path.strip_prefix(documents_dir()).unwrap_or(path);
        // Android keeps the designs in the app's private storage: no folder to name
        if cfg!(target_os = "android") {
            return rel.display().to_string();
        }
        return format!("{} › FormPly3D › {}", crate::i18n::pick("Dateien", "Files"), rel.display());
    }
    path.display().to_string()
}

/// The extensions the app's own file list shows when it is asked to open one; set by
/// `FileDialog::pick_file` on the iPad, taken by the app's window that shows the list.
static OPEN_REQUEST: Mutex<Option<Vec<String>>> = Mutex::new(None);

/// The system's picker, as the app's tablet entry (`formply3d-ios` or `formply3d-android`, the
/// crates that may call into the system) hands it over: one to choose a file to open (the choice comes back
/// through [`deliver_pick`]), one to place a copy of a file (where it went comes back through
/// [`deliver_exported`]).
pub struct FilesPicker {
    pub pick: fn(),
    /// The same for a picture, from the photos or the files.
    pub picture: fn(),
    pub export: fn(&std::path::Path),
    /// Puts the picture at the path into Photos (the gallery); whether it went in comes back
    /// through [`deliver_photo`].
    pub photo: fn(&std::path::Path),
}

static FILES_PICKER: std::sync::OnceLock<FilesPicker> = std::sync::OnceLock::new();

/// Called once by the tablet entry before the app starts.
pub fn set_files_picker(picker: FilesPicker) {
    let _ = FILES_PICKER.set(picker);
}

/// A file written for export (iPad): handed to the Files picker at the next frame.
static EXPORT_PENDING: Mutex<Option<PathBuf>> = Mutex::new(None);
/// Where the Files picker put an exported file: Some(name) placed, Some(None) cancelled.
static EXPORTED: Mutex<Option<Option<String>>> = Mutex::new(None);

/// Offers the file at `path` (written already, or written in this frame) to be placed with
/// the Files picker. Only the iPad has one; elsewhere nothing happens.
pub fn offer_export(path: &std::path::Path) {
    if TABLET
        && let Ok(mut p) = EXPORT_PENDING.lock()
    {
        *p = Some(path.to_path_buf());
    }
}

/// Once a frame: shows the Files picker for a file written for export.
pub fn flush_export() {
    // (none when writing it failed: the app said so)
    // (kept until it is written: a picture is taken a few frames later)
    let Some(path) = EXPORT_PENDING.lock().ok().and_then(|mut p| p.take_if(|p| p.exists())) else { return };
    if let Some(picker) = FILES_PICKER.get() {
        (picker.export)(&path);
    }
}

/// From the iPad's main.m: the exported file was placed (its name) or not (None).
pub fn deliver_exported(name: Option<String>) {
    if let Ok(mut e) = EXPORTED.lock() {
        *e = Some(name);
    }
    wake();
}

/// Whether a picture went into Photos, from the tablet entry: Some(saved) once.
static PHOTO_SAVED: Mutex<Option<bool>> = Mutex::new(None);

/// Whether the tablet can put pictures into its Photos (gallery).
pub fn has_photos() -> bool {
    FILES_PICKER.get().is_some()
}

/// Puts the picture at `path` into Photos; the answer comes as [`take_photo`]'s.
pub fn save_photo(path: &std::path::Path) {
    if let Some(picker) = FILES_PICKER.get() {
        (picker.photo)(path);
    }
}

/// From the tablet entry: whether the picture went into Photos.
pub fn deliver_photo(saved: bool) {
    if let Ok(mut p) = PHOTO_SAVED.lock() {
        *p = Some(saved);
    }
    wake();
}

/// Whether the last picture went into Photos, once.
pub fn take_photo() -> Option<bool> {
    PHOTO_SAVED.lock().ok().and_then(|mut p| p.take())
}

/// How the last export's Files picker ended, once.
pub fn take_exported() -> Option<Option<String>> {
    EXPORTED.lock().ok().and_then(|mut e| e.take())
}

/// The file chosen in the iPad's Files picker, until the app takes it.
static PICKED: Mutex<Option<String>> = Mutex::new(None);
/// The window to wake when the Files picker answers (it answers between frames).
static WAKER: Mutex<Option<egui::Context>> = Mutex::new(None);

/// The app's window, to wake when the Files picker answers.
pub fn set_waker(ctx: &egui::Context) {
    if let Ok(mut w) = WAKER.lock()
        && w.is_none()
    {
        *w = Some(ctx.clone());
    }
}

/// Wakes the window: something arrived from the system between two frames.
fn wake() {
    if let Some(ctx) = WAKER.lock().ok().and_then(|w| w.clone()) {
        ctx.request_repaint();
    }
}

/// Asks the tablet's picker for a picture (its choice comes back as [`deliver_pick`]'s); false
/// where there is none (the computer's file dialog asks then).
pub fn pick_picture() -> bool {
    FILES_PICKER.get().map(|p| (p.picture)()).is_some()
}

/// From the iPad's main.m: the file chosen in the Files picker (None: cancelled).
pub fn deliver_pick(path: Option<String>) {
    if let (Some(p), Ok(mut slot)) = (path, PICKED.lock()) {
        *slot = Some(p);
    }
    wake();
}

/// The file chosen in the Files picker since the last call.
pub fn take_picked() -> Option<String> {
    PICKED.lock().ok().and_then(|mut p| p.take())
}

/// An open request waiting for the app's own file list (iPad), with the extensions to show.
pub fn take_open_request() -> Option<Vec<String>> {
    OPEN_REQUEST.lock().ok().and_then(|mut r| r.take())
}

/// A file or folder to choose, built like rfd's FileDialog (the calls the app makes of it).
/// On the desktop it is the system's dialog. On the iPad, picking a file asks the app to show
/// its own list (and returns nothing now), saving goes straight into the Documents folder, and
/// the folder is always that one.
#[derive(Clone, Debug, Default)]
pub struct FileDialog {
    filters: Vec<(String, Vec<String>)>,
    file_name: Option<String>,
    directory: Option<PathBuf>,
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    parent: Option<rfd::FileDialog>,
}

impl FileDialog {
    pub fn new() -> Self {
        Self::default()
    }

    /// The system's dialog to start from, set to open over the app's window (desktop).
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub fn over(parent: rfd::FileDialog) -> Self {
        FileDialog { parent: Some(parent), ..Self::default() }
    }

    pub fn add_filter(mut self, name: impl Into<String>, extensions: &[&str]) -> Self {
        self.filters.push((name.into(), extensions.iter().map(|e| e.to_string()).collect()));
        self
    }

    pub fn set_file_name(mut self, name: impl Into<String>) -> Self {
        self.file_name = Some(name.into());
        self
    }

    pub fn set_directory(mut self, dir: impl Into<PathBuf>) -> Self {
        self.directory = Some(dir.into());
        self
    }

    pub fn pick_file(self) -> Option<PathBuf> {
        #[cfg(any(target_os = "ios", target_os = "android"))]
        {
            // the Files picker; its choice comes later (take_picked)
            if let Some(picker) = FILES_PICKER.get() {
                (picker.pick)();
            }
            None
        }
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        {
            // the preview of the iPad: the app's own list of its folder
            if MOBILE {
                let exts = self.filters.iter().flat_map(|(_, e)| e.iter().cloned()).collect();
                if let Ok(mut r) = OPEN_REQUEST.lock() {
                    *r = Some(exts);
                }
                return None;
            }
            self.system().and_then(|d| d.pick_file())
        }
    }

    /// Where to save. On the iPad: the Documents folder under the suggested name; a design gets
    /// a free name ("Teil 2.formply") rather than replacing another, an export replaces the
    /// earlier one of the same name.
    pub fn save_file(self) -> Option<PathBuf> {
        // the iPad: anything but a design is written to a scratch folder and then placed with
        // the Files picker (offer_export)
        if TABLET {
            let name = self.file_name.clone().unwrap_or_else(|| "Export".into());
            if !name.to_lowercase().ends_with(".formply") {
                let dir = std::env::temp_dir().join("Export");
                let _ = std::fs::remove_dir_all(&dir);
                std::fs::create_dir_all(&dir).ok()?;
                let path = dir.join(&name);
                offer_export(&path);
                return Some(path);
            }
        }
        if MOBILE {
            let dir = documents_dir();
            let _ = std::fs::create_dir_all(&dir);
            let name = self.file_name.unwrap_or_else(|| "Design".into());
            let path = dir.join(&name);
            if !name.to_lowercase().ends_with(".formply") || !path.exists() {
                return Some(path);
            }
            let stem = name.trim_end_matches(".formply");
            return (2..1000).map(|n| dir.join(format!("{stem} {n}.formply"))).find(|p| !p.exists());
        }
        self.system().and_then(|d| d.save_file())
    }

    pub fn pick_folder(self) -> Option<PathBuf> {
        if MOBILE {
            return Some(documents_dir());
        }
        self.system().and_then(|d| d.pick_folder())
    }

    /// The system's dialog with everything set so far.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    fn system(self) -> Option<rfd::FileDialog> {
        let mut d = self.parent.unwrap_or_default();
        for (name, exts) in &self.filters {
            d = d.add_filter(name, exts);
        }
        if let Some(n) = self.file_name {
            d = d.set_file_name(n);
        }
        if let Some(dir) = self.directory {
            d = d.set_directory(dir);
        }
        Some(d)
    }

    #[cfg(any(target_os = "ios", target_os = "android"))]
    fn system(self) -> Option<NoDialog> {
        None
    }
}

/// The iPad has no system dialog to fall back to.
#[cfg(any(target_os = "ios", target_os = "android"))]
struct NoDialog;

#[cfg(any(target_os = "ios", target_os = "android"))]
impl NoDialog {
    fn save_file(self) -> Option<PathBuf> {
        None
    }
    fn pick_folder(self) -> Option<PathBuf> {
        None
    }
}

/// The files in `dir` (and its folders) with one of `exts`, newest first, as paths.
pub fn list_files(dir: &std::path::Path, exts: &[String]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else { continue };
        for e in entries.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue; // the sync's own folder and hidden files
            }
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| exts.iter().any(|e| e.eq_ignore_ascii_case(&x.to_string_lossy()))) {
                out.push(p);
            }
        }
    }
    out.sort_by_key(|p| std::cmp::Reverse(std::fs::metadata(p).and_then(|m| m.modified()).ok()));
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn kept_paths_follow_the_moved_documents_folder() {
        let docs = std::path::Path::new("/private/var/mobile/Containers/Data/Application/NEU/Documents");
        let moved = |p: &str| super::moved_to(p, docs);
        // compared as paths: Windows, which runs this test too, joins with a backslash
        let kept = moved("/private/var/mobile/Containers/Data/Application/ALT/Documents/Teile/Documents/Haken.formply");
        assert_eq!(std::path::Path::new(&kept), docs.join("Teile/Documents/Haken.formply"));
        // everything outside the app's own folder stays: iCloud, temporary copies, a computer
        for other in ["/private/var/mobile/Library/Mobile Documents/com~apple~CloudDocs/Documents/Haken.formply", "/private/var/mobile/Containers/Data/Application/ALT/tmp/Documents/Haken.formply", "/Users/peter/Documents/Haken.formply"] {
            assert_eq!(moved(other), other);
        }
    }
}

#[cfg(test)]
mod look_tests {
    #[test]
    fn the_tablets_look_is_known_once_told() {
        // nothing else in the tests tells a look: unknown until the entry does
        assert_eq!(super::system_theme(), None);
        super::set_system_dark(true);
        assert_eq!(super::system_theme(), Some(egui::Theme::Dark));
        super::set_system_dark(false);
        assert_eq!(super::system_theme(), Some(egui::Theme::Light));
    }
}
