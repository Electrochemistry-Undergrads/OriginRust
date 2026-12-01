//! `sheaf import --pages` of a PDF (T601): only the chosen pages become sheets.

use std::path::PathBuf;
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sheaf-cli-pdf-pages-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn sheaf(args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_sheaf")).args(args).output().expect("the program starts");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// A plain PDF of three pages, each with one row of two cells: a label and the page's number.
fn three_pages() -> Vec<u8> {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>".to_string(),
    ];
    for k in 0..3 {
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 6 0 R >> >> \
             /Contents {} 0 R >>",
            7 + k
        ));
    }
    objects.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_string());
    for k in 1..=3 {
        let content = format!("BT /F1 10 Tf 72 700 Td (page) Tj ET BT /F1 10 Tf 200 700 Td ({k}) Tj ET");
        objects.push(format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()));
    }
    let mut pdf = String::from("%PDF-1.4\n");
    for (i, o) in objects.iter().enumerate() {
        pdf.push_str(&format!("{} 0 obj\n{o}\nendobj\n", i + 1));
    }
    pdf.push_str("trailer << /Root 1 0 R >>\n%%EOF\n");
    pdf.into_bytes()
}

#[test]
fn only_the_chosen_pages_are_imported_and_reimport_keeps_them() {
    let dir = scratch("import");
    let path = dir.join("report.pdf");
    std::fs::write(&path, three_pages()).unwrap();
    let out_path = dir.join("report.sheaf");
    let (ok, _, err) = sheaf(&["import", path.to_str().unwrap(), "--pages", "2-", "-o", out_path.to_str().unwrap()]);
    assert!(ok, "{err}");
    let p = sheaf_io::project_file::load(&out_path).unwrap();
    let book = p.workbooks().next().unwrap();
    let names: Vec<&str> = book.sheets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Page2", "Page3"]);
    assert_eq!(book.sheets[0].columns[1].numeric().unwrap(), [2.0]);
    // The book's source keeps the pages, so reading it again gives the same sheets.
    let source = book.source.clone().unwrap();
    let again = sheaf_io::import_file_again(&path, sheaf_io::ImportKind::Auto, &source).unwrap();
    assert_eq!(again.workbook.sheets.len(), 2);
    // A list naming no page of the file is refused.
    let (ok, _, err) = sheaf(&["import", path.to_str().unwrap(), "--pages", "7", "-o", out_path.to_str().unwrap()]);
    assert!(!ok && err.contains("none of them in"), "{err}");
}
