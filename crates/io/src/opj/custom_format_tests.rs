//! A column's custom display format from the storage of an `.opju` column (T810).

use super::strings::TextCode;
use super::window::WinColumn;
use super::{column_display, unread_custom_format};
use argos_core::format::NumberFormat;

/// A numeric column record with display 5 (custom) whose storage holds `code` as setting 0x298.
fn column(code: &str) -> WinColumn {
    let mut record = vec![0; 0x40];
    record[0x1E] = 0x50;
    let mut storage = b"SYSTEM\x03\x00X\x01".to_vec();
    storage.extend([0x98, 0x02, 0x10, code.len() as u8]);
    storage.extend(code.as_bytes());
    storage.extend([0, 0, 0, 0]);
    WinColumn {
        dataset: 1,
        designation: 0,
        short_name: "A".into(),
        value_type: 0,
        note: Vec::new(),
        record,
        storage,
        code: TextCode::default(),
    }
}

#[test]
fn a_custom_format_is_kept_and_an_unreadable_one_is_told() {
    // Codes that are a plain number of digits stay Argos's own displays.
    assert_eq!(column_display(&column(".2")), Some(NumberFormat::Decimal(2)));
    for (code, value, shown) in [("#.0%", 0.125, "12.5%"), ("*3 \"km\"", 71.4637, "71.5 km")] {
        let rec = column(code);
        let format = column_display(&rec).expect(code);
        assert!(matches!(format, NumberFormat::Custom(c) if c.as_str() == code), "{format:?}");
        assert_eq!(format.format(value), shown);
        assert_eq!(unread_custom_format(&rec), None);
    }
    let rec = column("0.00");
    assert_eq!(column_display(&rec), None);
    assert_eq!(unread_custom_format(&rec).as_deref(), Some("0.00"));
}
