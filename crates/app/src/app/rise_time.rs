//! The commands of the Rise Time gadget (T788): its Preferences window, New Output for a curve, a layer or the graph, Go to
//! Report Worksheet, Change Data and Fix ROI Position.

use super::ArgosApp;
use crate::dialogs::frame::DialogButton;
use crate::gadget::{GadgetKind, GadgetOp, Integrator, gadget_xy, plot_name};
use crate::gadget_rise::{Measured, RisePrefs, date_format, prefs_window, report_book, report_sheet, write_results};
use argos_calc::risetime::RiseError;
use argos_core::{Project, WindowId};
use eframe::egui;

/// The gadget over each visible plot of numbers of its layer, or of every layer: the same place on the page, read on
/// the axes and with the offset of each plot.
fn over_curves(project: &Project, graph: WindowId, g: &Integrator, all_layers: bool) -> Vec<Integrator> {
    let Some(gr) = project.graph(graph) else { return Vec::new() };
    let geoms = argos_plot::layout_geometry(project, graph).unwrap_or_default();
    let place = |layer: usize, plot: usize| {
        argos_plot::stack_places(project, graph, layer).ok().and_then(|p| p.get(plot).copied()).unwrap_or_default()
    };
    let own = place(g.layer, g.plot);
    let mut out = Vec::new();
    for (k, l) in gr.layers.iter().enumerate().filter(|(k, _)| all_layers || *k == g.layer) {
        for (i, p) in l.plots.iter().enumerate() {
            if !p.visible || project.column(p.y).is_none_or(|c| c.numeric().is_none()) {
                continue;
            }
            let x = |v: f64| {
                let shown = own.x(v);
                let here = match (geoms.get(g.layer), geoms.get(k)) {
                    (Some(from), Some(to)) if k != g.layer => {
                        to.page_to_data(from.data_to_page(shown, 0.0).0, to.frame.y).0
                    }
                    _ => shown,
                };
                place(k, i).source_x(here)
            };
            let (x0, x1) = if (k, i) == (g.layer, g.plot) { (g.x0, g.x1) } else { (x(g.x0), x(g.x1)) };
            out.push(Integrator { layer: k, plot: i, x0, x1, ..*g });
        }
    }
    out
}

impl ArgosApp {
    fn rise_gadget(&mut self, graph: WindowId) -> Option<&mut Integrator> {
        self.graphs.get_mut(&graph)?.gadget.as_mut().filter(|g| g.kind == GadgetKind::RiseTime)
    }

    /// Opens the Preferences window with the settings of the gadget.
    pub(super) fn open_rise_prefs(&mut self, graph: WindowId, starting: bool) {
        let Some(g) = self.rise_gadget(graph).copied() else { return };
        // A settings window another gadget left open.
        self.gadget_prefs = None;
        self.rise_prefs = Some(RisePrefs {
            graph,
            from: g.x0.min(g.x1),
            to: g.x0.max(g.x1),
            seen: (g.x0, g.x1, g.rise.fixed),
            settings: g.rise,
            tab: Default::default(),
            starting,
        });
    }

    /// Go to Report Worksheet (T144, T788): brings the workbook forward, and makes its report sheet the shown one
    /// unless it is shown already (the selection is cleared then).
    pub(super) fn go_to_report_sheet(&mut self, book: WindowId, sheet: Option<usize>) {
        self.focus(book);
        let shown = self.doc.project().workbook(book).map(|b| b.active_sheet);
        if let Some(sheet) = sheet.filter(|s| Some(*s) != shown) {
            if let Some(state) = self.books.get_mut(&book) {
                state.clear_selection();
            }
            self.doc.adjust_view(|p| {
                if let Some(b) = p.workbook_mut(book) {
                    b.active_sheet = sheet;
                }
            });
        }
    }

    /// Runs a command of the gadget; `false` leaves it to the commands that all gadgets share.
    pub(super) fn rise_command(&mut self, graph: WindowId, op: GadgetOp) -> bool {
        let Some(g) = self.rise_gadget(graph) else { return false };
        match op {
            GadgetOp::Preferences => self.open_rise_prefs(graph, false),
            GadgetOp::ToggleFixed => g.rise.fixed = !g.rise.fixed,
            GadgetOp::ChangeData(plot) => {
                let old = *g;
                let new = over_curves(self.doc.project(), graph, &old, false).into_iter().find(|n| n.plot == plot);
                if let (Some(new), Some(g)) = (new, self.rise_gadget(graph)) {
                    *g = new;
                }
            }
            GadgetOp::GoToReport => match report_book(self.doc.project(), graph) {
                Some(book) => {
                    let sheet = report_sheet(self.doc.project(), book);
                    self.go_to_report_sheet(book, sheet);
                }
                None => self.warn("Rise Time: there is no report worksheet yet; use New Output first"),
            },
            GadgetOp::NewOutput => {
                let one = vec![*g];
                self.rise_output(graph, &one);
            }
            GadgetOp::NewOutputLayer | GadgetOp::NewOutputGraph => {
                let g = *g;
                let all = over_curves(self.doc.project(), graph, &g, op == GadgetOp::NewOutputGraph);
                self.rise_output(graph, &all);
            }
            _ => return false,
        }
        true
    }

    fn rise_output(&mut self, graph: WindowId, gadgets: &[Integrator]) {
        let Some(settings) = gadgets.first().map(|g| g.rise) else { return };
        let project = self.doc.project();
        let (mut results, mut failed) = (Vec::new(), Vec::new());
        for g in gadgets {
            let name = plot_name(project, graph, g.layer, g.plot);
            match gadget_xy(project, graph, g.layer, g.plot)
                .ok_or(RiseError::TooFewPoints)
                .and_then(|(x, y)| g.rise(&x, &y))
            {
                Ok(result) => {
                    let dates = date_format(project, graph, g.layer, g.plot);
                    results.push(Measured { name, dates, result });
                }
                Err(e) => failed.push(format!("{name}: {e}")),
            }
        }
        if settings.log {
            for m in &results {
                let mut lines = settings.log_lines(m);
                let title = lines.remove(0);
                self.logs.result(title, lines);
            }
        }
        if !results.is_empty() {
            if settings.sheet {
                self.doc.apply("Rise Time", |p| write_results(p, graph, &settings, &results));
                let book = crate::gadget_rise::book_name(self.doc.project(), graph);
                self.say(format!("Rise Time: {} row(s) were added to [{book}]Result", results.len()));
            } else {
                self.say(format!("Rise Time: {} result(s) are in the Results Log", results.len()));
            }
        }
        if !failed.is_empty() {
            self.warn(format!("Rise Time: no output for {}", failed.join("; ")));
        }
    }

    /// The Preferences window. OK puts the settings into the gadget (a view setting, not an undo step).
    pub(super) fn rise_prefs_frame(&mut self, ctx: &egui::Context) {
        let Some(mut p) = self.rise_prefs else { return };
        let Some(mut g) = self.rise_gadget(p.graph).copied() else {
            self.rise_prefs = None;
            return;
        };
        p.follow(g.x0, g.x1, g.rise.fixed);
        (g.x0, g.x1, g.rise) = (p.from, p.to, p.settings);
        let found = gadget_xy(self.doc.project(), p.graph, g.layer, g.plot)
            .ok_or(RiseError::TooFewPoints)
            .and_then(|(x, y)| g.rise(&x, &y));
        let pressed = prefs_window(ctx, &mut p, &found);
        self.rise_prefs = Some(p);
        match pressed {
            Some(DialogButton::Ok) => {
                if let Some(why) = p.problem() {
                    self.warn(format!("Rise Time: {why}"));
                    return;
                }
                if let Some(g) = self.rise_gadget(p.graph) {
                    (g.x0, g.x1, g.rise) = (p.from, p.to, p.settings);
                }
                self.rise_prefs = None;
            }
            Some(DialogButton::Cancel) => {
                self.rise_prefs = None;
                // Origin starts the gadget from OK of the first window.
                if p.starting
                    && let Some(s) = self.graphs.get_mut(&p.graph)
                {
                    s.gadget = None;
                }
            }
            _ => {}
        }
    }
}
