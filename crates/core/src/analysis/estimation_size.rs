//! Statistics > Power and Sample Size > Sample Size for Estimation (T770): the sample size whose confidence interval
//! has a wanted margin of error, or the margin of error of given sample sizes. The numerics and their rules are in
//! `argos_calc::estimation_size`; `docs/spec/statistics.md` section 12.2. It needs no worksheet data; the result is a
//! new workbook.

use super::power::num;
use super::{AnalysisError, Report};
use crate::column::{ColumnData, Designation};
use crate::project::Project;
use argos_calc::estimation_size::{EstimatedParameter, EstimationError, EstimationPlan, IntervalSide};

/// What to compute.
#[derive(Debug, Clone, PartialEq)]
pub enum EstimationGoal {
    /// The smallest sample sizes with these margins of error.
    SampleSizes(Vec<f64>),
    /// The margins of error of these sample sizes.
    Margins(Vec<f64>),
}

/// The inputs of Sample Size for Estimation, as in Origin's dialog.
#[derive(Debug, Clone, PartialEq)]
pub struct EstimationSpec {
    pub plan: EstimationPlan,
    pub goal: EstimationGoal,
}

impl Default for EstimationSpec {
    fn default() -> Self {
        EstimationSpec {
            plan: EstimationPlan {
                parameter: EstimatedParameter::Mean { sd_known: false },
                value: 1.0,
                level: 0.95,
                side: IntervalSide::TwoSided,
                exposure: 1.0,
            },
            goal: EstimationGoal::SampleSizes(vec![0.5]),
        }
    }
}

fn bad(e: EstimationError) -> AnalysisError {
    AnalysisError::BadOption(e.to_string())
}

impl EstimationSpec {
    fn notes(&self) -> Vec<String> {
        let p = &self.plan;
        let v = num(p.value);
        let what = match p.parameter {
            EstimatedParameter::Mean { sd_known } => {
                let how = if sd_known { "known" } else { "estimated" };
                format!("Mean of a normal population, standard deviation {v} ({how})")
            }
            EstimatedParameter::StandardDeviation => format!("Standard deviation {v} of a normal population"),
            EstimatedParameter::Variance => format!("Variance {v} of a normal population"),
            EstimatedParameter::Proportion => format!("Proportion {v}, exact (Clopper-Pearson) interval"),
            EstimatedParameter::PoissonRate => {
                format!("Poisson rate {v}, exposure {}, exact interval", num(p.exposure))
            }
            EstimatedParameter::PoissonMean => format!("Poisson mean {v}, exact interval"),
        };
        let side = match p.side {
            IntervalSide::TwoSided => "two-sided interval",
            IntervalSide::LowerBound => "lower bound",
            IntervalSide::UpperBound => "upper bound",
        };
        let mut notes = vec![format!("{what}; confidence level {} %, {side}.", num(p.level * 100.0))];
        if self.lopsided() {
            notes.push("The margin of error is the larger of the distances to the two limits.".into());
        }
        notes
    }

    /// Whether the interval reaches further on one side of the estimate than on the other.
    fn lopsided(&self) -> bool {
        self.plan.side == IntervalSide::TwoSided && !matches!(self.plan.parameter, EstimatedParameter::Mean { .. })
    }

    /// The columns of the table: the values asked for, the result, and where they tell more the margins on both sides.
    pub fn table(&self) -> Result<Vec<(&'static str, Vec<f64>)>, AnalysisError> {
        let given = match &self.goal {
            EstimationGoal::SampleSizes(v) | EstimationGoal::Margins(v) => v.clone(),
        };
        if given.is_empty() {
            return Err(AnalysisError::BadOption("give at least one margin of error or sample size".into()));
        }
        let (sizes, mut columns) = match &self.goal {
            EstimationGoal::SampleSizes(margins) => {
                let sizes: Vec<f64> =
                    margins.iter().map(|&m| self.plan.sample_size(m)).collect::<Result<_, _>>().map_err(bad)?;
                (sizes.clone(), vec![("Margin of Error", given), ("Sample Size", sizes)])
            }
            EstimationGoal::Margins(sizes) => (sizes.clone(), vec![("Sample Size", given)]),
        };
        let both: Vec<(f64, f64)> =
            sizes.iter().map(|&n| self.plan.margins(n)).collect::<Result<_, _>>().map_err(bad)?;
        let larger = both.iter().map(|(l, u)| l.max(*u)).collect();
        columns.push(match self.goal {
            EstimationGoal::SampleSizes(_) => ("Actual Margin", larger),
            EstimationGoal::Margins(_) => ("Margin of Error", larger),
        });
        if self.lopsided() {
            columns.push(("Lower Margin", both.iter().map(|m| m.0).collect()));
            columns.push(("Upper Margin", both.iter().map(|m| m.1).collect()));
        }
        Ok(columns)
    }
}

impl Project {
    /// Runs Sample Size for Estimation and puts the table in a new workbook.
    pub fn sample_size_estimation(&mut self, spec: &EstimationSpec) -> Result<Report, AnalysisError> {
        let table = spec.table()?;
        let book = self.add_workbook("Sample Size for Estimation");
        let rows = table[0].1.len();
        for (title, values) in table {
            let id = self
                .add_column(book, 0, Designation::Y, ColumnData::numeric(values))
                .expect("the workbook was just added");
            if let Some(c) = self.column_mut(id) {
                c.long_name = title.to_string();
            }
        }
        if let Some(b) = self.workbook_mut(book) {
            b.sheets[0].name = match spec.goal {
                EstimationGoal::SampleSizes(_) => "SampleSizes",
                EstimationGoal::Margins(_) => "Margins",
            }
            .to_string();
        }
        Ok(Report {
            book,
            sheet: 0,
            new_columns: Vec::new(),
            new_sheet: Some(0),
            more_sheets: Vec::new(),
            new_graph: None,
            more_graphs: Vec::new(),
            table: None,
            message: format!(
                "Sample Size for Estimation: {rows} rows in workbook {}",
                self.workbook(book).map_or("", |b| &b.name)
            ),
            notes: spec.notes(),
        })
    }
}
