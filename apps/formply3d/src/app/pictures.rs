//! Pictures of the design for other people: the view as a PNG (for a print portal or a
//! message), and a drawing sheet as a PDF (views, the model's sizes, a title block).

use super::*;

/// The frame, once the window hands it over.
type Shot = std::sync::Arc<std::sync::Mutex<Option<std::sync::Arc<egui::ColorImage>>>>;

/// A picture of the view being taken: where it goes, whether the window was asked yet, and the
/// frame once it came.
#[derive(Clone, Debug)]
pub(super) struct Picture {
    pub path: std::path::PathBuf,
    pub asked: bool,
    /// Once written, put into Photos (a tablet's gallery) rather than kept at `path`.
    to_photos: bool,
    shot: Shot,
}

impl Picture {
    /// A picture to be taken of the view as it is, into `path`.
    pub fn to(path: std::path::PathBuf) -> Self {
        Picture { path, asked: false, to_photos: false, shot: Shot::default() }
    }
}

impl FormPlyApp {
    /// Bild speichern: asks where (a tablet puts it into Photos), then takes the view on the
    /// next frames without the panels.
    pub(super) fn save_picture(&mut self, ctx: &egui::Context) {
        let name = format!("{}.png", self.file_name());
        let to_photos = crate::platform::has_photos();
        let path = if to_photos { Some(std::env::temp_dir().join(name)) } else { self.file_dialog().add_filter("PNG", &["png"]).set_file_name(name).save_file() };
        let Some(path) = path else { return };
        self.context = None;
        self.picture = Some(Picture { path, asked: false, to_photos, shot: Shot::default() });
        ctx.request_repaint();
    }

    /// While a picture is taken: asks the window for its frame, and writes it once it comes.
    /// True while the frame is taken (nothing else is to be drawn over the view).
    pub(super) fn picture_frame(&mut self, ctx: &egui::Context) -> bool {
        let Some(pic) = self.picture.clone() else { return false };
        let shot = pic.shot.lock().ok().and_then(|mut s| s.take());
        if let Some(image) = shot {
            self.picture = None;
            self.view.bare = false;
            let rect = self.view.rect;
            let ppp = ctx.pixels_per_point();
            self.status = match write_png(&pic.path, &image, rect, ppp) {
                // the answer comes with take_photo
                Ok(()) if pic.to_photos => {
                    crate::platform::save_photo(&pic.path);
                    (t!("Bild wird in Fotos gespeichert …", "Saving the picture to Photos …").into(), false)
                }
                Ok(()) => (tf!("Bild gespeichert: {}", "Picture saved: {}", crate::platform::shown(&pic.path)), false),
                Err(e) => (tf!("Bild nicht gespeichert: {e}", "Picture not saved: {e}"), true),
            };
            ctx.request_repaint();
            return false;
        }
        if !pic.asked {
            // the window hands over the next frame it draws (this one again, bare)
            let into = pic.shot.clone();
            let wake = ctx.clone();
            ctx.request_screenshot(move |image| {
                if let Ok(mut s) = into.lock() {
                    *s = Some(image);
                }
                wake.request_repaint();
            });
            if let Some(p) = self.picture.as_mut() {
                p.asked = true;
            }
        }
        ctx.request_repaint();
        true
    }

    /// Zeichnung als PDF: a sheet with the standard views, the sizes the model was made with and
    /// a note of its outer size, made on a copy of the design (the design itself is unchanged),
    /// then opened in the PDF viewer.
    pub(super) fn save_drawing(&mut self) {
        let name = self.file_name();
        let Some(path) = self.file_dialog().add_filter("PDF", &["pdf"]).set_file_name(tf!("{name} Zeichnung.pdf", "{name} drawing.pdf")).save_file() else { return };
        match self.make_drawing(&name, &path) {
            Ok(dims) => {
                self.status = (tf!("Zeichnung gespeichert ({dims} Maße): {}", "Drawing saved ({dims} sizes): {}", crate::platform::shown(&path)), false);
                if !crate::platform::MOBILE
                    && let Err(e) = crate::slicer::open(None, &path)
                {
                    log::warn!("PDF öffnen: {e}");
                }
            }
            Err(e) => self.status = (tf!("Zeichnung nicht möglich: {}", "Drawing not possible: {}", crate::messages::for_user(&e)), true),
        }
    }

    /// The drawing, written to `path`: how many sizes it shows.
    fn make_drawing(&mut self, name: &str, path: &std::path::Path) -> Result<usize, String> {
        let bounds = cad_engine::view::bounds(&self.session).map_err(|e| e.to_string())?;
        let size = [bounds.max.x - bounds.min.x, bounds.max.y - bounds.min.y, bounds.max.z - bounds.min.z];
        if size.iter().all(|v| *v <= 0.0) {
            return Err(t!("Es gibt noch keinen Körper zum Zeichnen", "There is no body to draw yet").into());
        }
        // a small part on A4, a larger one on A3 (four views of an 80 mm part crowd an A4 sheet) (the views are fitted to the sheet either way)
        let template = if size.iter().cloned().fold(0.0, f64::max) <= 50.0 { "iso-a4-part" } else { "iso-a3-part" };
        let mut d = self.session.scratch();
        let created = d.execute("drawing.create", &json!({ "template": template, "standard_views": true, "language": if crate::i18n::english() { "en" } else { "de" }, "name": name })).map_err(|e| e.to_string())?;
        let mut dims = 0;
        for v in created["sheets"][0]["views"].as_array().cloned().unwrap_or_default() {
            if let Ok(r) = d.execute("drawing.dimension.from_model", &json!({ "view": v["id"] })) {
                dims += r["added"].as_array().map_or(0, Vec::len);
            }
        }
        let sheet = created["sheets"][0]["id"].clone();
        let sheet_w = created["sheets"][0]["size_mm"][0].as_f64().unwrap_or(210.0);
        // the title block: its labels in German when the window is, the title and today's date
        // filled in (the built-in block's labels are English, its cells empty for a design)
        let mut block = created["sheets"][0]["title_block"].clone();
        if !crate::i18n::english()
            && let Some(cells) = block["cells"].as_array_mut()
        {
            for cell in cells {
                if let Some(de) = cell["label"]["text"].as_str().and_then(title_label_de) {
                    cell["label"]["text"] = json!(de);
                }
            }
        }
        let today = today();
        let _ = d.execute("drawing.sheet.set", &json!({ "sheet": sheet, "title_block": block, "title_block_overrides": { "title": name, "date_of_issue": today } }));
        let outer = format!("{} · {} {} × {} × {} mm", name, t!("Außenmaße", "Overall size"), fmt_mm_plain(size[0]), fmt_mm_plain(size[1]), fmt_mm_plain(size[2]));
        // above the title block, on the left
        let _ = d.execute("drawing.note.add", &json!({ "anchor": { "sheet": sheet }, "at": [sheet_w * 0.3, 90.0], "content": outer }));
        d.execute("drawing.export", &json!({ "format": "pdf", "path": path.to_string_lossy() })).map_err(|e| e.to_string())?;
        Ok(dims)
    }
}

/// The German label of a built-in title block cell.
fn title_label_de(en: &str) -> Option<&'static str> {
    Some(match en {
        "Title" => "Benennung",
        "Identification number" => "Sachnummer",
        "Created by" => "Erstellt von",
        "Approved by" => "Geprüft von",
        "Date of issue" => "Ausgabedatum",
        "Sheet" => "Blatt",
        "Material" => "Werkstoff",
        "Finish" => "Oberfläche",
        "Mass" => "Masse",
        "Legal owner" => "Eigentümer",
        "General tolerances" => "Allgemeintoleranzen",
        "Projection" => "Projektion",
        _ => return None,
    })
}

/// Today as the window writes dates: 23.11.2026 (German) or 2026-11-23 (English).
fn today() -> String {
    let days = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86_400) as i64;
    // civil date from days since 1970-01-01 (Howard Hinnant's algorithm)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    if crate::i18n::english() { format!("{year}-{month:02}-{day:02}") } else { format!("{day:02}.{month:02}.{year}") }
}

/// A length for a note: up to two decimals, no trailing zeros.
fn fmt_mm_plain(v: f64) -> String {
    let s = format!("{:.2}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if crate::i18n::english() { s.to_string() } else { s.replace('.', ",") }
}

/// The view's part of the window's frame as a PNG.
fn write_png(path: &std::path::Path, image: &egui::ColorImage, view: egui::Rect, ppp: f32) -> Result<(), String> {
    let [w, h] = image.resolution();
    // the view's rectangle in pixels, inside the frame
    let x0 = ((view.left() * ppp).round().max(0.0) as usize).min(w);
    let y0 = ((view.top() * ppp).round().max(0.0) as usize).min(h);
    let x1 = ((view.right() * ppp).round().max(0.0) as usize).clamp(x0, w);
    let y1 = ((view.bottom() * ppp).round().max(0.0) as usize).clamp(y0, h);
    let (cw, ch) = (x1 - x0, y1 - y0);
    if cw == 0 || ch == 0 {
        return Err(t!("leeres Bild", "empty picture").into());
    }
    let mut data = Vec::with_capacity(cw * ch * 4);
    for y in y0..y1 {
        for p in &image.pixels()[y * w + x0..y * w + x1] {
            let [r, g, b, a] = p.to_srgba_unmultiplied();
            data.extend_from_slice(&[r, g, b, a]);
        }
    }
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), cw as u32, ch as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(&data).map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())
}
