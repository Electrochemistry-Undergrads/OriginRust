//! Two editable representations of the same opaque chooser draft.

use argos_core::Color;

#[derive(Clone, Debug)]
pub(super) struct Draft {
    pub channels: [String; 3],
    pub html: String,
    html_input: bool,
    /// The channel typed last with a number above 255, and the value its colour takes.
    over: Option<(usize, u8)>,
}

impl Draft {
    pub fn new(color: Color) -> Self {
        Self {
            channels: [color.r, color.g, color.b].map(|c| c.to_string()),
            html: format_html(color),
            html_input: false,
            over: None,
        }
    }

    pub fn color(&self) -> Option<Color> {
        if self.html_input { parse_html(&self.html) } else { self.rgb() }
    }

    /// `over` is what `limit_field` returned for the changed channel.
    pub fn rgb_edited(&mut self, channel: usize, over: Option<u8>) {
        self.over = over.map(|value| (channel, value));
        self.html_input = false;
        self.html = self.rgb().map(format_html).unwrap_or_default();
    }

    pub fn html_edited(&mut self) {
        self.html_input = true;
        self.over = None;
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
        let channel = |index: usize| match self.over {
            Some((over, value)) if over == index => Some(value),
            _ => self.channels[index].trim().parse().ok(),
        };
        Some(Color::rgb(channel(0)?, channel(1)?, channel(2)?))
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
