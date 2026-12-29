//! The rails around the view: the lockup with the Projekt menu and Verlauf (top left), the
//! groups of tools with their flyouts (left), undo and redo (bottom left), the view's settings
//! and Elemente (right), section and measure (right, middle); the hint under the title, the
//! help line and the status message at the bottom, and the F3 overlay.

use super::tips::{Group, Start, Tip, tools_in};
use super::*;

/// The side of the screen a rail stands on: a button's name goes on the inside.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Right,
}

/// A rail button's card, square, in points: 44 is the smallest target Apple recommends for a
/// fingertip.
const RAIL_BUTTON: f32 = 44.0;
/// The buttons in the middle of the right rail: section, measure, print check.
const MID_BUTTONS: f32 = 3.0;

/// The smallest a rail button gets on a low window, before the rail takes a second column.
const RAIL_BUTTON_MIN: f32 = 36.0;

/// How a rail's buttons are drawn: full size with names, or smaller (and the second column
/// without names) when the window is too low for all of them. Nothing ever scrolls.
#[derive(Clone, Copy)]
struct Fit {
    size: f32,
    gap: f32,
    labels: bool,
}

impl Fit {
    /// `n` buttons, `extra` points of space between them, in `room` points of height: the
    /// size of the buttons and how many fit in the first column.
    fn of(room: f32, n: usize, extra: f32, labels: bool) -> (Fit, usize) {
        let per = (room - extra) / n.max(1) as f32;
        if per >= RAIL_BUTTON + 4.0 {
            return (Fit { size: RAIL_BUTTON, gap: 4.0, labels }, n);
        }
        let size = (per - 2.0).clamp(RAIL_BUTTON_MIN, RAIL_BUTTON);
        let first = (((room - extra) / (size + 2.0)).floor() as usize).clamp(1, n);
        (Fit { size, gap: 2.0, labels }, first)
    }
}

/// What a button of a rail that lists tools does: while sketching, or with a group open.
#[derive(Clone, Copy)]
enum RailEntry {
    Done,
    Discard,
    /// Back to the groups.
    Back(&'static str),
    Draw(SketchTool),
    Tool(&'static Tip),
}

impl RailEntry {
    /// Done, Discard and Back come first, with a little space after them.
    fn leads(self) -> bool {
        matches!(self, RailEntry::Done | RailEntry::Discard | RailEntry::Back(_))
    }
}

/// How far from the window's edge the rails stand.
const EDGE: f32 = 12.0;
/// The lockup card top left (it opens the Projekt menu), and the logo in it.
const LOCKUP_CARD: egui::Vec2 = egui::vec2(184.0, 52.0);
const LOCKUP_LOGO: egui::Vec2 = egui::vec2(151.0, 40.0);
/// Where the F's tile stands in the lockup picture (as fractions of it: 24 + 112 of 606.8 × 160
/// in branding/lockup), and its corner radius as a fraction of its width (113 of 512).
const LOCKUP_TILE: egui::Rect = egui::Rect { min: egui::pos2(24.0 / 606.8, 0.15), max: egui::pos2(136.0 / 606.8, 0.85) };
const LOCKUP_TILE_ROUND: f32 = 113.0 / 512.0;
/// Where what stands below the lockup card begins.
pub(super) const BELOW_LOCKUP: f32 = EDGE + LOCKUP_CARD.y + 12.0;

/// The width of the side cards: Verlauf on the left, Elemente on the right.
pub(super) const SIDE_CARD: f32 = 290.0;

/// Where a side card stands: the left one (Verlauf) the window's full height beside the rail,
/// the right one (Elemente) from `top` down to at most `floor`.
#[derive(Clone, Copy, Debug)]
pub(super) struct CardAt {
    pub left: bool,
    pub top: f32,
    pub floor: f32,
}

/// A side card titled `title`; `add` gets the room left for its list. Returns where it ends.
pub(super) fn side_card(ctx: &egui::Context, id: &str, at: CardAt, title: &str, add: impl FnOnce(&mut egui::Ui, f32)) -> f32 {
    let (align, x) = if at.left { (egui::Align2::LEFT_TOP, EDGE) } else { (egui::Align2::RIGHT_TOP, -EDGE) };
    // the list's room: what is left once the title and the margins of the card are drawn
    let room = (at.floor - at.top - 56.0).max(120.0);
    let card = egui::Area::new(egui::Id::unique(id)).anchor(align, [x, at.top]).show(ctx, |ui| {
        style::card().inner_margin(egui::Margin::same(12)).show(ui, |ui| {
            ui.set_width(SIDE_CARD - 24.0);
            if at.left {
                ui.set_min_height(at.floor - at.top - 24.0);
            }
            ui.label(egui::RichText::new(title).size(15.0).strong());
            add(ui, room);
        });
    });
    card.response.rect.bottom()
}

/// The tools of a sketch: icon, name, tool and what it does. Drawing tools stand on the left,
/// constraints on the right.
type SketchTool = (Icon, Text, Tool, Text);

const DRAW_TOOLS: [SketchTool; 15] = [
    (Icon::Pointer, Text::new("Auswählen", "Select"), Tool::Select, Text::new("Formen am gelben Mittelpunkt antippen und verschieben, Flächen zum Extrudieren antippen", "Tap shapes at their yellow centre to move them, tap regions to extrude")),
    (Icon::Line, Text::new("Linie", "Line"), Tool::Line, Text::new("Linienzug zeichnen", "Draw lines")),
    (Icon::Arc, Text::new("Bogen", "Arc"), Tool::Arc, Text::new("Bogen durch drei Punkte: Anfang, Ende, Wölbung", "Arc through three points: start, end, bulge")),
    (Icon::Spline, Text::new("Spline", "Spline"), Tool::Spline, Text::new("Freie Kurve durch Punkte; letzten Punkt nochmal antippen zum Beenden, ersten für eine Schleife", "Free curve through points; tap the last point again to end, the first for a loop")),
    (Icon::Rectangle, Text::new("Rechteck", "Rectangle"), Tool::Rectangle, Text::new("Rechteck zeichnen", "Draw a rectangle")),
    (Icon::Circle, Text::new("Kreis", "Circle"), Tool::Circle, Text::new("Kreis zeichnen", "Draw a circle")),
    (Icon::Polygon, Text::new("Polygon", "Polygon"), Tool::Polygon, Text::new("Regelmäßiges Vieleck: Mitte, dann eine Ecke; Eckenzahl unten", "Regular polygon: centre, then a corner; number of corners below")),
    (Icon::Slot, Text::new("Langloch", "Slot"), Tool::Slot, Text::new("Langloch: Mittelpunkte der Rundungen setzen, Breite unten", "Slot: set the centres of the ends, width below")),
    (Icon::Text, Text::new("Text", "Text"), Tool::Text, Text::new("Text setzen: Wörter unten eintippen, Anfang antippen", "Place text: type the words below, tap where it starts")),
    (Icon::Project, Text::new("Projizieren", "Project"), Tool::Project, Text::new("Kante oder Flächenumriss eines Körpers in die Skizze holen", "Bring a body's edge or face outline into the sketch")),
    (Icon::Offset, Text::new("Kante versetzen", "Offset edge"), Tool::Offset, Text::new("Linienzug oder Kreis mit Abstand nachziehen", "Trace lines or a circle at a distance")),
    (Icon::Corner, Text::new("Ecke abrunden", "Round corner"), Tool::Corner, Text::new("Ecken der Skizze abrunden", "Round the sketch's corners")),
    (Icon::Extend, Text::new("Verlängern", "Extend"), Tool::Extend, Text::new("Linie am angetippten Ende bis zur nächsten Linie verlängern", "Lengthen a line at the tapped end up to the next line")),
    (Icon::Trim, Text::new("Beschneiden", "Trim"), Tool::Trim, Text::new("Linienstück bis zum nächsten Schnittpunkt entfernen", "Remove a piece of line up to the next crossing")),
    (Icon::Construction, Text::new("Konstruktion", "Construction"), Tool::Construction, Text::new("Linie zur Hilfslinie machen (wird nicht zur Fläche) oder zurück", "Make a line a guide line (no region) or back")),
];

const CONSTRAINTS: [SketchTool; 11] = [
    (Icon::Dimension, Text::new("Bemaßen", "Dimension"), Tool::Dimension, Text::new("Länge oder Durchmesser festlegen", "Fix a length or diameter")),
    (Icon::HorizVert, Text::new("Horizontal/Vertikal", "Horizontal/vertical"), Tool::HorizVert, Text::new("Linie waagrecht oder senkrecht ausrichten", "Make a line horizontal or vertical")),
    (Icon::Parallel, Text::new("Parallel", "Parallel"), Tool::Parallel, Text::new("Zwei Linien parallel machen", "Make two lines parallel")),
    (Icon::Perpendicular, Text::new("Senkrecht", "Perpendicular"), Tool::Perpendicular, Text::new("Zwei Linien senkrecht zueinander stellen", "Make two lines perpendicular")),
    (Icon::Tangent, Text::new("Tangential", "Tangent"), Tool::Tangent, Text::new("Linie und Bogen glatt aneinander legen", "Make a line and an arc touch smoothly")),
    (Icon::Coincident, Text::new("Zusammenfallend", "Coincident"), Tool::Coincident, Text::new("Zwei Linien auf eine Gerade legen, zwei Kreise aufeinander", "Put two lines on one line, two circles on each other")),
    (Icon::Midpoint, Text::new("Mittelpunkt", "Midpoint"), Tool::Midpoint, Text::new("Zwei Linien an ihren Mitten treffen lassen", "Make two lines meet at their middles")),
    (Icon::Concentric, Text::new("Konzentrisch", "Concentric"), Tool::Concentric, Text::new("Zwei Kreise oder Bögen auf einen Mittelpunkt legen", "Give two circles or arcs one centre")),
    (Icon::Equal, Text::new("Gleich", "Equal"), Tool::Equal, Text::new("Zwei Linien oder Kreise gleich groß machen", "Make two lines or circles the same size")),
    (Icon::Break, Text::new("Trennen", "Split"), Tool::Break, Text::new("Linie an ihren Schnittpunkten in Stücke teilen", "Split a line into pieces at its crossings")),
    (Icon::Lock, Text::new("Sperren", "Lock"), Tool::Lock, Text::new("Linie an ihrer Stelle festhalten oder wieder lösen", "Hold a line where it is or free it again")),
];

/// An icon for a button or menu row (in place of a picture).
pub(super) fn icon_atom<'a>(icon: Icon, color: egui::Color32) -> egui::Atom<'a> {
    egui::Atom::paint(egui::vec2(20.0, 20.0), move |ui, a| icons::paint(ui.painter(), a.rect, icon, color))
}

impl FormPlyApp {
    /// F3: how fast the view draws, to tell a slow graphics driver from slow app code.
    pub(super) fn perf_overlay(&self, ctx: &egui::Context, cpu_ms: Option<f32>) {
        let fps = if self.frame_ms > 0.0 { 1000.0 / self.frame_ms } else { 0.0 };
        let text = tf!("{fps:.0} Bilder/s · {:.1} ms/Bild · App {} · Zusatzdurchläufe {:.2}/Bild · {} · Kantenglättung {}x", "{fps:.0} fps · {:.1} ms/frame · app {} · extra passes {:.2}/frame · {} · anti-aliasing {}x",
            self.frame_ms,
            cpu_ms.map_or("–".into(), |c| format!("{c:.1} ms")),
            self.extra_passes,
            self.adapter,
            self.prefs.msaa
        );
        egui::Area::new(egui::Id::unique("perf")).anchor(egui::Align2::CENTER_BOTTOM, [0.0, -96.0]).interactable(false).show(ctx, |ui| {
            style::pill().inner_margin(egui::Margin::symmetric(10, 4)).show(ui, |ui| {
                ui.add(egui::Label::new(egui::RichText::new(text).size(11.5).color(style::pal().text)).extend());
                // how long the start took, step by step; on a second row where the screen is narrow
                ui.set_max_width(ctx.content_rect().width() - 48.0);
                ui.add(egui::Label::new(egui::RichText::new(crate::startup::summary()).size(11.5).color(style::pal().text_dim)).wrap());
            });
        });
        // draw continuously while the overlay is shown: the rate is then what the graphics manage
        ctx.request_repaint();
    }

    /// A square icon button (undo, redo, the title's buttons): whether it was pressed.
    pub(super) fn icon_button(ui: &mut egui::Ui, icon: Icon, active: bool, enabled: bool, tip: &str) -> bool {
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(36.0, 36.0), if enabled { egui::Sense::click() } else { egui::Sense::hover() });
        let p = ui.painter();
        if active {
            p.rect_filled(rect, 10.0, style::pal().accent_soft);
        } else if resp.hovered() && enabled {
            p.rect_filled(rect, 10.0, style::pal().panel_soft);
        }
        let color = if !enabled { style::pal().line } else if active { style::pal().accent } else { style::pal().icon };
        icons::paint(p, rect.shrink(8.0), icon, color);
        let resp = resp.on_hover_text(crate::platform::keys(tip));
        enabled && resp.clicked()
    }

    /// A button of the side rails: the icon on a small white card, with its name (and a line
    /// under it, such as the state) on the inside when names are on; else the name leads its
    /// tooltip `tip` (none when empty).
    #[allow(clippy::too_many_arguments)]
    fn rail_button(&self, ui: &mut egui::Ui, side: Side, icon: Icon, name: &str, sub: Option<&str>, on: bool, tip: &str) -> egui::Response {
        let fit = Fit { size: RAIL_BUTTON, gap: 4.0, labels: self.prefs.rail_labels };
        Self::fitted_button(ui, fit, side, icon, name, sub, on, tip)
    }

    /// [`Self::rail_button`] at the size of `fit`.
    #[allow(clippy::too_many_arguments)]
    fn fitted_button(ui: &mut egui::Ui, fit: Fit, side: Side, icon: Icon, name: &str, sub: Option<&str>, on: bool, tip: &str) -> egui::Response {
        let (labels, size) = (fit.labels, fit.size);
        let color = if on { style::pal().accent } else { style::pal().text };
        let title = ui.painter().layout_no_wrap(name.to_string(), egui::FontId::proportional(13.5), color);
        let under = sub.filter(|_| labels).map(|s| ui.painter().layout_no_wrap(s.to_string(), egui::FontId::proportional(11.0), style::pal().text_dim));
        let (title_size, under_size) = (title.size(), under.as_ref().map_or(egui::Vec2::ZERO, |g| g.size()));
        let text_width = if labels { title_size.x.max(under_size.x) + 10.0 } else { 0.0 };
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(size + text_width, size), egui::Sense::click());
        let card_x = if side == Side::Left { rect.left() } else { rect.right() - size };
        let card = egui::Rect::from_min_size(egui::pos2(card_x, rect.top()), egui::Vec2::splat(size));
        let p = ui.painter();
        p.rect_filled(card, 12.0, if on { style::pal().accent_soft } else if resp.hovered() { style::pal().panel_soft } else { style::pal().panel });
        p.rect_stroke(card, 12.0, egui::Stroke::new(1.0, style::pal().line), egui::StrokeKind::Inside);
        icons::paint(p, card.shrink(size / 4.0), icon, if on { style::pal().accent } else { style::pal().icon });
        if labels {
            let top = rect.center().y - (title_size.y + under_size.y) / 2.0;
            let x = |w: f32| if side == Side::Left { card.right() + 10.0 } else { card.left() - 10.0 - w };
            p.galley(egui::pos2(x(title_size.x), top), title, color);
            if let Some(g) = under {
                p.galley(egui::pos2(x(under_size.x), top + title_size.y), g, style::pal().text_dim);
            }
        }
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        match (labels, tip.is_empty()) {
            (true, true) => resp,
            (true, false) => resp.on_hover_text(tip),
            (false, true) => resp.on_hover_text(name),
            (false, false) => resp.on_hover_text(format!("{name}: {tip}")),
        }
    }

    /// How far right the left rail stands: beside the Verlauf card while it is open.
    fn rail_x(&self) -> f32 {
        if self.prefs.history_open { EDGE + SIDE_CARD + 10.0 } else { EDGE }
    }

    /// Top left: the lockup, which opens the Projekt menu, and Verlauf (the steps, beside the
    /// rail); bottom left: undo and redo.
    pub(super) fn left_top(&mut self, ctx: &egui::Context) {
        let x = self.rail_x();
        egui::Area::new(egui::Id::unique("rail-top")).anchor(egui::Align2::LEFT_TOP, [x, EDGE]).show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            let (rect, lockup) = ui.allocate_exact_size(LOCKUP_CARD, egui::Sense::click());
            let p = ui.painter();
            p.add(style::card().inner_margin(egui::Margin::ZERO).paint(rect));
            p.rect_stroke(rect, 14.0, egui::Stroke::new(1.0, if lockup.hovered() { style::pal().accent } else { style::pal().line }), egui::StrokeKind::Inside);
            if let Some(tex) = style::lockup(ui.ctx()) {
                let image = egui::Rect::from_min_size(rect.min + egui::vec2(8.0, (LOCKUP_CARD.y - LOCKUP_LOGO.y) / 2.0), LOCKUP_LOGO);
                p.image(tex.id(), image, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
                // the F's tile lifted off the card by a soft shadow: the shadow, then the tile
                // again on top of it (the logo's white ground would cover a shadow beneath)
                let uv = egui::Rect::from_min_max(egui::pos2(LOCKUP_TILE.min.x, LOCKUP_TILE.min.y), egui::pos2(LOCKUP_TILE.max.x, LOCKUP_TILE.max.y));
                let tile = egui::Rect::from_min_max(image.lerp_inside(uv.min.to_vec2()), image.lerp_inside(uv.max.to_vec2()));
                let round = tile.width() * LOCKUP_TILE_ROUND;
                p.add(egui::Shadow { offset: [0, 2], blur: 8, spread: 0, color: egui::Color32::from_black_alpha(40) }.as_shape(tile, round));
                egui::Image::new(egui::load::SizedTexture::new(tex.id(), tile.size())).uv(uv).corner_radius(round).paint_at(ui, tile);
            }
            let c = egui::pos2(rect.right() - 14.0, rect.center().y);
            p.add(egui::Shape::line(vec![c + egui::vec2(-4.0, -2.0), c + egui::vec2(0.0, 2.0), c + egui::vec2(4.0, -2.0)], egui::Stroke::new(2.0, style::pal().text_dim)));
            let lockup = lockup.on_hover_text(t!("Projekt: Neu, Öffnen, Zuletzt, Einstellungen …", "Project: new, open, recent, settings …"));
            egui::Popup::menu(&lockup).align(egui::RectAlign::BOTTOM_START).gap(6.0).show(|ui| self.project_menu(ui));
            if self.rail_button(ui, Side::Left, Icon::Recent, t!("Verlauf", "History"), None, self.prefs.history_open, t!("Die Schritte des Designs, zum Ändern", "The design's steps, to change them")).clicked() {
                self.show_history(!self.prefs.history_open);
            }
        });
        egui::Area::new(egui::Id::unique("undo")).anchor(egui::Align2::LEFT_BOTTOM, [x, -EDGE]).show(ctx, |ui| {
            style::card().inner_margin(egui::Margin::same(4)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    if Self::icon_button(ui, Icon::Undo, false, true, t!("Rückgängig (Strg+Z)", "Undo (Ctrl+Z)")) {
                        self.run("edit.undo", json!({}), t!("Rückgängig", "Undo"));
                    }
                    if Self::icon_button(ui, Icon::Redo, false, true, t!("Wiederholen (Strg+Y)", "Redo (Ctrl+Y)")) {
                        self.run("edit.redo", json!({}), t!("Wiederholt", "Redone"));
                    }
                });
            });
        });
        if self.prefs.history_open {
            let floor = ctx.content_rect().bottom() - EDGE;
            self.history_card(ctx, CardAt { left: true, top: EDGE, floor });
        }
    }

    /// The left rail: the groups of tools, each opening its flyout; while sketching, the tools
    /// of the sketch and Fertig.
    pub(super) fn tool_rail(&mut self, ctx: &egui::Context) {
        let x = self.rail_x();
        // under the lockup and the Verlauf button, above undo
        let screen = ctx.content_rect();
        let top = ctx.memory(|m| m.area_rect(egui::Id::unique("rail-top"))).map_or(BELOW_LOCKUP, |r| r.bottom() + 12.0);
        if self.sketching() {
            // Fertig first
            let room = screen.bottom() - top - 72.0;
            let entries: Vec<RailEntry> = [RailEntry::Done, RailEntry::Discard].into_iter().chain(DRAW_TOOLS.iter().map(|&t| RailEntry::Draw(t))).collect();
            egui::Area::new(egui::Id::unique("tools-sketch")).anchor(egui::Align2::LEFT_TOP, [x, top]).show(ctx, |ui| {
                self.fitted_rail(ui, Side::Left, room, &entries);
            });
            return;
        }
        // an open group stands in the rail's place, with the way back on top
        if let Some(group) = self.open_group
            && let Some((_, _, name)) = Group::RAIL.into_iter().find(|(g, ..)| *g == group)
        {
            // in the middle of the left edge, where the groups stand; a long one moves off the
            // middle as far as it must to stay between Verlauf and undo
            let between = egui::Rect::from_x_y_ranges(screen.x_range(), top..=screen.bottom() - 72.0);
            let entries: Vec<RailEntry> = std::iter::once(RailEntry::Back(name.get())).chain(tools_in(group).map(|(_, t)| RailEntry::Tool(t))).collect();
            egui::Area::new(egui::Id::unique("tools-group")).anchor(egui::Align2::LEFT_CENTER, [x, 0.0]).constrain_to(between).show(ctx, |ui| {
                self.fitted_rail(ui, Side::Left, between.height(), &entries);
            });
            return;
        }
        egui::Area::new(egui::Id::unique("tools")).anchor(egui::Align2::LEFT_CENTER, [x, 0.0]).show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            for (group, icon, name) in Group::RAIL {
                let lit = match group {
                    Group::Sketch => matches!(self.mode, Mode::PickFace(FaceMode::Sketch)),
                    _ => tools_in(group).any(|(_, t)| self.started(t.start)),
                };
                let button = self.rail_button(ui, Side::Left, icon, name.get(), None, lit, "");
                // Skizze asks for the plane; every other group shows its tools in the rail
                if group == Group::Sketch {
                    egui::Popup::menu(&button).align(egui::RectAlign::RIGHT_START).gap(10.0).show(|ui| {
                        ui.set_min_width(200.0);
                        ui.label(egui::RichText::new(name.get().to_uppercase()).size(11.0).color(style::pal().text_dim));
                        self.plane_menu(ui);
                    });
                } else if button.clicked() {
                    self.open_group = Some(group);
                }
            }
        });
    }

    /// A rail of tools in `room` points of height: smaller on a low window, and what still does
    /// not fit in a second column (icons only), on the outside of the names.
    fn fitted_rail(&mut self, ui: &mut egui::Ui, side: Side, room: f32, entries: &[RailEntry]) {
        // a little space after Fertig and Verwerfen, or Zurück
        let leading = entries.iter().take_while(|e| e.leads()).count();
        let extra = if leading > 0 { 6.0 } else { 0.0 };
        let (fit, first) = Fit::of(room, entries.len(), extra, self.prefs.rail_labels);
        let layout = if side == Side::Left { egui::Layout::left_to_right(egui::Align::Min) } else { egui::Layout::right_to_left(egui::Align::Min) };
        let align = if side == Side::Left { egui::Align::Min } else { egui::Align::Max };
        ui.with_layout(layout, |ui| {
            for (column, part) in [&entries[..first], &entries[first..]].into_iter().enumerate().filter(|(_, p)| !p.is_empty()) {
                let fit = Fit { labels: fit.labels && column == 0, ..fit };
                ui.with_layout(egui::Layout::top_down(align), |ui| {
                    ui.spacing_mut().item_spacing.y = fit.gap;
                    for (i, &entry) in part.iter().enumerate() {
                        if column == 0 && i == leading && extra > 0.0 {
                            ui.add_space(extra);
                        }
                        self.rail_entry(ui, side, fit, entry);
                    }
                });
            }
        });
    }

    fn rail_entry(&mut self, ui: &mut egui::Ui, side: Side, fit: Fit, entry: RailEntry) {
        match entry {
            RailEntry::Done => {
                if Self::fitted_button(ui, fit, side, Icon::Done, t!("Fertig", "Done"), None, false, t!("Skizze abschließen", "Finish the sketch")).clicked() {
                    self.finish_sketch();
                }
            }
            RailEntry::Discard => {
                if Self::fitted_button(ui, fit, side, Icon::Cancel, t!("Verwerfen", "Discard"), None, false, t!("Skizze verwerfen", "Discard the sketch")).clicked() {
                    self.discard_sketch();
                }
            }
            RailEntry::Back(group) => {
                if Self::fitted_button(ui, fit, side, Icon::Back, group, Some(t!("zurück", "back")), false, t!("Zurück zu allen Gruppen", "Back to all groups")).clicked() {
                    self.open_group = None;
                }
            }
            RailEntry::Draw((icon, name, tool, tip)) => {
                if Self::fitted_button(ui, fit, side, icon, name.get(), None, self.tool == tool, tip.get()).clicked() {
                    self.flush_chain();
                    self.set_tool(tool);
                }
            }
            RailEntry::Tool(tip) => {
                if Self::fitted_button(ui, fit, side, tip.icon, tip.name.get(), None, self.started(tip.start), tip.what.get()).clicked() {
                    self.start_tip(tip.start);
                }
            }
        }
    }

    /// Skizze: the plane to sketch on.
    fn plane_menu(&mut self, ui: &mut egui::Ui) {
        for (label, plane) in [(t!("Oben (XY)", "Top (XY)"), "XY"), (t!("Vorne (XZ)", "Front (XZ)"), "XZ"), (t!("Rechts (YZ)", "Right (YZ)"), "YZ")] {
            if ui.button(label).clicked() {
                self.start_sketch(plane);
                ui.close();
            }
        }
        let planes = self.plane_names();
        if !planes.is_empty() {
            ui.separator();
            for (name, shown) in planes {
                if ui.button(shown).clicked() {
                    self.start_sketch(&name);
                    ui.close();
                }
            }
        }
        ui.separator();
        if ui.button(t!("Auf einer Fläche …", "On a face …")).clicked() {
            self.set_mode(Mode::PickFace(FaceMode::Sketch));
            ui.close();
        }
    }

    /// Verwerfen: the sketch goes, the view returns to the model.
    fn discard_sketch(&mut self) {
        self.pending = Pending::None;
        if self.run("sketch.cancel", json!({}), t!("Skizze verworfen", "Sketch discarded")) {
            self.set_tool(Tool::Select);
            self.after_sketch = None;
            self.view.set_standard(StandardView::Iso);
        }
    }

    /// The right rail: snapping, the look, a picture and Elemente (top); while sketching,
    /// snapping and the constraints; section, measure and the print check in the middle.
    pub(super) fn right_rail(&mut self, ctx: &egui::Context) {
        let mut want_picture = false;
        let top = right_column(ctx, "viewrail", EDGE, |ui| {
            self.snap_button(ui);
            if !self.sketching() {
                self.look_button(ui);
                want_picture = self.rail_button(ui, Side::Right, Icon::Picture, t!("Bild speichern", "Save picture"), None, false, t!("Die Ansicht als Bild speichern", "Save the view as a picture")).clicked();
            }
            if !self.sketching() && self.rail_button(ui, Side::Right, Icon::Layers, t!("Elemente", "Elements"), None, self.show_bodies, t!("Körper und Ordner des Designs", "The design's bodies and folders")).clicked() {
                self.show_bodies = !self.show_bodies;
            }
        });
        let mut below = top.bottom() + 8.0;
        if self.show_bodies && !self.sketching() {
            // above the middle buttons (section, measure, print check) and the view cube under them
            let floor = crate::viewcube::rect(ctx.content_rect()).top() - (MID_BUTTONS * (RAIL_BUTTON + 8.0) + 8.0);
            below = self.bodies_card(ctx, CardAt { left: false, top: below, floor }) + 8.0;
        }
        if self.sketching() {
            // down to the view cube
            let room = crate::viewcube::rect(ctx.content_rect()).top() - below - 8.0 - 20.0;
            let entries: Vec<RailEntry> = CONSTRAINTS.iter().map(|&t| RailEntry::Draw(t)).collect();
            right_column(ctx, "viewrail-constraints", below, |ui| {
                ui.label(egui::RichText::new(t!("Einschränkungen", "Constraints")).size(11.0).color(style::pal().text_dim));
                self.fitted_rail(ui, Side::Right, room, &entries);
            });
        } else {
            // in the middle of the right edge, or below the history while it is open
            let y = below.max(ctx.content_rect().center().y - RAIL_BUTTON);
            right_column(ctx, "viewrail-mid", y, |ui| {
                let on = self.section.is_some();
                if self.rail_button(ui, Side::Right, Icon::Section, t!("Schnittansicht", "Section view"), Some(if on { t!("Ein", "On") } else { t!("Aus", "Off") }), on, t!("Das Modell aufschneiden", "Cut the model open")).clicked() {
                    self.toggle_section();
                }
                let measuring = self.started(Start::Measure);
                if self.rail_button(ui, Side::Right, Icon::Measure, t!("Messen", "Measure"), None, measuring, t!("Kanten und Flächen ausmessen", "Measure edges and faces")).clicked() {
                    if measuring {
                        self.end_mode();
                    } else {
                        self.start_tip(Start::Measure);
                    }
                }
                let checking = self.print_check.is_some();
                let state = if checking { t!("Ein", "On") } else { t!("Aus", "Off") };
                let check = self.rail_button(ui, Side::Right, Icon::PrintCheck, t!("Druckprüfung", "Print check"), Some(state), checking, t!("Überhänge und dünne Wände zeigen", "Show overhangs and thin walls"));
                if check.clicked() {
                    self.toggle_print_check();
                }
                self.print_check_card(&check);
            });
        }
        if want_picture {
            self.save_picture(ctx);
        }
    }

    /// Einrasten: the raster sketch points snap to (1, 0.5 or 0.1 mm, or none), and whether
    /// they snap to the points and curves drawn.
    fn snap_button(&mut self, ui: &mut egui::Ui) {
        let step = |mm: f64| fmt_mm(super::direct_ui::snap_step(mm));
        let sub = match (self.prefs.snap_grid, self.prefs.snap_points) {
            (true, _) => step(self.prefs.grid_mm),
            (false, true) => t!("Punkte", "Points").to_string(),
            (false, false) => t!("Aus", "Off").to_string(),
        };
        let button = self.rail_button(ui, Side::Right, Icon::Magnet, t!("Einrasten", "Snapping"), Some(&sub), false, t!("Raster und Punkte (Alt: frei)", "Grid and points (Alt: free)"));
        egui::Popup::menu(&button).align(egui::RectAlign::LEFT_START).gap(10.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.label(egui::RichText::new(t!("Raster", "Grid")).strong());
            let inches = matches!(crate::prefs::units(), "in" | "ft");
            let mut changed = false;
            // in inches there is one raster (1/16")
            let steps: &[f64] = if inches { &[1.0] } else { &[1.0, 0.5, 0.1] };
            for &mm in steps {
                if ui.radio(self.prefs.snap_grid && (inches || self.prefs.grid_mm == mm), step(mm)).clicked() {
                    (self.prefs.snap_grid, self.prefs.grid_mm, changed) = (true, mm, true);
                }
            }
            if ui.radio(!self.prefs.snap_grid, t!("Aus", "Off")).clicked() {
                (self.prefs.snap_grid, changed) = (false, true);
            }
            ui.separator();
            changed |= ui.checkbox(&mut self.prefs.snap_points, t!("Ecken, Enden, Mittelpunkte und Kreise", "Corners, ends, centres and circles")).changed();
            if changed {
                self.prefs.save();
            }
        });
    }

    /// Anzeige: how the bodies look, the build volume, and fitting the view.
    fn look_button(&mut self, ui: &mut egui::Ui) {
        use crate::viewport::Look;
        let looks = [(Look::Shaded, t!("Schattiert", "Shaded")), (Look::XRay, t!("Röntgen", "X-ray")), (Look::Wire, t!("Drahtmodell", "Wireframe"))];
        let look = self.view.style;
        let shown = looks.iter().find(|(l, _)| *l == look).map_or("", |(_, n)| *n);
        let button = self.rail_button(ui, Side::Right, Icon::Volume, t!("Anzeige", "Display"), Some(shown), false, t!("Darstellung, Bauraum, einpassen", "Look, build volume, fit"));
        egui::Popup::menu(&button).align(egui::RectAlign::LEFT_START).gap(10.0).show(|ui| {
            ui.set_min_width(240.0);
            for (l, label) in looks {
                if ui.radio(look == l, label).clicked() {
                    self.view.style = l;
                    self.view.stale = true;
                    ui.close();
                }
            }
            ui.separator();
            let printer = build_volume::printer(&self.prefs).0;
            let mut volume = self.show_volume;
            if ui.checkbox(&mut volume, tf!("Bauraum ({printer})", "Build volume ({printer})")).on_hover_text(t!("Der Drucker ist in den Einstellungen wählbar", "The printer is chosen in the settings")).changed() {
                self.toggle_build_volume();
            }
            ui.separator();
            if ui.add(egui::Button::new((icon_atom(Icon::Fit, style::pal().icon), t!("Alles einpassen", "Fit all"))).shortcut_text("F")).clicked() {
                self.view.fit(&self.session);
                ui.close();
            }
            if ui.add_enabled(self.push.is_some(), egui::Button::new((icon_atom(Icon::ZoomSel, style::pal().icon), t!("Auf die Auswahl zoomen", "Zoom to the selection")))).clicked() {
                self.zoom_to_selection(ui.ctx());
                ui.close();
            }
        });
    }

    /// Under the title: what to do next in the tool in use. Bottom right: how the view is
    /// moved. Bottom middle: a status message, for a while.
    pub(super) fn status(&mut self, ctx: &egui::Context) {
        // a new message (set anywhere) starts its 5 seconds
        if self.status != self.status_seen {
            self.status_seen = self.status.clone();
            self.status_since = ctx.input(|i| i.time);
        }
        // a message goes after 5 s, an error after 10 s (or when something new is started)
        let age = ctx.input(|i| i.time) - self.status_since;
        let lasts = if self.status.1 { ERROR_SECONDS } else { STATUS_SECONDS };
        if age > lasts && !self.status.0.is_empty() {
            // gone for good: the same text set again later (a second "Radius geändert") is a
            // new message, not the one already seen
            self.status = (String::new(), false);
            self.status_seen = self.status.clone();
        }
        let (msg, err) = &self.status;
        let message = !msg.is_empty();
        // the bottom line, or just above a tool bar standing there
        let bar_top = style::take_bar_top(ctx);
        if message {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64((lasts - age).max(0.05)));
            let lift = bar_top.map_or(8.0, |top| ctx.content_rect().bottom() - top + 6.0);
            egui::Area::new(egui::Id::unique("message")).anchor(egui::Align2::CENTER_BOTTOM, [0.0, -lift]).interactable(false).show(ctx, |ui| {
                style::pill().inner_margin(egui::Margin::symmetric(12, 3)).show(ui, |ui| {
                    // a tick or a warning before it, so success and error tell apart without their
                    // colour (red and green look alike to many)
                    let (icon, color) = if *err { (Icon::Warning, style::pal().accent) } else { (Icon::Done, style::pal().ok) };
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        let (r, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                        icons::paint(ui.painter(), r, icon, color);
                        ui.add(egui::Label::new(egui::RichText::new(crate::platform::keys(msg)).size(12.0).color(color)).extend());
                    });
                });
            });
        }
        self.help_line(ctx, bar_top.is_some());
        self.step_hint(ctx);
    }

    /// What the mouse (or fingers) do, in the bottom line on the right: for 10 seconds after the
    /// start and after a sketch begins, then it fades. Not while a tool bar stands at the bottom
    /// (`bar_open`): a wide one reaches under the line, and above it the line would run across
    /// the view cube.
    fn help_line(&mut self, ctx: &egui::Context, bar_open: bool) {
        let now = ctx.input(|i| i.time);
        let sketching = self.sketching();
        // back on the way from the start page, and when a sketch begins
        if self.help_for.is_none_or(|was| sketching && !was) {
            self.help_since = now;
        }
        self.help_for = Some(sketching);
        let left = HELP_SECONDS - (now - self.help_since);
        if left <= 0.0 || bar_open {
            return;
        }
        ctx.request_repaint();
        let help = match (crate::platform::MOBILE, sketching) {
            (true, false) => t!("Ein Finger: drehen · Zwei Finger: verschieben, zusammenziehen: zoomen · Lange drücken: Menü", "One finger: orbit · Two fingers: pan, pinch: zoom · Long press: menu"),
            (true, true) => t!("Ein Finger: zeichnen · Zwei Finger: verschieben, zusammenziehen: zoomen, tippen: abbrechen", "One finger: draw · Two fingers: pan, pinch: zoom, tap: cancel"),
            (false, false) => t!("Linke Maustaste: drehen · Rechte: verschieben, antippen: Menü · Rad: zoomen", "Left mouse: orbit · Right: pan, click: menu · Wheel: zoom"),
            (false, true) => t!("Linke Maustaste: zeichnen · Rechte: verschieben, antippen: abbrechen · Rad: zoomen", "Left mouse: draw · Right: pan, click: cancel · Wheel: zoom"),
        };
        // fades out over the last second
        let color = style::pal().text_dim.gamma_multiply(left.min(1.0) as f32);
        // measured from the screen's real bottom edge: the iPad's home bar area is free for a
        // line of small text, and its safe area would lift it a centimetre
        egui::Area::new(egui::Id::unique("help")).anchor(egui::Align2::RIGHT_BOTTOM, [-EDGE, -4.0]).constrain_to(ctx.viewport_rect()).interactable(false).show(ctx, |ui| {
            ui.add(egui::Label::new(egui::RichText::new(help).size(11.5).color(color)).extend());
        });
    }

    /// What to do next, in a pill under the title (not while the tour, the section bar or the
    /// rename field use that place). On a tablet, a ✕ in it undoes the step begun (the right
    /// click of a mouse).
    fn step_hint(&mut self, ctx: &egui::Context) {
        if self.tour.is_some() || self.section.is_some() || self.rename.is_some() {
            return;
        }
        let Some(title) = ctx.memory(|m| m.area_rect(egui::Id::unique("title"))) else { return };
        let hint = match (self.sketching(), self.tool, &self.pending) {
            (false, _, _) => match self.mode_hint() {
                Some(h) => h,
                None => return,
            },
            (true, Tool::Rectangle, Pending::None) => t!("Rechteck: aufziehen oder zwei Ecken antippen · Maß oder Linie antippen ändert es · Alt+Ziehen dreht", "Rectangle: drag or tap two corners · tap a size or a line to change it · Alt+drag turns"),
            (true, Tool::Rectangle, _) => t!("Rechteck: zweite Ecke setzen oder Breite und Höhe eintippen", "Rectangle: set the second corner or type width and height"),
            (true, Tool::Circle, Pending::None) => t!("Kreis: vom Mittelpunkt aus aufziehen oder antippen · Maß oder Rand antippen ändert es", "Circle: drag or tap from the centre · tap a size or the rim to change it"),
            (true, Tool::Circle, _) => t!("Kreis: Punkt auf dem Rand setzen oder Durchmesser eintippen", "Circle: set a point on the rim or type the diameter"),
            (true, Tool::Line, Pending::Chain(_)) => t!("Linie: nächster Punkt · Startpunkt schließt · Enter beendet", "Line: next point · the start point closes · Enter ends"),
            (true, Tool::Line, _) => t!("Linie: Startpunkt setzen", "Line: set the start point"),
            (true, Tool::Dimension, _) => t!("Bemaßen: Linie oder Kreis antippen, dann Maß eingeben", "Dimension: tap a line or circle, then enter the size"),
            (true, Tool::HorizVert, _) => t!("Linie antippen: sie wird waagrecht bzw. senkrecht", "Tap a line: it becomes horizontal or vertical"),
            (true, Tool::Parallel | Tool::Perpendicular | Tool::Equal | Tool::Tangent | Tool::Coincident | Tool::Midpoint | Tool::Concentric, Pending::Curve(_)) => t!("Zweites Element antippen", "Tap the second item"),
            (true, Tool::Parallel | Tool::Perpendicular | Tool::Equal | Tool::Tangent | Tool::Coincident | Tool::Midpoint | Tool::Concentric, _) => t!("Erstes Element antippen", "Tap the first item"),
            (true, Tool::Extend, _) => t!("Verlängern: Linie nahe dem Ende antippen, das wachsen soll", "Extend: tap a line near the end to grow"),
            (true, Tool::Break, _) => t!("Trennen: Linie antippen, sie wird an ihren Schnittpunkten geteilt", "Split: tap a line, it is cut at its crossings"),
            (true, Tool::Construction, _) => t!("Linie antippen: Konstruktionslinie an/aus", "Tap a line: construction line on/off"),
            (true, Tool::Lock, _) => t!("Linie antippen: sperren/lösen", "Tap a line: lock/unlock"),
            (true, Tool::Arc, Pending::Chain(p)) if p.len() == 1 => t!("Bogen: Endpunkt setzen", "Arc: set the end point"),
            (true, Tool::Arc, Pending::Chain(_)) => t!("Bogen: Wölbung zeigen und antippen", "Arc: show the bulge and tap"),
            (true, Tool::Arc, _) => t!("Bogen: Anfangspunkt setzen", "Arc: set the start point"),
            (true, Tool::Trim, _) => t!("Beschneiden: das Stück antippen, das weg soll", "Trim: tap the piece to remove"),
            (true, Tool::Slot, Pending::From(_)) => t!("Langloch: zweiten Mittelpunkt setzen (oder ziehen)", "Slot: set the second centre (or drag)"),
            (true, Tool::Slot, _) => t!("Langloch: ersten Mittelpunkt setzen, Breite unten", "Slot: set the first centre, width below"),
            (true, Tool::Polygon, Pending::From(_)) => t!("Polygon: eine Ecke setzen", "Polygon: set a corner"),
            (true, Tool::Polygon, _) => t!("Polygon: Mitte setzen, Eckenzahl unten", "Polygon: set the centre, number of corners below"),
            (true, Tool::Offset, _) => t!("Kante versetzen: Linie, Bogen oder Kreis antippen, Abstand unten", "Offset edge: tap a line, arc or circle, distance below"),
            (true, Tool::Corner, _) => t!("Ecke abrunden: Ecken antippen, Radius unten", "Round corner: tap corners, radius below"),
            (true, Tool::Spline, Pending::Chain(_)) => t!("Spline: weitere Punkte; letzten nochmal antippen beendet, ersten schließt", "Spline: more points; tap the last again to end, the first to close"),
            (true, Tool::Spline, _) => t!("Spline: ersten Punkt setzen", "Spline: set the first point"),
            (true, Tool::Text, _) => t!("Text: Wörter unten eintippen, dann den Anfang der Zeile antippen", "Text: type the words below, then tap where the line starts"),
            (true, Tool::Project, _) => t!("Projizieren: Kante oder Fläche eines Körpers antippen", "Project: tap an edge or face of a body"),
            (true, Tool::Select, _) => t!("Auswählen: gelben Mittelpunkt ziehen oder antippen · Linie oder Kreisrand antippen ändert das Maß · Fläche antippen zum Extrudieren", "Select: drag or tap a yellow centre · tap a line or a circle's rim to change its size · tap a region to extrude"),
        };
        let cancel = crate::platform::MOBILE && self.sketching() && self.step_begun();
        let mut cancelled = false;
        egui::Area::new(egui::Id::unique("hint")).pivot(egui::Align2::CENTER_TOP).fixed_pos(title.center_bottom() + egui::vec2(0.0, 8.0)).interactable(cancel).show(ctx, |ui| {
            style::pill().inner_margin(egui::Margin::symmetric(14, 6)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                    icons::paint(ui.painter(), r, Icon::Tips, style::pal().icon);
                    ui.add(egui::Label::new(egui::RichText::new(hint).size(13.0)).extend());
                    if cancel {
                        // (painted: the font has no ✕)
                        let (r, resp) = ui.allocate_exact_size(egui::vec2(32.0, 24.0), egui::Sense::click());
                        let s = egui::Stroke::new(2.0, if resp.hovered() { style::pal().accent } else { style::pal().text_dim });
                        let (c, d) = (r.center(), 5.5);
                        ui.painter().line_segment([c + egui::vec2(-d, -d), c + egui::vec2(d, d)], s);
                        ui.painter().line_segment([c + egui::vec2(-d, d), c + egui::vec2(d, -d)], s);
                        cancelled = resp.on_hover_text(t!("Schritt abbrechen", "Cancel the step")).clicked();
                    }
                });
            });
        });
        if cancelled {
            self.cancel_step();
        }
    }
}

/// A column of buttons at the right edge, `y` down, right-aligned; its rect. The Area itself is
/// laid out right-aligned: an Area grows from its left, so right-aligned content inside a
/// left-aligned Area would stretch it over the whole default width, an invisible strip that
/// swallows taps in the view.
fn right_column(ctx: &egui::Context, id: &'static str, y: f32, add: impl FnOnce(&mut egui::Ui)) -> egui::Rect {
    egui::Area::new(egui::Id::unique(id))
        .anchor(egui::Align2::RIGHT_TOP, [-EDGE, y])
        .layout(egui::Layout::top_down(egui::Align::Max))
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            add(ui);
        })
        .response
        .rect
}

#[cfg(test)]
mod fit_tests {
    use super::*;

    #[test]
    fn rails_shrink_then_take_a_second_column() {
        let (fit, first) = Fit::of(1000.0, 17, 6.0, true);
        assert_eq!((fit.size, first), (RAIL_BUTTON, 17));
        // a 1080p laptop at 125 %: smaller, but one column
        let (fit, first) = Fit::of(676.0, 17, 6.0, true);
        assert!(fit.size < RAIL_BUTTON && fit.size >= RAIL_BUTTON_MIN && first == 17, "{} {first}", fit.size);
        // lower still: the smallest size, the rest in a second column
        let (fit, first) = Fit::of(500.0, 17, 6.0, true);
        assert_eq!((fit.size, first), (RAIL_BUTTON_MIN, 13));
        assert!(first as f32 * (fit.size + fit.gap) + 6.0 <= 500.0);
    }
}
