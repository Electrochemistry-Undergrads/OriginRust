//! Structured tables, slice 1 (T533; Origin 2026b Pro's Life Science structured tables, Sheaf's own design): data
//! sets with replicates. A data set is the columns of a sheet whose user parameter `Group` holds its name; each
//! column's `Role` says what it holds: `Replicate 1`, `Replicate 2`, ... (or `Value` for a data set of one column),
//! or a summary (`Mean`, `SD`, `SEM`, `N`). GraphPad Prism files import with these parameters (T447), and Worksheet >
//! Data Sets > Group Selected Columns makes a data set of chosen columns.
//!
//! Summarize Replicates writes, for every data set with replicate columns, the mean, standard deviation (n - 1),
//! standard error of the mean and count of each row's replicates into a new sheet `Summary` (after the sheet's X column, when it has one), the mean
//! a Y column, its SD a Y error column, so that a graph of the means carries the SDs as error bars.
//!
//! A survival data set (T589, as GraphPad Prism's survival tables) has `Role` `Survival`: each of its cells is 1 for
//! an event (death) or 0 for a censored case at the time in the sheet's X column, and an empty cell is a subject that
//! is not in the set. Kaplan-Meier of Survival Data Sets stacks them into time, censor and group columns for the
//! Kaplan-Meier tool.
//!
//! Sheaf's choices (Origin 2026b not measured here): missing and masked cells are left out of a row; a row with one
//! value has a missing SD; a row with none has missing mean and SD and N 0; data sets in the order their first
//! column stands in the sheet.

use crate::column::{ColumnData, Designation};
use crate::ids::{ColumnId, WindowId};
use crate::project::{Project, ProjectError};

/// A data set of a sheet: its name and its replicate columns in sheet order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataSet {
    pub name: String,
    pub replicates: Vec<ColumnId>,
}

/// The `Role` of a survival data set's columns: 1 = event, 0 = censored (T589).
pub const SURVIVAL_ROLE: &str = "Survival";

/// Whether a `Role` is a replicate (as opposed to a summary of them).
fn is_replicate(role: &str) -> bool {
    role.starts_with("Replicate") || role == "Value"
}

impl Project {
    /// The data sets of sheet `sheet` of workbook `book` that have replicate columns.
    pub fn data_sets(&self, book: WindowId, sheet: usize) -> Vec<DataSet> {
        let Some(s) = self.workbook(book).and_then(|b| b.sheets.get(sheet)) else { return Vec::new() };
        let mut out: Vec<DataSet> = Vec::new();
        for c in &s.columns {
            let (Some(group), Some(role)) = (c.params.get("Group"), c.params.get("Role")) else { continue };
            if !is_replicate(role) || !c.data.is_numeric() {
                continue;
            }
            match out.iter_mut().find(|d| &d.name == group) {
                Some(d) => d.replicates.push(c.id),
                None => out.push(DataSet { name: group.clone(), replicates: vec![c.id] }),
            }
        }
        out
    }

    /// Worksheet > Data Sets > Group Selected Columns: `columns` become data set `name`, its replicates in the order
    /// given (`Group` and `Role` parameters; the long name of a column without one becomes the data set's name).
    pub fn group_data_set(&mut self, columns: &[ColumnId], name: &str) -> Result<(), ProjectError> {
        self.mark_data_set(columns, name, false)
    }

    /// Like [`Project::group_data_set`], for survival data: every column gets `Role` `Survival` (T589).
    pub fn group_survival_set(&mut self, columns: &[ColumnId], name: &str) -> Result<(), ProjectError> {
        self.mark_data_set(columns, name, true)
    }

    fn mark_data_set(&mut self, columns: &[ColumnId], name: &str, survival: bool) -> Result<(), ProjectError> {
        let name = name.trim();
        if columns.is_empty() || name.is_empty() {
            return Err(ProjectError::DataSet("choose columns and give the data set a name".into()));
        }
        for id in columns {
            self.column(*id).ok_or(ProjectError::NoSuchColumn(*id))?;
        }
        let one = columns.len() == 1;
        for (k, id) in columns.iter().enumerate() {
            let c = self.column_mut(*id).expect("checked above");
            c.params.insert("Group".into(), name.to_string());
            let role = if survival {
                SURVIVAL_ROLE.into()
            } else if one {
                "Value".into()
            } else {
                format!("Replicate {}", k + 1)
            };
            c.params.insert("Role".into(), role);
            if c.long_name.is_empty() {
                c.long_name = name.to_string();
            }
        }
        Ok(())
    }

    /// Summarize Replicates: a new sheet `Summary` (or `Summary2` ...) of workbook `book` with the X column of sheet
    /// `sheet` and each data set's Mean, SD and N per row. Returns the new sheet's index and its Mean columns.
    pub fn summarize_replicates(
        &mut self,
        book: WindowId,
        sheet: usize,
    ) -> Result<(usize, Vec<ColumnId>), ProjectError> {
        self.summarize_replicates_with(book, sheet, false)
    }

    /// Like [`Project::summarize_replicates`]; with `sem` the SEM column is the Y error column and the SD column is
    /// Disregard, so that a graph of the means carries the SEMs as error bars (T590).
    pub fn summarize_replicates_with(
        &mut self,
        book: WindowId,
        sheet: usize,
        sem_bars: bool,
    ) -> Result<(usize, Vec<ColumnId>), ProjectError> {
        let sets = self.data_sets(book, sheet);
        if sets.is_empty() {
            return Err(ProjectError::DataSet(
                "the sheet has no data sets: group columns with Worksheet > Data Sets > Group Selected Columns".into(),
            ));
        }
        let b = self.workbook(book).ok_or(ProjectError::NoSuchWindow(book))?;
        let s = b.sheets.get(sheet).ok_or(ProjectError::NoSuchLayer(sheet))?;
        let x = s.columns.iter().find(|c| c.designation == Designation::X).cloned();
        // Each data set's rows: the values of its replicates there, without missing or masked cells.
        let mut stats: Vec<(String, Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>)> = Vec::new();
        for d in &sets {
            let cols: Vec<(&[f64], Option<&std::collections::BTreeSet<usize>>)> =
                d.replicates.iter().filter_map(|id| Some((self.numeric(*id)?, s.column(*id)?.active_mask()))).collect();
            let rows = cols.iter().map(|c| c.0.len()).max().unwrap_or(0);
            let (mut mean, mut sd, mut sem, mut n) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
            for r in 0..rows {
                let vals: Vec<f64> = cols
                    .iter()
                    .filter(|(_, mask)| mask.is_none_or(|m| !m.contains(&r)))
                    .filter_map(|(v, _)| v.get(r).copied())
                    .filter(|v| v.is_finite())
                    .collect();
                let k = vals.len() as f64;
                let m = if vals.is_empty() { f64::NAN } else { vals.iter().sum::<f64>() / k };
                let var = if vals.len() < 2 {
                    f64::NAN
                } else {
                    vals.iter().map(|v| (v - m) * (v - m)).sum::<f64>() / (k - 1.0)
                };
                mean.push(m);
                sd.push(var.sqrt());
                sem.push((var / k).sqrt());
                n.push(k);
            }
            stats.push((d.name.clone(), mean, sd, sem, n));
        }
        let name = (1..)
            .map(|k| if k == 1 { "Summary".to_string() } else { format!("Summary{k}") })
            .find(|n| !b.sheets.iter().any(|s| s.name.eq_ignore_ascii_case(n)))
            .expect("unbounded");
        let wb = self.workbook_mut(book).ok_or(ProjectError::NoSuchWindow(book))?;
        wb.sheets.push(crate::worksheet::Worksheet::new(name));
        let at = wb.sheets.len() - 1;
        if let Some(x) = x {
            let id = self.add_column(book, at, Designation::X, x.data.clone())?;
            let c = self.column_mut(id).expect("just added");
            c.long_name = x.long_name.clone();
            c.units = x.units.clone();
        }
        let mut means = Vec::new();
        for (set, mean, sd, sem, n) in stats {
            for (data, designation, role) in [
                (mean, Designation::Y, "Mean"),
                (sd, if sem_bars { Designation::Disregard } else { Designation::YError }, "SD"),
                (sem, if sem_bars { Designation::YError } else { Designation::Disregard }, "SEM"),
                (n, Designation::Disregard, "N"),
            ] {
                let id = self.add_column(book, at, designation, ColumnData::numeric(data))?;
                let c = self.column_mut(id).expect("just added");
                c.long_name = set.clone();
                c.comments = role.to_string();
                c.params.insert("Group".into(), set.clone());
                c.params.insert("Role".into(), role.to_string());
                if role == "Mean" {
                    means.push(id);
                }
            }
        }
        Ok((at, means))
    }

    /// Each data set's replicate values of sheet `sheet`, row by row, without missing or masked cells.
    pub fn data_set_values(&self, book: WindowId, sheet: usize) -> Vec<(String, Vec<f64>)> {
        self.data_set_values_by_row(book, sheet)
            .into_iter()
            .map(|(name, rows)| (name, rows.into_iter().flatten().collect()))
            .collect()
    }

    /// Compare Data Sets: a new sheet `Data Set Values` (`Data Set Values2` ...) of workbook `book` with one column
    /// per data set of sheet `sheet` holding all its replicate values, ready for a one-way ANOVA with each data set
    /// as a group. Returns the new sheet's index and its columns. At least two data sets are needed.
    pub fn pool_data_sets(&mut self, book: WindowId, sheet: usize) -> Result<(usize, Vec<ColumnId>), ProjectError> {
        if self.data_sets(book, sheet).len() < 2 {
            return Err(ProjectError::DataSet(
                "comparing data sets needs two or more: group columns with Worksheet > Data Sets > Group Selected Columns"
                    .into(),
            ));
        }
        self.pool_any_data_sets(book, sheet)
    }

    /// Like [`Project::pool_data_sets`] for one data set or more (Column Statistics, T618).
    pub fn pool_any_data_sets(&mut self, book: WindowId, sheet: usize) -> Result<(usize, Vec<ColumnId>), ProjectError> {
        let sets = self.data_set_values(book, sheet);
        if sets.is_empty() {
            return Err(ProjectError::DataSet(
                "the sheet has no data sets: group columns with Worksheet > Data Sets > Group Selected Columns".into(),
            ));
        }
        let b = self.workbook(book).ok_or(ProjectError::NoSuchWindow(book))?;
        let name = (1..)
            .map(|k| if k == 1 { "Data Set Values".to_string() } else { format!("Data Set Values{k}") })
            .find(|n| !b.sheets.iter().any(|s| s.name.eq_ignore_ascii_case(n)))
            .expect("unbounded");
        let wb = self.workbook_mut(book).ok_or(ProjectError::NoSuchWindow(book))?;
        wb.sheets.push(crate::worksheet::Worksheet::new(name));
        let at = wb.sheets.len() - 1;
        let mut out = Vec::new();
        for (set, values) in sets {
            let id = self.add_column(book, at, Designation::Y, ColumnData::numeric(values))?;
            let c = self.column_mut(id).expect("just added");
            c.long_name = set.clone();
            c.params.insert("Group".into(), set);
            c.params.insert("Role".into(), "Values".into());
            out.push(id);
        }
        Ok((at, out))
    }
}

impl Project {
    /// Two-Way ANOVA of Data Sets (T591, as GraphPad Prism's grouped tables): a new sheet `Grouped Values`
    /// (`Grouped Values2` ...) of workbook `book` in Origin's indexed layout, one row per replicate value of the data
    /// sets of sheet `sheet`: Data set (factor A), Row (factor B: the row's label in the sheet's Label column, else its
    /// X value, else "Row k") and Value. Missing and masked cells are left out. Returns the new sheet's index, its
    /// factor A, factor B and value columns, and whether some cell of the design holds two or more values (so that the
    /// interaction can be fitted). Two or more data sets and rows are needed.
    pub fn stack_grouped_data_sets(
        &mut self,
        book: WindowId,
        sheet: usize,
    ) -> Result<(usize, [ColumnId; 3], bool), ProjectError> {
        let sets = self.data_set_values_by_row(book, sheet);
        if sets.len() < 2 {
            return Err(ProjectError::DataSet(
                "a two-way ANOVA of data sets needs two or more: group columns with Worksheet > Data Sets".into(),
            ));
        }
        let b = self.workbook(book).ok_or(ProjectError::NoSuchWindow(book))?;
        let s = b.sheets.get(sheet).ok_or(ProjectError::NoSuchLayer(sheet))?;
        let labels = s.columns.iter().find(|c| c.designation == Designation::Label).and_then(|c| c.text());
        let x = s.columns.iter().find(|c| c.designation == Designation::X).and_then(|c| self.numeric(c.id));
        let row_name = |r: usize| -> String {
            if let Some(t) = labels.and_then(|l| l.get(r)).filter(|t| !t.trim().is_empty()) {
                return t.trim().to_string();
            }
            match x.and_then(|x| x.get(r)).filter(|v| v.is_finite()) {
                Some(v) => format!("{v}"),
                None => format!("Row {}", r + 1),
            }
        };
        let (mut a, mut f, mut v) = (Vec::new(), Vec::new(), Vec::new());
        let mut cells: std::collections::BTreeMap<(usize, String), usize> = std::collections::BTreeMap::new();
        for (k, (name, rows)) in sets.iter().enumerate() {
            for (r, values) in rows.iter().enumerate() {
                for &value in values {
                    let row = row_name(r);
                    *cells.entry((k, row.clone())).or_default() += 1;
                    a.push(name.clone());
                    f.push(row);
                    v.push(value);
                }
            }
        }
        let levels: std::collections::BTreeSet<&String> = f.iter().collect();
        if levels.len() < 2 {
            return Err(ProjectError::DataSet("a two-way ANOVA of data sets needs values in two or more rows".into()));
        }
        let repeated = cells.values().any(|&n| n > 1);
        let name = (1..)
            .map(|k| if k == 1 { "Grouped Values".to_string() } else { format!("Grouped Values{k}") })
            .find(|n| !b.sheets.iter().any(|s| s.name.eq_ignore_ascii_case(n)))
            .expect("unbounded");
        let wb = self.workbook_mut(book).ok_or(ProjectError::NoSuchWindow(book))?;
        wb.sheets.push(crate::worksheet::Worksheet::new(name));
        let at = wb.sheets.len() - 1;
        let mut ids = Vec::new();
        for (data, long) in
            [(ColumnData::text(a), "Data set"), (ColumnData::text(f), "Row"), (ColumnData::numeric(v), "Value")]
        {
            let id = self.add_column(book, at, Designation::Y, data)?;
            self.column_mut(id).expect("just added").long_name = long.to_string();
            ids.push(id);
        }
        Ok((at, [ids[0], ids[1], ids[2]], repeated))
    }

    /// Each data set's replicate values of sheet `sheet` per row (missing and masked cells left out).
    fn data_set_values_by_row(&self, book: WindowId, sheet: usize) -> Vec<(String, Vec<Vec<f64>>)> {
        let Some(s) = self.workbook(book).and_then(|b| b.sheets.get(sheet)) else { return Vec::new() };
        self.data_sets(book, sheet)
            .into_iter()
            .map(|d| {
                let cols: Vec<(&[f64], Option<&std::collections::BTreeSet<usize>>)> = d
                    .replicates
                    .iter()
                    .filter_map(|id| Some((self.numeric(*id)?, s.column(*id)?.active_mask())))
                    .collect();
                let rows = cols.iter().map(|c| c.0.len()).max().unwrap_or(0);
                let values = (0..rows)
                    .map(|r| {
                        cols.iter()
                            .filter(|(_, mask)| mask.is_none_or(|m| !m.contains(&r)))
                            .filter_map(|(v, _)| v.get(r).copied())
                            .filter(|v| v.is_finite())
                            .collect()
                    })
                    .collect();
                (d.name, values)
            })
            .collect()
    }

    /// The survival data sets of a sheet: name and columns, in the order their first column stands (T589).
    pub fn survival_sets(&self, book: WindowId, sheet: usize) -> Vec<DataSet> {
        let Some(s) = self.workbook(book).and_then(|b| b.sheets.get(sheet)) else { return Vec::new() };
        let mut out: Vec<DataSet> = Vec::new();
        for c in &s.columns {
            let (Some(group), Some(role)) = (c.params.get("Group"), c.params.get("Role")) else { continue };
            if role != SURVIVAL_ROLE || !c.data.is_numeric() {
                continue;
            }
            match out.iter_mut().find(|d| &d.name == group) {
                Some(d) => d.replicates.push(c.id),
                None => out.push(DataSet { name: group.clone(), replicates: vec![c.id] }),
            }
        }
        out
    }

    /// Kaplan-Meier of Survival Data Sets: a new sheet `Survival Data` (`Survival Data2` ...) of workbook `book` with
    /// one row per subject of the survival data sets of sheet `sheet`: its time (the X column), Censored (1 for a
    /// censored case, as the Kaplan-Meier tool's default censoring value, 0 for an event) and its data set. Empty
    /// and masked cells (and rows without a time) are left out; a cell other than 0 or 1 is refused. Returns the new
    /// sheet's index, its time, censor and group columns, and the number of data sets.
    pub fn stack_survival_sets(
        &mut self,
        book: WindowId,
        sheet: usize,
    ) -> Result<(usize, [ColumnId; 3], usize), ProjectError> {
        let sets = self.survival_sets(book, sheet);
        if sets.is_empty() {
            return Err(ProjectError::DataSet(
                "the sheet has no survival data sets: group columns of 1 (event) and 0 (censored) as survival data"
                    .into(),
            ));
        }
        let b = self.workbook(book).ok_or(ProjectError::NoSuchWindow(book))?;
        let s = b.sheets.get(sheet).ok_or(ProjectError::NoSuchLayer(sheet))?;
        let x = s
            .columns
            .iter()
            .find(|c| c.designation == Designation::X && c.data.is_numeric())
            .ok_or_else(|| ProjectError::DataSet("survival data sets need an X column of times".into()))?;
        let times = self.numeric(x.id).unwrap_or(&[]);
        let x_mask = x.active_mask();
        let time_name = if x.long_name.is_empty() { "Time".to_string() } else { x.long_name.clone() };
        let (mut t, mut cens, mut group) = (Vec::new(), Vec::new(), Vec::new());
        for d in &sets {
            for id in &d.replicates {
                let (Some(v), Some(col)) = (self.numeric(*id), s.column(*id)) else { continue };
                let mask = col.active_mask();
                for (r, &e) in v.iter().enumerate() {
                    let left_out = |m: Option<&std::collections::BTreeSet<usize>>| m.is_some_and(|m| m.contains(&r));
                    let time = times.get(r).copied().unwrap_or(f64::NAN);
                    if !e.is_finite() || !time.is_finite() || left_out(mask) || left_out(x_mask) {
                        continue;
                    }
                    if e != 0.0 && e != 1.0 {
                        return Err(ProjectError::DataSet(format!(
                            "survival data set {} holds {e} in row {}: use 1 for an event and 0 for a censored case",
                            d.name,
                            r + 1
                        )));
                    }
                    t.push(time);
                    cens.push(1.0 - e);
                    group.push(d.name.clone());
                }
            }
        }
        if t.is_empty() {
            return Err(ProjectError::DataSet("the survival data sets have no subjects".into()));
        }
        let name = (1..)
            .map(|k| if k == 1 { "Survival Data".to_string() } else { format!("Survival Data{k}") })
            .find(|n| !b.sheets.iter().any(|s| s.name.eq_ignore_ascii_case(n)))
            .expect("unbounded");
        let wb = self.workbook_mut(book).ok_or(ProjectError::NoSuchWindow(book))?;
        wb.sheets.push(crate::worksheet::Worksheet::new(name));
        let at = wb.sheets.len() - 1;
        let mut ids = Vec::new();
        for (data, designation, long, comment) in [
            (ColumnData::numeric(t), Designation::X, time_name, ""),
            (ColumnData::numeric(cens), Designation::Y, "Censored".to_string(), "1 = censored, 0 = event"),
            (ColumnData::text(group), Designation::Y, "Data set".to_string(), ""),
        ] {
            let id = self.add_column(book, at, designation, data)?;
            let c = self.column_mut(id).expect("just added");
            c.long_name = long;
            c.comments = comment.to_string();
            ids.push(id);
        }
        Ok((at, [ids[0], ids[1], ids[2]], sets.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::column::ColumnData;

    #[test]
    fn replicates_summarize_into_mean_sd_and_n() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let x = p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![0.0, 1.0, 2.0])).unwrap();
        p.column_mut(x).unwrap().long_name = "Time".into();
        let r1 = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0, 4.0, f64::NAN])).unwrap();
        let r2 = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![3.0, 6.0, f64::NAN])).unwrap();
        let r3 = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![5.0, 8.0, 7.0])).unwrap();
        let other = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![10.0, 20.0, 30.0])).unwrap();
        assert!(p.summarize_replicates(b, 0).is_err(), "no data sets yet");
        p.group_data_set(&[r1, r2, r3], "Control").unwrap();
        p.group_data_set(&[other], "Drug").unwrap();
        assert_eq!(p.column(r2).unwrap().params.get("Role").map(String::as_str), Some("Replicate 2"));
        let sets = p.data_sets(b, 0);
        assert_eq!(sets.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["Control", "Drug"]);
        // A masked cell is left out of its row.
        p.column_mut(r3).unwrap().mask.insert(1);
        let (sheet, means) = p.summarize_replicates(b, 0).unwrap();
        let s = &p.workbook(b).unwrap().sheets[sheet];
        assert_eq!(s.name, "Summary");
        assert_eq!(s.columns.len(), 1 + 4 * 2, "X, then Mean/SD/SEM/N per data set");
        assert_eq!(s.columns[0].long_name, "Time");
        assert_eq!(p.numeric(means[0]).unwrap(), [3.0, 5.0, 7.0]);
        let sd = p.numeric(s.columns[2].id).unwrap();
        assert!((sd[0] - 2.0).abs() < 1e-12 && (sd[1] - 2f64.sqrt()).abs() < 1e-12 && sd[2].is_nan(), "{sd:?}");
        let sem = p.numeric(s.columns[3].id).unwrap();
        assert!((sem[0] - 2.0 / 3f64.sqrt()).abs() < 1e-12 && (sem[1] - 1.0).abs() < 1e-12, "{sem:?}");
        assert_eq!(p.numeric(s.columns[4].id).unwrap(), [3.0, 2.0, 1.0]);
        assert_eq!(s.columns[2].designation, Designation::YError);
        // A second summary gets its own name.
        let again = p.summarize_replicates(b, 0).unwrap().0;
        assert_eq!(p.workbook(b).unwrap().sheets[again].name, "Summary2");
        assert!(p.group_data_set(&[], "x").is_err());
        // With SEM bars the SEM column is the Y error column.
        let third = p.summarize_replicates_with(b, 0, true).unwrap().0;
        let s = &p.workbook(b).unwrap().sheets[third];
        assert_eq!((s.columns[2].designation, s.columns[3].designation), (Designation::Disregard, Designation::YError));
        // Compare Data Sets pools each set's replicates (masked and missing cells left out), one column per set.
        let (pooled, cols) = p.pool_data_sets(b, 0).unwrap();
        assert_eq!(p.workbook(b).unwrap().sheets[pooled].name, "Data Set Values");
        assert_eq!(p.numeric(cols[0]).unwrap(), [1.0, 3.0, 5.0, 4.0, 6.0, 7.0]);
        assert_eq!(p.numeric(cols[1]).unwrap(), [10.0, 20.0, 30.0]);
        assert_eq!(p.column(cols[1]).unwrap().long_name, "Drug");
        let one = p.add_workbook("");
        let c = p.add_column(one, 0, Designation::Y, ColumnData::numeric(vec![1.0])).unwrap();
        p.group_data_set(&[c], "Only").unwrap();
        assert!(p.pool_data_sets(one, 0).is_err(), "one data set");
    }

    #[test]
    fn grouped_data_sets_stack_into_indexed_factors() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        p.add_column(b, 0, Designation::Label, ColumnData::text(vec!["Male".into(), String::new()])).unwrap();
        p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
        let a1 = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
        let a2 = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![3.0, f64::NAN])).unwrap();
        let c1 = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![5.0, 6.0])).unwrap();
        p.group_data_set(&[a1, a2], "Control").unwrap();
        assert!(p.stack_grouped_data_sets(b, 0).is_err(), "one data set");
        p.group_data_set(&[c1], "Drug").unwrap();
        let (at, [fa, fb, v], repeated) = p.stack_grouped_data_sets(b, 0).unwrap();
        assert_eq!(p.workbook(b).unwrap().sheets[at].name, "Grouped Values");
        assert!(repeated, "Control/Male holds two values");
        assert_eq!(p.column(fa).unwrap().text().unwrap(), ["Control", "Control", "Control", "Drug", "Drug"]);
        assert_eq!(p.column(fb).unwrap().text().unwrap(), ["Male", "Male", "2", "Male", "2"], "label, else X");
        assert_eq!(p.numeric(v).unwrap(), [1.0, 3.0, 2.0, 5.0, 6.0]);
    }

    #[test]
    fn survival_sets_stack_into_time_censor_and_group() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let x = p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![2.0, 4.0, 6.0, 8.0])).unwrap();
        p.column_mut(x).unwrap().long_name = "Days".into();
        let a = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0, 0.0, f64::NAN, f64::NAN])).unwrap();
        let c = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![f64::NAN, f64::NAN, 1.0, 1.0])).unwrap();
        assert!(p.stack_survival_sets(b, 0).is_err(), "no survival sets yet");
        p.group_survival_set(&[a], "Placebo").unwrap();
        p.group_survival_set(&[c], "Drug").unwrap();
        assert!(p.data_sets(b, 0).is_empty(), "survival sets are not replicates");
        p.column_mut(c).unwrap().mask.insert(3);
        let (at, [t, cens, g], groups) = p.stack_survival_sets(b, 0).unwrap();
        assert_eq!(groups, 2);
        assert_eq!(p.workbook(b).unwrap().sheets[at].name, "Survival Data");
        assert_eq!(p.numeric(t).unwrap(), [2.0, 4.0, 6.0]);
        assert_eq!(p.column(t).unwrap().long_name, "Days");
        assert_eq!(p.numeric(cens).unwrap(), [0.0, 1.0, 0.0], "0 (censored) becomes 1");
        assert_eq!(p.column(g).unwrap().text().unwrap()[2], "Drug");
        p.column_mut(a).unwrap().data = ColumnData::numeric(vec![2.0, 0.0, f64::NAN, f64::NAN]);
        assert!(p.stack_survival_sets(b, 0).unwrap_err().to_string().contains("Placebo holds 2 in row 1"));
    }
}
