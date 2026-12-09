//! Two editable representations of the same opaque chooser draft.

use sheaf_core::Color;

#[derive(Clone, Debug)]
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
            "Enter six hexadecimal digits, for example #1F4DB4."
        } else {
            "Enter whole numbers from 0 to 255."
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
