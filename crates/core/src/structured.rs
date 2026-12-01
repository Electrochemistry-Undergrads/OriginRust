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
            c.params.insert("Role".into(), if one { "Value".into() } else { format!("Replicate {}", k + 1) });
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
                (sd, Designation::YError, "SD"),
                (sem, Designation::Disregard, "SEM"),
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
                    .flat_map(|r| {
                        cols.iter()
                            .filter(move |(_, mask)| mask.is_none_or(|m| !m.contains(&r)))
                            .filter_map(move |(v, _)| v.get(r).copied())
                    })
                    .filter(|v| v.is_finite())
                    .collect();
                (d.name, values)
            })
            .collect()
    }

    /// Compare Data Sets: a new sheet `Data Set Values` (`Data Set Values2` ...) of workbook `book` with one column
    /// per data set of sheet `sheet` holding all its replicate values, ready for a one-way ANOVA with each data set
    /// as a group. Returns the new sheet's index and its columns. At least two data sets are needed.
    pub fn pool_data_sets(&mut self, book: WindowId, sheet: usize) -> Result<(usize, Vec<ColumnId>), ProjectError> {
        let sets = self.data_set_values(book, sheet);
        if sets.len() < 2 {
            return Err(ProjectError::DataSet(
                "comparing data sets needs two or more: group columns with Worksheet > Data Sets > Group Selected Columns"
                    .into(),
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
}
