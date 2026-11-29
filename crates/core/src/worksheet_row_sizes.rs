//! One-shot data-row sizing, stored as runs of equal heights.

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

    pub(crate) fn height(&self, row: usize) -> Option<NonZeroU16> {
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
}
