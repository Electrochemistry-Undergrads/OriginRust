//! Send Graphs to Word (T242): a Word document (`.docx`, Office Open XML) with one graph per page, the
//! graph as a PNG picture as large as fits the text area of the project's page (Page Setup's paper and
//! orientation, one-inch margins; keeping its proportions, centred), and the graph's name in a paragraph
//! under it. Origin hands its graphs to a
//! running Word; Argos writes the file, which Word (and LibreOffice Writer) opens. The package holds the
//! document, its relationships and the pictures, and no more.

use crate::pptx::png_size;
use argos_core::page_setup::{Orientation, PageSetup};
use std::io::{Cursor, Write};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

/// The page of the document: its size in twips (1440 a inch), landscape when Page Setup says so.
/// Automatic orientation is portrait: a Word document with captions, as before Page Setup was used.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct DocxPage {
    pub w_twips: i64,
    pub h_twips: i64,
}

impl DocxPage {
    /// The paper of `setup`, turned when its orientation is Landscape.
    pub fn from_setup(setup: &PageSetup) -> DocxPage {
        let (w, h) = setup.paper.size_pt();
        let (w, h) = if setup.orientation == Orientation::Landscape { (h, w) } else { (w, h) };
        DocxPage { w_twips: (w * 20.0).round() as i64, h_twips: (h * 20.0).round() as i64 }
    }

    /// The text area in EMU (914400 an inch; a twip is 635 EMU): the page less one inch at each side,
    /// and less one inch at the top and bottom and half an inch kept for the caption.
    pub fn text_emu(&self) -> (i64, i64) {
        ((self.w_twips - 2880) * 635, (self.h_twips - 2880 - 720) * 635)
    }
}

/// One graph: a PNG picture and its name (the caption).
#[derive(Clone, Debug, PartialEq)]
pub struct DocxPicture {
    pub png: Vec<u8>,
    pub name: String,
}

/// The size in EMU of a picture of `w` x `h` pixels: as large as fits the text area `text` (EMU),
/// proportions kept.
pub fn fit(w: u32, h: u32, text: (i64, i64)) -> (i64, i64) {
    let k = (text.0 as f64 / f64::from(w)).min(text.1 as f64 / f64::from(h));
    ((f64::from(w) * k).round() as i64, (f64::from(h) * k).round() as i64)
}

/// The bytes of a `.docx` with the pictures in order, one per page, on `page`. An error names a picture
/// that is not a PNG, or says that there is none.
pub fn docx_bytes(pictures: &[DocxPicture], page: &DocxPage) -> Result<Vec<u8>, String> {
    if pictures.is_empty() {
        return Err("there is no graph to send".to_string());
    }
    let sizes = pictures
        .iter()
        .map(|p| png_size(&p.png).ok_or_else(|| format!("the picture of '{}' is not a PNG", p.name)))
        .collect::<Result<Vec<_>, _>>()?;
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let mut put = |name: &str, bytes: &[u8], deflate: bool| -> Result<(), String> {
        zip.start_file(name, if deflate { deflated } else { stored }).map_err(|e| e.to_string())?;
        zip.write_all(bytes).map_err(|e| e.to_string())
    };
    put("[Content_Types].xml", CONTENT_TYPES.as_bytes(), true)?;
    put("_rels/.rels", ROOT_RELS.as_bytes(), true)?;
    put("docProps/core.xml", CORE_PROPS.as_bytes(), true)?;
    put("docProps/app.xml", APP_PROPS.as_bytes(), true)?;
    put("word/document.xml", document(pictures, &sizes, page).as_bytes(), true)?;
    put("word/_rels/document.xml.rels", document_rels(pictures.len()).as_bytes(), true)?;
    for (i, p) in pictures.iter().enumerate() {
        // PNG data is already compressed.
        put(&format!("word/media/image{}.png", i + 1), &p.png, false)?;
    }
    let cursor = zip.finish().map_err(|e| e.to_string())?;
    Ok(cursor.into_inner())
}

/// Text for XML.
fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if (c as u32) < 0x20 && !matches!(c, '\t' | '\n' | '\r') => {}
            c => out.push(c),
        }
    }
    out
}

const XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;

const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/><Override PartName="/docProps/app.xml" ContentType="application/vnd.openxmlformats-officedocument.extended-properties+xml"/></Types>"#;

const ROOT_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/><Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties" Target="docProps/app.xml"/></Relationships>"#;

const CORE_PROPS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Graphs</dc:title><dc:creator>Argos</dc:creator></cp:coreProperties>"#;

const APP_PROPS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/extended-properties"><Application>Argos</Application></Properties>"#;

fn document(pictures: &[DocxPicture], sizes: &[(u32, u32)], page: &DocxPage) -> String {
    let mut body = String::new();
    let text = page.text_emu();
    for (i, (p, &(w, h))) in pictures.iter().zip(sizes).enumerate() {
        let k = i + 1;
        let (cx, cy) = fit(w, h, text);
        let name = escape(&p.name);
        // The picture, centred, in a paragraph of its own; the caption under it; a page break before
        // every graph but the first.
        let brk = if i > 0 { r#"<w:r><w:br w:type="page"/></w:r>"# } else { "" };
        body.push_str(&format!(
            r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr>{brk}<w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="{cx}" cy="{cy}"/><wp:docPr id="{k}" name="{name}" descr="{name}"/><wp:cNvGraphicFramePr><a:graphicFrameLocks noChangeAspect="1"/></wp:cNvGraphicFramePr><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic><pic:nvPicPr><pic:cNvPr id="{k}" name="image{k}.png"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="rId{k}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p><w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:t xml:space="preserve">{name}</w:t></w:r></w:p>"#
        ));
    }
    // A landscape page is wider than tall: Word needs the orient attribute as well as the swapped sizes.
    let (w, h) = (page.w_twips, page.h_twips);
    let orient = if w > h { r#" w:orient="landscape""# } else { "" };
    format!(
        r#"{XML}<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><w:body>{body}<w:sectPr><w:pgSz w:w="{w}" w:h="{h}"{orient}/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr></w:body></w:document>"#
    )
}

fn document_rels(n: usize) -> String {
    let mut s = format!(r#"{XML}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#);
    for k in 1..=n {
        s.push_str(&format!(
            r#"<Relationship Id="rId{k}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/image{k}.png"/>"#
        ));
    }
    s.push_str("</Relationships>");
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use argos_core::page_setup::Paper;
    use std::io::Read;

    /// The 24 header bytes `png_size` reads.
    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut v = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];
        v.extend_from_slice(b"IHDR");
        v.extend_from_slice(&w.to_be_bytes());
        v.extend_from_slice(&h.to_be_bytes());
        v
    }

    /// The text area of a Letter portrait page with one-inch margins (6.5 x 9 inches less the caption).
    const LETTER_TEXT: (i64, i64) = (5_943_600, 7_772_400);

    /// The document part of a `.docx` of `pics` on the page of `setup`.
    fn document_of(pics: &[DocxPicture], setup: &PageSetup) -> String {
        let page = DocxPage::from_setup(setup);
        let mut zip = zip::ZipArchive::new(Cursor::new(docx_bytes(pics, &page).unwrap())).unwrap();
        let mut s = String::new();
        zip.by_name("word/document.xml").unwrap().read_to_string(&mut s).unwrap();
        s
    }

    /// The picture's extent (cx, cy) in the document part.
    fn extent_of(doc: &str) -> (i64, i64) {
        let rest = doc.split(r#"<wp:extent cx=""#).nth(1).unwrap();
        let (cx, rest) = rest.split_once(r#"" cy=""#).unwrap();
        let cy = rest.split('"').next().unwrap();
        (cx.parse().unwrap(), cy.parse().unwrap())
    }

    #[test]
    fn a_picture_fills_the_text_width_or_height_keeping_its_proportions() {
        assert_eq!(fit(2000, 1000, LETTER_TEXT), (LETTER_TEXT.0, LETTER_TEXT.0 / 2));
        let (cx, cy) = fit(500, 1000, LETTER_TEXT);
        assert_eq!((cx, cy), (LETTER_TEXT.1 / 2, LETTER_TEXT.1));
    }

    #[test]
    fn the_default_page_setup_is_the_letter_portrait_document_of_before() {
        let pics = [DocxPicture { png: png(2000, 1000), name: "G".into() }];
        let doc = document_of(&pics, &PageSetup::default());
        assert!(doc.contains(r#"<w:pgSz w:w="12240" w:h="15840"/>"#), "{doc}");
        assert!(!doc.contains("w:orient"));
        assert_eq!(extent_of(&doc), (LETTER_TEXT.0, LETTER_TEXT.0 / 2));
    }

    #[test]
    fn a_4_portrait_page_is_a4_and_its_text_area_is_a4_less_the_margins() {
        let pics = [DocxPicture { png: png(2000, 1000), name: "G".into() }];
        let setup = PageSetup { paper: Paper::A4, ..PageSetup::default() };
        let doc = document_of(&pics, &setup);
        assert!(doc.contains(r#"<w:pgSz w:w="11906" w:h="16838"/>"#), "{doc}");
        assert!(!doc.contains("w:orient"));
        assert_eq!(extent_of(&doc), ((11906 - 2880) * 635, (11906 - 2880) * 635 / 2));
    }

    #[test]
    fn a_landscape_page_swaps_its_sizes_and_says_so_and_a_wide_graph_is_larger() {
        let wide = [DocxPicture { png: png(2000, 1000), name: "G".into() }];
        let landscape = PageSetup { orientation: Orientation::Landscape, ..PageSetup::default() };
        let doc = document_of(&wide, &landscape);
        assert!(doc.contains(r#"<w:pgSz w:w="15840" w:h="12240" w:orient="landscape"/>"#), "{doc}");
        let (cx, _) = extent_of(&doc);
        let (portrait_cx, _) = extent_of(&document_of(&wide, &PageSetup::default()));
        assert!(cx > portrait_cx, "{cx} > {portrait_cx}");
        // The text area of the landscape page: 9 x 6.5 inches less the caption, never left.
        let (_, cy) = extent_of(&doc);
        assert!(cx <= (15840 - 2880) * 635 && cy <= (12240 - 3600) * 635);
    }

    #[test]
    fn a_very_high_graph_on_a_landscape_page_stays_in_the_text_area() {
        let tall = [DocxPicture { png: png(300, 3000), name: "T".into() }];
        // Letter's landscape text area is lower than its portrait one, A3's is higher: the graph fills either.
        for (paper, text_height) in [(Paper::Letter, (12240 - 3600) * 635), (Paper::A3, (16838 - 3600) * 635)] {
            let landscape = PageSetup { paper, orientation: Orientation::Landscape, ..PageSetup::default() };
            let doc = document_of(&tall, &landscape);
            assert_eq!(DocxPage::from_setup(&landscape).text_emu().1, text_height);
            assert_eq!(extent_of(&doc), (text_height / 10, text_height), "{paper:?}");
        }
    }

    #[test]
    fn one_picture_per_page_with_its_name_under_it() {
        let pics = vec![
            DocxPicture { png: png(800, 600), name: "Graph1".into() },
            DocxPicture { png: png(600, 800), name: "B & <C>".into() },
        ];
        let page = DocxPage::from_setup(&PageSetup::default());
        let mut zip = zip::ZipArchive::new(Cursor::new(docx_bytes(&pics, &page).unwrap())).unwrap();
        let mut text = |name: &str| {
            let mut s = String::new();
            zip.by_name(name).unwrap().read_to_string(&mut s).unwrap();
            s
        };
        let doc = text("word/document.xml");
        assert_eq!(doc.matches("<wp:inline ").count(), 2);
        assert_eq!(doc.matches(r#"<w:br w:type="page"/>"#).count(), 1, "a break between the two");
        assert!(doc.contains(r#"r:embed="rId2""#) && doc.contains("B &amp; &lt;C&gt;"));
        assert!(text("word/_rels/document.xml.rels").contains(r#"Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/image2.png""#));
        assert!(zip.by_name("word/media/image1.png").is_ok());
    }

    #[test]
    fn nothing_to_send_or_not_a_png_is_an_error() {
        let page = DocxPage::from_setup(&PageSetup::default());
        assert!(docx_bytes(&[], &page).is_err());
        let bad = [DocxPicture { png: vec![1, 2, 3], name: "G".into() }];
        assert_eq!(docx_bytes(&bad, &page).unwrap_err(), "the picture of 'G' is not a PNG");
    }
}
