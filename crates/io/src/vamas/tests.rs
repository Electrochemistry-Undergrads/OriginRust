use super::*;

const FIXTURE: &str = include_str!("../../tests/fixtures/vamas/xps.vms");

// These boundaries describe the hand-written synthetic fixture, not a format reader.
// Its header has 18 lines; Survey is followed by C1s and an end marker.
fn header() -> Vec<String> {
    FIXTURE.lines().take(18).map(str::to_string).collect()
}

fn survey() -> Vec<String> {
    FIXTURE.lines().skip(18).take(63).map(str::to_string).collect()
}

fn one_spectrum(change: impl FnOnce(&mut Vec<String>, &mut Vec<String>)) -> String {
    let mut h = header();
    h[17] = "1".into();
    let mut b = survey();
    change(&mut h, &mut b);
    h.extend(b);
    h.push("end of experiment".into());
    h.join("\n") + "\n"
}

fn parse(text: &str) -> VamasImport {
    read_vamas(text.as_bytes(), "synthetic.vms").unwrap()
}

fn error(text: &str, contains: &str) {
    let e = read_vamas(text.as_bytes(), "synthetic.vms").unwrap_err().to_string();
    assert!(e.contains("synthetic.vms") && e.contains("VAMAS"), "{e}");
    assert!(e.contains(contains), "expected {contains:?} in {e}");
}

#[test]
fn every_block_keeps_raw_axes_variables_metadata_and_acquisition_settings() {
    let r = parse(FIXTURE);
    assert!(r.warnings.is_empty());
    assert_eq!(r.workbook.sheets.len(), 2);
    let survey = &r.workbook.sheets[0];
    assert_eq!(survey.name, "Survey");
    assert_eq!(survey.columns[0].designation, Designation::X);
    assert_eq!(survey.columns[0].long_name, "Kinetic Energy");
    assert_eq!(survey.columns[0].numeric().unwrap(), [100.0, 100.5, 101.0]);
    assert_eq!(survey.columns[1].designation, Designation::Y);
    // Dwell time 0.2 and two scans must not change stored counts.
    assert_eq!(survey.columns[1].numeric().unwrap(), [10.0, 20.0, 30.0]);
    assert_eq!(survey.columns[1].units, "counts/s");
    assert_eq!(survey.columns[2].numeric().unwrap(), [1.0, 0.9, 0.8]);
    assert_eq!(survey.columns[2].long_name, "Transmission");
    assert_eq!(r.workbook.sheets[1].columns[0].numeric().unwrap(), [285.0, 284.5, 284.0]);
    let comments = &survey.columns[1].comments;
    for detail in [
        "Synthetic laboratory",
        "Synthetic block comment",
        "Synthetic sample",
        "Al K alpha",
        "1486.6",
        "Sensitivity (d): 1",
        "Etch time (s): 0",
    ] {
        assert!(comments.contains(detail), "missing {detail:?}: {comments}");
    }
    assert!(r.header.iter().any(|(k, v)| k.contains("C1s") && k.ends_with("Block") && v == "C1s"));
}

#[test]
fn irregular_scans_keep_explicit_nonuniform_x_and_interleaved_signals() {
    let text = one_spectrum(|h, b| {
        h[8] = "IRREGULAR".into();
        // Replace regular-axis metadata and corresponding-variable descriptors.
        b.splice(32..41, ["3", "Binding Energy", "eV", "counts", "counts/s", "Transmission", "d"].map(str::to_string));
        // Replace count, minima/maxima and interleaved data as an independent three-row example.
        let tail = b.len() - 11;
        b.splice(
            tail..,
            ["9", "283.1", "285", "10", "30", "0.8", "1", "285 10 1", "284.3 20 0.9", "283.1 30 0.8"]
                .map(str::to_string),
        );
    });
    let r = parse(&text);
    let s = &r.workbook.sheets[0];
    assert_eq!(s.columns.len(), 3);
    assert_eq!(s.columns[0].designation, Designation::X);
    assert_eq!(s.columns[0].long_name, "Binding Energy");
    assert_eq!(s.columns[0].numeric().unwrap(), [285.0, 284.3, 283.1]);
    assert_eq!(s.columns[1].numeric().unwrap(), [10.0, 20.0, 30.0]);
    assert_eq!(s.columns[2].numeric().unwrap(), [1.0, 0.9, 0.8]);
}

#[test]
fn inclusion_and_exclusion_lists_inherit_first_block_fields_across_three_spectra() {
    for exclusion in [false, true] {
        let mut h = header();
        h[17] = "3".into();
        let list = if exclusion {
            std::iter::once("-39".to_string())
                .chain((1..=40).filter(|&n| n != 31).map(|n| n.to_string()))
                .collect::<Vec<_>>()
        } else {
            vec!["1".into(), "31".into()]
        };
        h.splice(13..14, list);
        h.extend(survey());
        // Only parameter group 31 (regular abscissa) is supplied in later blocks.
        // Corresponding variables, comments, technique and all acquisition settings inherit.
        for (id, start, step, data) in [
            ("Narrow A", "300", "-1", [11.0, 1.1, 21.0, 1.2, 31.0, 1.3]),
            ("Narrow B", "500", "2", [12.0, 2.1, 22.0, 2.2, 32.0, 2.3]),
        ] {
            h.extend(
                [id, "Second sample", "Binding Energy", "eV", start, step, "6", "0", "100", "0", "3"]
                    .map(str::to_string),
            );
            h.extend(data.map(|n| n.to_string()));
        }
        let r = parse(&h.join("\n"));
        assert_eq!(r.workbook.sheets.len(), 3);
        let a = &r.workbook.sheets[1];
        let b = &r.workbook.sheets[2];
        assert_eq!(a.columns[0].numeric().unwrap(), [300.0, 299.0, 298.0]);
        assert_eq!(b.columns[0].numeric().unwrap(), [500.0, 502.0, 504.0]);
        assert_eq!(a.columns[1].numeric().unwrap(), [11.0, 21.0, 31.0]);
        assert_eq!(b.columns[1].numeric().unwrap(), [12.0, 22.0, 32.0]);
        assert_eq!(b.columns[2].long_name, "Transmission");
        assert!(b.columns[1].comments.contains("Synthetic block comment"));
        assert!(b.columns[1].comments.contains("Second sample"));
    }
}

#[test]
fn empty_transition_multiple_comments_manual_and_future_entries_do_not_shift_values() {
    let text = one_spectrum(|h, b| {
        b[30] = String::new(); // Transition is allowed to be empty; the following charge is still read.
        b[9] = "2".into();
        b.insert(11, "Second block comment".into());
        // One manual group ID, one future experiment entry and one future block entry.
        h.splice(14..17, ["1", "29", "1", "1", "Experiment extension"].map(str::to_string));
        b.insert(53, "Block extension".into());
    });
    let r = parse(&text);
    let s = &r.workbook.sheets[0];
    assert_eq!(s.columns[1].numeric().unwrap(), [10.0, 20.0, 30.0]);
    for fact in
        ["Second block comment", "Future block entry 1: Block extension", "Transition: \n", "Particle charge: -1"]
    {
        assert!(s.columns[0].comments.contains(fact), "missing {fact:?}: {}", s.columns[0].comments);
    }
    assert!(r.header.iter().any(|(k, v)| k == "Future experiment entry 1" && v == "Experiment extension"));
}

#[test]
fn map_and_depth_profile_conditional_fields_keep_the_spectrum_aligned() {
    for mode in ["MAP", "SDP", "MAPDP"] {
        let text = one_spectrum(|h, b| {
            h[7] = mode.into();
            let depth = mode != "MAP";
            let map = mode != "SDP";
            // Insert from last to first so positions refer to the unchanged synthetic block.
            if depth {
                b.splice(45..45, ["500", "2", "3", "4", "45", "0", "Ar+"].map(str::to_string));
            }
            if map {
                b.splice(18..18, ["10", "20"].map(str::to_string));
            }
            if depth {
                b.splice(14..14, ["18", "1", "1"].map(str::to_string));
            }
            if map {
                b.splice(12..12, ["1", "2"].map(str::to_string));
                h.splice(10..10, ["1", "1", "1"].map(str::to_string));
            }
        });
        let r = parse(&text);
        let s = &r.workbook.sheets[0];
        assert_eq!(s.columns[0].numeric().unwrap(), [100.0, 100.5, 101.0], "{mode}");
        assert_eq!(s.columns[1].numeric().unwrap(), [10.0, 20.0, 30.0], "{mode}");
        if mode != "SDP" {
            assert!(s.columns[1].comments.contains("Map X: 1"));
        }
        if mode != "MAP" {
            assert!(s.columns[1].comments.contains("Sputtering atomic number: 18"));
        }
    }
}

#[test]
fn malformed_layouts_and_data_report_context_instead_of_partial_workbooks() {
    for (old, new, message) in [
        ("\nNORM\n", "\nSEM\n", "unsupported experiment mode"),
        ("\nREGULAR\n", "\nMAPPING\n", "unsupported scan mode"),
        ("\nXPS\n", "\nSIMS\n", "unsupported technique"),
        ("\n100\n0.5\n2\ncounts", "\n100\n0\n2\ncounts", "abscissa increment"),
        ("\n10\n1\n20\n", "\nNaN\n1\n20\n", "ordinate value"),
    ] {
        let changed = FIXTURE.replacen(old, new, 1);
        assert_ne!(changed, FIXTURE);
        error(&changed, message);
    }
    error(&one_spectrum(|_, b| b[52] = "5".into()), "divisible");
    error(&one_spectrum(|_, b| b[52] = "50000001".into()), "limit");
    error(&one_spectrum(|_, b| b.truncate(58)), "ordinate");
    error(&one_spectrum(|_, b| b[36] = "0".into()), "at least one signal");
    error(&one_spectrum(|h, _| h[17] = "0".into()), "no spectra");
    error(&format!("{FIXTURE}\nunexpected data\n"), "unexpected content");
}

#[test]
fn duplicate_sheet_names_are_disambiguated_and_fortran_exponents_are_numeric() {
    let text = FIXTURE.replacen("\nC1s\n", "\nSurvey\n", 1).replacen("\n10\n1\n20\n", "\n1D1\n1\n2d1\n", 1);
    let r = parse(&text);
    assert_eq!(r.workbook.sheets[0].name, "Survey");
    assert_eq!(r.workbook.sheets[1].name, "Survey (2)");
    assert_eq!(r.workbook.sheets[0].columns[1].numeric().unwrap(), [10.0, 20.0, 30.0]);
}

#[test]
fn bom_encodings_and_windows_metadata_autodetect_without_a_vamas_extension() {
    let text = FIXTURE.replace("Synthetic laboratory", "Café laboratory – 測定");
    let utf8 = [vec![0xef, 0xbb, 0xbf], text.as_bytes().to_vec()].concat();
    let utf16le = [0xff, 0xfe].into_iter().chain(text.encode_utf16().flat_map(u16::to_le_bytes)).collect();
    let utf16be = [0xfe, 0xff].into_iter().chain(text.encode_utf16().flat_map(u16::to_be_bytes)).collect();
    let windows =
        FIXTURE.as_bytes().windows(b"Synthetic laboratory".len()).position(|p| p == b"Synthetic laboratory").unwrap();
    let mut cp1252 = FIXTURE.as_bytes().to_vec();
    cp1252.splice(windows..windows + b"Synthetic laboratory".len(), b"Caf\xe9 \x93laboratory\x94".iter().copied());
    let dir = std::env::temp_dir().join(format!("sheaf-vamas-encoding-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (name, bytes, expected) in [
        ("utf8", utf8, "Café laboratory – 測定"),
        ("utf16le", utf16le, "Café laboratory – 測定"),
        ("utf16be", utf16be, "Café laboratory – 測定"),
        ("windows", cp1252, "Café “laboratory”"),
        ("crlines", FIXTURE.replace('\n', "\r").into_bytes(), "Synthetic laboratory"),
    ] {
        assert!(looks_like_vamas(&bytes), "{name}");
        let path = dir.join(name);
        assert!(path.extension().is_none());
        std::fs::write(&path, bytes).unwrap();
        let r = crate::import_file(&path, crate::ImportKind::Auto, &Default::default(), &Default::default()).unwrap();
        assert_eq!(r.format, "vamas", "{name}");
        assert!(r.meta.iter().any(|(key, value)| key == "Institution" && value == expected), "{name}");
        assert_eq!(r.workbook.sheets[0].columns[1].numeric().unwrap(), [10.0, 20.0, 30.0]);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn signature_detection_does_not_decode_an_arbitrary_prefix_through_a_partial_character() {
    // A 256-byte prefix ends immediately after the first byte of this four-byte UTF-8 character.
    let utf8_padding = 255 - (3 + MAGIC.len() + 1);
    let text = FIXTURE.replace("Synthetic laboratory", &format!("{}🧪 laboratory", "a".repeat(utf8_padding)));
    let utf8 = [vec![0xef, 0xbb, 0xbf], text.into_bytes()].concat();
    assert_eq!(utf8[255], 0xf0);
    assert!(looks_like_vamas(&utf8));
    assert_eq!(read_vamas(&utf8, "unknown").unwrap().workbook.sheets.len(), 2);
    // A UTF-16 prefix ends with a high surrogate while its low surrogate is outside the prefix.
    let utf16_padding = (254 - (2 + 2 * (MAGIC.len() + 1))) / 2;
    let text = FIXTURE.replace("Synthetic laboratory", &format!("{}🧪 laboratory", "a".repeat(utf16_padding)));
    for big_endian in [false, true] {
        let mut bytes = if big_endian { vec![0xfe, 0xff] } else { vec![0xff, 0xfe] };
        for unit in text.encode_utf16() {
            bytes.extend(if big_endian { unit.to_be_bytes() } else { unit.to_le_bytes() });
        }
        let high_surrogate = if big_endian {
            u16::from_be_bytes([bytes[254], bytes[255]])
        } else {
            u16::from_le_bytes([bytes[254], bytes[255]])
        };
        assert!((0xd800..=0xdbff).contains(&high_surrogate));
        assert!(looks_like_vamas(&bytes));
        assert_eq!(read_vamas(&bytes, "unknown").unwrap().workbook.sheets.len(), 2);
    }
}

#[test]
fn invalid_manual_parameter_ids_are_rejected() {
    for id in ["0", "41", "-1"] {
        let text = one_spectrum(|h, _| {
            h.splice(14..15, ["1", id].map(str::to_string));
        });
        error(&text, "manual parameter");
    }
}

#[test]
fn case_variant_block_names_do_not_collide_in_the_workbook() {
    let mut h = header();
    h[17] = "3".into();
    for id in ["Survey", "survey", "SURVEY"] {
        let mut b = survey();
        b[0] = id.into();
        h.extend(b);
    }
    let r = parse(&h.join("\n"));
    let names = r.workbook.sheets.iter().map(|s| s.name.as_str()).collect::<Vec<_>>();
    assert_eq!(names, ["Survey", "survey (2)", "SURVEY (3)"]);
}
