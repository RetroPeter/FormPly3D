//! Windows: the app icon and version information inside FormPly3D.exe.

fn main() {
    println!("cargo:rerun-if-changed=../../branding/logo/formply3d.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    // cross-compiling from Linux/macOS: the MinGW resource compiler
    if !cfg!(windows) {
        res.set_windres_path("x86_64-w64-mingw32-windres");
        res.set_ar_path("x86_64-w64-mingw32-ar");
    }
    res.set_icon("../../branding/logo/formply3d.ico")
        .set("ProductName", "FormPly3D")
        .set("FileDescription", "FormPly3D – parametrische 3D-CAD-App")
        .set("CompanyName", "Peter Schäfer (Peter Klecks)")
        .set("LegalCopyright", "© 2026 Peter Schäfer (Peter Klecks), GNU AGPL v3 oder später")
        .set("OriginalFilename", "FormPly3D.exe");
    if let Err(e) = res.compile() {
        println!("cargo:warning=Windows-Ressourcen nicht eingebunden: {e}");
    }
}
