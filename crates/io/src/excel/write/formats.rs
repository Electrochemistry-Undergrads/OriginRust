//! Combine resolved worksheet styles with Excel number formats, without changing the sheet.
use argos_core::cellformat::{FormatIndex, FormatTarget, HAlign, LabelKind, ResolvedStyle, VAlign, clamp_cell_pt};
use argos_core::color::Color;
use argos_core::condformat::{self, CellStyles};
use argos_core::{ColumnId, Worksheet};
use rust_xlsxwriter::{Color as XlsxColor, Format, FormatAlign, FormatUnderline};
use std::collections::HashMap;
use std::ops::Range;

pub(super) struct Formats<'a> {
    sheet: &'a Worksheet,
    manual: FormatIndex,
    conditional: CellStyles,
    /// The row spans of each column's manual formats, found once for all columns.
    spans: HashMap<ColumnId, Vec<(usize, Option<usize>)>>,
}

impl<'a> Formats<'a> {
    pub(super) fn new(sheet: &'a Worksheet) -> Self {
        let mut spans: HashMap<ColumnId, Vec<(usize, Option<usize>)>> = HashMap::new();
        for range in sheet.cell_formats.iter() {
            if let FormatTarget::Cells { columns, rows } = &range.target {
                for column in columns {
                    spans.entry(*column).or_default().push(rows.unwrap_or((0, None)));
                }
            }
        }
        let conditional = condformat::evaluate(sheet, &sheet.cond_formats);
        Self { sheet, manual: sheet.format_index(), conditional, spans }
    }

    pub(super) fn data_style(&self, column: ColumnId, row: usize) -> ResolvedStyle<'_> {
        self.manual.resolve(self.sheet, column, row).with_conditional(self.conditional.get(column, row))
    }

    pub(super) fn data(&self, column: ColumnId, row: usize, number: Option<&Format>) -> Format {
        combine(self.data_style(column, row), number)
    }

    pub(super) fn label(&self, column: ColumnId, kind: Option<&LabelKind>) -> Format {
        combine(kind.map(|k| self.manual.resolve_label(self.sheet, column, k)).unwrap_or_default(), None)
    }

    /// Only scan styled intervals within the existing data rectangle. Open-ended styles must
    /// never manufacture a million blank rows, nor stretch the exported data to a remote range.
    pub(super) fn blank_ranges(&self, column: ColumnId) -> Vec<Range<usize>> {
        let limit = self.sheet.row_count();
        if self.sheet.font_defaults.has_data_fonts() || !self.sheet.data_color_defaults().is_empty() {
            return (limit > 0).then_some(0..limit).into_iter().collect();
        }
        // Conditional colours count too: a rule such as Color Whole Row colours blank cells.
        let manual = self.spans.get(&column).into_iter().flatten().copied();
        let conditional = self.conditional.styled_rows(column).map(|row| (row, Some(row)));
        let mut ranges: Vec<_> = manual
            .chain(conditional)
            .filter_map(|(first, last)| {
                let end = last.map_or(limit, |n| n.saturating_add(1).min(limit));
                (first < end).then_some(first..end)
            })
            .collect();
        ranges.sort_by_key(|r| r.start);
        let mut merged: Vec<Range<usize>> = Vec::new();
        for range in ranges {
            if let Some(last) = merged.last_mut().filter(|last| range.start <= last.end) {
                last.end = last.end.max(range.end);
            } else {
                merged.push(range);
            }
        }
        merged
    }

    pub(super) fn warn_omissions(&self, labels: &[Option<LabelKind>], warnings: &mut Vec<String>) {
        let defaults = &self.sheet.font_defaults;
        if defaults.has_cell_fonts() {
            warnings.push(format!(
                "sheet '{}': worksheet default fonts are exported as current-cell styles; future cells use Excel defaults",
                self.sheet.name
            ));
        }
        if !defaults.column_header_style().is_default() || !defaults.row_header_style().is_default() {
            warnings.push(format!(
                "sheet '{}': worksheet header fonts are omitted; Excel controls its row and column headings",
                self.sheet.name
            ));
        }
        if !self.sheet.label_colors.column_header.is_empty() || !self.sheet.label_colors.row_header.is_empty() {
            warnings.push(format!(
                "sheet '{}': worksheet header colors are omitted; Excel controls its row and column headings",
                self.sheet.name
            ));
        }
        if !self.sheet.standard_colors.is_empty() {
            warnings.push(format!(
                "sheet '{}': worksheet Standard colors are exported as current-cell styles; future cells use Excel defaults",
                self.sheet.name
            ));
        }
        if !self.sheet.data_colors.is_empty() {
            warnings.push(format!(
                "sheet '{}': worksheet data colors are exported as current-cell styles; future cells use Excel defaults",
                self.sheet.name
            ));
        }
        let bulk_colors = self.sheet.column_label_colors;
        if self.sheet.has_label_cell_colors() {
            warnings.push(format!(
                "sheet '{}': worksheet column label colors are exported as current-cell styles; future cells use Excel defaults",
                self.sheet.name
            ));
        }
        let rows = self.sheet.row_count();
        let mut outside = false;
        let has_label_style = |kind| {
            defaults.label_size(kind).is_some()
                || defaults.label_family(kind).is_some()
                || !self.sheet.label_color_defaults(kind).is_empty()
        };
        let omitted_formula =
            has_label_style(&LabelKind::Formula) && self.sheet.columns.iter().any(|c| c.formula.is_some());
        let omitted_params = (!defaults.column_labels.is_empty()
            || !defaults.standard.is_empty()
            || !bulk_colors.is_empty()
            || self.sheet.standard_colors.text_color.is_some())
            && self.sheet.columns.iter().any(|c| !c.params.is_empty());
        let mut omitted_labels = omitted_formula
            || omitted_params
            || [LabelKind::LongName, LabelKind::Units, LabelKind::Comments]
                .iter()
                .any(|kind| has_label_style(kind) && !labels.iter().any(|label| label.as_ref() == Some(kind)));
        let mut alpha = [self.sheet.standard_colors, self.sheet.data_colors, bulk_colors]
            .into_iter()
            .chain(self.sheet.label_colors.label_rows())
            .flat_map(|colors| [colors.text_color, colors.fill])
            .flatten()
            .any(|c| c.a != 0 && c.a != 255);
        for range in self.sheet.cell_formats.iter() {
            match &range.target {
                FormatTarget::Cells { rows: span, .. } => {
                    let (first, last) = span.unwrap_or((0, None));
                    outside |= first >= rows || last.is_some_and(|last| last >= rows);
                }
                FormatTarget::LabelRows { rows, .. } => {
                    omitted_labels |= rows.iter().any(|r| !labels.iter().any(|l| l.as_ref() == Some(r)));
                }
            }
            alpha |= [range.style.text_color, range.style.fill].into_iter().flatten().any(|c| c.a != 0 && c.a != 255);
        }
        let name = &self.sheet.name;
        if outside {
            warnings.push(format!("sheet '{name}': cell formatting outside the exported data rows is not written"));
        }
        if omitted_labels {
            warnings.push(format!("sheet '{name}': formatting for label rows omitted from this export is not written"));
        }
        if !self.sheet.cond_formats.is_empty() {
            warnings.push(format!(
                "sheet '{name}': conditional colours are exported as a snapshot; the conditional rules are not written"
            ));
        }
        for rule in &self.sheet.cond_formats {
            let colours = match &rule.rule {
                condformat::Rule::MinMax { max, min, .. } => vec![*max, *min],
                condformat::Rule::TopBottom { colours, .. } => vec![*colours],
                condformat::Rule::Outliers { colours, .. }
                | condformat::Rule::Pareto { colours, .. }
                | condformat::Rule::Highlight { colours, .. } => {
                    vec![*colours]
                }
                condformat::Rule::Heatmap(heat) => {
                    let (from, middle, to) = match heat.mixing {
                        condformat::heatmap::Mixing::Limited { from, to } => (Some(from), None, Some(to)),
                        condformat::heatmap::Mixing::ThreeColor { from, middle, to, .. } => {
                            (Some(from), Some(middle), Some(to))
                        }
                        condformat::heatmap::Mixing::Palette(ref palette) => {
                            alpha |= palette.colors.iter().any(|c| c.a != 0 && c.a != 255);
                            (None, None, None)
                        }
                    };
                    let c = |fill: Option<Color>, font: Option<Color>| condformat::Colours { fill, font };
                    vec![c(from, to), c(middle, heat.below), c(heat.above, None)]
                }
            };
            alpha |= colours.iter().flat_map(|c| [c.fill, c.font]).flatten().any(|c| c.a != 0 && c.a != 255);
        }
        if alpha {
            warnings
                .push(format!("sheet '{name}': partially transparent cell colours are written as opaque RGB in Excel"));
        }
    }
}

fn rgb(color: Color) -> XlsxColor {
    XlsxColor::RGB((u32::from(color.r) << 16) | (u32::from(color.g) << 8) | u32::from(color.b))
}

fn combine(style: ResolvedStyle<'_>, number: Option<&Format>) -> Format {
    let mut format = number
        .cloned()
        .unwrap_or_default()
        .set_font_name(style.font.unwrap_or("Arial"))
        .set_font_size(f64::from(clamp_cell_pt(style.size_pt.unwrap_or(9.0))));
    if style.bold {
        format = format.set_bold();
    }
    if style.italic {
        format = format.set_italic();
    }
    if style.underline {
        format = format.set_underline(FormatUnderline::Single);
    }
    if style.strikeout {
        format = format.set_font_strikethrough();
    }
    if let Some(align) = style.v_align {
        format = format.set_align(match align {
            VAlign::Top => FormatAlign::Top,
            VAlign::Middle => FormatAlign::VerticalCenter,
        });
    }
    if let Some(color) = style.text_color.filter(|c| c.a != 0) {
        format = format.set_font_color(rgb(color));
    }
    if let Some(color) = style.fill.filter(|c| c.a != 0) {
        format = format.set_background_color(rgb(color));
    }
    if let Some(align) = style.h_align {
        format = format.set_align(match align {
            HAlign::Left => FormatAlign::Left,
            HAlign::Center => FormatAlign::Center,
            HAlign::Right => FormatAlign::Right,
            HAlign::Auto => FormatAlign::General,
        });
    }
    // Set Data Style > Wrap Text (T753).
    if style.wrap {
        format = format.set_text_wrap();
    }
    format
}
