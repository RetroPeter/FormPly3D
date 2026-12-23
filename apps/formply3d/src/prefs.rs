//! App preferences kept between starts: recent designs, units, autosave. Stored as JSON next
//! to the sync settings, in the user's config folder under "FormPly3D".

use crate::i18n::Text;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// The app's own folder for settings and recovery data.
pub fn app_dir() -> Option<PathBuf> {
    crate::platform::config_dir()
}

/// Where unsaved designs are autosaved (and found again after a crash).
pub fn recovery_dir() -> Option<PathBuf> {
    // Local, not roaming, data on Windows: autosaves can be large and are per machine.
    let local = std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("FormPly 3D"));
    Some(local.or_else(app_dir)?.join("Wiederherstellung"))
}

/// Units the user can work in (the kernel's names and what the UI shows).
pub const UNITS: [(&str, Text); 5] = [("mm", Text::new("Millimeter (mm)", "Millimetres (mm)")), ("cm", Text::new("Zentimeter (cm)", "Centimetres (cm)")), ("m", Text::new("Meter (m)", "Metres (m)")), ("in", Text::new("Zoll (in)", "Inches (in)")), ("ft", Text::new("Fuß (ft)", "Feet (ft)"))];

/// Millimetres per unit.
pub fn mm_per(unit: &str) -> f64 {
    match unit {
        "cm" => 10.0,
        "m" => 1000.0,
        "in" => 25.4,
        "ft" => 304.8,
        _ => 1.0,
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub recent: Vec<String>,
    pub units: String,
    pub autosave: bool,
    /// Edge smoothing of the 3D view (samples per pixel: 4, or 1 for speed). Needs a restart.
    pub msaa: u32,
    /// Graphics interface: "auto", "dx12" (Windows) or "vulkan". Needs a restart.
    #[serde(default = "auto")]
    pub backend: String,
    /// The slicer last sent to: its program, "default" for the program Windows has for 3MF
    /// files, or empty.
    pub slicer: String,
    /// The 3D printer for Bauraum anzeigen (an id from the list, or "eigener"), and the size
    /// typed in for "eigener".
    pub printer: String,
    pub printer_size: [f64; 3],
    /// The window's language: "de" or "en".
    pub language: String,
    /// The guided first steps were done or skipped.
    pub tour_done: bool,
    /// What a finger does in the view (app/touch.rs): with confirmation by default on the iPad.
    pub finger: Finger,
    /// Sketch points snap to the grid's crossings, and to the points already drawn (the magnet).
    pub snap_grid: bool,
    pub snap_points: bool,
    /// The raster's step in mm: 1, 0.5 or 0.1 (in inches it stays 1/16").
    pub grid_mm: f64,
    /// The names beside the buttons of the side rails: on by default, off on small screens.
    pub rail_labels: bool,
    /// Druckprüfung: degrees from upright past which a downward face overhangs, and the thinnest
    /// wall (mm).
    pub print_overhang: f64,
    pub print_wall: f64,
    /// The Verlauf card was open when last left: it opens so at the next start.
    pub history_open: bool,
}

/// What a finger may do in the 3D view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Finger {
    /// Draws and picks like a mouse.
    #[default]
    Direct,
    /// Draws a sketch point only on a second tap (or Setzen).
    Confirm,
    /// Only turns, moves and zooms the view: drawing and picking are the Apple Pencil's.
    Pencil,
}

fn auto() -> String {
    "auto".into()
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs { recent: Vec::new(), units: "mm".into(), autosave: true, msaa: 4, backend: auto(), slicer: String::new(), printer: "kobra-s1".into(), printer_size: [250.0, 250.0, 250.0], language: "de".into(), tour_done: false, finger: if crate::platform::MOBILE { Finger::Confirm } else { Finger::Direct }, snap_grid: true, snap_points: true, grid_mm: 1.0, rail_labels: !crate::platform::MOBILE, print_overhang: 45.0, print_wall: 0.8, history_open: !crate::platform::MOBILE }
    }
}

impl Prefs {
    fn file() -> Option<PathBuf> {
        Some(app_dir()?.join("app.json"))
    }

    pub fn load() -> Prefs {
        let mut prefs: Prefs = Self::file().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        if crate::platform::MOBILE {
            let docs = crate::platform::documents_dir();
            for p in &mut prefs.recent {
                *p = moved_to(p, &docs);
            }
        }
        prefs
    }

    pub fn save(&self) {
        if let Some(p) = Self::file() {
            if let Some(d) = p.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            if let Ok(b) = serde_json::to_vec_pretty(self) {
                let _ = std::fs::write(p, b);
            }
        }
    }

    /// Puts `path` at the top of the recent list (at most 10, existing files only).
    pub fn add_recent(&mut self, path: &str) {
        self.recent.retain(|p| p != path && std::path::Path::new(p).exists());
        self.recent.insert(0, path.to_string());
        self.recent.truncate(10);
        self.save();
    }
}

/// `path` in the app's Documents folder as it is now: iPadOS moves it with every update.
fn moved_to(path: &str, docs: &std::path::Path) -> String {
    match path.split_once("/Documents/") {
        Some((_, rest)) => docs.join(rest).to_string_lossy().into_owned(),
        None => path.to_string(),
    }
}

#[cfg(not(test))]
static CURRENT_UNITS: std::sync::RwLock<&'static str> = std::sync::RwLock::new("mm");

/// The units typed values and shown lengths use (one of [`UNITS`]).
#[cfg(not(test))]
pub fn units() -> &'static str {
    CURRENT_UNITS.read().map(|u| *u).unwrap_or("mm")
}

#[cfg(not(test))]
pub fn set_units(u: &str) {
    let u = known_units(u);
    if let Ok(mut cur) = CURRENT_UNITS.write() {
        *cur = u;
    }
}

// Tests run side by side, each on its own thread: one that switches to inches must not change
// the lengths another one types.
#[cfg(test)]
thread_local! {
    static CURRENT_UNITS: std::cell::Cell<&'static str> = const { std::cell::Cell::new("mm") };
}

#[cfg(test)]
pub fn units() -> &'static str {
    CURRENT_UNITS.with(std::cell::Cell::get)
}

#[cfg(test)]
pub fn set_units(u: &str) {
    CURRENT_UNITS.with(|c| c.set(known_units(u)));
}

/// One of [`UNITS`]; anything else is millimetres.
fn known_units(u: &str) -> &'static str {
    UNITS.iter().find(|(k, _)| *k == u).map_or("mm", |(k, _)| *k)
}

#[cfg(test)]
mod tests {
    #[test]
    fn recent_designs_follow_the_moved_documents_folder() {
        let docs = std::path::Path::new("/c/NEU/Documents");
        assert_eq!(super::moved_to("/c/ALT/Documents/Teile/Haken.formply", docs), "/c/NEU/Documents/Teile/Haken.formply");
        assert_eq!(super::moved_to("/woanders/Haken.formply", docs), "/woanders/Haken.formply");
    }
}
