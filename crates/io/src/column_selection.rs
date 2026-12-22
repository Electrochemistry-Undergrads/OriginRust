//! Shared column checkboxes applied after a format reader has produced its tables.

use crate::{Imported, IoError};
use argos_core::column::default_short_name;
use argos_core::worksheet::ImportSource;
use std::collections::{BTreeMap, HashSet};

/// Keep the checked columns of an unfiltered import, retaining their order, labels and designations.
/// Generated A/B/C short names compact with the output columns; custom names and names in a
/// workbook containing formulas or scripts remain stable.
///
/// `excluded` names zero-based sheet and column indices in the reader's output, after its existing
/// range settings. Apply this once to fresh reader output, rather than to a previously filtered
/// preview. Missing indices and duplicates are harmless when a source has become narrower.
/// The selection is saved alongside importer-specific options for subsequent re-imports.
/// No sheet is changed if a selection would remove every column of a data sheet.
pub fn apply_import_column_selection(
    imported: &mut Imported,
    excluded: &BTreeMap<usize, Vec<usize>>,
) -> Result<(), IoError> {
    // Validate every sheet before mutating any, so a failed selection leaves the preview intact.
    for (&index, columns) in excluded {
        let Some(sheet) = imported.workbook.sheets.get(index) else { continue };
        if sheet.columns.is_empty() || sheet.is_notes() || sheet.graph_sheet.is_some() {
            continue;
        }
        let removed: HashSet<_> = columns.iter().copied().filter(|&i| i < sheet.columns.len()).collect();
        if removed.len() == sheet.columns.len() {
            return Err(IoError::InvalidOption(format!(
                "'{}', sheet '{}': choose at least one column to import",
                imported.path.display(),
                sheet.name
            )));
        }
    }
    // A formula in another sheet can refer to this sheet's short names. Preserve names throughout
    // formula-bearing imports instead of attempting to rewrite arbitrary expressions or scripts.
    let has_formulas = imported.workbook.sheets.iter().any(|sheet| {
        !sheet.cell_formulas.is_empty()
            || sheet.columns.iter().any(|column| column.formula.is_some() || column.before_formula.is_some())
    });
    for (&index, columns) in excluded {
        let Some(sheet) = imported.workbook.sheets.get_mut(index) else { continue };
        let compact_names = !has_formulas
            && sheet.columns.iter().enumerate().all(|(index, column)| column.short_name == default_short_name(index));
        let removed_indices: HashSet<_> = columns.iter().copied().collect();
        let removed_ids: HashSet<_> = sheet
            .columns
            .iter()
            .enumerate()
            .filter(|(index, _)| removed_indices.contains(index))
            .map(|(_, column)| column.id)
            .collect();
        if removed_ids.is_empty() {
            continue;
        }
        let mut index = 0;
        sheet.columns.retain(|_| {
            let keep = !removed_indices.contains(&index);
            index += 1;
            keep
        });
        if compact_names {
            for (index, column) in sheet.columns.iter_mut().enumerate() {
                column.short_name = default_short_name(index);
            }
        }
        let remap = |id| (!removed_ids.contains(&id)).then_some(id);
        sheet.remap_note_columns(&remap);
        sheet.remap_cond_format_columns(&remap);
        sheet.remap_format_columns(&remap);
    }
    imported
        .workbook
        .source
        .get_or_insert_with(|| ImportSource::new(imported.path.display().to_string(), imported.format))
        .excluded_columns = excluded.clone();
    Ok(())
}

#[cfg(test)]
mod tests;
