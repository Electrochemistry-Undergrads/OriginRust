//! Eight-bit HSL chooser coordinates, separate from saved RGB colours.
use sheaf_core::Color;

fn byte(value: f64) -> u8 {
    (value * 255.0).round().clamp(0.0, 255.0) as u8
}

pub(super) fn from_rgb(color: Color) -> [u8; 3] {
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

pub(super) fn to_rgb([hue, saturation, luminance]: [u8; 3]) -> Color {
    let h = (f64::from(hue) / 255.0).rem_euclid(1.0) * 6.0;
    let s = f64::from(saturation) / 255.0;
    let l = f64::from(luminance) / 255.0;
    let chroma = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let secondary = chroma * (1.0 - (h.rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match h as u8 {
        0 => (chroma, secondary, 0.0),
        1 => (secondary, chroma, 0.0),
        2 => (0.0, chroma, secondary),
        3 => (0.0, secondary, chroma),
        4 => (secondary, 0.0, chroma),
        _ => (chroma, 0.0, secondary),
    };
    let offset = l - chroma / 2.0;
    Color::rgb(byte(r + offset), byte(g + offset), byte(b + offset))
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
    fn worksheet_hsl_primary_hues_and_wrap_use_the_same_byte_scale() {
        for (hue, rgb) in [(0, [170, 0, 0]), (85, [0, 170, 0]), (170, [0, 0, 170]), (255, [170, 0, 0])] {
            assert_eq!(to_rgb([hue, 255, 85]), Color::rgb(rgb[0], rgb[1], rgb[2]));
        }
        // Quantized display coordinates cannot replace an unedited exact RGB seed.
        let color = Color::rgb(32, 128, 224);
        assert_eq!(to_rgb(from_rgb(color)), Color::rgb(32, 127, 224));
    }

    #[test]
    fn worksheet_hsl_achromatic_and_lightness_endpoints_are_hue_independent() {
        for hue in [0, 17, 85, 128, 170, 255] {
            for level in [0, 1, 51, 128, 254, 255] {
                assert_eq!(to_rgb([hue, 0, level]), Color::rgb(level, level, level));
            }
            assert_eq!(to_rgb([hue, 255, 0]), Color::rgb(0, 0, 0));
            assert_eq!(to_rgb([hue, 255, 255]), Color::rgb(255, 255, 255));
        }
        assert_eq!(from_rgb(Color::rgb(51, 51, 51)), [0, 0, 51]);
    }
}
