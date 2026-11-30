use sheaf_core::{Worksheet, condformat::CondRange};

/// Format the rule using the manager's column and bracketed row notation.
pub(super) fn format(sheet: &Worksheet, range: &CondRange) -> String {
    let mut spans: Vec<(usize, usize)> = Vec::new();
    for (index, column) in sheet.columns.iter().enumerate() {
        if range.columns.contains(&column.id) {
            if let Some((_, last)) = spans.last_mut().filter(|(_, last)| *last + 1 == index) {
                *last = index;
            } else {
                spans.push((index, index));
            }
        }
    }
    let first_row = range.first_row.saturating_add(1);
    let last_row = range.last_row.map_or(0, |row| row.saturating_add(1));
    spans
        .into_iter()
        .map(|(first, last)| {
            let left = &sheet.columns[first].short_name;
            let right = &sheet.columns[last].short_name;
            match (first == last, first_row == 1 && last_row == 0, first_row == last_row) {
                (true, true, _) => left.clone(),
                (false, true, _) => format!("{left}:{right}"),
                (true, _, true) => format!("{left}[{first_row}]"),
                _ => format!("{left}[{first_row}]:{right}[{last_row}]"),
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Resolve the typed column names to stable IDs. All segments share one row span.
pub(super) fn parse(sheet: &Worksheet, text: &str) -> Option<CondRange> {
    let mut selected = vec![false; sheet.columns.len()];
    let mut rows = None;
    for segment in text.split(',') {
        let (left, right) = segment.split_once(':').unwrap_or((segment, segment));
        let (first_col, first) = endpoint(sheet, left)?;
        let (last_col, last) = endpoint(sheet, right)?;
        let span = match (first, last) {
            (None, None) => (0, None),
            (Some(first), Some(last)) if first > 0 && (last == 0 || last >= first) => (first - 1, last.checked_sub(1)),
            _ => return None,
        };
        if last_col < first_col || rows.is_some_and(|old| span != old) {
            return None;
        }
        rows = Some(span);
        selected[first_col..=last_col].fill(true);
    }
    let (first_row, last_row) = rows?;
    let columns = sheet.columns.iter().zip(selected).filter(|(_, include)| *include).map(|(c, _)| c.id).collect();
    Some(CondRange { columns, first_row, last_row })
}

fn endpoint(sheet: &Worksheet, text: &str) -> Option<(usize, Option<usize>)> {
    let text = text.trim();
    let (name, row) = match text.split_once('[') {
        Some((column, row)) => (column.trim(), Some(row.strip_suffix(']')?.trim().parse::<usize>().ok()?)),
        None => (text, None),
    };
    if name.is_empty() {
        return None;
    }
    let mut matches = sheet.columns.iter().enumerate().filter(|(_, c)| c.short_name.eq_ignore_ascii_case(name));
    let (index, _) = matches.next()?;
    matches.next().is_none().then_some((index, row))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sheaf_core::{Column, ColumnData, ColumnId, Designation};

    #[test]
    fn typed_ranges_roundtrip_disjoint_columns_and_open_ends() {
        let mut sheet = Worksheet::new("Sheet1");
        for (id, name) in [(7, "A"), (4, "Signal.2"), (5, "C"), (2, "D")] {
            sheet.columns.push(Column::new(ColumnId(id), name, Designation::Y, ColumnData::numeric(vec![])));
        }
        let range = parse(&sheet, "d[2]:D[0], a[2]:a[0]").unwrap();
        assert_eq!(range.columns, [ColumnId(7), ColumnId(2)]);
        assert_eq!((range.first_row, range.last_row), (1, None));
        assert_eq!(format(&sheet, &range), "A[2]:A[0], D[2]:D[0]");
        assert_eq!(parse(&sheet, &format(&sheet, &range)), Some(range));

        let range = parse(&sheet, "Signal.2:D").unwrap();
        assert_eq!(range, CondRange::whole_columns(vec![ColumnId(4), ColumnId(5), ColumnId(2)]));
        assert_eq!(format(&sheet, &range), "Signal.2:D");
        let single = parse(&sheet, "Signal.2[3]").unwrap();
        assert_eq!((single.first_row, single.last_row), (2, Some(2)));
        for bad in ["", "A[0]", "D:A", "A[4]:D[3]", "A[2]:D", "A[2], D[3]", "A:D,", "A[1]:Z[2]"] {
            assert!(parse(&sheet, bad).is_none(), "{bad}");
        }
    }
}
