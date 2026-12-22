//! RGB and HTML inputs share one explicit text-colour draft.
use argos_core::Color;

pub(super) struct Draft {
    pub channels: [String; 3],
    pub html: String,
    html_input: bool,
}

impl Draft {
    pub fn new(color: Color) -> Self {
        Self {
            channels: [color.r, color.g, color.b].map(|c| c.to_string()),
            html: format_html(color),
            html_input: false,
        }
    }

    pub fn color(&self) -> Option<Color> {
        if self.html_input { parse_html(&self.html) } else { self.rgb() }
    }

    pub fn rgb_edited(&mut self) {
        self.html_input = false;
        self.html = self.rgb().map(format_html).unwrap_or_default();
    }

    pub fn html_edited(&mut self) {
        self.html_input = true;
        if let Some(color) = parse_html(&self.html) {
            self.channels = [color.r, color.g, color.b].map(|c| c.to_string());
        }
    }

    pub fn error_message(&self) -> &'static str {
        if self.html_input {
            "Use six hexadecimal digits, for example #1F4DB4."
        } else {
            "Use whole numbers from 0 to 255."
        }
    }

    fn rgb(&self) -> Option<Color> {
        Some(Color::rgb(
            self.channels[0].trim().parse().ok()?,
            self.channels[1].trim().parse().ok()?,
            self.channels[2].trim().parse().ok()?,
        ))
    }
}

fn format_html(color: Color) -> String {
    format!("#{:02X}{:02X}{:02X}", color.r, color.g, color.b)
}

fn parse_html(text: &str) -> Option<Color> {
    let text = text.trim();
    let digits = text.strip_prefix('#').unwrap_or(text);
    if digits.len() != 6 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    Some(Color::rgb(
        u8::from_str_radix(&digits[0..2], 16).ok()?,
        u8::from_str_radix(&digits[2..4], 16).ok()?,
        u8::from_str_radix(&digits[4..6], 16).ok()?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_accepts_six_ascii_digits_with_optional_hash_case_and_outer_whitespace() {
        for (raw, color) in [
            ("#000000", Color::BLACK),
            ("FFFFFF", Color::WHITE),
            (" \t#1f4DB4\n", Color::rgb(31, 77, 180)),
            ("010203", Color::rgb(1, 2, 3)),
        ] {
            assert_eq!(parse_html(raw), Some(color), "{raw}");
        }
        for raw in ["", "#F00", "#12345678", "##123456", "0x123456", "#12GG56", "12 456", "é1234", "１２３４５６"]
        {
            assert_eq!(parse_html(raw), None, "{raw}");
        }
    }

    #[test]
    fn invalid_html_never_falls_back_to_valid_rgb_and_rgb_can_recover() {
        let mut draft = Draft::new(Color::rgb(17, 34, 51));
        draft.html = "#XYZ".into();
        draft.html_edited();
        assert_eq!(draft.color(), None);
        assert_eq!(draft.channels, ["17", "34", "51"]);
        draft.channels[1] = "128".into();
        draft.rgb_edited();
        assert_eq!(draft.color(), Some(Color::rgb(17, 128, 51)));
        assert_eq!(draft.html, "#118033");
    }

    #[test]
    fn invalid_rgb_clears_html_and_html_can_recover_both_representations() {
        let mut draft = Draft::new(Color::RED);
        draft.channels[0] = "256".into();
        draft.rgb_edited();
        assert_eq!(draft.color(), None);
        assert_eq!(draft.html, "");
        draft.html = " aBcD01 ".into();
        draft.html_edited();
        assert_eq!(draft.color(), Some(Color::rgb(171, 205, 1)));
        assert_eq!(draft.channels, ["171", "205", "1"]);
    }
}
