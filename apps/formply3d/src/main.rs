//! FormPly3D for the desktop: starts the app with the file it was given, if any.
#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]

fn main() -> eframe::Result<()> {
    formply3d::run(std::env::args().nth(1))
}
