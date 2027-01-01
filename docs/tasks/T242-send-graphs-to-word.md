# T242: Send Graphs to Word (parity "Send to PowerPoint or Word")

**Status:** done 2026-11-20 (Claude Windows "claude:1"), **not measured** in Origin. The Send Graphs to
PowerPoint window has a Word (.docx) choice, and `argos export project -o graphs.docx` writes the same: a
Word document with one graph per page, the graph as a 300 dpi PNG fitted to the text area, its name under it
(`argos_io::docx`, `argos_ops::render::write_graphs_docx`). Opened in Word through COM: 2 pages, 2 inline
pictures, the captions (Letter). The page is the project's Page Setup paper and orientation (graphing 17.11):
Automatic stays portrait, Landscape turns the page; the Letter default gives the document of before.
**Size:** S. **Source:** feature-parity "Send to PowerPoint or Word"; follows T232.
**Spec:** `docs/spec/graphing.md` 17.11.

## Tests

- `crates/io/src/docx.rs`: picture fit, one picture per page with its caption and escaping, errors; the default
  Letter document, A4 portrait, Letter landscape (swapped sizes and `orient`), a very high graph on A3 landscape.
- `crates/cli/tests/it/send_pptx.rs`: `--all-graphs -o graphs.docx`; the A4 landscape sizes of the Page Setup.
- `crates/app/src/app/ui_tests/send_ppt.rs`: the Word choice and the written file.

## Left

- Origin's Send Graphs to Word options (later versions were not compared).
