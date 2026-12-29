//! FormPly3D – parametric 3D CAD for the desktop and the tablets on the same kernel. The app
//! itself; the desktop program (main.rs), the iPad app (apps/formply3d-ios) and the Android app
//! (apps/formply3d-android) only start it.

#[macro_use]
mod i18n;
mod app;
mod direct;
mod icons;
mod input_fix;
mod prefs;
mod sketch_pick;
mod messages;
mod slicer;
mod viewcube;
mod sync_ui;
mod style;
mod viewport;
mod ref_images;
mod startup;
pub mod platform;

/// The activity the Android app runs in, as the Android entry receives it.
#[cfg(target_os = "android")]
pub use winit::platform::android::activity::AndroidApp;

fn icon() -> Option<egui::IconData> {
    let png = include_bytes!("../../../branding/logo/formply3d-icon-512.png");
    eframe::icon_data::from_png_bytes(png).ok()
}

/// Log lines go to stderr and to "formply.log" in the app's folder: a Windows app has no
/// console, and the file is what a bug report can include. The file starts fresh each launch.
fn init_log() {
    struct Tee(Option<std::fs::File>);
    impl std::io::Write for Tee {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            let _ = std::io::stderr().write_all(buf);
            if let Some(f) = self.0.as_mut() {
                let _ = f.write_all(buf);
            }
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            if let Some(f) = self.0.as_mut() {
                let _ = f.flush();
            }
            Ok(())
        }
    }
    let file = prefs::app_dir().and_then(|d| {
        std::fs::create_dir_all(&d).ok()?;
        std::fs::File::create(d.join("formply.log")).ok()
    });
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn,formply3d=info"))
        .target(env_logger::Target::Pipe(Box::new(Tee(file))))
        .init();
    log::info!("FormPly3D {} startet", env!("CARGO_PKG_VERSION"));
}

/// Starts the app; `open` is a design or model to open (the desktop's first argument).
pub fn run(open: Option<String>) -> eframe::Result<()> {
    init_log();
    run_with(open, options())
}

/// Starts the Android app in the activity `app` (its log goes to logcat, set up by the entry).
#[cfg(target_os = "android")]
pub fn run_android(app: AndroidApp) -> eframe::Result<()> {
    // the event loop runs until Android ends the app (a second one could not be made in the same
    // process: returning would leave the next start blank)
    run_with(None, eframe::NativeOptions { android_app: Some(app), run_and_return: false, ..options() })
}

fn run_with(open: Option<String>, options: eframe::NativeOptions) -> eframe::Result<()> {
    startup::begin();
    eframe::run_native("FormPly3D", options, Box::new(move |cc| Ok(Box::new(app::FormPlyApp::new(cc, open)))))
}

fn options() -> eframe::NativeOptions {
    let mut viewport = egui::ViewportBuilder::default().with_title("FormPly3D").with_inner_size([1400.0, 880.0]).with_min_inner_size([900.0, 600.0]);
    if let Some(icon) = icon() {
        viewport = viewport.with_icon(icon);
    }
    let mut wgpu_options = egui_wgpu::WgpuConfiguration::default();
    let backend = prefs::Prefs::load().backend;
    if let egui_wgpu::WgpuSetup::CreateNew(setup) = &mut wgpu_options.wgpu_setup
        && std::env::var_os("WGPU_BACKEND").is_none()
    {
        // "auto" keeps wgpu's own choice; DirectX 12 can run smoother than Vulkan on laptops
        // whose picture goes through the built-in graphics (NVIDIA Optimus and the like)
        match backend.as_str() {
            "dx12" if cfg!(target_os = "windows") => setup.instance_descriptor.backends = wgpu::Backends::DX12,
            "vulkan" => setup.instance_descriptor.backends = wgpu::Backends::VULKAN,
            _ => {}
        }
    }
    eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Wgpu,
        wgpu_options,
        // The scene is drawn offscreen with its own depth and MSAA, then composited.
        depth_buffer: 0,
        stencil_buffer: 0,
        multisampling: 1,
        ..Default::default()
    }
}
