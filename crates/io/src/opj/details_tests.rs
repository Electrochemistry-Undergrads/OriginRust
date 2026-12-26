//! Synthetic settings in the forms of `docs/spec/opj-format.md`, section 14.

use super::*;
use crate::opju::testutil::{number, pack_lz4, pack_runs};

/// A double as the settings hold it: the bytes that are not zero, with their count in front.
fn real(v: f64) -> Vec<u8> {
    let bytes = v.to_le_bytes();
    let skip = bytes.iter().take_while(|b| **b == 0).count();
    if skip == 8 {
        return vec![0];
    }
    [&[(8 + 9 * (8 - skip)) as u8][..], &bytes[skip..]].concat()
}

fn item(b: &[u8]) -> Vec<u8> {
    [&number(b.len())[..], b].concat()
}

/// A record: its version, the list of its fields and the fields.
fn record(list: &[u8], fields: &[Vec<u8>]) -> Vec<u8> {
    let list = pack_runs(list);
    [&[0x0C, 4, list.len() as u8][..], &list, &fields.concat()].concat()
}

/// The storage of a layer with the settings of the X axis, its bottom side, the Y axis and its left side.
fn storage(parts: [Vec<u8>; 4]) -> Vec<u8> {
    let [x, bottom, y, left] = parts.map(|p| item(&p));
    let all =
        [item(b"general"), vec![0, 2], x, vec![0, 2], bottom, vec![0], item(b"top"), vec![0, 0], y, vec![0, 2], left];
    let all = all.concat();
    let packed = [&(all.len() as u32).to_le_bytes()[..], &pack_lz4(&all)].concat();
    [b"other", AXIS_STORAGE, &[1, 0], &number(packed.len()), &[0], &packed].concat()
}

/// The list of fields of a break with these bits besides the ones every break has.
fn break_list(more: &[(usize, u8)]) -> Vec<u8> {
    let mut list = vec![0u8; 24];
    for (k, bits) in [(2, 0x18), (15, 0x40), (20, 0x20)].iter().chain(more) {
        list[*k] |= bits;
    }
    list
}

#[test]
fn breaks_of_both_axes_are_read_with_their_steps_and_scales() {
    let plain = record(&break_list(&[(2, 0xA0), (3, 0x04)]), &[vec![1], real(2.5), real(7.0), real(0.5), vec![3]]);
    let log = record(
        &break_list(&[(2, 0x80), (3, 0x01), (16, 0x40)]),
        &[vec![1], real(10.0), real(100.0), vec![1], vec![0, 0], number(5000)],
    );
    let off = record(&break_list(&[]), &[real(1.0), real(2.0)]);
    let bytes = storage([[&b"front"[..], &plain, &off].concat(), vec![], log, vec![]]);
    let [x, y] = axis_breaks(&bytes);
    let usual =
        StoredBreak { from: 2.5, to: 7.0, step: Some(0.5), log_after: false, minor: Some(3), position_pct: None };
    assert_eq!(x, [usual]);
    let on_log =
        StoredBreak { from: 10.0, to: 100.0, step: None, log_after: true, minor: None, position_pct: Some(25.0) };
    assert_eq!(y, [on_log]);
    // without a place of its own the gap stands where the first part ends: 2.5 of the 2.5 + 3 that are left
    let placed = usual.on_axis(0.0, 10.0, ScaleKind::Linear);
    assert!((placed.position_pct - 100.0 * 2.5 / 5.5).abs() < 1e-9 && !placed.auto_position);
    assert_eq!((placed.step_after, placed.minor_after), (Some(0.5), Some(3)));
    assert_eq!(on_log.on_axis(1.0, 1000.0, ScaleKind::Log10).position_pct, 25.0);
    // cut or missing settings give no breaks
    for n in 0..bytes.len() {
        axis_breaks(&bytes[..n]);
    }
    assert_eq!(axis_breaks(&bytes[..bytes.len() - 9]), [vec![], vec![]]);
}

#[test]
fn special_ticks_have_a_place_and_a_text() {
    let mut list = vec![0u8; 16];
    (list[11], list[15]) = (0x08, 0x01);
    let tick = |v: f64, t: &str| [&[0x23][..], &v.to_le_bytes(), &[t.len() as u8], t.as_bytes()].concat();
    let ticks = record(&list, &[vec![2], tick(1.5, "\u{393}"), tick(4.0, "")]);
    let [x, y] = special_ticks(&storage([vec![], [&b"side"[..], &ticks].concat(), vec![], vec![]]));
    let expected = [(1.5, "\u{393}"), (4.0, "")].map(|(value, t)| SpecialTick { value, label: t.to_string() });
    assert_eq!(x, expected);
    assert!(y.is_empty());
}

#[test]
fn reference_lines_have_a_value_a_colour_a_width_and_a_dash() {
    // the colour is a colour code: red as it stands
    let red = number(u32::from_le_bytes([255, 0, 0, 1]) as usize);
    let line = |v: f64| {
        let fields = [number(7), red.clone(), number(1000), vec![1], vec![0; 4], real(v)];
        record(&[4, 0, 0, 0, 0xC0, 1, 0, 0], &fields)
    };
    let [x, y] = reference_lines(&storage([vec![], vec![], [line(2.0), line(-3.5)].concat(), vec![]]));
    assert!(x.is_empty());
    let expected = [2.0, -3.5].map(|value| ReferenceLine {
        value,
        color: Color::rgb(255, 0, 0),
        width_pt: 2.0,
        dash: Dash::ALL[1],
    });
    assert_eq!(y, expected);
}

#[test]
fn the_bins_of_a_histogram_are_given_by_size_or_by_number() {
    let bins = |by_number: bool, first: f64| {
        let mut b = vec![0u8; 48];
        b[14] = u8::from(by_number);
        for (at, v) in [(16, first), (32, 10.0), (40, 2.0)] {
            b[at..at + 8].copy_from_slice(&v.to_le_bytes());
        }
        let mut header = vec![0u8; 131];
        header[crate::opj::window::ANN_NAME_AT..][..6].copy_from_slice(b"__BCO2");
        histogram_bins(&WinAnnotation { header, block2: b, ..Default::default() })
    };
    let style = |size| {
        Some(HistogramStyle {
            bin_size: Some(size),
            begin: Some(2.0),
            end: Some(10.0),
            gap_pct: None,
            ..Default::default()
        })
    };
    assert_eq!((bins(false, 0.5), bins(true, 4.0)), (style(0.5), style(2.0)));
    assert_eq!((bins(false, 0.0), bins(false, f64::NAN)), (None, None));
}

#[test]
fn hatches_are_counted_in_threes() {
    assert_eq!(fill_pattern(0).0, FillPattern::None);
    assert_eq!(fill_pattern(4), (FillPattern::BackwardDiagonal, 2.5));
    assert_eq!(fill_pattern(11), (FillPattern::Horizontal, 4.0));
    assert_eq!(fill_pattern(18), (FillPattern::Cross, 6.0));
    assert_eq!(fill_pattern(19).0, FillPattern::None);
}
