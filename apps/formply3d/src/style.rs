//! FormPly3D's look: light, airy, floating white panels over a soft grey view,
//! with the coral of the FormPly logo as the only accent. Original to FormPly3D.

use egui::{Color32, CornerRadius, FontFamily, FontId, Margin, Shadow, Stroke, TextStyle, Visuals};

pub const VIEW_TOP: Color32 = Color32::from_rgb(0xF4, 0xF6, 0xF9);
pub const VIEW_BOTTOM: Color32 = Color32::from_rgb(0xDB, 0xE0, 0xE7);
pub const PANEL: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
pub const PANEL_SOFT: Color32 = Color32::from_rgb(0xF4, 0xF5, 0xF7);
pub const LINE: Color32 = Color32::from_rgb(0xE2, 0xE5, 0xEA);
pub const TEXT: Color32 = Color32::from_rgb(0x1F, 0x23, 0x29);
pub const TEXT_DIM: Color32 = Color32::from_rgb(0x5F, 0x66, 0x70);
pub const ICON: Color32 = Color32::from_rgb(0x3A, 0x40, 0x48);
/// Coral of the logo, dark enough for text on white.
pub const ACCENT: Color32 = Color32::from_rgb(0xD6, 0x30, 0x4F);
/// The red inside tool icons: between the accent and a rosé, so it does not glare.
pub const ICON_ACCENT: Color32 = Color32::from_rgb(0xCD, 0x4D, 0x65);
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(0xFD, 0xE9, 0xEC);
pub const OK: Color32 = Color32::from_rgb(0x1F, 0x8A, 0x55);
/// Material taken away (Abziehen) in previews.
pub const CUT: Color32 = Color32::from_rgb(0x2F, 0x6F, 0xDB);

/// A floating white card with a soft shadow.
pub fn card() -> egui::Frame {
    egui::Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(8))
        .shadow(Shadow { offset: [0, 4], blur: 18, spread: 0, color: Color32::from_black_alpha(28) })
}

/// A pill-shaped floating bar.
pub fn pill() -> egui::Frame {
    card().corner_radius(CornerRadius::same(22)).inner_margin(Margin::symmetric(8, 4))
}

/// A PNG as a texture, or none when it does not decode.
pub fn png_texture(ctx: &egui::Context, name: impl Into<String>, png: &[u8]) -> Option<egui::TextureHandle> {
    let icon = eframe::icon_data::from_png_bytes(png).ok()?;
    let image = egui::ColorImage::from_rgba_unmultiplied([icon.width as usize, icon.height as usize], &icon.rgba);
    Some(ctx.load_texture(name, image, egui::TextureOptions::LINEAR))
}

/// The FormPly3D lockup (logo and name, light), decoded once and kept in the context.
pub fn lockup(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let id = egui::Id::unique("lockup");
    if let Some(tex) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return Some(tex);
    }
    let tex = png_texture(ctx, "lockup", include_bytes!("../../../branding/png/lockup/formply3d-lockup-light-600.png"))?;
    ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
    Some(tex)
}

/// Width of a field for a length ("31,725 mm" fits whole).
pub const LENGTH_FIELD: f32 = 84.0;

/// The free middle of the window between the rails, as they were last frame: the right edge of
/// whatever stands on the left (rails, Verlauf) and the left edge of what stands on the right.
pub fn rails(ctx: &egui::Context) -> (f32, f32) {
    let screen = ctx.content_rect();
    ctx.memory(|m| {
        let rect = |n: &str| {
            let id = egui::Id::unique(n);
            m.areas().visible_last_frame(&egui::LayerId::new(egui::Order::Middle, id)).then(|| m.area_rect(id)).flatten()
        };
        let left = ["rail-top", "tools", "tools-sketch", "tools-group", "history", "undo"].iter().filter_map(|n| rect(n)).map(|r| r.right()).fold(screen.left() + 68.0, f32::max);
        let right = ["viewrail", "viewrail-mid", "viewrail-constraints", "bodies"].iter().filter_map(|n| rect(n)).map(|r| r.left()).fold(screen.right() - 68.0, f32::min);
        (left, right)
    })
}

/// The buttons a tool bar ends with: the bar's content names them, the bar draws them in a row
/// of their own under it, in the middle, the main one last.
#[derive(Default)]
pub struct BarButtons {
    main: Option<(String, bool)>,
    cancel: Option<String>,
}

impl BarButtons {
    /// The main button (Fertig, Zeichnen …), filled with the accent; greyed out when not `enabled`.
    pub fn main(&mut self, text: &str, enabled: bool) {
        self.main = Some((text.into(), enabled));
    }

    /// The button that closes the bar without doing anything (Abbrechen, or Fertig where the
    /// bar has nothing to apply).
    pub fn cancel(&mut self, text: &str) {
        self.cancel = Some(text.into());
    }
}

/// Which of a tool bar's buttons was pressed.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pressed {
    pub main: bool,
    pub cancel: bool,
}

/// A bar at the bottom of the view, between the rails: what the tool in use needs (its picks
/// and values), its buttons in a row under them. `id` tells the bars apart.
pub fn tool_bar<R>(ctx: &egui::Context, id: &str, add: impl FnOnce(&mut egui::Ui, &mut BarButtons) -> R) -> (R, Pressed) {
    // in the middle of the screen; moved right only as far as it must to stay clear of the left
    // rail (wider while sketching). Never wider than the room right of the rail: what does not
    // fit goes on a second row (an iPad held upright)
    let screen = ctx.content_rect();
    let strip_right = rails(ctx).0;
    let room = screen.right() - strip_right - 2.0 * 12.0 - 2.0 * 14.0;
    let area = egui::Id::unique(id);
    let width = ctx.memory(|m| m.area_rect(area)).map_or(0.0, |r| r.width());
    let x = screen.center().x.max(strip_right + 12.0 + width / 2.0);
    // level with undo and redo in the corner
    let shown = egui::Area::new(area)
        .pivot(egui::Align2::CENTER_BOTTOM)
        .fixed_pos(egui::pos2(x, screen.bottom() - 12.0))
        .show(ctx, |ui| {
            pill()
                .inner_margin(egui::Margin::symmetric(14, 8))
                .show(ui, |ui| {
                    ui.set_max_width(room);
                    let mut buttons = BarButtons::default();
                    let r = ui
                        .horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.y = 8.0;
                            add(ui, &mut buttons)
                        })
                        .inner;
                    (r, button_row(ui, area.with("buttons"), buttons))
                })
                .inner
        });
    let top = shown.response.rect.top();
    ctx.data_mut(|d| {
        let lowest = d.get_temp::<f32>(bar_top_id()).map_or(top, |t| t.min(top));
        d.insert_temp(bar_top_id(), lowest);
    });
    shown.inner
}

/// A tool bar's buttons, side by side in the middle of the bar (centred by their width last frame).
fn button_row(ui: &mut egui::Ui, id: egui::Id, buttons: BarButtons) -> Pressed {
    let mut pressed = Pressed::default();
    if buttons.main.is_none() && buttons.cancel.is_none() {
        return pressed;
    }
    let width = ui.ctx().data(|d| d.get_temp::<f32>(id)).unwrap_or(0.0);
    // the middle of what the bar shows above: the row of picks and values
    let above = ui.min_rect().width();
    // a grey line across that row, like the upright one between its parts
    let (line, _) = ui.allocate_exact_size(egui::vec2(above, 1.0), egui::Sense::hover());
    ui.painter().hline(line.x_range(), line.center().y, ui.visuals().widgets.noninteractive.bg_stroke);
    let row = ui.horizontal(|ui| {
        ui.add_space(((above - width) / 2.0).max(0.0));
        let start = ui.cursor().left();
        if let Some(text) = &buttons.cancel {
            pressed.cancel = ui.button(text).clicked();
        }
        if let Some((text, enabled)) = &buttons.main {
            pressed.main = main_button(ui, text, *enabled);
        }
        ui.min_rect().right() - start
    });
    ui.ctx().data_mut(|d| d.insert_temp(id, row.inner));
    pressed
}

fn bar_top_id() -> egui::Id {
    egui::Id::unique("tool-bar-top")
}

/// The top of the tool bars shown this frame, if any (asked once, after the bars): what floats
/// in the bottom middle goes above them.
pub fn take_bar_top(ctx: &egui::Context) -> Option<f32> {
    ctx.data_mut(|d| d.remove_temp::<f32>(bar_top_id()))
}

/// The main button of a bar or dialog, filled with the accent: whether it was pressed.
pub fn main_button(ui: &mut egui::Ui, text: &str, enabled: bool) -> bool {
    ui.add_enabled(enabled, egui::Button::new(egui::RichText::new(text).color(Color32::WHITE)).fill(ACCENT).corner_radius(14.0)).clicked()
}

/// A grey pill for the other actions beside the main button, so they read as buttons.
pub fn pill_button<'a>(ui: &mut egui::Ui, content: impl egui::IntoAtoms<'a>) -> egui::Response {
    ui.add(egui::Button::new(content).fill(LINE).corner_radius(14.0))
}

/// A quiet label: a field's name, a unit, what to do next.
pub fn dim(ui: &mut egui::Ui, text: impl Into<String>) {
    ui.label(egui::RichText::new(text).color(TEXT_DIM));
}

/// How much larger than on the desktop a tablet draws everything, for fingers.
const FINGER_ZOOM: f32 = 1.15;

/// The smallest screen (points) the layout is made for: the tool columns never scroll.
const LAYOUT_MIN: egui::Vec2 = egui::vec2(900.0, 560.0);

/// On a tablet or phone: finger-sized, but never larger than lets the whole layout fit the
/// screen (a phone draws it smaller). Follows the screen as it turns.
pub fn fit(ctx: &egui::Context) {
    let screen = ctx.content_rect().size() * ctx.zoom_factor();
    let zoom = FINGER_ZOOM.min(screen.x / LAYOUT_MIN.x).min(screen.y / LAYOUT_MIN.y);
    if zoom.is_finite() && zoom > 0.0 && (zoom - ctx.zoom_factor()).abs() > 0.01 {
        ctx.set_zoom_factor(zoom);
    }
}

pub fn install(ctx: &egui::Context) {
    // on a tablet everything a little larger, for fingers (see fit)
    if crate::platform::MOBILE {
        ctx.set_zoom_factor(FINGER_ZOOM);
        // a fingertip wobbles: a tap still counts as one when it moved a little, and a widget
        // reacts a few points beyond its edge
        ctx.options_mut(|o| o.input_options.max_click_dist = 14.0);
        ctx.all_styles_mut(|s| s.interaction.interact_radius = 8.0);
    }
    let mut v = Visuals::light();
    v.panel_fill = PANEL;
    v.window_fill = PANEL;
    v.extreme_bg_color = PANEL_SOFT;
    v.faint_bg_color = PANEL_SOFT;
    v.override_text_color = Some(TEXT);
    v.selection.bg_fill = ACCENT_SOFT;
    v.selection.stroke = Stroke::new(1.0, ACCENT);
    v.hyperlink_color = ACCENT;
    v.window_corner_radius = CornerRadius::same(14);
    v.menu_corner_radius = CornerRadius::same(12);
    v.window_stroke = Stroke::new(1.0, LINE);
    v.window_shadow = Shadow { offset: [0, 6], blur: 24, spread: 0, color: Color32::from_black_alpha(30) };
    v.popup_shadow = Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(26) };
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open, &mut v.widgets.noninteractive] {
        w.corner_radius = CornerRadius::same(10);
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    // buttons show as light grey pills at rest, like the fields: a finger has no hover to find them
    v.widgets.inactive.weak_bg_fill = PANEL_SOFT;
    v.widgets.inactive.bg_fill = PANEL_SOFT;
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    v.widgets.hovered.weak_bg_fill = LINE;
    v.widgets.hovered.bg_fill = PANEL_SOFT;
    v.widgets.hovered.bg_stroke = Stroke::NONE;
    v.widgets.active.weak_bg_fill = ACCENT_SOFT;
    v.widgets.active.bg_stroke = Stroke::NONE;
    // the same light look whatever theme the system asks for (else egui's own blue selection
    // shows up when Windows switches between light and dark)
    ctx.set_visuals_of(egui::Theme::Light, v.clone());
    ctx.set_visuals_of(egui::Theme::Dark, v);
    ctx.set_theme(egui::ThemePreference::Light);

    ctx.all_styles_mut(|s| {
        // texts are read, not copied: a click on one does not select it
        s.interaction.selectable_labels = false;
        s.spacing.item_spacing = egui::vec2(6.0, 6.0);
        s.spacing.button_padding = egui::vec2(10.0, 6.0);
        s.spacing.interact_size.y = 30.0;
        s.text_styles.insert(TextStyle::Heading, FontId::new(15.0, FontFamily::Proportional));
        s.text_styles.insert(TextStyle::Body, FontId::new(13.5, FontFamily::Proportional));
        s.text_styles.insert(TextStyle::Button, FontId::new(13.5, FontFamily::Proportional));
        s.text_styles.insert(TextStyle::Small, FontId::new(10.5, FontFamily::Proportional));
    });
}

/// Shows `window` (while `open`) over a layer that takes every tap beside it: nothing behind the
/// window reacts any more (a near miss of its X used to press the button below), and that tap
/// closes the window like its X. `salt` tells the layers of different windows apart.
pub fn window_over<R>(ctx: &egui::Context, salt: &str, open: &mut bool, window: egui::Window<'_>, add: impl FnOnce(&mut egui::Ui) -> R) {
    if !*open {
        return;
    }
    // a tap beside an open list (a choice box in the window) only closes the list
    let popup = egui::Popup::is_any_open(ctx);
    // shown before the window, so the window opens above it
    let beside = egui::Area::new(egui::Id::unique(("beside", salt)))
        .fixed_pos(egui::Pos2::ZERO)
        .movable(false)
        .constrain(false)
        .show(ctx, |ui| ui.allocate_rect(ctx.viewport_rect(), egui::Sense::click()))
        .inner;
    if let Some(shown) = window.open(open).show(ctx, add) {
        // the window stays above the layer, and the layers below it take no input
        ctx.move_to_top(shown.response.layer_id);
        ctx.memory_mut(|m| m.set_modal_layer(beside.layer_id));
    }
    if beside.clicked() && !popup {
        *open = false;
    }
}

#[cfg(test)]
mod beside_tests {
    use super::window_over;

    /// One frame with a button behind and a window over it, with these input events.
    /// Returns (button behind clicked, window to close).
    fn frame(ctx: &egui::Context, events: Vec<egui::Event>) -> (bool, bool) {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))), events, ..Default::default() };
        let (mut behind, mut close) = (false, false);
        let mut out = ctx.run_ui(input, |ui| {
            let ctx = ui.ctx().clone();
            egui::CentralPanel::default().show(ui, |ui| {
                behind = ui.put(egui::Rect::from_min_size(egui::pos2(20.0, 20.0), egui::vec2(120.0, 40.0)), egui::Button::new("dahinter")).clicked();
            });
            let mut open = true;
            window_over(&ctx, "test", &mut open, egui::Window::new("Fenster").collapsible(false).resizable(false).fixed_pos(egui::pos2(300.0, 200.0)), |ui| {
                ui.label("Inhalt");
            });
            close = !open;
        });
        // nothing paints here: the font textures are not needed
        out.textures_delta.clear();
        (behind, close)
    }

    fn tap(ctx: &egui::Context, at: egui::Pos2) -> (bool, bool) {
        let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        frame(ctx, vec![egui::Event::PointerMoved(at), button(true)]);
        frame(ctx, vec![button(false)])
    }

    #[test]
    fn a_tap_beside_closes_and_reaches_nothing_behind() {
        let ctx = egui::Context::default();
        for _ in 0..3 {
            frame(&ctx, Vec::new());
        }
        assert_eq!(tap(&ctx, egui::pos2(310.0, 230.0)), (false, false), "inside the window");
        assert_eq!(tap(&ctx, egui::pos2(60.0, 40.0)), (false, true), "on the button behind");
        assert_eq!(tap(&ctx, egui::pos2(700.0, 550.0)), (false, true), "on empty ground");
    }
}
