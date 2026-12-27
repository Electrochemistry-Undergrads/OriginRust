//! Heights set for data rows, stored as runs of equal heights.

use serde::{Deserialize, Serialize};
use std::{num::NonZeroU16, ops::Range};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RowHeight {
    pub rows: Range<usize>,
    pub pixels: NonZeroU16,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RowSizes(Vec<RowHeight>);

impl RowSizes {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn runs(&self) -> &[RowHeight] {
        &self.0
    }

    pub fn height(&self, row: usize) -> Option<NonZeroU16> {
        let i = self.0.partition_point(|run| run.rows.end <= row);
        self.0.get(i).filter(|run| run.rows.contains(&row)).map(|run| run.pixels)
    }

    /// Replace sizes in one interval, keeping the sizes on either side.
    pub fn replace(&mut self, rows: Range<usize>, heights: Vec<RowHeight>) {
        let old = std::mem::take(&mut self.0);
        for run in &old {
            self.push(run.rows.start..run.rows.end.min(rows.start), run.pixels);
        }
        for run in heights {
            self.push(run.rows.start.max(rows.start)..run.rows.end.min(rows.end), run.pixels);
        }
        for run in old {
            self.push(run.rows.start.max(rows.end)..run.rows.end, run.pixels);
        }
    }

    /// Sets many intervals in one pass; `None` removes the height of its rows. The intervals are in order and do
    /// not overlap. Rows outside them keep their heights.
    pub fn set_runs(&mut self, runs: &[(Range<usize>, Option<NonZeroU16>)]) {
        let mut old = std::mem::take(&mut self.0).into_iter();
        let mut next = old.next();
        for (rows, pixels) in runs.iter().filter(|(rows, _)| !rows.is_empty()) {
            while let Some(run) = next.as_mut().filter(|run| run.rows.start < rows.end) {
                self.push(run.rows.start..run.rows.end.min(rows.start), run.pixels);
                if run.rows.end > rows.end {
                    run.rows.start = rows.end;
                    break;
                }
                next = old.next();
            }
            if let Some(pixels) = pixels {
                self.push(rows.clone(), *pixels);
            }
        }
        for run in next.into_iter().chain(old) {
            self.push(run.rows, run.pixels);
        }
    }

    /// Puts the heights of `top` over these, each `down` rows further down.
    pub fn overlay(&mut self, top: &RowSizes, down: usize) {
        let runs: Vec<_> =
            top.0.iter().map(|run| (run.rows.start + down..run.rows.end + down, Some(run.pixels))).collect();
        self.set_runs(&runs);
    }

    pub(crate) fn insert_rows(&mut self, at: usize, count: usize) {
        for run in std::mem::take(&mut self.0) {
            self.push(run.rows.start..run.rows.end.min(at), run.pixels);
            if run.rows.end > at {
                self.push(run.rows.start.max(at).saturating_add(count)..run.rows.end.saturating_add(count), run.pixels);
            }
        }
    }

    pub(crate) fn delete_rows(&mut self, rows: Range<usize>) {
        for run in std::mem::take(&mut self.0) {
            self.push(run.rows.start..run.rows.end.min(rows.start), run.pixels);
            if run.rows.end > rows.end {
                self.push(run.rows.start.max(rows.end) - rows.len()..run.rows.end - rows.len(), run.pixels);
            }
        }
    }

    fn push(&mut self, rows: Range<usize>, pixels: NonZeroU16) {
        if rows.is_empty() {
            return;
        }
        if let Some(last) = self.0.last_mut()
            && last.rows.end == rows.start
            && last.pixels == pixels
        {
            last.rows.end = rows.end;
        } else {
            self.0.push(RowHeight { rows, pixels });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sheet_print::RowHeights;

    #[test]
    fn replacing_and_shifting_row_runs_preserves_the_rest() {
        let small = NonZeroU16::new(20).unwrap();
        let large = NonZeroU16::new(35).unwrap();
        let mut sizes = RowSizes::default();
        sizes.replace(1..1_000_001, vec![RowHeight { rows: 1..1_000_001, pixels: small }]);
        sizes.replace(3..4, vec![RowHeight { rows: 3..4, pixels: large }]);
        assert_eq!(sizes.runs().len(), 3);
        sizes.insert_rows(3, 1);
        assert_eq!(sizes.height(3), None);
        assert_eq!(sizes.height(4), Some(large));
        sizes.delete_rows(3..5);
        assert_eq!(sizes.runs().len(), 1);
        assert_eq!(sizes.height(3), Some(small));
        let saved: RowSizes = serde_json::from_str(&serde_json::to_string(&sizes).unwrap()).unwrap();
        let heights = RowHeights::constant(12.0).with_sizes(&saved, 0.75).shown(&[0, 3]);
        assert_eq!(heights.height(0), 12.0);
        assert_eq!(heights.height(1), 15.0);
        assert_eq!(heights.offset(2), 27.0);
    }

    #[test]
    fn setting_many_runs_equals_setting_them_one_by_one() {
        let px = |v: u16| NonZeroU16::new(v);
        let run = |rows: Range<usize>, v: u16| RowHeight { rows, pixels: px(v).unwrap() };
        let starts = [
            vec![],
            vec![run(0..4, 20)],
            vec![run(2..5, 20), run(5..9, 30), run(12..14, 20)],
            vec![run(0..1, 9), run(3..40, 20)],
            vec![run(6..7, 30), run(50..usize::MAX, 40)],
        ];
        let edits: [Vec<(Range<usize>, Option<NonZeroU16>)>; 6] = [
            vec![],
            vec![(0..100, None)],
            vec![(3..3, px(9)), (3..4, px(50)), (4..5, None), (8..13, px(20))],
            vec![(0..2, px(20)), (2..5, px(20)), (13..60, px(30))],
            vec![(5..6, px(30)), (7..8, px(30))],
            vec![(0..1, None), (6..7, None), (20..21, px(21)), (39..41, None)],
        ];
        for start in &starts {
            for edit in &edits {
                let mut one = RowSizes::default();
                start.iter().for_each(|r| one.push(r.rows.clone(), r.pixels));
                let mut single = one.clone();
                one.set_runs(edit);
                for (rows, pixels) in edit {
                    let heights = pixels.map(|pixels| RowHeight { rows: rows.clone(), pixels });
                    single.replace(rows.clone(), heights.into_iter().collect());
                }
                assert_eq!(one, single, "{start:?} {edit:?}");
            }
        }
    }

    #[test]
    fn many_runs_stay_compact_and_quick() {
        let mut sizes = RowSizes::default();
        let (a, b) = (NonZeroU16::new(24).unwrap(), NonZeroU16::new(40).unwrap());
        sizes.set_runs(&[(0..1_000_000, Some(a))]);
        sizes.set_runs(&[(0..10, Some(a)), (10..500_000, Some(a))]);
        assert_eq!(sizes.runs().len(), 1);
        // A filter that shows every other row of 100,000.
        let odd: Vec<_> = (0..50_000).map(|i| (2 * i + 1..2 * i + 2, Some(b))).collect();
        let start = std::time::Instant::now();
        sizes.set_runs(&odd);
        assert!(start.elapsed().as_secs_f64() < 0.5, "{:?}", start.elapsed());
        assert_eq!((sizes.height(1), sizes.height(2), sizes.height(99_999)), (Some(b), Some(a), Some(b)));
        assert_eq!(sizes.runs().len(), 100_001);
        let even: Vec<_> = (0..50_000).map(|i| (2 * i + 1..2 * i + 2, Some(a))).collect();
        sizes.set_runs(&even);
        assert_eq!(sizes.runs().len(), 1);
    }

    #[test]
    fn heights_follow_whole_rows_beside_a_calculated_column() {
        use crate::{Column, ColumnId, Designation, RecalcMode, Worksheet, column::ColumnData};

        let mut sheet = Worksheet::new("Sheet1");
        for (id, name) in [(1, "A"), (2, "B"), (3, "C")] {
            let data = ColumnData::numeric(vec![1.0, 2.0, 3.0]);
            sheet.columns.push(Column::new(ColumnId(id), name, Designation::Y, data));
        }
        sheet.columns[2].formula = Some("col(A)".into());
        sheet.columns[2].recalc = RecalcMode::Auto;
        let (set, kept) = (NonZeroU16::new(30).unwrap(), NonZeroU16::new(40).unwrap());
        sheet.row_sizes.set_runs(&[(1..2, Some(set))]);
        sheet.font_row_sizes.set_runs(&[(1..2, Some(kept))]);
        assert_eq!(sheet.insert_rows(&[0, 1, 2], 0, 2), 1);
        assert_eq!((sheet.row_sizes.height(1), sheet.row_sizes.height(3)), (None, Some(set)));
        assert_eq!(sheet.font_row_sizes.height(3), Some(kept));
        assert_eq!(sheet.delete_rows(&[0, 1, 2], 1..2), 1);
        assert_eq!((sheet.row_sizes.height(2), sheet.row_sizes.height(3)), (Some(set), None));
        // Not all columns were meant, or none moved: the heights stay.
        let before = sheet.clone();
        sheet.insert_rows(&[0, 1], 0, 1);
        sheet.delete_rows(&[2], 0..1);
        assert_eq!((&sheet.row_sizes, &sheet.font_row_sizes), (&before.row_sizes, &before.font_row_sizes));
    }

    #[test]
    fn font_minimums_round_trip_and_follow_whole_row_edits() {
        use crate::{Column, ColumnId, Designation, Worksheet, column::ColumnData};

        let mut sheet = Worksheet::new("Sheet1");
        for (id, name) in [(1, "A"), (2, "B")] {
            sheet.columns.push(Column::new(
                ColumnId(id),
                name,
                Designation::Y,
                ColumnData::numeric(vec![1.0, 2.0, 3.0]),
            ));
        }
        let large = NonZeroU16::new(40).unwrap();
        sheet.font_row_sizes.replace(1..3, vec![RowHeight { rows: 1..3, pixels: large }]);
        let saved = serde_json::to_value(&sheet).unwrap();
        let restored: Worksheet = serde_json::from_value(saved.clone()).unwrap();
        assert_eq!(restored.font_row_sizes, sheet.font_row_sizes);
        assert_eq!(serde_json::to_value(&restored).unwrap(), saved);
        let mut old = saved;
        old.as_object_mut().unwrap().remove("font_row_sizes");
        let old: Worksheet = serde_json::from_value(old).unwrap();
        assert!(old.font_row_sizes.is_empty());
        assert!(serde_json::to_value(old).unwrap().get("font_row_sizes").is_none());

        sheet.insert_rows(&[0, 1], 1, 1);
        assert_eq!(sheet.font_row_sizes.height(1), None, "inserted rows start without a retained height");
        assert_eq!(sheet.font_row_sizes.height(2), Some(large));
        assert_eq!(sheet.font_row_sizes.height(3), Some(large));
        sheet.delete_rows(&[0, 1], 2..3);
        assert_eq!(sheet.font_row_sizes.height(2), Some(large));
        assert_eq!(sheet.font_row_sizes.height(3), None);
        let before = sheet.font_row_sizes.clone();
        sheet.insert_rows(&[0], 1, 1);
        assert_eq!(sheet.font_row_sizes, before, "partial-column edits keep sheet row positions");
    }
}
