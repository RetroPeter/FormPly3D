//! "An Slicer senden": finds the slicers installed on this computer and opens a 3MF of the
//! design in one of them.

use std::path::{Path, PathBuf};
use std::process::Command;

/// A slicer the app knows: its name, the folder names it installs into, and its program files.
struct Known {
    name: &'static str,
    folders: &'static [&'static str],
    exes: &'static [&'static str],
}

const KNOWN: &[Known] = &[
    Known { name: "Anycubic Slicer Next", folders: &["AnycubicSlicerNext", "Anycubic Slicer Next"], exes: &["AnycubicSlicerNext.exe", "AnycubicSlicer.exe"] },
    Known { name: "UltiMaker Cura", folders: &["UltiMaker Cura", "Ultimaker Cura", "Cura"], exes: &["UltiMaker-Cura.exe", "Ultimaker-Cura.exe", "Cura.exe"] },
    Known { name: "PrusaSlicer", folders: &["Prusa3D", "PrusaSlicer"], exes: &["prusa-slicer.exe"] },
    Known { name: "OrcaSlicer", folders: &["OrcaSlicer"], exes: &["orca-slicer.exe", "OrcaSlicer.exe"] },
    Known { name: "Bambu Studio", folders: &["Bambu Studio", "BambuStudio"], exes: &["bambu-studio.exe"] },
    Known { name: "Creality Print", folders: &["Creality Print", "CrealityPrint"], exes: &["CrealityPrint.exe", "Creality Print.exe"] },
];

/// A slicer found on this computer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slicer {
    pub name: String,
    pub exe: PathBuf,
}

/// The program `k` in `dir`, in it or one folder down (versioned folders such as
/// "UltiMaker Cura 5.8.1" or "Prusa3D\PrusaSlicer").
fn exe_in(dir: &Path, k: &Known) -> Option<PathBuf> {
    let direct = k.exes.iter().map(|e| dir.join(e)).find(|p| p.is_file());
    direct.or_else(|| {
        std::fs::read_dir(dir).ok()?.flatten().filter(|e| e.path().is_dir()).find_map(|e| k.exes.iter().map(|x| e.path().join(x)).find(|p| p.is_file()))
    })
}

/// The folders programs install into.
fn roots() -> Vec<PathBuf> {
    let mut r: Vec<PathBuf> = ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"].iter().filter_map(std::env::var_os).map(PathBuf::from).collect();
    if let Some(l) = std::env::var_os("LOCALAPPDATA") {
        r.push(PathBuf::from(l).join("Programs"));
    }
    r.sort();
    r.dedup();
    r
}

/// Install folders that Windows' uninstall list names for the known slicers (for installs
/// outside Program Files).
#[cfg(windows)]
fn registered_folders() -> Vec<PathBuf> {
    use std::os::windows::process::CommandExt;
    const NO_WINDOW: u32 = 0x0800_0000;
    let keys = [
        r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        r"HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        r"HKCU\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
    ];
    let mut out = Vec::new();
    for key in keys {
        let Ok(o) = Command::new("reg").args(["query", key, "/s", "/v", "InstallLocation"]).creation_flags(NO_WINDOW).output() else { continue };
        for line in String::from_utf8_lossy(&o.stdout).lines() {
            if let Some((_, v)) = line.split_once("REG_SZ") {
                let v = v.trim().trim_matches('"');
                if !v.is_empty() {
                    out.push(PathBuf::from(v));
                }
            }
        }
    }
    out
}

#[cfg(not(windows))]
fn registered_folders() -> Vec<PathBuf> {
    Vec::new()
}

/// Every known slicer installed here, each once.
pub fn find() -> Vec<Slicer> {
    let mut found: Vec<Slicer> = Vec::new();
    let mut add = |name: &str, exe: PathBuf| {
        if !found.iter().any(|s| s.exe == exe) {
            found.push(Slicer { name: name.to_string(), exe });
        }
    };
    for root in roots() {
        let Ok(entries) = std::fs::read_dir(&root) else { continue };
        let dirs: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
        for k in KNOWN {
            for d in &dirs {
                let n = d.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
                if k.folders.iter().any(|f| n.starts_with(&f.to_lowercase()))
                    && let Some(exe) = exe_in(d, k)
                {
                    add(k.name, exe);
                }
            }
        }
    }
    for d in registered_folders() {
        for k in KNOWN {
            if let Some(exe) = exe_in(&d, k) {
                add(k.name, exe);
            }
        }
    }
    found
}

/// A name for a program the user picked themselves.
pub fn name_of(exe: &Path) -> String {
    let stem = exe.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    KNOWN.iter().find(|k| k.exes.iter().any(|e| e.eq_ignore_ascii_case(&format!("{stem}.exe")))).map_or(stem, |k| k.name.to_string())
}

/// Where the file for the slicer goes: a folder of the app's own in the temp folder.
pub fn handoff_path(design: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("FormPly 3D");
    let _ = std::fs::create_dir_all(&dir);
    let safe: String = design.chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' { c } else { '_' }).collect();
    dir.join(format!("{}.3mf", if safe.trim().is_empty() { "Design" } else { safe.trim() }))
}

/// Opens `file` in `exe`, or with the program Windows has for 3MF files when `exe` is None.
pub fn open(exe: Option<&Path>, file: &Path) -> std::io::Result<()> {
    match exe {
        Some(exe) => Command::new(exe).arg(file).spawn().map(|_| ()),
        None => default_open(file),
    }
}

#[cfg(windows)]
fn default_open(file: &Path) -> std::io::Result<()> {
    // the Explorer, not "cmd /C start": cmd would read & ^ % in a file name as commands
    use std::os::windows::process::CommandExt;
    let p = file.to_string_lossy().replace('/', "\\");
    Command::new("explorer").raw_arg(format!("\"{p}\"")).spawn().map(|_| ())
}

#[cfg(target_os = "macos")]
fn default_open(file: &Path) -> std::io::Result<()> {
    Command::new("open").arg(file).spawn().map(|_| ())
}

#[cfg(not(any(windows, target_os = "macos")))]
fn default_open(file: &Path) -> std::io::Result<()> {
    Command::new("xdg-open").arg(file).spawn().map(|_| ())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_slicer_in_a_versioned_folder() {
        let root = std::env::temp_dir().join(format!("formply-slicer-{}", std::process::id()));
        let cura = root.join("UltiMaker Cura 5.8.1");
        std::fs::create_dir_all(&cura).unwrap();
        std::fs::write(cura.join("UltiMaker-Cura.exe"), b"").unwrap();
        let any = root.join("AnycubicSlicerNext");
        std::fs::create_dir_all(&any).unwrap();
        std::fs::write(any.join("AnycubicSlicerNext.exe"), b"").unwrap();
        let k = |n: &str| KNOWN.iter().find(|k| k.name == n).unwrap();
        assert_eq!(exe_in(&cura, k("UltiMaker Cura")), Some(cura.join("UltiMaker-Cura.exe")));
        assert_eq!(exe_in(&root, k("UltiMaker Cura")), Some(cura.join("UltiMaker-Cura.exe")));
        assert_eq!(exe_in(&any, k("Anycubic Slicer Next")), Some(any.join("AnycubicSlicerNext.exe")));
        assert_eq!(name_of(&any.join("AnycubicSlicerNext.exe")), "Anycubic Slicer Next");
        assert_eq!(handoff_path("Halter: v2").file_name().unwrap(), "Halter_ v2.3mf");
        std::fs::remove_dir_all(&root).ok();
    }
}
