//! What is special to the `.opju` reader. That a project gives the same import from both formats is checked by
//! the tests of the `.opj` writer, which pack everything they write as an `.opju` file too
//! (`testutil::assert_same_as_opju`).

use super::coding::EMPTY;
use super::testutil::{classic, number, opju_from, plain, record};
use super::*;
use crate::opj::testutil::dataset_header;
use sheaf_core::column::{Column, Designation};
use sheaf_core::{ColumnData, Project};

fn read(bytes: &[u8]) -> Result<OpjImport, IoError> {
    read_opju_bytes(bytes, Path::new("made.opju"))
}

/// The start of a file, up to the first data set.
fn start() -> Vec<u8> {
    [&b"CPYUA 4.3811 180\n"[..], &plain(b"head"), b"PrvwOPJU", &[0; 8], &classic(&[0; 100]), &EMPTY].concat()
}

/// A file with one data set and nothing behind the data.
fn one_set(header: &[u8], values: &[u8]) -> Vec<u8> {
    let about = [&24u64.to_le_bytes()[..], &(values.len() as u64).to_le_bytes(), &[1; 8]].concat();
    [&start()[..], &record(header), &plain(&about), values, &[0; 4], &[0], &EMPTY, &[0, 0], &EMPTY].concat()
}

fn first_column(bytes: &[u8]) -> Column {
    read(bytes).unwrap().workbooks[0].sheets[0].columns[0].clone()
}

/// A project with a workbook (text, numbers, a formula) and a graph, small enough to damage at every byte.
fn small_project() -> Vec<u8> {
    let mut p = Project::new();
    let book = p.add_workbook("Book1");
    let x = p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 2.0, 3.5])).unwrap();
    let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![0.1, 0.2, f64::NAN, 0.4])).unwrap();
    let t = ["one", "two", "two", "\u{b5}m"].map(String::from).to_vec();
    p.add_column(book, 0, Designation::Label, ColumnData::text(t)).unwrap();
    let graph = p.add_graph(sheaf_core::template::Template::Line);
    p.add_plot_xy(graph, 0, Some(x), y, None).unwrap();
    opju_from(&crate::opj::write_named(&p, "small", 0.0).unwrap().bytes)
}

#[test]
fn files_that_are_not_unicode_projects_are_refused() {
    for bytes in [
        &b""[..],
        b"CPYA 4.2673 378#\n",
        b"CPYUA 4.3811 180",
        b"CPYUA 4.3811 180\n",
        b"CPYUA 4.3811 180\n\x04head\nPrvwOPJ",
    ] {
        assert!(matches!(read(bytes), Err(IoError::OpjuFormat { .. })), "{bytes:?}");
    }
    assert!(has_signature(b"CPYUA 4.3811 180\n") && !has_signature(b"CPYA 4.2673 378#\n"));
}

#[test]
fn an_unknown_width_of_numbers_is_a_warning_and_the_other_columns_are_read() {
    // a column of 2-byte integers, a form no sample has, then a text column
    let short = dataset_header("Book1_A", 0x0801 | 0x4000, 2, 3);
    let values = [&[5][..], &number(3), &[6, 0x11, 0x3F]].concat();
    let text = dataset_header("Book1_B", 0x6021, 50, 2);
    let words = [&[5][..], &number(2), &number(2), b"ab", &number(0)].concat();
    let about = |v: &[u8]| plain(&[&24u64.to_le_bytes()[..], &(v.len() as u64).to_le_bytes(), &[1; 8]].concat());
    let mut file = start();
    for (h, v) in [(&short, &values), (&text, &words)] {
        file.extend([record(h), about(v), v.clone(), vec![0; 4]].concat());
    }
    file.extend([&[0][..], &EMPTY, &[0, 0], &EMPTY].concat());
    let imp = read(&file).unwrap();
    assert_eq!(imp.workbooks[0].sheets[0].columns.len(), 1);
    let Some(texts) = imp.workbooks[0].sheets[0].columns[0].text() else { panic!("a text column") };
    assert_eq!(texts, ["ab", ""]);
    assert!(imp.warnings.iter().any(|w| w.contains("1 column(s) were skipped")), "{:?}", imp.warnings);
}

#[test]
fn complex_numbers_are_unpacked_in_pairs() {
    // the pair (1, 0) twice, then the end: as an `.opj` file holds the same 16-byte cells
    let header = dataset_header("Book1_A", 0x0601, 16, 2);
    let values = [&[5][..], &number(2), &number(4), &[9 * 2 + 8, 0xF0, 0x3F], &[0x64]].concat();
    let imp = read(&one_set(&header, &values)).unwrap();
    let elements = [1.0f64, 0.0, 1.0, 0.0].map(f64::to_le_bytes).concat();
    let info = opj::dataset::parse_header(
        &header,
        opj::frame::Extent { pos: 0, len: 0 },
        opj::frame::Extent { pos: 0, len: 0 },
    );
    match opj::dataset::decode(&info, &elements) {
        Ok(d) => assert_eq!(format!("{:?}", imp.workbooks[0].sheets[0].columns[0].data), format!("{:?}", d.data)),
        Err(why) => assert!(imp.warnings.iter().any(|w| w.contains(&why)), "{:?}", imp.warnings),
    }
}

#[test]
fn a_run_of_equal_cells_cannot_ask_for_more_than_the_limit() {
    let header = dataset_header("Book1_A", 0x6121, 10, 0x7FFF_FFFF);
    let rows = 1usize << 40;
    let values = [&[5][..], &number(rows), &[0xFF, 0xFF], &number(rows), &[0], &number(2 * rows), &[0x64, 0xCE, 0xFA]];
    let imp = read(&one_set(&header, &values.concat())).unwrap();
    assert!(imp.workbooks.is_empty());
    assert!(imp.warnings.iter().any(|w| w.contains("could not be unpacked")), "{:?}", imp.warnings);
}

#[test]
fn runs_of_equal_cells_and_single_cells_are_read() {
    let header = dataset_header("Book1_A", 0x6121, 10, 6);
    let values = [
        &[5][..],
        &number(6),
        &[0, 0, 0x64],                          // one zero
        &[0xFF, 0xFF, 3, 0, 6, 26, 0xF0, 0x3F], // three times 1.0
        &[1, 0, 2, b'h', b'i'],                 // one text
        &[0, 0, 0x65],                          // no value
        &[0xCE, 0xFA],
    ]
    .concat();
    let c = first_column(&one_set(&header, &values));
    let ColumnData::Mixed { numbers, texts } = &c.data else { panic!("{:?}", c.data) };
    assert_eq!(numbers[..4], [0.0, 1.0, 1.0, 1.0]);
    assert!(numbers[4].is_nan() && numbers[5].is_nan());
    assert_eq!(texts.iter().map(|(r, t)| (*r, t.as_str())).collect::<Vec<_>>(), [(4, "hi")]);
}

#[test]
fn damage_behind_the_data_keeps_the_data() {
    let file = small_project();
    let whole = read(&file).unwrap();
    assert_eq!((whole.workbooks.len(), whole.graphs.len()), (1, 1));
    let windows = file.windows(6).rposition(|w| w == b"\x05Book1").unwrap_or(file.len() / 2);
    let cut = read(&file[..windows]).unwrap();
    assert_eq!(cut.workbooks[0].sheets[0].columns.len(), 3);
    assert_eq!(cut.workbooks[0].sheets[0].columns[2].data, whole.workbooks[0].sheets[0].columns[2].data);
    assert!(!cut.warnings.is_empty());
}

#[test]
fn damaged_bytes_and_cut_files_give_errors_not_panics() {
    // every byte set to 0x00 and 0xFF in turn (as for the `.opj` reader, T694), and the file cut there
    let file = small_project();
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let mut panics = Vec::new();
    for at in 0..file.len() {
        for v in [0x00u8, 0x81, 0xFF] {
            let mut b = file.clone();
            b[at] = v;
            if std::panic::catch_unwind(|| drop(read(&b))).is_err() {
                panics.push((at, v));
            }
        }
        if std::panic::catch_unwind(|| drop(read(&file[..at]))).is_err() {
            panics.push((at, 1));
        }
    }
    std::panic::set_hook(hook);
    assert!(
        panics.is_empty(),
        "{} panics in {} bytes: {:?}",
        panics.len(),
        file.len(),
        &panics[..panics.len().min(12)]
    );
}

#[test]
fn open_project_gives_the_graph_of_an_opju_file() {
    let dir = std::env::temp_dir().join(format!("sheaf-opju-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("made.OPJU");
    std::fs::write(&path, small_project()).unwrap();
    let opened = crate::open_project(&path).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(opened.foreign && opened.save_path.is_none());
    assert_eq!((opened.project.workbooks().count(), opened.project.graphs().count()), (1, 1));
    assert!(opened.warnings[0].contains("Unicode project"), "{:?}", opened.warnings);
}

/// Reads every `.opju` file of the folder in `SHEAF_OPJU_SAMPLES`; run by hand, no sample is part of the
/// repository.
#[test]
#[ignore = "needs a folder of .opju files in SHEAF_OPJU_SAMPLES"]
fn every_sample_file_is_read_to_its_end() {
    let dir = std::env::var("SHEAF_OPJU_SAMPLES").expect("SHEAF_OPJU_SAMPLES");
    let mut n = 0;
    for e in std::fs::read_dir(dir).unwrap() {
        let path = e.unwrap().path();
        if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("opju")) {
            let imp = read_opju(&path).unwrap_or_else(|e| panic!("{e}"));
            let bad = ["damaged", "could not be unpacked", "folder tree"];
            assert!(!imp.warnings.iter().any(|w| bad.iter().any(|b| w.contains(b))), "{path:?}: {:?}", imp.warnings);
            n += 1;
        }
    }
    assert!(n > 0, "no .opju file in the folder");
}
