//! Analysis > Mathematics > Integrate Ranges on a graph (T353): each peak's two limits are picked on the graph
//! with the Data Reader (a double-click on a data point of the active plot, or Enter, as Multiple Peak Fit's Get
//! Points window); every two picks make one range. Integrate runs Integrate Ranges (`Tool::IntegrateRanges`) over
//! the rows of the ranges, with or without the end-point baseline of each range, as one undo step. From a
//! workbook the typed window of `analysis.rs` is used.

use crate::buttons::{PushButton as _, push};
use crate::reader;
use argos_core::analysis::{IntegrateRangesSpec, Report, Request, RowRange, Tool};
use argos_core::{ColumnId, Document, Project, WindowId};
use eframe::egui;

/// What the window asks of the application after a frame.
pub enum RangePickOutcome {
    Open,
    /// Cancelled or closed: the Data Reader goes off again.
    Closed,
    /// The ranges were integrated.
    Done(Box<Report>),
}

pub struct RangePickDialog {
    pub graph: WindowId,
    pub layer: usize,
    pub plot: usize,
    y: ColumnId,
    label: String,
    /// The picked limits: (row, X), in picking order; each two make a range.
    pub limits: Vec<(usize, f64)>,
    /// Subtract the straight line through each range's ends first.
    pub end_point_baseline: bool,
    problem: Option<String>,
    /// Where the window was drawn, so a double-click on it does not pick.
    pub window_rect: Option<egui::Rect>,
}

impl RangePickDialog {
    /// The tool for the plot of `y` in `graph`, preferring `layer`.
    pub fn new(project: &Project, graph: WindowId, y: ColumnId, layer: usize) -> Option<Self> {
        let g = project.graph(graph)?;
        let found = |l: usize| g.layers.get(l)?.plots.iter().position(|p| p.y == y).map(|i| (l, i));
        let (layer, plot) = found(layer).or_else(|| (0..g.layers.len()).find_map(found))?;
        let col = project.column(y)?;
        Some(RangePickDialog {
            graph,
            layer,
            plot,
            y,
            label: format!("{} of {}", col.display_name(), g.title()),
            limits: Vec::new(),
            end_point_baseline: false,
            problem: None,
            window_rect: None,
        })
    }

    /// Picks the Data Reader's point as a limit when it is a point of this plot. True when added.
    pub fn pick(&mut self, project: &Project, p: reader::Point) -> bool {
        if p.layer != self.layer || p.plot != self.plot {
            return false;
        }
        let Some((x, y)) = crate::gadget::plot_xy(project, self.graph, p.layer, p.plot) else { return false };
        let (Some(&px), Some(&py)) = (x.get(p.row), y.get(p.row)) else { return false };
        // The second limit of a range must be another row than the first.
        let open = self.limits.len() % 2 == 1;
        if !(px.is_finite() && py.is_finite()) || (open && self.limits.last().is_some_and(|l| l.0 == p.row)) {
            return false;
        }
        self.limits.push((p.row, px));
        true
    }

    /// What is drawn on the graph while picking (T353): a vertical line at each limit, a band for each
    /// finished range and, with the end-point baseline, the line through its ends. A limit is drawn only
    /// while its row is drawn and still holds the X that was picked (an edited X moves it off); a range
    /// only when both its limits are.
    pub fn marks(&self, project: &Project) -> reader::PickMarks {
        let mut marks = reader::PickMarks { layer: self.layer, plot: self.plot, ..Default::default() };
        if !reader::plot_holds(project, self.graph, self.layer, self.plot, self.y) {
            return marks;
        }
        let rows: Vec<usize> = self.limits.iter().map(|l| l.0).collect();
        let drawn: Vec<Option<(f64, f64)>> = reader::lifted_rows(project, self.graph, self.layer, self.plot, &rows)
            .into_iter()
            .zip(&self.limits)
            .map(|(p, &(_, x))| p.filter(|&(px, _)| px == x))
            .collect();
        marks.limits = drawn.iter().flatten().copied().collect();
        for [a, b] in drawn.as_chunks::<2>().0 {
            if let (Some(a), Some(b)) = (a, b) {
                marks.bands.push([*a, *b]);
                if self.end_point_baseline {
                    marks.lines.push([*a, *b]);
                }
            }
        }
        marks
    }

    /// The finished ranges as rows (0-based, inclusive, lower first).
    pub fn ranges(&self) -> Vec<(usize, usize)> {
        self.limits.as_chunks::<2>().0.iter().map(|[a, b]| (a.0.min(b.0), a.0.max(b.0))).collect()
    }

    fn request(&self) -> Request {
        Request {
            columns: vec![self.y],
            rows: RowRange::All,
            tool: Tool::IntegrateRanges(IntegrateRangesSpec {
                ranges: self.ranges().into_iter().map(|(a, b)| RowRange::Rows(a + 1, b + 1)).collect(),
                end_point_baseline: self.end_point_baseline,
            }),
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, doc: &mut Document) -> RangePickOutcome {
        if doc.project().graph(self.graph).is_none() || doc.project().column(self.y).is_none() {
            return RangePickOutcome::Closed;
        }
        let mut open = true;
        let mut run = false;
        let mut cancel = false;
        let response = egui::Window::new("Integrate Ranges")
            .id(egui::Id::new("integrate_ranges_pick"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(format!("Input: {}", self.label));
                ui.label(
                    "Click a data point, then double-click it or press Enter to pick a limit; two limits make a range.",
                );
                let ranges = self.ranges();
                ui.label(format!(
                    "Ranges: {}{}",
                    ranges.len(),
                    if self.limits.len() % 2 == 1 { " (one limit of the next picked)" } else { "" }
                ));
                if !ranges.is_empty() {
                    egui::Grid::new("range_pick_list").striped(true).num_columns(3).show(ui, |ui| {
                        ui.strong("Range");
                        ui.strong("From row");
                        ui.strong("To row");
                        ui.end_row();
                        for (k, (a, b)) in ranges.iter().enumerate() {
                            ui.label(format!("{}", k + 1));
                            ui.label(format!("{}", a + 1));
                            ui.label(format!("{}", b + 1));
                            ui.end_row();
                        }
                    });
                }
                ui.checkbox(&mut self.end_point_baseline, "Subtract the line through each range's ends");
                if let Some(p) = &self.problem {
                    ui.colored_label(egui::Color32::from_rgb(170, 30, 30), p);
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.add_enabled(!self.limits.is_empty(), push(egui::Button::new("Remove Last"))).clicked() {
                        self.limits.pop();
                    }
                    if ui.add_enabled(!ranges.is_empty(), push(egui::Button::new("Integrate"))).clicked() {
                        run = true;
                    }
                    if ui.push_button("Cancel").clicked() {
                        cancel = true;
                    }
                });
            });
        self.window_rect = response.map(|r| r.response.rect);
        if cancel || !open {
            return RangePickOutcome::Closed;
        }
        if run {
            let request = self.request();
            match doc.edit("Integrate ranges", |p| p.analyze(&request)) {
                Ok(report) => return RangePickOutcome::Done(Box::new(report)),
                Err(e) => self.problem = Some(e.to_string()),
            }
        }
        RangePickOutcome::Open
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use argos_core::{ColumnData, Designation, template::Template};

    /// Rows 0 to 9 of a plot: X = row + 1, Y = 2 X; the window picks rows 2 and 6 as one range.
    fn picked() -> (Project, WindowId, ColumnId, RangePickDialog) {
        let mut p = Project::new();
        let b = p.add_workbook("Data");
        let x = p.add_column(b, 0, Designation::X, ColumnData::numeric((1..=10).map(f64::from).collect())).unwrap();
        let y = p
            .add_column(b, 0, Designation::Y, ColumnData::numeric((1..=10).map(|v| 2.0 * f64::from(v)).collect()))
            .unwrap();
        let g = p.add_graph(Template::Scatter);
        p.add_plot_xy(g, 0, Some(x), y, None).unwrap();
        let mut d = RangePickDialog::new(&p, g, y, 0).unwrap();
        assert!(d.pick(&p, reader::Point { layer: 0, plot: 0, row: 2 }));
        assert!(d.pick(&p, reader::Point { layer: 0, plot: 0, row: 6 }));
        (p, g, x, d)
    }

    #[test]
    fn the_range_is_drawn_while_its_limits_hold_the_picked_x() {
        let (p, _, _, d) = picked();
        let marks = d.marks(&p);
        assert_eq!(marks.limits, vec![(3.0, 6.0), (7.0, 14.0)]);
        assert_eq!(marks.bands, vec![[(3.0, 6.0), (7.0, 14.0)]]);
    }

    #[test]
    fn an_edited_x_takes_its_limit_and_band_away() {
        let (mut p, _, x, d) = picked();
        // Row 2 (the first limit) now reads X = 100: the line and the band would sit where no picked point is.
        p.column_mut(x).unwrap().set_cell_text(2, "100");
        let marks = d.marks(&p);
        assert_eq!(marks.limits, vec![(7.0, 14.0)], "only the second limit is still at its picked X");
        assert!(marks.bands.is_empty(), "a band needs both limits");
        assert_eq!(d.ranges(), vec![(2, 6)], "Integrate still takes the rows");
    }

    #[test]
    fn the_marks_go_when_the_picked_plot_is_removed() {
        let (mut p, g, x, d) = picked();
        // Another curve over the same X moves into the picked plot's place: the limits are not its points.
        let b = p.add_workbook("Other");
        let other = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0; 10])).unwrap();
        p.add_plot_xy(g, 0, Some(x), other, None).unwrap();
        p.graph_mut(g).unwrap().layers[0].plots.remove(0);
        let marks = d.marks(&p);
        assert!(marks.limits.is_empty() && marks.bands.is_empty() && marks.lines.is_empty());
    }
}
