//! The title of a legend (Graph > Legend > Add Legend Title, T747), kept apart from its entries.

use crate::graph::Legend;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

impl Legend {
    /// The title when there is something to show.
    pub fn shown_title(&self) -> Option<&str> {
        self.title.as_deref().filter(|t| !t.trim().is_empty())
    }

    /// Gives the legend this title; a blank one removes it.
    pub fn set_title(&mut self, title: &str) {
        self.title = (!title.trim().is_empty()).then(|| title.to_string());
    }

    /// `entries` below the title, as one text.
    pub fn titled(&self, entries: &str) -> String {
        match self.shown_title() {
            Some(title) if entries.is_empty() => title.to_string(),
            Some(title) => format!("{title}\n{entries}"),
            None => entries.to_string(),
        }
    }
}

/// Whether a legend text has a sample `\l(...)` or a plot's name `%(n)`.
fn names_plots(text: &str) -> bool {
    let text = text.to_lowercase();
    text.contains("\\l(") || text.split("%(").skip(1).any(|t| t.trim_start().starts_with(|c: char| c.is_ascii_digit()))
}

impl Serialize for Legend {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        Legend::serialize(self, serializer)
    }
}

/// A legend as files hold it. For a few hours of 2026-12-22 the title was the first line of the text, with
/// a flag `title_row`.
#[derive(Deserialize)]
struct Stored {
    #[serde(flatten, deserialize_with = "Legend::deserialize")]
    legend: Legend,
    #[serde(default)]
    title_row: bool,
}

impl<'de> Deserialize<'de> for Legend {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let Stored { mut legend, title_row } = Stored::deserialize(deserializer)?;
        if title_row
            && legend.title.is_none()
            && let Some((title, entries)) = legend.text.as_deref().and_then(|t| t.split_once('\n'))
            // Such a line would take entries along; the text then stays as it is.
            && !["%(CR", "%(LF"].iter().any(|end| title.to_uppercase().contains(end))
            // The flag was drawn as a title only for a line of this kind above entries that name plots.
            && !title.trim().is_empty()
            && !names_plots(title)
            && names_plots(entries)
        {
            (legend.title, legend.text) = (Some(title.trim_end_matches('\r').to_string()), Some(entries.to_string()));
        }
        Ok(legend)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::WindowId;
    use crate::template::Template;

    fn legend() -> Legend {
        Template::Line.new_graph(WindowId(1), "G").layers[0].legend.clone()
    }

    #[test]
    fn a_title_is_written_only_when_set_and_read_back() {
        let mut l = legend();
        assert!(!serde_json::to_string(&l).unwrap().contains("title"));
        l.set_title("Run 7");
        let json = serde_json::to_string(&l).unwrap();
        assert!(json.contains(r#""title":"Run 7""#) && !json.contains("title_row"), "{json}");
        assert_eq!(serde_json::from_str::<Legend>(&json).unwrap(), l);
        l.set_title("  ");
        assert_eq!(l.title, None);
    }

    #[test]
    fn a_title_stored_as_the_first_line_of_the_text_becomes_the_title() {
        let mut l = legend();
        l.columns = 2;
        let read = |text: &str, flag: bool| {
            let mut json = serde_json::to_value(&l).unwrap();
            json["text"] = text.into();
            if flag {
                json["title_row"] = true.into();
            }
            let back: Legend = serde_json::from_value(json).unwrap();
            assert_eq!((back.columns, &back.font), (2, &l.font), "the rest is read as before");
            back
        };
        let titled = read("Run 7\r\n\\l(1) %(1)", true);
        assert_eq!((titled.title.as_deref(), titled.text.as_deref()), (Some("Run 7"), Some("\\l(1) %(1)")));
        for (text, flag) in [
            ("Run 7\n\\l(1) %(1)", false),
            ("Run 7%(CRLF)\\l(1)\n\\l(2)", true),
            ("Run 7", true),
            // The title line was deleted by hand and the flag stayed: an entry is no title.
            ("\\l(1) own\n\\l(2) %(2)", true),
            ("%(1)\n\\l(2) %(2)", true),
            ("T\na\nb", true),
        ] {
            let back = read(text, flag);
            assert_eq!((back.title, back.text.as_deref()), (None, Some(text)), "no text is lost");
        }
    }

    #[test]
    fn the_title_stands_above_the_entries_and_stays_on_reconstruct() {
        let mut l = legend();
        assert_eq!(l.titled("a\nb"), "a\nb");
        l.set_title("T");
        l.text = Some("own".into());
        assert_eq!((l.titled("a\nb"), l.titled("")), ("T\na\nb".into(), "T".into()));
        l.reconstruct();
        assert_eq!((l.title.as_deref(), l.text), (Some("T"), None));
    }
}
