//! Ziffernblock and keyboard: on the iPad a number field gets the app's own small keypad instead
//! of the system keyboard, which would cover half the screen. It floats above everything and can
//! be moved by its title bar. Its taps never reach egui: they are taken out of the raw input and
//! turned into key presses for the field, so the field keeps its focus (a field that applies its
//! value when it loses focus would otherwise apply half a number). A text field still gets the
//! system keyboard, and its window moves up to stay above it.

use super::*;
use egui::emath::TSTransform;

/// A key of the keypad.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
    Char(char),
    Back,
    Enter,
}

/// Rows of the keypad: label, key and width in key widths.
const ROWS: [&[(&str, Key, f32)]; 4] = [
    &[("7", Key::Char('7'), 1.0), ("8", Key::Char('8'), 1.0), ("9", Key::Char('9'), 1.0), ("", Key::Back, 1.0)],
    &[("4", Key::Char('4'), 1.0), ("5", Key::Char('5'), 1.0), ("6", Key::Char('6'), 1.0), ("−", Key::Char('-'), 1.0)],
    &[("1", Key::Char('1'), 1.0), ("2", Key::Char('2'), 1.0), ("3", Key::Char('3'), 1.0), (",", Key::Char(','), 1.0)],
    &[("0", Key::Char('0'), 2.0), ("", Key::Enter, 2.0)],
];

const KEY: f32 = 54.0;
const GAP: f32 = 6.0;
const TITLE: f32 = 30.0;
const PAD: f32 = 10.0;

/// The keypad's state between frames.
pub(super) struct Keypad {
    /// The number field it types into, while it is up.
    target: Option<egui::Id>,
    /// Its top left corner, and the window whose fields it was moved by hand for (it stays where
    /// it was put while that tool's bar is up).
    pos: Option<egui::Pos2>,
    moved_for: Option<egui::LayerId>,
    /// Last frame's whole keypad, title bar, close button and keys (for the taps).
    whole: egui::Rect,
    title: egui::Rect,
    close: egui::Rect,
    keys: Vec<(egui::Rect, Key)>,
    /// The key held down, or the grab point in the title bar while moving.
    held: Option<Key>,
    closing: bool,
    grab: Option<egui::Vec2>,
    /// How far a text field's window is moved up above the keyboard, and which window.
    lifted: Option<(egui::LayerId, f32)>,
}

/// Marks the field `id` as one for numbers (the keypad's, not the keyboard's). Called while
/// the field is laid out, every frame.
pub(super) fn mark_number(ctx: &egui::Context, id: egui::Id) {
    let frame = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        let marks = d.get_temp_mut_or_default::<(u64, Vec<egui::Id>)>(egui::Id::unique("number_fields"));
        if marks.0 != frame {
            *marks = (frame, Vec::new());
        }
        marks.1.push(id);
    });
}

/// Whether the field typed into is a number field (it gets the keypad).
pub(crate) fn number_focused(ctx: &egui::Context) -> bool {
    ctx.memory(|m| m.focused()).is_some_and(|id| is_number(ctx, id))
}

fn is_number(ctx: &egui::Context, id: egui::Id) -> bool {
    let frame = ctx.cumulative_pass_nr();
    ctx.data(|d| d.get_temp::<(u64, Vec<egui::Id>)>(egui::Id::unique("number_fields")).is_some_and(|(f, ids)| f == frame && ids.contains(&id)))
}

/// Whether the field `id` has the focus now and did not have it in the pass before, however it
/// got it. (egui's own `gained_focus` misses a focus asked for after the field was laid out, as
/// a tool bar does for its value when it opens.)
fn focus_gained(ui: &egui::Ui, id: egui::Id, focused: bool) -> bool {
    if !focused {
        return false;
    }
    let pass = ui.ctx().cumulative_pass_nr();
    let last = ui.data_mut(|d| std::mem::replace(d.get_temp_mut_or_insert_with(id.with("focused-in-pass"), || 0u64), pass));
    last + 1 < pass
}

/// Adds `field`, a one-line field for a number (a length, an angle, a count): on the iPad it
/// gets the keypad. Its value is selected whenever it gets the focus (click, tap, Tab, a tool
/// opening), so typing replaces it; a second click places the cursor.
pub(super) fn number(ui: &mut egui::Ui, field: egui::TextEdit<'_>) -> egui::Response {
    let mut out = field.show(ui);
    let r = out.response.response;
    mark_number(ui.ctx(), r.id);
    let pending = r.id.with("select-on-focus");
    if focus_gained(ui, r.id, r.has_focus()) {
        ui.data_mut(|d| d.insert_temp(pending, true));
    }
    // only once the press is over: egui places the cursor where the pointer went down and would
    // undo a selection made in the same frame. A range the user dragged out is kept.
    if r.has_focus() && ui.data(|d| d.get_temp::<bool>(pending).unwrap_or(false)) && !ui.input(|i| i.pointer.any_down()) {
        ui.data_mut(|d| d.remove::<bool>(pending));
        if out.state.cursor.char_range().is_none_or(|c| c.is_empty()) {
            out.state.cursor.set_char_range(Some(egui::text::CCursorRange::select_all(&out.galley)));
            out.state.store(ui.ctx(), r.id);
        }
    } else if !r.has_focus() {
        ui.data_mut(|d| d.remove::<bool>(pending));
    }
    r
}

/// Adds a [`egui::DragValue`], whose typing goes to the keypad on the iPad.
pub(super) fn number_drag(ui: &mut egui::Ui, enabled: bool, field: egui::DragValue<'_>) -> egui::Response {
    let r = ui.add_enabled(enabled, field);
    mark_number(ui.ctx(), r.id);
    r
}

impl Default for Keypad {
    fn default() -> Keypad {
        let none = egui::Rect::NOTHING;
        Keypad { target: None, pos: None, moved_for: None, whole: none, title: none, close: none, keys: Vec::new(), held: None, closing: false, grab: None, lifted: None }
    }
}

fn key_event(key: egui::Key, pressed: bool) -> egui::Event {
    egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE }
}

impl Keypad {
    /// Before egui sees the input: the keypad's taps and drags become key presses and moves.
    pub(super) fn filter(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let Some(target) = self.target else { return };
        let mut events = Vec::with_capacity(raw.events.len());
        let ours = |s: &Self, p: egui::Pos2| s.whole.contains(p) || s.held.is_some() || s.closing || s.grab.is_some();
        for ev in std::mem::take(&mut raw.events) {
            match &ev {
                egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, .. } if self.whole.contains(*pos) => {
                    if self.close.contains(*pos) {
                        self.closing = true;
                    } else if self.title.contains(*pos) {
                        self.grab = Some(*pos - self.whole.min);
                    } else {
                        self.held = self.keys.iter().find(|(r, _)| r.contains(*pos)).map(|(_, k)| *k);
                    }
                }
                egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, .. } if ours(self, *pos) => {
                    if std::mem::take(&mut self.closing) && self.close.contains(*pos) {
                        ctx.memory_mut(|m| m.surrender_focus(target));
                    }
                    if let Some(k) = self.held.take()
                        && self.keys.iter().any(|(r, kk)| *kk == k && r.expand(8.0).contains(*pos))
                    {
                        match k {
                            Key::Char(c) => events.push(egui::Event::Text(c.to_string())),
                            Key::Back => events.extend([key_event(egui::Key::Backspace, true), key_event(egui::Key::Backspace, false)]),
                            Key::Enter => events.extend([key_event(egui::Key::Enter, true), key_event(egui::Key::Enter, false)]),
                        }
                    }
                    self.grab = None;
                }
                egui::Event::PointerMoved(pos) if ours(self, *pos) => {
                    if let Some(g) = self.grab {
                        self.pos = Some(*pos - g);
                        self.moved_for = ctx.read_response(target).map(|f| f.layer_id);
                    }
                }
                egui::Event::Touch { pos, .. } if ours(self, *pos) => {}
                _ => events.push(ev),
            }
        }
        raw.events = events;
    }

    /// After the frame: up while a number field has focus (and the system keyboard then stays
    /// down); a text field's window moved above the keyboard.
    pub(super) fn show(&mut self, ctx: &egui::Context) {
        let focused = ctx.memory(|m| m.focused());
        self.lift_above_keyboard(ctx, focused);
        let target = focused.filter(|id| is_number(ctx, *id));
        if target != self.target {
            self.held = None;
            self.grab = None;
        }
        self.target = target;
        if target.is_none() {
            self.whole = egui::Rect::NOTHING;
            self.keys.clear();
            return;
        }
        ctx.output_mut(|o| o.ime = None);
        let width = 4.0 * KEY + 3.0 * GAP + 2.0 * PAD;
        let height = TITLE + 4.0 * KEY + 3.0 * GAP + 2.0 * PAD;
        let screen = ctx.content_rect();
        // over the middle of the field it types into, above its bar, clear of the tool columns
        // at the sides; where it was put by hand while that bar stays up
        let field = target.and_then(|id| ctx.read_response(id));
        let by_hand = field.as_ref().is_some_and(|f| Some(f.layer_id) == self.moved_for);
        let pos = match (self.pos, field) {
            (Some(p), _) if by_hand => p,
            (_, Some(f)) => {
                let bar = ctx.memory(|m| m.area_rect(f.layer_id.id)).unwrap_or(f.rect);
                let rails = 130.0_f32.min((screen.width() - width) / 2.0).max(0.0);
                egui::pos2((f.rect.center().x - width / 2.0).clamp(screen.left() + rails, screen.right() - rails - width), bar.top() - height - 12.0)
            }
            (p, None) => p.unwrap_or(screen.right_bottom() - egui::vec2(width + 16.0, height + 110.0)),
        };
        // kept on the screen, also after a turn of the iPad
        let pos = egui::pos2(pos.x.clamp(screen.left(), (screen.right() - width).max(screen.left())), pos.y.clamp(screen.top(), (screen.bottom() - height).max(screen.top())));
        self.pos = Some(pos);
        let whole = egui::Rect::from_min_size(pos, egui::vec2(width, height));
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("keypad")));
        painter.add(egui::epaint::RectShape::filled(whole.translate(egui::vec2(0.0, 3.0)), 14.0, egui::Color32::from_black_alpha(28)));
        painter.rect(whole, 14.0, style::pal().panel, egui::Stroke::new(1.0, style::pal().line), egui::StrokeKind::Inside);
        self.title = egui::Rect::from_min_size(pos, egui::vec2(width, TITLE + PAD));
        self.close = egui::Rect::from_center_size(egui::pos2(whole.right() - PAD - 12.0, pos.y + PAD + TITLE / 2.0 - 2.0), egui::vec2(28.0, 28.0));
        // grip in the middle of the title bar
        for dx in [-12.0, -4.0, 4.0, 12.0] {
            painter.circle_filled(egui::pos2(whole.center().x + dx, pos.y + PAD + 8.0), 2.0, style::pal().line);
        }
        painter.text(egui::pos2(whole.left() + PAD + 4.0, pos.y + PAD + TITLE / 2.0 - 2.0), egui::Align2::LEFT_CENTER, t!("Zahl", "Number"), egui::FontId::proportional(13.0), style::pal().text_dim);
        cross(&painter, self.close.center(), 5.0, style::pal().text_dim);
        self.keys.clear();
        let mut y = pos.y + PAD + TITLE;
        for row in ROWS {
            let mut x = whole.left() + PAD;
            for (label, key, span) in row {
                let w = KEY * span + GAP * (span - 1.0);
                let r = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, KEY));
                let held = self.held == Some(*key);
                let (fill, text) = match key {
                    Key::Enter => (if held { style::pal().accent_fill.gamma_multiply(0.8) } else { style::pal().accent_fill }, egui::Color32::WHITE),
                    _ => (if held { style::pal().accent_soft } else { style::pal().panel_soft }, style::pal().text),
                };
                painter.rect_filled(r, 10.0, fill);
                match key {
                    Key::Back => backspace(&painter, r.center(), text),
                    Key::Enter => enter(&painter, r.center(), text),
                    Key::Char(_) => {
                        painter.text(r.center(), egui::Align2::CENTER_CENTER, *label, egui::FontId::proportional(22.0), text);
                    }
                }
                self.keys.push((r, *key));
                x += w + GAP;
            }
            y += KEY + GAP;
        }
        self.whole = whole;
    }

    /// A text field below the system keyboard: its window moves up until the field is above it.
    fn lift_above_keyboard(&mut self, ctx: &egui::Context, focused: Option<egui::Id>) {
        let keyboard = crate::platform::keyboard_height(ctx.egui_wants_keyboard_input()) / ctx.zoom_factor();
        let field = focused.filter(|id| !is_number(ctx, *id)).and_then(|id| ctx.read_response(id));
        let want = field.filter(|_| keyboard > 0.0).map(|f| {
            let visible = ctx.viewport_rect().bottom() - keyboard - 16.0;
            (f.layer_id, (f.rect.bottom() - visible).max(0.0))
        });
        let want = want.filter(|(_, dy)| *dy > 0.5);
        if want != self.lifted {
            if let Some((layer, _)) = self.lifted {
                ctx.set_transform_layer(layer, TSTransform::IDENTITY);
            }
            if let Some((layer, dy)) = want {
                ctx.set_transform_layer(layer, TSTransform::from_translation(egui::vec2(0.0, -dy)));
            }
            self.lifted = want;
            ctx.request_repaint();
        }
        if focused.is_some() && crate::platform::MOBILE {
            // the keyboard's height comes from the system a moment after the focus
            ctx.request_repaint_after(std::time::Duration::from_millis(150));
        }
    }
}

/// The keys' symbols, drawn (the font has no ⌫, ↵ or ✕).
fn cross(p: &egui::Painter, c: egui::Pos2, r: f32, color: egui::Color32) {
    let s = egui::Stroke::new(1.8, color);
    p.line_segment([c + egui::vec2(-r, -r), c + egui::vec2(r, r)], s);
    p.line_segment([c + egui::vec2(-r, r), c + egui::vec2(r, -r)], s);
}

fn backspace(p: &egui::Painter, c: egui::Pos2, color: egui::Color32) {
    let s = egui::Stroke::new(1.8, color);
    let pts = [(-13.0, 0.0), (-6.0, -8.0), (12.0, -8.0), (12.0, 8.0), (-6.0, 8.0), (-13.0, 0.0)].map(|(x, y)| c + egui::vec2(x, y));
    p.add(egui::Shape::line(pts.to_vec(), s));
    cross(p, c + egui::vec2(3.0, 0.0), 3.5, color);
}

fn enter(p: &egui::Painter, c: egui::Pos2, color: egui::Color32) {
    let s = egui::Stroke::new(2.2, color);
    let (corner, tip) = (c + egui::vec2(10.0, -8.0), c + egui::vec2(-10.0, 4.0));
    p.add(egui::Shape::line(vec![corner, corner + egui::vec2(0.0, 12.0), tip], s));
    p.add(egui::Shape::line(vec![tip + egui::vec2(6.0, -6.0), tip, tip + egui::vec2(6.0, 6.0)], s));
}
