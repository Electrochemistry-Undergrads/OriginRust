//! Eight-bit HSL chooser coordinates, separate from saved RGB colours.
use argos_core::Color;
use eframe::egui;

fn byte(value: f64) -> u8 {
    (value * 255.0).round().clamp(0.0, 255.0) as u8
}

pub(crate) fn from_rgb(color: Color) -> [u8; 3] {
    let [r, g, b] = [color.r, color.g, color.b].map(|v| f64::from(v) / 255.0);
    let hi = r.max(g).max(b);
    let lo = r.min(g).min(b);
    let light = (hi + lo) / 2.0;
    let delta = hi - lo;
    if delta == 0.0 {
        return [0, 0, byte(light)];
    }
    let saturation = delta / (1.0 - (2.0 * light - 1.0).abs());
    let hue = if hi == r {
        ((g - b) / delta).rem_euclid(6.0)
    } else if hi == g {
        (b - r) / delta + 2.0
    } else {
        (r - g) / delta + 4.0
    } / 6.0;
    [byte(hue), byte(saturation), byte(light)]
}

/// Origin's Colors dialog (measured 2026-12-23, 40 typed triples): each typed coordinate
/// counts as the middle of its step, `min(value + 0.5, 255) / 255`, and each channel is cut off,
/// not rounded. Saturation 0 is a gray of the luminance.
pub(crate) fn to_rgb([hue, saturation, luminance]: [u8; 3]) -> Color {
    let middle = |v: u8| (f64::from(v) + 0.5).min(255.0) / 255.0;
    let (h, l) = (middle(hue), middle(luminance));
    let s = if saturation == 0 { 0.0 } else { middle(saturation) };
    let high = if l <= 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let low = 2.0 * l - high;
    let channel = |h: f64| {
        let h = h.rem_euclid(1.0);
        let value = if h < 1.0 / 6.0 {
            low + (high - low) * h * 6.0
        } else if h < 0.5 {
            high
        } else if h < 2.0 / 3.0 {
            low + (high - low) * (2.0 / 3.0 - h) * 6.0
        } else {
            low
        };
        (value * 255.0).floor().clamp(0.0, 255.0) as u8
    };
    Color::rgb(channel(h + 1.0 / 3.0), channel(h), channel(h - 1.0 / 3.0))
}

/// What a number field of Origin's Colors dialog holds after a change (measured 2026-12-23):
/// digits only (a minus sign or a letter is not accepted), no leading zeros, and 255 for a larger
/// number. An empty field stays empty. `Some(n mod 256)` when the number was larger than 255: an
/// RGB field then shows 255 but its colour takes this value until another field is changed. An HSL
/// field takes the 255 it shows.
pub(crate) fn limit_field(text: &mut String) -> Option<u8> {
    text.retain(|c| c.is_ascii_digit());
    if text.is_empty() {
        return None;
    }
    let (value, over) = text.bytes().fold((0_u32, false), |(value, over), digit| {
        let next = value * 10 + u32::from(digit - b'0');
        (next % 256, over || next > 255)
    });
    let shown = if over { 255 } else { value };
    *text = shown.to_string();
    over.then_some(value as u8)
}

/// `limit_field` for the text field `id` that just changed. Where Origin rewrites what was typed,
/// its caret goes back to the start, so the next digit lands in front.
pub(crate) fn limit_typed(ctx: &egui::Context, id: egui::Id, text: &mut String) -> Option<u8> {
    let typed: String = text.chars().filter(char::is_ascii_digit).collect();
    let over = limit_field(text);
    if *text != typed
        && let Some(mut state) = egui::TextEdit::load_state(ctx, id)
    {
        let start = egui::text::CCursorRange::one(egui::text::CCursor::default());
        state.cursor.set_char_range(Some(start));
        state.store(ctx, id);
    }
    over
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worksheet_hsl_display_matches_three_archived_native_rgb_controls() {
        // Origin 2016 visible controls, 2026-11-16, t59-custom-colors/rgb and slots.
        for (rgb, hsl) in
            [([17, 34, 51], [149, 128, 34]), ([32, 128, 224], [149, 193, 128]), ([64, 192, 192], [128, 129, 128])]
        {
            assert_eq!(from_rgb(Color::rgb(rgb[0], rgb[1], rgb[2])), hsl);
        }
    }

    #[test]
    fn hsl_to_rgb_reproduces_every_triple_typed_into_origins_colors_dialog() {
        for (hsl, rgb) in [
            ([10, 200, 100], [179, 60, 21]),
            ([200, 33, 77], [81, 67, 87]),
            ([85, 255, 127], [0, 255, 2]),
            ([170, 128, 64], [32, 31, 97]),
            ([43, 77, 201], [216, 217, 185]),
            ([0, 255, 128], [255, 4, 1]),
            ([255, 255, 128], [255, 1, 1]),
            ([21, 255, 128], [255, 129, 1]),
            ([127, 254, 129], [4, 254, 254]),
            ([128, 1, 128], [127, 129, 129]),
            ([77, 0, 90], [90, 90, 90]),
            ([200, 0, 255], [255, 255, 255]),
            ([33, 180, 0], [0, 0, 0]),
            ([33, 180, 255], [255, 255, 255]),
            ([99, 99, 99], [60, 138, 87]),
            ([255, 129, 128], [192, 64, 64]),
            ([128, 255, 128], [1, 249, 255]),
            ([5, 129, 128], [192, 80, 64]),
            ([165, 77, 202], [186, 189, 218]),
            ([24, 37, 48], [55, 49, 41]),
            ([187, 29, 109], [107, 96, 122]),
            ([19, 44, 222], [228, 222, 216]),
            ([214, 35, 123], [140, 106, 139]),
            ([46, 217, 30], [51, 56, 4]),
            ([63, 114, 31], [31, 45, 17]),
            ([203, 25, 113], [120, 102, 124]),
            ([23, 68, 148], [177, 151, 119]),
            ([214, 73, 60], [77, 43, 76]),
            ([157, 92, 52], [33, 44, 71]),
            ([96, 190, 49], [12, 86, 32]),
            ([32, 30, 105], [118, 112, 92]),
            ([254, 218, 160], [241, 79, 81]),
            ([238, 232, 185], [248, 122, 171]),
            ([153, 127, 92], [46, 82, 138]),
            ([124, 41, 153], [136, 170, 167]),
            ([253, 175, 229], [247, 211, 213]),
            ([0, 255, 127], [255, 3, 0]),
            ([254, 200, 128], [227, 29, 31]),
            ([42, 255, 128], [254, 255, 1]),
            ([212, 77, 3], [4, 2, 4]),
        ] {
            assert_eq!(to_rgb(hsl), Color::rgb(rgb[0], rgb[1], rgb[2]), "{hsl:?}");
        }
    }

    #[test]
    fn rgb_to_hsl_reproduces_every_colour_typed_into_origins_colors_dialog() {
        for (rgb, hsl) in [
            ([64, 192, 192], [128, 129, 128]),
            ([255, 10, 20], [253, 255, 133]),
            ([7, 10, 20], [160, 123, 14]),
            ([255, 255, 254], [43, 255, 255]),
            ([1, 0, 0], [0, 255, 1]),
            ([10, 20, 30], [149, 128, 20]),
            ([200, 100, 50], [14, 153, 125]),
            ([128, 128, 129], [170, 1, 129]),
            ([17, 34, 51], [149, 128, 34]),
            ([32, 128, 224], [149, 193, 128]),
            ([147, 37, 60], [246, 152, 92]),
            ([214, 84, 175], [225, 156, 149]),
            ([77, 250, 215], [119, 241, 163]),
            ([20, 39, 160], [164, 198, 90]),
            ([174, 179, 254], [167, 249, 214]),
            ([233, 35, 47], [252, 209, 134]),
            ([138, 242, 33], [64, 227, 138]),
            ([31, 158, 228], [143, 200, 130]),
            ([90, 90, 90], [0, 0, 90]),
            ([255, 0, 1], [255, 255, 128]),
            ([0, 0, 0], [0, 0, 0]),
            ([254, 255, 255], [128, 255, 255]),
        ] {
            assert_eq!(from_rgb(Color::rgb(rgb[0], rgb[1], rgb[2])), hsl, "{rgb:?}");
        }
    }

    #[test]
    fn a_typed_field_keeps_digits_only_and_stops_at_255() {
        // Origin: 256 and 300 show 255, "-5" becomes 5, leading zeros go.
        for (typed, kept) in [("256", "255"), ("300", "255"), ("-5", "5"), ("-7", "7"), ("999999", "255"), ("", "")] {
            let mut text = typed.to_string();
            limit_field(&mut text);
            assert_eq!(text, kept, "{typed:?}");
        }
    }

    #[test]
    fn typed_digits_give_origins_field_and_colour_value() {
        // Each character goes in at the caret, which returns to the start when the field is
        // rewritten. The values are what Origin's swatch and HSL fields showed.
        for (typed, value) in [
            ("300", 44),
            ("500", 244),
            ("999", 231),
            ("256", 0),
            ("70000", 255),
            ("99999999999", 39),
            ("3001", 231),
            ("1234567", 87),
            ("2600", 255),
            ("40012", 207),
            ("5123", 183),
            ("777", 9),
            ("10300", 255),
            ("03000", 3),
            ("0300", 3),
            ("007", 70),
            ("05", 5),
            ("050", 5),
            ("0012", 120),
            ("30", 30),
        ] {
            let (mut text, mut caret, mut colour) = (String::new(), 0, 0);
            for digit in typed.chars() {
                text.insert(caret, digit);
                caret += 1;
                let before = text.clone();
                let over = limit_field(&mut text);
                if text != before {
                    caret = 0;
                }
                colour = over.unwrap_or_else(|| text.parse().unwrap());
            }
            assert_eq!(colour, value, "{typed}");
        }
    }
}
