//! Projekte: the page in place of the view at the start and behind the title's folder: the
//! designs opened last (on the iPad those in the app's own folder, which sync keeps in step), a
//! card for a new design, and the templates to start from.

use std::path::PathBuf;

use super::*;

/// A design's picture as a texture, or none (an older design has none), per file and its time.
type Pictures = std::collections::HashMap<PathBuf, (std::time::SystemTime, Option<egui::TextureHandle>)>;

/// The width of the page's side bar.
const SIDEBAR: f32 = 250.0;

/// The designs to show with their times: on the iPad the ones in its folder, newest first;
/// elsewhere the ones opened last that still exist, in that order.
fn designs(recent: &[String]) -> Vec<(PathBuf, std::time::SystemTime)> {
    let files = if crate::platform::MOBILE { crate::platform::list_files(&crate::platform::documents_dir(), &["formply".to_string()]) } else { recent.iter().map(PathBuf::from).collect() };
    let mut out: Vec<_> = files.into_iter().filter_map(|p| Some((p.clone(), std::fs::metadata(&p).ok()?.modified().ok()?))).collect();
    if crate::platform::MOBILE {
        out.sort_by_key(|f| std::cmp::Reverse(f.1));
    }
    out
}

/// The picture saved in the design `path`, as a texture (read once per change of the file).
fn picture(ctx: &egui::Context, pictures: &mut Pictures, path: &PathBuf, time: std::time::SystemTime) -> Option<egui::TextureHandle> {
    if let Some((t, tex)) = pictures.get(path)
        && *t == time
    {
        return tex.clone();
    }
    let tex = cad_io::read_design_thumbnail_file(&path.to_string_lossy()).and_then(|png| style::png_texture(ctx, format!("design-{}", path.display()), &png));
    pictures.insert(path.clone(), (time, tex.clone()));
    tex
}

fn tile(ui: &mut egui::Ui, name: &str, when: &str, tex: Option<&egui::TextureHandle>) -> egui::Response {
    let size = egui::vec2(170.0, 150.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let hot = resp.hovered();
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 12.0, if hot { style::ACCENT.gamma_multiply(0.08) } else { style::PANEL });
    let pic = egui::Rect::from_min_size(rect.min + egui::vec2(6.0, 6.0), egui::vec2(size.x - 12.0, 96.0));
    match tex {
        Some(tex) => {
            // the saved picture is wider than the tile: its middle, without stretching
            let [w, h] = tex.size().map(|v| v as f32);
            let keep = (pic.aspect_ratio() / (w / h)).min(1.0);
            let uv = egui::Rect::from_center_size(egui::pos2(0.5, 0.5), egui::vec2(keep, (w / h / pic.aspect_ratio()).min(1.0)));
            p.add(egui::epaint::RectShape::filled(pic, 8.0, egui::Color32::WHITE).with_texture(tex.id(), uv));
        }
        None => {
            p.rect_filled(pic, 8.0, style::PANEL_SOFT);
            crate::icons::paint(&p, egui::Rect::from_center_size(pic.center(), egui::vec2(34.0, 34.0)), Icon::Open, style::LINE);
        }
    }
    p.rect_stroke(rect, 12.0, egui::Stroke::new(1.0, if hot { style::ACCENT } else { style::LINE }), egui::StrokeKind::Inside);
    let title = p.layout(name.to_string(), egui::FontId::proportional(13.5), style::TEXT, size.x - 24.0);
    let title_h = title.size().y.min(18.0);
    p.with_clip_rect(egui::Rect::from_min_size(egui::pos2(rect.min.x + 12.0, rect.min.y + 108.0), egui::vec2(size.x - 24.0, 18.0))).galley(egui::pos2(rect.min.x + 12.0, rect.min.y + 108.0), title, style::TEXT);
    p.text(egui::pos2(rect.min.x + 12.0, rect.min.y + 110.0 + title_h), egui::Align2::LEFT_TOP, when, egui::FontId::proportional(11.0), style::TEXT_DIM);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The card for a new design: a dashed outline with a plus.
fn new_tile(ui: &mut egui::Ui) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(170.0, 150.0), egui::Sense::click());
    let p = ui.painter_at(rect);
    let r = rect.shrink(1.0);
    let corners = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    let color = if resp.hovered() { style::ACCENT } else { egui::Color32::from_rgb(0xC9, 0xCD, 0xD3) };
    p.extend(egui::Shape::dashed_line(&corners, egui::Stroke::new(1.5, color), 6.0, 4.0));
    icons::paint(&p, egui::Rect::from_center_size(rect.center() - egui::vec2(0.0, 14.0), egui::vec2(30.0, 30.0)), Icon::New, style::ACCENT);
    p.text(rect.center() + egui::vec2(0.0, 20.0), egui::Align2::CENTER_CENTER, t!("Neues Design", "New design"), egui::FontId::proportional(14.5), style::ACCENT);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// What a click on the page asks for.
enum Act {
    Replace(Replace),
    Import,
    Back,
    Panel(Panel),
}

impl FormPlyApp {
    /// The Projekte page: a side bar with the lockup, sync and the program's windows; the
    /// designs and templates beside it.
    pub(super) fn projects_page(&mut self, ui: &mut egui::Ui) {
        let full = ui.max_rect();
        let side = egui::Rect::from_min_size(full.min, egui::vec2(SIDEBAR, full.height()));
        ui.painter().rect_filled(side, 0.0, style::PANEL);
        ui.painter().vline(side.right(), side.y_range(), egui::Stroke::new(1.0, style::LINE));
        let mut act = None;
        let synced = self.sync.running();
        ui.scope_builder(egui::UiBuilder::new().max_rect(side.shrink2(egui::vec2(16.0, 20.0))), |ui| {
            if let Some(tex) = style::lockup(ui.ctx()) {
                ui.add(egui::Image::new(&tex).fit_to_exact_size(egui::vec2(166.0, 44.0)));
            }
            ui.add_space(18.0);
            // the sync state, and the way to the sync window
            let cloud = super::bars::icon_atom(Icon::Cloud, if synced { style::OK } else { style::ICON });
            if style::pill_button(ui, (cloud, if synced { t!("Synchronisiert", "Synced") } else { t!("Sync einrichten", "Set up sync") })).clicked() {
                act = Some(Act::Panel(Panel::Sync));
            }
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                for (icon, label, panel) in [(Icon::Info, t!("Über FormPly3D", "About FormPly3D"), Panel::About), (Icon::Settings, t!("Einstellungen", "Settings"), Panel::Settings), (Icon::Tips, t!("Tipps", "Tips"), Panel::Tips)] {
                    if style::pill_button(ui, (super::bars::icon_atom(icon, style::ICON), label)).clicked() {
                        act = Some(Act::Panel(panel));
                    }
                }
            });
        });
        let main = egui::Rect::from_min_max(egui::pos2(side.right() + 36.0, full.top() + 24.0), full.max - egui::vec2(24.0, 0.0));
        let list = designs(&self.prefs.recent);
        let pictures = &mut self.design_pictures;
        // a design is open behind the page (not an empty new one): the way back to it
        let behind = self.session.path.is_some() || !self.session.design().features.is_empty();
        ui.scope_builder(egui::UiBuilder::new().max_rect(main), |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(egui::RichText::new(if crate::platform::MOBILE { t!("Meine Designs", "My designs") } else { t!("Zuletzt", "Recent") }).size(26.0).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(12.0);
                        if style::main_button(ui, t!("Neues Design", "New design"), true) {
                            act = Some(Act::Replace(Replace::New));
                        }
                        if style::pill_button(ui, t!("Importieren …", "Import …")).clicked() {
                            act = Some(Act::Import);
                        }
                        let open = if crate::platform::MOBILE { t!("Aus Dateien öffnen …", "Open from Files …") } else { t!("Öffnen …", "Open …") };
                        if style::pill_button(ui, open).clicked() {
                            act = Some(Act::Replace(Replace::Pick));
                        }
                        if behind && style::pill_button(ui, t!("Zurück zum Design", "Back to the design")).clicked() {
                            act = Some(Act::Back);
                        }
                    });
                });
                ui.add_space(18.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(18.0, 18.0);
                    if new_tile(ui).clicked() {
                        act = Some(Act::Replace(Replace::New));
                    }
                    for (path, time) in &list {
                        let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                        let secs = time.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
                        let tex = picture(ui.ctx(), pictures, path, *time);
                        if tile(ui, &name, &tf!("vor {}", "{} ago", format::ago(secs)), tex.as_ref()).on_hover_text(crate::platform::shown(path)).clicked() {
                            act = Some(Act::Replace(Replace::Open(path.to_string_lossy().to_string())));
                        }
                    }
                });
                ui.add_space(36.0);
                ui.label(egui::RichText::new(t!("Mit einer Vorlage anfangen", "Start from a template")).size(20.0).strong());
                style::dim(ui, t!("Im Verlauf lässt sich jeder Schritt ändern.", "Every step can be changed in the history."));
                ui.add_space(12.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(18.0, 18.0);
                    for (i, t) in templates::TEMPLATES.iter().enumerate() {
                        if templates::template_tile(ui, i, t).clicked() {
                            act = Some(Act::Replace(Replace::Template(i)));
                        }
                    }
                });
                ui.add_space(24.0);
            });
        });
        match act {
            Some(Act::Replace(what)) => self.replace(what),
            Some(Act::Import) => {
                self.start_page = false;
                self.import();
            }
            Some(Act::Back) => self.start_page = false,
            Some(Act::Panel(p)) => self.panel = Some(p),
            None => {}
        }
    }
}
