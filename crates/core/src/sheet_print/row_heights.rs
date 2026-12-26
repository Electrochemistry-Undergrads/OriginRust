//! Compact derived row geometry. Its storage depends on formatting intervals, never data length.

use crate::Worksheet;
use crate::cellformat::{FormatIndex, FormatTarget, ResolvedStyle};
use crate::worksheet_row_sizes::{RowHeight, RowSizes};
use std::{num::NonZeroU16, ops::Range};

#[derive(Clone, Debug)]
struct Band {
    start: usize,
    height: f64,
    top: f64,
}

#[derive(Clone, Debug)]
pub struct RowHeights {
    bands: Vec<Band>,
}

impl RowHeights {
    /// Fixed row heights need only one band, even on sheets with per-cell formatting.
    pub fn constant(height: f64) -> Self {
        Self { bands: vec![Band { start: 0, height, top: 0.0 }] }
    }

    /// Resolve at formatting boundaries, considering only displayed columns.
    pub fn new(
        sheet: &Worksheet,
        index: &FormatIndex,
        default: f64,
        measure: impl Fn(ResolvedStyle<'_>) -> f64,
    ) -> Self {
        let mut starts = vec![0];
        // Only a font or size can change a height, so the many colour ranges of an imported sheet cost nothing.
        for range in sheet.cell_formats.iter().filter(|r| r.style.size_pt.is_some() || r.style.font.is_some()) {
            if let FormatTarget::Cells { rows: Some((first, last)), .. } = &range.target {
                starts.push(*first);
                if let Some(next) = last.and_then(|r| r.checked_add(1)) {
                    starts.push(next);
                }
            }
        }
        starts.sort_unstable();
        starts.dedup();
        let mut result = Self { bands: Vec::new() };
        for row in starts {
            let height = sheet
                .columns
                .iter()
                .filter(|c| !c.hidden)
                .map(|c| measure(index.resolve(sheet, c.id, row)))
                .fold(default, f64::max);
            result.push(row, height);
        }
        result
    }

    fn push(&mut self, start: usize, height: f64) {
        if self.bands.last().is_some_and(|b| b.height == height) {
            return;
        }
        let top = self.bands.last().map_or(0.0, |b| b.top + (start - b.start) as f64 * b.height);
        self.bands.push(Band { start, height, top });
    }

    fn band(&self, row: usize) -> &Band {
        &self.bands[self.bands.partition_point(|b| b.start <= row) - 1]
    }

    /// Apply row sizes before projecting filtered or selected rows into displayed coordinates.
    pub fn with_sizes(self, sizes: &crate::worksheet_row_sizes::RowSizes, units_per_pixel: f64) -> Self {
        self.sized(sizes, units_per_pixel, false)
    }

    /// Retain font-grown row heights without clipping text that subsequently grows taller.
    /// Explicit row sizes can still be applied afterward with [`Self::with_sizes`].
    pub fn with_minimums(self, sizes: &RowSizes, units_per_pixel: f64) -> Self {
        self.sized(sizes, units_per_pixel, true)
    }

    fn sized(self, sizes: &RowSizes, units_per_pixel: f64, minimum: bool) -> Self {
        if sizes.is_empty() {
            return self;
        }
        let mut starts: Vec<_> = self.bands.iter().map(|band| band.start).collect();
        for run in sizes.runs() {
            starts.extend([run.rows.start, run.rows.end]);
        }
        starts.sort_unstable();
        starts.dedup();
        let mut heights = Self { bands: Vec::new() };
        for row in starts {
            let height = sizes.height(row).map_or_else(
                || self.height(row),
                |px| {
                    let saved = f64::from(px.get()) * units_per_pixel;
                    if minimum { saved.max(self.height(row)) } else { saved }
                },
            );
            heights.push(row, height);
        }
        heights
    }

    /// Remember grid-pixel heights in a row interval, keeping any greater saved minimum.
    /// Work follows formatting and saved-size boundaries, including open-ended column styles.
    pub fn remember_minimums(&self, sizes: &mut RowSizes, rows: Range<usize>) {
        if rows.is_empty() {
            return;
        }
        let mut starts = vec![rows.start, rows.end];
        starts.extend(self.bands.iter().map(|band| band.start).filter(|row| rows.contains(row)));
        for run in sizes.runs() {
            starts.extend([run.rows.start, run.rows.end].into_iter().filter(|row| rows.contains(row)));
        }
        starts.sort_unstable();
        starts.dedup();
        let heights = starts
            .windows(2)
            .map(|pair| {
                let saved = sizes.height(pair[0]).map_or(0, NonZeroU16::get);
                let measured = self.height(pair[0]).ceil().clamp(1.0, f64::from(u16::MAX)) as u16;
                RowHeight { rows: pair[0]..pair[1], pixels: NonZeroU16::new(saved.max(measured)).unwrap() }
            })
            .collect();
        sizes.replace(rows, heights);
    }

    pub fn uniform_height(&self) -> Option<f64> {
        (self.bands.len() == 1).then_some(self.bands[0].height)
    }

    /// The parts of `rows` that have one height each, in order.
    pub fn spans(&self, rows: Range<usize>) -> impl Iterator<Item = (Range<usize>, f64)> + '_ {
        let first = self.bands.partition_point(|b| b.start <= rows.start) - 1;
        self.bands[first..].iter().enumerate().map_while(move |(i, b)| {
            let end = self.bands.get(first + i + 1).map_or(rows.end, |next| next.start.min(rows.end));
            let start = b.start.max(rows.start);
            (start < end).then_some((start..end, b.height))
        })
    }

    pub fn height(&self, row: usize) -> f64 {
        self.band(row).height
    }

    /// The top of `row`, including a row beyond the current data or an open formatted tail.
    pub fn offset(&self, row: usize) -> f64 {
        let b = self.band(row);
        b.top + (row - b.start) as f64 * b.height
    }

    /// The row containing this distance from the top, by bisection over format intervals.
    pub fn row_at(&self, y: f64) -> usize {
        let y = y.max(0.0);
        let b = &self.bands[self.bands.partition_point(|b| b.top <= y).saturating_sub(1)];
        b.start.saturating_add(((y - b.top) / b.height).floor() as usize)
    }

    /// Project filtered rows into displayed coordinates, merging equal neighbours again.
    pub fn shown(&self, rows: &[usize]) -> Self {
        if self.uniform_height().is_some() {
            return self.clone();
        }
        let mut result = Self { bands: Vec::new() };
        for (i, &r) in rows.iter().enumerate() {
            result.push(i, self.height(r));
        }
        if result.bands.is_empty() {
            result.push(0, self.height(0));
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cellformat::CellFormat;
    use crate::column::{ColumnData, Designation};
    use crate::{Column, ColumnId};

    #[test]
    fn million_row_columns_and_overrides_keep_compact_geometry() {
        let mut s = Worksheet::new("sheet");
        s.columns.push(Column::new(ColumnId(1), "A", Designation::X, ColumnData::numeric(vec![])));
        s.apply_cell_format(
            FormatTarget::whole_columns(vec![ColumnId(1)]),
            CellFormat { size_pt: Some(20.0), ..Default::default() },
        );
        s.apply_cell_format(
            FormatTarget::cells(vec![ColumnId(1)], 12, Some(13)),
            CellFormat { size_pt: Some(9.0), ..Default::default() },
        );
        let g = RowHeights::new(&s, &s.format_index(), 16.0, |f| f64::from(f.size_pt.unwrap_or(9.0)) * 2.0);
        assert_eq!(g.bands.len(), 3);
        assert_eq!(g.height(1_000_000), 40.0);
        assert_eq!(g.offset(14), 12.0 * 40.0 + 2.0 * 18.0);
        for row in [0, 11, 12, 13, 14, 1_000_000] {
            assert_eq!(g.row_at(g.offset(row) + g.height(row) / 2.0), row);
        }
        let shown = g.shown(&[11, 13, 20]);
        assert_eq!(shown.offset(3), 98.0);
    }

    #[test]
    fn spans_cut_an_interval_at_the_changes_of_height() {
        let mut heights = RowHeights::constant(16.0);
        heights.push(2, 40.0);
        heights.push(5, 16.0);
        let spans = |rows| heights.spans(rows).collect::<Vec<_>>();
        assert_eq!(spans(0..9), [(0..2, 16.0), (2..5, 40.0), (5..9, 16.0)]);
        assert_eq!(spans(3..4), [(3..4, 40.0)]);
        assert_eq!(spans(2..6), [(2..5, 40.0), (5..6, 16.0)]);
        assert_eq!(spans(4..4), []);
    }

    #[test]
    fn remembered_font_heights_survive_shrinking_and_allow_explicit_short_rows() {
        let mut grown = RowHeights::constant(16.0);
        grown.push(2, 39.5);
        grown.push(4, 16.0);
        let mut saved = RowSizes::default();
        grown.remember_minimums(&mut saved, 2..5);
        let shrunk = RowHeights::constant(16.0).with_minimums(&saved, 1.0);
        assert_eq!((shrunk.height(1), shrunk.height(2), shrunk.height(4), shrunk.height(5)), (16.0, 40.0, 16.0, 16.0));
        assert_eq!(shrunk.shown(&[0, 2, 4]).offset(3), 72.0);

        let mut explicit = RowSizes::default();
        explicit.replace(2..3, vec![RowHeight { rows: 2..3, pixels: NonZeroU16::new(12).unwrap() }]);
        let sized = shrunk.with_sizes(&explicit, 1.0);
        assert_eq!(sized.height(2), 12.0);
        assert_eq!(sized.height(3), 40.0);
        let printed = RowHeights::constant(12.0).with_minimums(&saved, 0.75);
        assert_eq!(printed.height(2), 30.0);
        assert_eq!(printed.height(5), 12.0);
    }

    #[test]
    fn minimums_only_grow_and_a_million_rows_stay_one_saved_run() {
        let mut saved = RowSizes::default();
        RowHeights::constant(40.0).remember_minimums(&mut saved, 0..1_000_000);
        RowHeights::constant(20.0).remember_minimums(&mut saved, 3..999_997);
        assert_eq!(saved.runs().len(), 1);
        assert_eq!(saved.height(999_999).unwrap().get(), 40);
        let larger = RowHeights::constant(60.0).with_minimums(&saved, 1.0);
        assert_eq!(larger.height(2), 60.0);
        larger.remember_minimums(&mut saved, 2..4);
        assert_eq!(saved.runs().len(), 3);
        assert_eq!(saved.height(2).unwrap().get(), 60);
        let before = saved.clone();
        larger.remember_minimums(&mut saved, 5..5);
        assert_eq!(saved, before);
    }
}
