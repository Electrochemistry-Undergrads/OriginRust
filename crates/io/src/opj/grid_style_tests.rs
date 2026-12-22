//! Synthetic grid settings in the forms of `docs/spec/opj-format.md`, section 14.

use super::*;
use crate::opj::window::ANN_NAME_AT;
use argos_core::Designation;
use argos_core::column::Column;

fn layer(name: &str, settings: Vec<u8>, bits: u8) -> WinLayer {
    let mut header = vec![0u8; 131];
    header[ANN_NAME_AT..ANN_NAME_AT + name.len()].copy_from_slice(name.as_bytes());
    let mut sheet = vec![0u8; 361];
    sheet[SHEET_LABEL_ROWS_AT] = bits;
    WinLayer {
        storage: Vec::new(),
        note: Vec::new(),
        name: "Sheet1".into(),
        header: sheet,
        annotations: vec![WinAnnotation { header, block2: settings, ..Default::default() }],
        columns: Vec::new(),
        axes: Vec::new(),
    }
}

fn sheet() -> (Worksheet, Vec<Option<ColumnId>>) {
    let mut s = Worksheet::new("Sheet1".to_string());
    for (id, name) in [(1, "A"), (2, "B")] {
        let data = ColumnData::numeric(vec![1.0, 2.0, f64::NAN]);
        s.columns.push(Column::new(ColumnId(id), name, Designation::Y, data));
    }
    (s, vec![Some(ColumnId(1)), None, Some(ColumnId(2))])
}

/// Packed settings that show these label rows and have these ranges.
fn packed(rows: &[u8], ranges: &[Vec<u8>]) -> Vec<u8> {
    let mut b = PACKED.1.to_vec();
    b.resize(PACKED_ROWS_AT, 0);
    b.push(rows.len() as u8);
    b.extend(rows.iter().map(|r| 2 * r));
    b.extend([9; 5]);
    b.extend([0, 0, 0xFF, 0xFF, 0xFF, 0xFF, 0x0F, 0xFF, 0xFF, 0xFF, 0xFF, 0x0F]);
    // one width of a column, then the ranges
    b.extend([1, 1, 2, 3, 4, 5, 0, 2 * ranges.len() as u8]);
    b.extend(ranges.concat());
    b
}

/// The number of a colour in 7-bit groups.
fn color(c: Color) -> Vec<u8> {
    crate::opju::testutil::number(usize::from(c.r) | usize::from(c.g) << 8 | usize::from(c.b) << 16)
}

#[test]
fn the_shown_label_rows_come_from_the_header_or_the_settings() {
    let shown = |l: &WinLayer| {
        let (mut s, columns) = sheet();
        apply(&mut s, l, &columns);
        (s.view.long_name, s.view.units, s.view.comments, s.view.formula)
    };
    // the header says nothing of the formula row, which a sheet shows by itself
    assert_eq!(shown(&layer("Other", vec![], 0b101)), (true, false, true, true));
    assert_eq!(shown(&layer("_LGS2", packed(&[1, 2], &[]), 0b001)), (false, true, true, false));
    let mut plain = PLAIN.1.to_vec();
    plain.resize(PLAIN_ROWS_AT, 0);
    plain.extend([2, 0, 0, 0, 145, 0]);
    plain.extend([0xFF; 8]);
    plain.extend([0; 20]);
    assert_eq!(shown(&layer("__LayerGridStyle", plain, 0b111)), (true, false, false, true));
}

#[test]
fn looks_of_cell_ranges_are_read_and_a_range_that_is_not_known_is_reported() {
    // rows 2 to 3 below two rows of headings and labels: the cells 0 and 1 of the first column
    let red = Color::rgb(255, 0, 0);
    let fill = [
        &[4, 2, 6, 2, 6][..],
        &crate::opju::testutil::number((FILL | HORIZONTAL | FONT) as usize),
        &[1, 1],
        &color(red),
        &[0, 0, 0],
        &[1, 2],
        &crate::opju::testutil::number((WEIGHT | SIZE) as usize),
        &crate::opju::testutil::number(700),
        &crate::opju::testutil::number(120),
        &[0, 0, 0, 0, 0],
    ]
    .concat();
    // the third column (the second one that was made): two decimal places in every row
    let text = b".2";
    let format =
        [&[4, 6, 8, 6, 6][..], &crate::opju::testutil::number(SETTINGS as usize), &[0, 1, 1, 1, 0, 2], text].concat();
    let format = [format, vec![NUMBER_FORMAT as u8, 0, 0]].concat();
    let (mut s, columns) = sheet();
    let incomplete = apply(&mut s, &layer("_LGS2", packed(&[0], &[fill.clone(), format]), 0), &columns);
    assert!(!incomplete);
    let at = |row| s.cell_format_at(ColumnId(1), row);
    assert_eq!((at(0).fill, at(1).fill, at(2).fill), (Some(red), Some(red), None));
    assert_eq!((at(0).bold, at(0).size_pt, at(0).h_align), (true, Some(12.0), Some(HAlign::Center)));
    assert_eq!(s.columns[1].format, NumberFormat::Decimal(2));
    assert_eq!(s.columns[0].format, NumberFormat::General);
    // a style with a part that is not known
    let strange = [&[4, 2, 6, 2, 6][..], &crate::opju::testutil::number(1 << 12), &[0; 8]].concat();
    let (mut s, columns) = sheet();
    assert!(apply(&mut s, &layer("_LGS2", packed(&[0], &[fill, strange]), 0), &columns));
    assert_eq!(s.cell_format_at(ColumnId(1), 0).fill, Some(red), "the ranges in front of it are kept");
}
