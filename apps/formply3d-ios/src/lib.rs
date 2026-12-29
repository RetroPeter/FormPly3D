//! The iPad app's entry: Xcode's main.m calls `formply_main`, which runs FormPly3D and only
//! returns when the app ends (UIKit takes over the main thread inside).

unsafe extern "C" {
    /// main.m: shows the Files picker; the choice comes back through `formply_picked`.
    fn formply_pick_file();
    /// main.m: asks for a picture from Photos or Files; it comes back through `formply_picked`.
    fn formply_pick_picture();
    /// main.m: lets the user put a copy of the file at `path` somewhere with the Files picker;
    /// where it went comes back through `formply_exported`.
    fn formply_export_file(path: *const std::ffi::c_char);
    /// main.m: puts the picture at `path` into Photos; whether it went in comes back through
    /// `formply_photo_saved`.
    fn formply_save_photo(path: *const std::ffi::c_char);
}

fn pick_file() {
    // SAFETY: main.m's function takes no arguments and runs on the main thread, as the app does.
    unsafe { formply_pick_file() };
}

fn pick_picture() {
    // SAFETY: as for pick_file.
    unsafe { formply_pick_picture() };
}

fn export_file(path: &std::path::Path) {
    if let Ok(c) = std::ffi::CString::new(path.to_string_lossy().as_bytes()) {
        // SAFETY: `c` is a NUL-terminated string that outlives the call; main.m copies it.
        unsafe { formply_export_file(c.as_ptr()) };
    }
}

fn save_photo(path: &std::path::Path) {
    if let Ok(c) = std::ffi::CString::new(path.to_string_lossy().as_bytes()) {
        // SAFETY: as for export_file; main.m reads the picture before returning.
        unsafe { formply_save_photo(c.as_ptr()) };
    }
}

/// Runs the app. Called once, from main() on the main thread.
#[unsafe(no_mangle)]
pub extern "C" fn formply_main() {
    formply3d::platform::set_files_picker(formply3d::platform::FilesPicker { pick: pick_file, picture: pick_picture, export: export_file, photo: save_photo });
    if let Err(e) = formply3d::run(None) {
        log::error!("FormPly3D beendet: {e}");
    }
}

/// main.m: the on-screen keyboard now covers `height` points of the screen's bottom (0: down).
#[unsafe(no_mangle)]
pub extern "C" fn formply_keyboard(height: f64) {
    formply3d::platform::set_keyboard_height(height as f32);
}

/// main.m: the file chosen in the Files picker (a copy in the app's own storage), or null when
/// it was cancelled.
///
/// # Safety
/// `path` is null or a NUL-terminated string that stays valid during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn formply_picked(path: *const std::ffi::c_char) {
    let path = (!path.is_null()).then(|| unsafe { std::ffi::CStr::from_ptr(path) }.to_string_lossy().into_owned());
    formply3d::platform::deliver_pick(path);
}

/// main.m: the name under which an exported file was placed with the Files picker, or null
/// when it was not.
///
/// # Safety
/// `name` is null or a NUL-terminated string that stays valid during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn formply_exported(name: *const std::ffi::c_char) {
    let name = (!name.is_null()).then(|| unsafe { std::ffi::CStr::from_ptr(name) }.to_string_lossy().into_owned());
    formply3d::platform::deliver_exported(name);
}

/// main.m: whether a picture went into Photos.
#[unsafe(no_mangle)]
pub extern "C" fn formply_photo_saved(saved: bool) {
    formply3d::platform::deliver_photo(saved);
}

/// main.m: the system's look is dark (or light), told whenever the app comes to the front.
#[unsafe(no_mangle)]
pub extern "C" fn formply_dark(dark: bool) {
    formply3d::platform::set_system_dark(dark);
}
