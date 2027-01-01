# T238: MCP `batch_process` (Batch Processing for assistants)

**Status:** done 2026-11-20; read options (MCP) and a CLI template name (`argos batch -t NAME`) done 2027-01-01. (Claude Windows "claude:3"). The MCP tool `batch_process {files, template,
summary?, identifier?, delete_books?}` runs the batch of File > Batch Processing... (T165, T233) and
`argos batch` (T235) on the session project through the same `Project::batch_process`; attached to
the app it is one undo step.
**Size:** S. **Source:** T235 "Left" (MCP access).
**Spec:** `docs/spec/mcp.md` 5.1 (`batch_process`), `docs/spec/workbook-model.md` 13p.

## Tests

- `crates/mcp/tests/batch.rs`: books made and readable, the summary with the books deleted, refusals
  (unknown sheet, delete_books without summary, a template outside the roots, no readable file) that
  change nothing.
- `crates/mcp/tests/stdio.rs`: the tool is listed.

## Left

- Only the first sheet read from each file fills the template: rows on a second sheet (`non_numeric`
  `new-sheet`) and the further sheets of `excel.sheets` are not used. The reader's warnings (rows cut out)
  are listed per book. Read options (format, ASCII, CHI, Excel) are as in `import_files`; `argos batch -t NAME`
  takes a saved template by name (`--templates-dir`), and a folder of that name does not hide it. A template
  by name stays out of MCP on purpose: the template folder is outside the allowed roots.
