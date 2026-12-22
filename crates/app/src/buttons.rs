//! The colours of the buttons ("Clear Sight", ADR 0007 point 7, T745): white tool buttons with a dark
//! border and near-black icons, whose second colour is blue, vermilion or green in turn, and blue push
//! buttons. The three accents are the Okabe-Ito colours, which colour-blind people can tell apart, the last
//! two darkened until they stand out from white.
//!
//! egui draws drop-down lists, number boxes and buttons with the same style, so push buttons are named as
//! such: `ui.push_button("OK")`, or `push(Button::new("OK"))` where a widget is needed.

use eframe::egui::{
    Button, Color32, CornerRadius, IntoAtoms, Painter, Rect, Response, RichText, Stroke, StrokeKind, Ui, Widget,
    style::WidgetVisuals,
};

/// The main lines of an icon.
pub const ICON: Color32 = Color32::from_rgb(17, 17, 17);
pub const ICON_OFF: Color32 = Color32::from_rgb(156, 156, 156);
/// The second colour of an icon; the buttons of a bar take turns.
pub const ACCENTS: [Color32; 3] =
    [Color32::from_rgb(0, 114, 178), Color32::from_rgb(200, 85, 0), Color32::from_rgb(0, 138, 100)];
pub const ACCENT_OFF: Color32 = Color32::from_rgb(184, 184, 184);

const RADIUS: CornerRadius = CornerRadius::same(2);

/// The box of a button: fill, border and text.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Face {
    fill: Color32,
    line: Color32,
    text: Color32,
}

const fn face(fill: Color32, line: Color32, text: Color32) -> Face {
    Face { fill, line, text }
}

const TOOL: Face = face(Color32::WHITE, Color32::from_rgb(77, 77, 77), ICON);
const TOOL_HOVER: Face = face(Color32::from_rgb(255, 241, 184), ICON, ICON);
const TOOL_ON: Face = face(Color32::from_rgb(191, 224, 247), Color32::from_rgb(0, 84, 133), ICON);
const OFF: Face = face(Color32::from_rgb(243, 243, 243), Color32::from_rgb(196, 196, 196), ICON_OFF);
/// [`OFF`] before egui fades a greyed widget by half: over a white window the result is [`OFF`].
const PUSH_OFF: Face =
    face(Color32::from_rgb(231, 231, 231), Color32::from_rgb(137, 137, 137), Color32::from_rgb(69, 69, 69));
const PUSH: Face = face(Color32::from_rgb(0, 114, 178), Color32::from_rgb(0, 58, 92), Color32::WHITE);
const PUSH_HOVER: Face = face(Color32::from_rgb(0, 95, 150), Color32::from_rgb(0, 40, 64), Color32::WHITE);
const PUSH_DOWN: Face = face(Color32::from_rgb(0, 72, 114), Color32::from_rgb(0, 40, 64), Color32::WHITE);

/// What a tool button shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Off,
    Rest,
    Hover,
    /// Switched on, or held down.
    On,
}

impl Tool {
    pub fn of(response: &Response, enabled: bool, on: bool) -> Tool {
        if on || (enabled && response.is_pointer_button_down_on()) {
            Tool::On
        } else if !enabled {
            Tool::Off
        } else if response.hovered() || response.has_focus() {
            Tool::Hover
        } else {
            Tool::Rest
        }
    }
}

/// Draws the box behind the icon of a tool button that fills `rect`.
pub fn tool_face(painter: &Painter, rect: Rect, state: Tool) {
    let f = match state {
        Tool::Off => OFF,
        Tool::Rest => TOOL,
        Tool::Hover => TOOL_HOVER,
        Tool::On => TOOL_ON,
    };
    painter.rect(rect.shrink(1.0), RADIUS, f.fill, Stroke::new(1.0_f32, f.line), StrokeKind::Inside);
}

/// Runs `add` with the widgets of `ui` in the given faces (at rest, under the mouse, held down). Unlike
/// `Ui::scope` this leaves the layout and the ids of the widgets as they are.
fn with_faces<R>(ui: &mut Ui, [rest, hover, down]: [Face; 3], add: impl FnOnce(&mut Ui) -> R) -> R {
    let old = ui.style().clone();
    ui.visuals_mut().override_text_color = None;
    let w = &mut ui.visuals_mut().widgets;
    let set = |v: &mut WidgetVisuals, f: Face| {
        v.weak_bg_fill = f.fill;
        v.bg_stroke = Stroke::new(1.0_f32, f.line);
        v.fg_stroke.color = f.text;
        v.corner_radius = RADIUS;
    };
    set(&mut w.inactive, rest);
    set(&mut w.noninteractive, rest);
    set(&mut w.hovered, hover);
    set(&mut w.active, down);
    set(&mut w.open, down);
    let result = add(ui);
    ui.set_style(old);
    result
}

/// A letter in the colour that a button of the Format bar sets. A light colour, which would be lost on the
/// white face, gets a dark ground.
pub fn colour_letter(letter: &str, colour: Color32) -> RichText {
    let text = RichText::new(letter).strong().color(colour);
    let [r, g, b, _] = colour.to_array().map(u32::from);
    if r * 299 + g * 587 + b * 114 > 190_000 { text.background_color(ICON) } else { text }
}

/// Draws the framed button that `add` adds as a tool button (the letter buttons of the Format bar).
pub fn as_tool<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    with_faces(ui, [TOOL, TOOL_HOVER, TOOL_ON], add)
}

/// Draws the framed widget that `add` adds as a push button. An entry of a menu stays an entry of a menu.
pub fn as_push<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    // egui's own mark of a menu: its entries have no box until the mouse is over them.
    if ui.visuals().widgets.inactive.weak_bg_fill == Color32::TRANSPARENT {
        add(ui)
    } else if ui.is_enabled() {
        with_faces(ui, [PUSH, PUSH_HOVER, PUSH_DOWN], add)
    } else {
        with_faces(ui, [PUSH_OFF; 3], add)
    }
}

/// A push button as a widget, for `ui.add`, `ui.add_enabled` and `ui.add_sized`.
pub struct Push<'a>(Button<'a>);

pub fn push(button: Button<'_>) -> Push<'_> {
    Push(button)
}

impl Widget for Push<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        as_push(ui, |ui| ui.add(self.0))
    }
}

/// `ui.push_button("OK")`: a button that does something when pressed, as in the windows.
pub trait PushButton {
    fn push_button<'a>(&mut self, text: impl IntoAtoms<'a>) -> Response;
    fn small_push_button<'a>(&mut self, text: impl IntoAtoms<'a>) -> Response;
}

impl PushButton for Ui {
    fn push_button<'a>(&mut self, text: impl IntoAtoms<'a>) -> Response {
        self.add(push(Button::new(text)))
    }

    fn small_push_button<'a>(&mut self, text: impl IntoAtoms<'a>) -> Response {
        self.add(push(Button::new(text).small()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui;

    /// Contrast of two opaque colours after WCAG 2.
    fn contrast(a: Color32, b: Color32) -> f32 {
        let light = |c: Color32| {
            let [r, g, b, _] = egui::Rgba::from(c).to_array();
            0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
        };
        let (a, b) = (light(a), light(b));
        a.max(b) / a.min(b)
    }

    #[test]
    fn icons_and_texts_stand_out_from_every_face() {
        for f in [TOOL, TOOL_HOVER, TOOL_ON, PUSH, PUSH_HOVER, PUSH_DOWN] {
            assert!(contrast(f.fill, f.text) >= 4.5, "{f:?}");
            assert!(contrast(f.fill, f.line).max(contrast(Color32::WHITE, f.fill)) >= 3.0, "{f:?}");
        }
        for accent in ACCENTS {
            assert!(contrast(TOOL.fill, accent) >= 3.0, "{accent:?}");
        }
        // A greyed button is weaker than a live one and can still be read.
        assert!((2.0..3.0).contains(&contrast(OFF.fill, OFF.text)));
    }

    /// The boxes (fill, border) and the texts that a frame draws.
    fn drawn(add: impl FnMut(&mut Ui)) -> (Vec<(Color32, Color32)>, Vec<Color32>) {
        fn walk(s: &egui::Shape, boxes: &mut Vec<(Color32, Color32)>, texts: &mut Vec<Color32>) {
            match s {
                egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, boxes, texts)),
                egui::Shape::Rect(r) if r.fill.a() > 0 => boxes.push((r.fill, r.stroke.color)),
                egui::Shape::Text(t) => texts.push(t.override_text_color.unwrap_or(t.fallback_color)),
                _ => {}
            }
        }
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        let mut add = add;
        let mut frame = || {
            ctx.run(egui::RawInput::default(), |ctx| {
                egui::Area::new("a".into()).fade_in(false).show(ctx, |ui| add(ui));
            })
        };
        // egui only measures an area in its first frame.
        frame();
        let out = frame();
        let (mut boxes, mut texts) = (Vec::new(), Vec::new());
        out.shapes.iter().for_each(|s| walk(&s.shape, &mut boxes, &mut texts));
        (boxes, texts)
    }

    #[test]
    fn only_the_push_button_is_blue_and_the_next_widgets_keep_their_look() {
        let (mut number, mut tick) = (1.0, false);
        let (boxes, texts) = drawn(|ui| {
            ui.push_button("OK");
            ui.add(egui::DragValue::new(&mut number));
            ui.checkbox(&mut tick, "Tick");
        });
        let grey = (Color32::from_rgb(225, 225, 225), crate::theme::BORDER);
        assert_eq!(boxes, [(PUSH.fill, PUSH.line), grey, grey]);
        assert_eq!(texts, [Color32::WHITE, Color32::BLACK, Color32::BLACK]);
    }

    #[test]
    fn a_light_letter_gets_a_dark_ground() {
        for (colour, ground) in [(Color32::WHITE, true), (Color32::YELLOW, true), (Color32::RED, false)] {
            let expected = RichText::new("A").strong().color(colour);
            let expected = if ground { expected.background_color(ICON) } else { expected };
            assert_eq!(colour_letter("A", colour), expected, "{colour:?}");
        }
    }

    #[test]
    fn a_menu_entry_stays_a_menu_entry() {
        let (boxes, texts) = drawn(|ui| {
            egui::containers::menu::menu_style(ui.style_mut());
            ui.push_button("Copy");
        });
        assert_eq!((boxes, texts), (vec![], vec![Color32::BLACK]));
    }

    #[test]
    fn a_greyed_push_button_looks_like_a_greyed_tool_button() {
        let (boxes, texts) = drawn(|ui| {
            assert_eq!(ui.visuals().disabled_alpha(), 0.5);
            ui.add_enabled(false, push(Button::new("OK")));
        });
        let over = |c: Color32, back: u8| {
            let [r, g, b, a] = c.to_array();
            assert!(r == g && g == b, "{c:?} is grey");
            r as i32 + back as i32 * (255 - a as i32) / 255
        };
        let near = |a: i32, b: Color32| assert!((a - b.r() as i32).abs() <= 3, "{a} {b:?}");
        assert_eq!((boxes.len(), texts.len()), (1, 1));
        near(over(boxes[0].0, 255), OFF.fill);
        near(over(boxes[0].1, 255), OFF.line);
        near(over(texts[0], OFF.fill.r()), OFF.text);
    }
}
