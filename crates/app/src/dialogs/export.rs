//! The Export Graphs window, laid out as Origin's: image type, which graphs, the file name (with
//! `<long name>` style substitution), the folder and what to do about an existing file, then the
//! groups Export Settings (margin), Image Size and Image Settings (resolution, colour depth, TIFF
//! compression, JPEG quality), a preview pane and the buttons Preview, OK, Cancel and Apply.
//! With PDF and more than one graph chosen, a check box writes them all into one multi-page PDF
//! (Origin 2018b, expGraph `multipage`; graphing.md 9.6).

use crate::buttons::{PushButton as _, push};
use crate::workspace::{Mode, Workspace};
use argos_core::{Document, WindowId};
use argos_plot::{ColorDepth, ExportLayout, ExportSize, Margin, RasterOptions, SizeUnit, TiffCompression};
use eframe::egui::{self, DragValue};
use std::path::{Path, PathBuf};

mod themes;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ExportFormat {
    Png,
    Tiff,
    Jpeg,
    Bmp,
    Gif,
    Tga,
    Pcx,
    Psd,
    Svg,
    Pdf,
    Eps,
    Emf,
}

impl ExportFormat {
    const ALL: [ExportFormat; 12] = [
        ExportFormat::Png,
        ExportFormat::Tiff,
        ExportFormat::Jpeg,
        ExportFormat::Bmp,
        ExportFormat::Gif,
        ExportFormat::Tga,
        ExportFormat::Pcx,
        ExportFormat::Psd,
        ExportFormat::Svg,
        ExportFormat::Pdf,
        ExportFormat::Eps,
        ExportFormat::Emf,
    ];

    pub fn extension(self) -> &'static str {
        match self {
            ExportFormat::Png => "png",
            ExportFormat::Tiff => "tif",
            ExportFormat::Jpeg => "jpg",
            ExportFormat::Bmp => "bmp",
            ExportFormat::Gif => "gif",
            ExportFormat::Tga => "tga",
            ExportFormat::Pcx => "pcx",
            ExportFormat::Psd => "psd",
            ExportFormat::Svg => "svg",
            ExportFormat::Pdf => "pdf",
            ExportFormat::Eps => "eps",
            ExportFormat::Emf => "emf",
        }
    }

    fn label(self) -> String {
        let name = match self {
            ExportFormat::Png => "Portable Network Graphics",
            ExportFormat::Tiff => "Tagged Image File Format",
            ExportFormat::Jpeg => "JPEG",
            ExportFormat::Bmp => "Windows Bitmap",
            ExportFormat::Gif => "Graphics Interchange Format",
            ExportFormat::Tga => "Truevision Targa",
            ExportFormat::Pcx => "ZSoft PC Paintbrush",
            ExportFormat::Psd => "Photoshop Document",
            ExportFormat::Svg => "Scalable Vector Graphics",
            ExportFormat::Pdf => "Portable Document Format",
            ExportFormat::Eps => "Encapsulated PostScript",
            ExportFormat::Emf => "Enhanced Metafile",
        };
        format!("{name} (*.{})", self.extension())
    }

    fn is_raster(self) -> bool {
        matches!(
            self,
            ExportFormat::Png
                | ExportFormat::Tiff
                | ExportFormat::Jpeg
                | ExportFormat::Bmp
                | ExportFormat::Gif
                | ExportFormat::Tga
                | ExportFormat::Pcx
                | ExportFormat::Psd
        )
    }

    /// The colour depths the format can store.
    pub(crate) fn depths(self) -> &'static [ColorDepth] {
        match self {
            // Origin 2016's Color Depth lists, in its order (graphing.md 9.4).
            ExportFormat::Bmp => &[
                ColorDepth::Mono,
                ColorDepth::Colors16,
                ColorDepth::Colors256,
                ColorDepth::Bit16,
                ColorDepth::Bit24,
                ColorDepth::Grey8,
            ],
            ExportFormat::Png | ExportFormat::Pcx | ExportFormat::Tiff => {
                &[ColorDepth::Mono, ColorDepth::Colors16, ColorDepth::Colors256, ColorDepth::Bit24, ColorDepth::Grey8]
            }
            ExportFormat::Psd => &[ColorDepth::Mono, ColorDepth::Colors256, ColorDepth::Bit24, ColorDepth::Grey8],
            ExportFormat::Tga => &[ColorDepth::Colors256, ColorDepth::Bit16, ColorDepth::Bit24, ColorDepth::Grey8],
            ExportFormat::Jpeg => &[ColorDepth::Bit24, ColorDepth::Grey8],
            ExportFormat::Gif => &[ColorDepth::Mono, ColorDepth::Colors16, ColorDepth::Colors256, ColorDepth::Grey8],
            _ => &[],
        }
    }
}

pub(crate) fn depth_label(d: ColorDepth) -> &'static str {
    match d {
        ColorDepth::Mono => "Monochrome",
        ColorDepth::Colors16 => "16 Colors",
        ColorDepth::Colors256 => "256 Colors",
        ColorDepth::Bit16 => "16-bit Color",
        ColorDepth::Bit24 => "24-bit Color",
        ColorDepth::Grey8 => "8-bit Gray Scale",
    }
}

fn compression_label(c: TiffCompression) -> &'static str {
    match c {
        TiffCompression::None => "None",
        TiffCompression::PackBits => "PackBits",
        TiffCompression::Lzw => "LZW",
    }
}

fn unit_label(u: SizeUnit) -> &'static str {
    match u {
        SizeUnit::Inch => "in",
        SizeUnit::Cm => "cm",
        SizeUnit::Pixel => "px",
        SizeUnit::PageRatio => "% of page",
    }
}

fn margin_label(m: Margin) -> &'static str {
    match m {
        Margin::Auto => "Auto (Copy Page setting)",
        Margin::Border => "Border",
        Margin::Tight => "Tight",
        Margin::Page => "Page",
        Margin::TightInPage => "Tight in page",
    }
}

/// The tabs of the preview pane (Origin's Image and Graph, T251).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum PreviewTab {
    /// The picture the export writes.
    #[default]
    Image,
    /// The whole graph page, with the area the export takes outlined.
    Graph,
}

/// Where the exported area lies on the page, as fractions of the page's width and height (left,
/// top, right, bottom); `None` when either is empty (T251).
pub fn area_on_page(page: argos_plot::Rect, area: argos_plot::Rect) -> Option<[f32; 4]> {
    if !(page.w > 0.0 && page.h > 0.0 && area.w > 0.0 && area.h > 0.0) {
        return None;
    }
    let fx = |x: f64| ((x - page.x) / page.w) as f32;
    let fy = |y: f64| ((y - page.y) / page.h) as f32;
    Some([fx(area.x), fy(area.y), fx(area.x + area.w), fy(area.y + area.h)])
}

/// Which graphs are exported.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Which {
    ActivePage,
    AllGraphs,
    /// The graphs of the Explorer folder open when the window opened (T250), as Merge Graph Windows
    /// takes them (graphing 15.11, measured for merge_graph).
    ActiveFolder,
    /// The same with its subfolders, depth first, subfolders by name.
    ActiveFolderRecursive,
    /// The folder's own graphs that were shown and not minimised when the window opened (T250), as
    /// Merge Graph Windows' "All in Active Folder (Open)".
    ActiveFolderOpen,
    /// The graphs ticked in the list under the combo box, in project order (T05).
    Specified,
}

impl Which {
    /// The folder choices need the Explorer folder the window was opened with.
    fn needs_folder(self) -> bool {
        matches!(self, Which::ActiveFolder | Which::ActiveFolderRecursive | Which::ActiveFolderOpen)
    }

    /// The name a theme stores. Ticks belong to one project, so a theme keeps Active Page instead (T05).
    fn saved(self) -> Which {
        if self == Which::Specified { Which::ActivePage } else { self }
    }
}

/// What to do when the file exists.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Overwrite {
    Ask,
    /// Add a number to the name until it is free.
    Rename,
    Replace,
    Skip,
}

fn which_label(w: Which) -> &'static str {
    match w {
        Which::ActivePage => "Active Page",
        Which::AllGraphs => "All Graphs in Project",
        Which::ActiveFolder => "All in Active Folder",
        Which::ActiveFolderRecursive => "All in Active Folder (Recursive)",
        Which::ActiveFolderOpen => "All in Active Folder (Open)",
        Which::Specified => "Specified",
    }
}

fn overwrite_label(o: Overwrite) -> &'static str {
    match o {
        Overwrite::Ask => "Ask",
        Overwrite::Rename => "Rename (Auto Enumerate)",
        Overwrite::Replace => "Replace",
        Overwrite::Skip => "Skip",
    }
}

/// The file name for graph number `index` (from 1): `<long name>`, `<short name>` (also `<name>`)
/// and `<index>` are replaced; an empty long name gives the short name; characters a file name
/// cannot hold become `_`. With `enabled` false the text is used as typed.
pub fn substitute(template: &str, short: &str, long: &str, index: usize, enabled: bool) -> String {
    let mut s = template.to_string();
    if enabled {
        let long = if long.is_empty() { short } else { long };
        s = s.replace("<long name>", long).replace("<short name>", short).replace("<name>", short);
        s = s.replace("<index>", &index.to_string());
    }
    let s: String = s.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) { '_' } else { c }).collect();
    let s = s.trim().trim_end_matches('.').to_string();
    if s.is_empty() { short.to_string() } else { s }
}

pub struct ExportDialog {
    themes: themes::Themes,
    pub graph: WindowId,
    format: ExportFormat,
    which: Which,
    /// The file name, with substitution tokens.
    file_name: String,
    substitution: bool,
    /// The folder the files go in.
    path: String,
    overwrite: Overwrite,
    /// Origin's expGraph `multipage` (default 0): with PDF and more than one graph, all of them go
    /// into one file, one graph per page. Only effective as [`ExportDialog::multipage_on`] says.
    multipage: bool,
    dpi: f64,
    depth: ColorDepth,
    tiff_compression: TiffCompression,
    jpeg_quality: u8,
    /// When set, the picture is scaled to this width (in `width_unit`), text and lines included;
    /// the height follows the proportions of the exported area.
    width: Option<f64>,
    width_unit: SizeUnit,
    /// Which part of the page is exported. Origin's default `Auto` is `Border`.
    margin: Margin,
    /// The border width of `Margin::Border` in pixels; `None` is the default.
    border_px: Option<f64>,
    auto_preview: bool,
    show_preview: bool,
    preview: Option<(egui::TextureHandle, String)>,
    /// The preview pane's tab (T251).
    pub preview_tab: PreviewTab,
    /// On the Graph tab: the exported area on the page, as fractions (see [`area_on_page`]).
    outline: Option<[f32; 4]>,
    /// Set when existing files need a yes: the files, and whether the window closes after writing.
    pending: Option<bool>,
    /// The files the last successful export wrote, with the graph of each, until taken (Recent Exports).
    written: Vec<(WindowId, PathBuf)>,
    /// The Explorer folder when the window opened, for the folder choices (T250).
    scope: Option<crate::dialogs::merge_graphs::folders::FolderScope>,
    /// The graphs shown and not minimised when the window opened (T250, All in Active Folder (Open)).
    open: Vec<WindowId>,
    /// Every graph of the project in project order, with its tick (T05, Specified). Fixed when the
    /// window opens, as the folder is; a graph deleted meanwhile is left out of the export.
    specified: Vec<(WindowId, bool)>,
}

/// What happened in one frame of the dialog.
pub enum ExportOutcome {
    Open,
    Closed,
    /// A file was written and the window closes.
    Saved(PathBuf),
    /// A file was written, with notes about what the format could not hold; the window closes.
    SavedWithNotes(PathBuf, Vec<String>),
    /// Apply: files were written (or skipped) and the window stays; the text is for the status bar.
    Applied(String),
    Failed(String),
}

impl ExportDialog {
    pub fn new(graph: WindowId, folder: Option<PathBuf>) -> Self {
        let folder = folder.or_else(|| std::env::current_dir().ok()).unwrap_or_default();
        ExportDialog {
            themes: themes::Themes::default(),
            graph,
            format: ExportFormat::Png,
            which: Which::ActivePage,
            file_name: "<long name>".to_string(),
            substitution: true,
            path: folder.display().to_string(),
            overwrite: Overwrite::Ask,
            multipage: false,
            dpi: 300.0,
            depth: ColorDepth::Bit24,
            tiff_compression: TiffCompression::Lzw,
            jpeg_quality: 90,
            width: None,
            width_unit: SizeUnit::Inch,
            margin: Margin::Auto,
            border_px: None,
            auto_preview: true,
            show_preview: true,
            preview: None,
            preview_tab: PreviewTab::Image,
            outline: None,
            pending: None,
            written: Vec::new(),
            scope: None,
            open: Vec::new(),
            specified: Vec::new(),
        }
    }

    /// The Explorer folder (its path) the folder choices of Select Graph(s) take their graphs from
    /// (T250).
    pub fn with_explorer_folder(mut self, project: &argos_core::Project, path: &[usize]) -> Self {
        self.scope = Some(crate::dialogs::merge_graphs::folders::FolderScope::new(project, path));
        self
    }

    /// The graphs shown and not minimised, and the list of Specified with the active graph ticked (T250, T05).
    /// Call it where the window opens, with the workspace of that moment.
    pub fn with_open_graphs(mut self, project: &argos_core::Project, workspace: &Workspace) -> Self {
        self.open = project
            .graphs()
            .map(|g| g.id)
            .filter(|&id| workspace.is_shown(id) && workspace.mode(id) != Some(Mode::Minimised))
            .collect();
        self.specified = project.graphs().map(|g| (g.id, g.id == self.graph)).collect();
        self
    }

    /// File > Export from a workbook or with no window open (T182): the window starts on every graph of
    /// the project, in `format`; `multipage` ticks the multi-page PDF box.
    pub fn for_all_graphs(mut self, format: ExportFormat, multipage: bool) -> Self {
        self.which = Which::AllGraphs;
        self.format = format;
        self.multipage = multipage;
        self
    }

    #[cfg(test)]
    pub fn starts_on_all_graphs(&self) -> bool {
        self.which == Which::AllGraphs
    }

    #[cfg(test)]
    pub fn format_and_multipage(&self) -> (ExportFormat, bool) {
        (self.format, self.multipage)
    }

    /// The files written since the last call, each with the graph it shows (for Recent Exports).
    pub fn take_written(&mut self) -> Vec<(WindowId, PathBuf)> {
        std::mem::take(&mut self.written)
    }

    fn layout(&self) -> ExportLayout {
        ExportLayout { margin: self.margin, border_px: self.border_px }
    }

    fn raster_options(&self) -> RasterOptions {
        RasterOptions { depth: self.depth, tiff_compression: self.tiff_compression, jpeg_quality: self.jpeg_quality }
    }

    fn size(&self) -> ExportSize {
        self.width.map_or_else(ExportSize::default, |w| ExportSize::from_unit(Some(w), None, self.width_unit, self.dpi))
    }

    /// The file name (without extension) the graph with this index would get.
    pub fn name_for(&self, doc: &Document, graph: WindowId) -> String {
        let (short, long) = doc
            .project()
            .graph(graph)
            .map_or((String::new(), String::new()), |g| (g.name.clone(), g.long_name.clone()));
        let index = doc.project().graphs().position(|g| g.id == graph).map_or(1, |i| i + 1);
        substitute(&self.file_name, &short, &long, index, self.substitution)
    }

    #[cfg(test)]
    pub fn set_file_name(&mut self, name: &str) {
        self.file_name = name.to_string();
    }

    #[cfg(test)]
    pub fn set_path(&mut self, path: &Path) {
        self.path = path.display().to_string();
    }

    /// The first graph of the chosen ones (the preview and the name shown follow it), else the active graph.
    fn first_graph(&self, doc: &Document) -> WindowId {
        self.graph_ids(doc).first().copied().unwrap_or(self.graph)
    }

    /// Whether the multi-page check box can be ticked: the chosen graphs are more than one.
    fn multipage_possible(&self, doc: &Document) -> bool {
        self.graph_ids(doc).len() > 1
    }

    /// Whether one multi-page PDF is written instead of a file per graph: the box is ticked, the
    /// type is PDF and more than one graph is chosen. Otherwise the export is as without it.
    fn multipage_on(&self, doc: &Document) -> bool {
        self.multipage && self.format == ExportFormat::Pdf && self.multipage_possible(doc)
    }

    /// Whether Apply and OK can write: there is a file name, a folder and at least one graph.
    pub fn can_apply(&self, doc: &Document) -> bool {
        !self.file_name.trim().is_empty() && !self.path.trim().is_empty() && !self.graph_ids(doc).is_empty()
    }

    /// Why there is no graph to export, for the line that else names the file; None when there is one.
    fn no_graph_reason(&self, doc: &Document) -> Option<&'static str> {
        if !self.graph_ids(doc).is_empty() {
            return None;
        }
        let moved = self.scope.as_ref().is_some_and(|s| !s.valid(doc.project()));
        Some(match self.which {
            _ if self.which.needs_folder() && moved => "The project's folders changed. Open Export Graphs again",
            Which::ActiveFolder => "The active folder has no graphs",
            Which::ActiveFolderRecursive => "The active folder and its subfolders have no graphs",
            Which::ActiveFolderOpen => "The active folder has no open graphs",
            Which::ActivePage | Which::AllGraphs | Which::Specified => "No graph is chosen",
        })
    }

    fn graph_ids(&self, doc: &Document) -> Vec<WindowId> {
        match self.which {
            Which::ActivePage => vec![self.graph],
            Which::AllGraphs => doc.project().graphs().map(|g| g.id).collect(),
            // A changed folder tree gives no graphs: nothing is written (as Merge Graph Windows refuses).
            Which::ActiveFolder | Which::ActiveFolderRecursive => self
                .scope
                .as_ref()
                .map(|s| s.graphs(doc.project(), self.which == Which::ActiveFolderRecursive))
                .unwrap_or_default(),
            Which::ActiveFolderOpen => self
                .scope
                .as_ref()
                .map(|s| s.graphs(doc.project(), false))
                .unwrap_or_default()
                .into_iter()
                .filter(|id| self.open.contains(id))
                .collect(),
            Which::Specified => doc
                .project()
                .graphs()
                .map(|g| g.id)
                .filter(|id| self.specified.iter().any(|(s, on)| s == id && *on))
                .collect(),
        }
    }

    /// The files to write: the overwrite rule applied. The flag says an existing file needs a yes.
    /// For a multi-page PDF it is one file, named from the first graph in the list (project order,
    /// as Origin indexes file names in Graph Page list order); the job carries that first graph.
    /// The combined file's name is Argos's choice; Origin's is not measured.
    fn plan(&self, doc: &Document) -> (Vec<(WindowId, PathBuf)>, bool) {
        let ext = self.format.extension();
        let mut jobs: Vec<(WindowId, PathBuf)> = Vec::new();
        let mut asks = false;
        let mut ids = self.graph_ids(doc);
        if self.multipage_on(doc) {
            ids.truncate(1);
        }
        for id in ids {
            let name = self.name_for(doc, id);
            let mut file = Path::new(self.path.trim()).join(format!("{name}.{ext}"));
            let taken = |f: &Path, jobs: &[(WindowId, PathBuf)]| jobs.iter().any(|(_, j)| j == f);
            if taken(&file, &jobs) || (self.overwrite == Overwrite::Rename && file.exists()) {
                let mut n = 1;
                loop {
                    file = Path::new(self.path.trim()).join(format!("{name}_{n}.{ext}"));
                    if !file.exists() && !taken(&file, &jobs) {
                        break;
                    }
                    n += 1;
                }
            } else if file.exists() {
                match self.overwrite {
                    Overwrite::Skip => continue,
                    Overwrite::Ask => asks = true,
                    _ => {}
                }
            }
            jobs.push((id, file));
        }
        (jobs, asks)
    }

    /// Writes the files. With `close` the window closes afterwards (OK); otherwise it stays (Apply).
    fn run(&mut self, doc: &Document, close: bool, confirmed: bool) -> ExportOutcome {
        let (jobs, asks) = self.plan(doc);
        if asks && !confirmed {
            self.pending = Some(close);
            return ExportOutcome::Open;
        }
        self.pending = None;
        if jobs.is_empty() {
            return if close { ExportOutcome::Closed } else { ExportOutcome::Applied("Nothing was exported".into()) };
        }
        if let Err(e) = std::fs::create_dir_all(self.path.trim()) {
            return ExportOutcome::Failed(format!("cannot use the folder '{}': {e}", self.path.trim()));
        }
        if self.multipage_on(doc) {
            let ids = self.graph_ids(doc);
            let file = &jobs[0].1;
            if let Err(e) = argos_plot::export_multipage_pdf_file(doc.project(), &ids, file, self.size(), self.layout())
            {
                return ExportOutcome::Failed(e.to_string());
            }
            self.written = vec![(jobs[0].0, file.clone())];
            let outcome = if close {
                ExportOutcome::Saved(file.clone())
            } else {
                ExportOutcome::Applied(format!("Wrote {} graphs to {}", ids.len(), file.display()))
            };
            return self.remember_export(outcome);
        }
        for (id, file) in &jobs {
            let r = argos_plot::export_file_opts(
                doc.project(),
                *id,
                file,
                self.dpi,
                self.size(),
                self.layout(),
                &self.raster_options(),
            );
            if let Err(e) = r {
                return ExportOutcome::Failed(e.to_string());
            }
        }
        self.written = jobs.clone();
        let outcome = if close {
            ExportOutcome::Saved(jobs[jobs.len() - 1].1.clone())
        } else if jobs.len() == 1 {
            ExportOutcome::Applied(format!("Wrote {}", jobs[0].1.display()))
        } else {
            ExportOutcome::Applied(format!("Wrote {} files to {}", jobs.len(), self.path.trim()))
        };
        self.remember_export(outcome)
    }

    /// What the preview shows, as a key: when it changes the preview is drawn again. The graph drawn is the
    /// first of the chosen ones, so a tick on an earlier graph changes the key (T05).
    fn settings_key(&self, doc: &Document) -> String {
        format!(
            "{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
            self.margin,
            self.border_px,
            self.width,
            self.width_unit,
            self.dpi,
            self.format,
            self.first_graph(doc),
            self.which,
            self.preview_tab
        )
    }

    fn make_preview(&mut self, ctx: &egui::Context, doc: &Document) {
        self.outline = None;
        let graph = self.first_graph(doc);
        let mut layout = self.layout();
        let Ok(mut area) = argos_plot::export_area(doc.project(), graph, layout, None) else {
            self.preview = None;
            return;
        };
        if self.preview_tab == PreviewTab::Graph {
            // The whole page, and where the exported area lies on it.
            let page_layout = ExportLayout { margin: Margin::Page, border_px: None };
            let Ok(page) = argos_plot::export_area(doc.project(), graph, page_layout, None) else {
                self.preview = None;
                return;
            };
            self.outline = area_on_page(page, area);
            (layout, area) = (page_layout, page);
        }
        let dpi = 72.0 * 320.0 / area.w.max(area.h).max(1.0);
        match argos_plot::export_raster(doc.project(), graph, dpi, ExportSize::default(), layout) {
            Ok(r) => {
                let img = egui::ColorImage::from_rgba_unmultiplied([r.width as usize, r.height as usize], &r.rgba);
                let tex = ctx.load_texture("export_preview", img, egui::TextureOptions::LINEAR);
                self.preview = Some((tex, self.settings_key(doc)));
            }
            Err(_) => self.preview = None,
        }
    }

    /// The tick list of Specified: All and None, one check box per graph, and a hint when none is ticked.
    fn specified_list(&mut self, ui: &mut egui::Ui, doc: &Document) {
        ui.label("");
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                if ui.push_button("All").clicked() {
                    self.specified.iter_mut().for_each(|(_, on)| *on = true);
                }
                if ui.push_button("None").clicked() {
                    self.specified.iter_mut().for_each(|(_, on)| *on = false);
                }
            });
            egui::ScrollArea::vertical().max_height(110.0).id_salt("export_specified").show(ui, |ui| {
                for (id, on) in self.specified.iter_mut() {
                    // A graph deleted while the window is open is not listed; an undo that brings it back lists it
                    // again with its tick. The list of Merge Graph Windows shows the short name too.
                    let Some(graph) = doc.project().graph(*id) else { continue };
                    ui.checkbox(on, graph.name.as_str());
                }
            });
            if self.graph_ids(doc).is_empty() {
                ui.weak("Tick at least one graph");
            }
        });
    }

    pub fn show(&mut self, ctx: &egui::Context, doc: &Document) -> ExportOutcome {
        let Some(graph) = doc.project().graph(self.graph) else {
            return ExportOutcome::Closed;
        };
        // The depth must be one the format can store.
        if self.format.is_raster() && !self.format.depths().contains(&self.depth) {
            let d = self.format.depths();
            // Not offered by this format: 24-bit, else 256 colours (GIF), else the first depth.
            self.depth = [ColorDepth::Bit24, ColorDepth::Colors256].into_iter().find(|c| d.contains(c)).unwrap_or(d[0]);
        }
        if !self.format.is_raster() && self.width_unit == SizeUnit::Pixel {
            self.width_unit = SizeUnit::Inch;
            self.width = None;
        }
        let mut open = true;
        let mut outcome = ExportOutcome::Open;
        let mut want_preview = false;
        egui::Window::new("Export Graphs")
            .id(egui::Id::new("export_dialog"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .enabled(!self.themes.modal_open())
            .show(ctx, |ui| {
                let modified = self.theme_modified();
                if let Some(command) = self.themes.ui(ui, modified) {
                    self.theme_command(command);
                }
                let raster_dpi = self.format.is_raster().then_some(self.dpi);
                let area = argos_plot::export_area(doc.project(), self.graph, self.layout(), raster_dpi).ok();
                let (page_w, page_h) = (graph.page.width_pt / 72.0, graph.page.height_pt / 72.0);
                let (w_in, h_in) = area.map_or((page_w, page_h), |a| (a.w / 72.0, a.h / 72.0));
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(430.0);
                        egui::Grid::new("export_grid").num_columns(2).spacing([14.0, 6.0]).show(ui, |ui| {
                            ui.label("Image Type");
                            egui::ComboBox::from_id_salt("export_type")
                                .selected_text(self.format.label())
                                .width(280.0)
                                .show_ui(ui, |ui| {
                                    for f in ExportFormat::ALL {
                                        ui.selectable_value(&mut self.format, f, f.label());
                                    }
                                });
                            ui.end_row();
                            ui.label("Select Graph(s)");
                            egui::ComboBox::from_id_salt("export_which")
                                .selected_text(which_label(self.which))
                                .width(280.0)
                                .show_ui(ui, |ui| {
                                    for w in [Which::ActivePage, Which::AllGraphs] {
                                        ui.selectable_value(&mut self.which, w, which_label(w));
                                    }
                                    if self.scope.is_some() {
                                        for w in
                                            [Which::ActiveFolder, Which::ActiveFolderRecursive, Which::ActiveFolderOpen]
                                        {
                                            ui.selectable_value(&mut self.which, w, which_label(w));
                                        }
                                    }
                                    ui.selectable_value(
                                        &mut self.which,
                                        Which::Specified,
                                        which_label(Which::Specified),
                                    );
                                });
                            ui.end_row();
                            if self.which == Which::Specified {
                                self.specified_list(ui, doc);
                                ui.end_row();
                            }
                            ui.label("File Name(s)");
                            ui.add(egui::TextEdit::singleline(&mut self.file_name).desired_width(280.0));
                            ui.end_row();
                            ui.label("");
                            ui.checkbox(&mut self.substitution, "Enable Substitution").on_hover_text(
                                "Replace <long name>, <short name> and <index> in the file name; \
                                 an empty long name gives the short name",
                            );
                            ui.end_row();
                            if self.format == ExportFormat::Pdf {
                                ui.label("");
                                let possible = self.multipage_possible(doc);
                                // The label is Argos's; Origin's (expGraph `multipage`) is not measured.
                                ui.add_enabled(
                                    possible,
                                    egui::Checkbox::new(&mut self.multipage, "Export as multi-page PDF file"),
                                )
                                .on_hover_text("Write all the chosen graphs into one PDF file, one graph per page")
                                .on_disabled_hover_text(
                                    "Choose more than one graph (All Graphs in Project, or Specified with two or \
                                     more ticked) to write them into one PDF file",
                                );
                                ui.end_row();
                            }
                            ui.label("");
                            if let Some(reason) = self.no_graph_reason(doc) {
                                ui.label(reason);
                            } else if self.multipage_on(doc) {
                                let ids = self.graph_ids(doc);
                                ui.label(format!(
                                    "File will be saved as {}.pdf ({} pages)",
                                    self.name_for(doc, ids[0]),
                                    ids.len()
                                ));
                            } else {
                                ui.label(format!(
                                    "File will be saved as {}.{}",
                                    self.name_for(doc, self.first_graph(doc)),
                                    self.format.extension()
                                ));
                            }
                            ui.end_row();
                            ui.label("Path");
                            ui.horizontal(|ui| {
                                ui.add(egui::TextEdit::singleline(&mut self.path).desired_width(250.0));
                                if ui.push_button("...").on_hover_text("Choose the folder").clicked()
                                    && let Some(dir) =
                                        crate::file_dialog::FileDialog::new().set_title("Export folder").pick_folder()
                                {
                                    self.path = dir.display().to_string();
                                }
                            });
                            ui.end_row();
                            ui.label("Overwrite Existing");
                            egui::ComboBox::from_id_salt("export_overwrite")
                                .selected_text(overwrite_label(self.overwrite))
                                .width(280.0)
                                .show_ui(ui, |ui| {
                                    for o in [Overwrite::Ask, Overwrite::Rename, Overwrite::Replace, Overwrite::Skip] {
                                        ui.selectable_value(&mut self.overwrite, o, overwrite_label(o));
                                    }
                                });
                            ui.end_row();
                            ui.label("Graph Theme");
                            ui.add_enabled(false, egui::TextEdit::singleline(&mut "<Original>".to_string()));
                            ui.end_row();
                        });
                        egui::CollapsingHeader::new("Export Settings").default_open(true).show(ui, |ui| {
                            egui::Grid::new("export_settings").num_columns(2).spacing([14.0, 6.0]).show(ui, |ui| {
                                ui.label("Margin");
                                ui.horizontal(|ui| {
                                    egui::ComboBox::from_id_salt("export_margin")
                                        .selected_text(margin_label(self.margin))
                                        .show_ui(ui, |ui| {
                                            for m in [
                                                Margin::Auto,
                                                Margin::Border,
                                                Margin::Tight,
                                                Margin::Page,
                                                Margin::TightInPage,
                                            ] {
                                                ui.selectable_value(&mut self.margin, m, margin_label(m));
                                            }
                                        })
                                        .response
                                        .on_hover_text(
                                            "Border: everything drawn plus a border. Tight: everything drawn. \
                                             Page: the whole page. Tight in page: the objects that are over \
                                             half inside the page.",
                                        );
                                    if self.margin.resolved() == Margin::Border {
                                        let mut px = self.border_px.unwrap_or(argos_plot::DEFAULT_BORDER_PT);
                                        if ui
                                            .add(
                                                DragValue::new(&mut px)
                                                    .range(0.0..=500.0)
                                                    .speed(0.5)
                                                    .max_decimals(1)
                                                    .suffix(" px"),
                                            )
                                            .on_hover_text(
                                                "Border width (pixels of the picture; points for vector formats)",
                                            )
                                            .changed()
                                        {
                                            self.border_px = Some(px);
                                        }
                                    }
                                });
                                ui.end_row();
                            });
                        });
                        egui::CollapsingHeader::new("Image Size").default_open(true).show(ui, |ui| {
                            egui::Grid::new("export_size").num_columns(2).spacing([14.0, 6.0]).show(ui, |ui| {
                                ui.label("Page size");
                                ui.label(format!("{page_w:.2} x {page_h:.2} in"));
                                ui.end_row();
                                ui.label("Width");
                                ui.horizontal(|ui| {
                                    let mut set = self.width.is_some();
                                    if ui
                                        .checkbox(&mut set, "Scale to")
                                        .on_hover_text(
                                            "Scale the whole picture, text and lines included, to this width",
                                        )
                                        .changed()
                                    {
                                        self.width = set.then_some(self.width_unit.from_inches(w_in, self.dpi, w_in));
                                    }
                                    if let Some(w) = &mut self.width {
                                        let before = self.width_unit;
                                        ui.add(DragValue::new(w).range(0.1..=20000.0).speed(0.05).max_decimals(2));
                                        egui::ComboBox::from_id_salt("export_width_unit")
                                            .selected_text(unit_label(self.width_unit))
                                            .width(80.0)
                                            .show_ui(ui, |ui| {
                                                ui.selectable_value(&mut self.width_unit, SizeUnit::Inch, "in");
                                                ui.selectable_value(&mut self.width_unit, SizeUnit::Cm, "cm");
                                                if self.format.is_raster() {
                                                    ui.selectable_value(&mut self.width_unit, SizeUnit::Pixel, "px");
                                                }
                                                ui.selectable_value(
                                                    &mut self.width_unit,
                                                    SizeUnit::PageRatio,
                                                    "% of page",
                                                );
                                            });
                                        if self.width_unit != before {
                                            let inches = before.to_inches(*w, self.dpi, w_in);
                                            *w = self.width_unit.from_inches(inches, self.dpi, w_in);
                                        }
                                    }
                                });
                                ui.end_row();
                                let scale =
                                    self.width.map_or(1.0, |w| self.width_unit.to_inches(w, self.dpi, w_in) / w_in);
                                let (w_in, h_in) = (w_in * scale, h_in * scale);
                                ui.label("Picture size");
                                ui.label(format!("{w_in:.2} x {h_in:.2} in"));
                                ui.end_row();
                                if self.format.is_raster() {
                                    ui.label("Image size");
                                    ui.label(format!(
                                        "{} x {} pixels",
                                        (w_in * self.dpi).round() as u64,
                                        (h_in * self.dpi).round() as u64
                                    ));
                                    ui.end_row();
                                }
                            });
                        });
                        egui::CollapsingHeader::new("Image Settings").default_open(true).show(ui, |ui| {
                            egui::Grid::new("export_image").num_columns(2).spacing([14.0, 6.0]).show(ui, |ui| {
                                if self.format.is_raster() {
                                    ui.label("Resolution");
                                    ui.horizontal(|ui| {
                                        ui.add(
                                            DragValue::new(&mut self.dpi)
                                                .range(36.0..=2400.0)
                                                .speed(5.0)
                                                .suffix(" dpi"),
                                        );
                                        for preset in [150.0, 300.0, 600.0, 1200.0] {
                                            if ui.small_push_button(format!("{preset}")).clicked() {
                                                self.dpi = preset;
                                            }
                                        }
                                    });
                                    ui.end_row();
                                    ui.label("Color Depth");
                                    ui.add_enabled_ui(self.format.depths().len() > 1, |ui| {
                                        egui::ComboBox::from_id_salt("export_depth")
                                            .selected_text(depth_label(self.depth))
                                            .show_ui(ui, |ui| {
                                                for d in self.format.depths() {
                                                    ui.selectable_value(&mut self.depth, *d, depth_label(*d));
                                                }
                                            });
                                    });
                                    ui.end_row();
                                }
                                if self.format == ExportFormat::Tiff {
                                    ui.label("Compression");
                                    egui::ComboBox::from_id_salt("export_tiff_compression")
                                        .selected_text(compression_label(self.tiff_compression))
                                        .show_ui(ui, |ui| {
                                            for c in
                                                [TiffCompression::None, TiffCompression::PackBits, TiffCompression::Lzw]
                                            {
                                                ui.selectable_value(
                                                    &mut self.tiff_compression,
                                                    c,
                                                    compression_label(c),
                                                );
                                            }
                                        });
                                    ui.end_row();
                                }
                                if self.format == ExportFormat::Jpeg {
                                    ui.label("Quality");
                                    ui.add(DragValue::new(&mut self.jpeg_quality).range(1..=100).suffix(" %"))
                                        .on_hover_text("100 is the best picture and the largest file");
                                    ui.end_row();
                                }
                                if !self.format.is_raster() {
                                    ui.label("");
                                    ui.label("A vector format has no resolution or colour depth.");
                                    ui.end_row();
                                }
                            });
                            if self.format == ExportFormat::Psd {
                                ui.small("Exports a flattened image, without editable graph layers.");
                            }
                        });
                    });
                    if self.show_preview {
                        ui.add_space(8.0);
                        ui.vertical(|ui| {
                            ui.set_width(330.0);
                            // T251: Origin's Image and Graph tabs.
                            ui.horizontal(|ui| {
                                ui.selectable_value(&mut self.preview_tab, PreviewTab::Image, "Image");
                                ui.selectable_value(&mut self.preview_tab, PreviewTab::Graph, "Graph")
                                    .on_hover_text("The whole page; the outline is the area the export takes");
                            });
                            let (rect, _) = ui.allocate_exact_size(egui::vec2(330.0, 330.0), egui::Sense::hover());
                            ui.painter().rect_filled(rect, 0.0, ui.visuals().extreme_bg_color);
                            match &self.preview {
                                Some((tex, _)) => {
                                    let sz = tex.size_vec2();
                                    let k = (rect.width() / sz.x).min(rect.height() / sz.y);
                                    let r = egui::Rect::from_center_size(rect.center(), sz * k);
                                    ui.painter().image(
                                        tex.id(),
                                        r,
                                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                                        egui::Color32::WHITE,
                                    );
                                    if let (PreviewTab::Graph, Some([l, t, rr, b])) = (self.preview_tab, self.outline) {
                                        let at = |fx: f32, fy: f32| r.min + egui::vec2(fx * r.width(), fy * r.height());
                                        ui.painter().rect_stroke(
                                            egui::Rect::from_min_max(at(l, t), at(rr, b)),
                                            0.0,
                                            egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(220, 30, 30)),
                                            egui::StrokeKind::Middle,
                                        );
                                    }
                                }
                                None => {
                                    ui.painter().text(
                                        rect.center(),
                                        egui::Align2::CENTER_CENTER,
                                        "No Preview",
                                        egui::FontId::proportional(14.0),
                                        ui.visuals().weak_text_color(),
                                    );
                                }
                            }
                        });
                    }
                });
                if let Some(close) = self.pending {
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label("A file with this name exists. Replace it?");
                        if ui.push_button("Replace").clicked() {
                            outcome = self.run(doc, close, true);
                        }
                        if ui.push_button("Don't replace").clicked() {
                            self.pending = None;
                        }
                    });
                }
                ui.separator();
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.auto_preview, "Auto Preview");
                    if ui.push_button("Preview").clicked() {
                        want_preview = true;
                    }
                    if ui
                        .push_button(if self.show_preview { "<<" } else { ">>" })
                        .on_hover_text("Hide or show the preview")
                        .clicked()
                    {
                        self.show_preview = !self.show_preview;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let can = self.can_apply(doc);
                        if ui.add_enabled(can, push(egui::Button::new("Apply"))).clicked() {
                            outcome = self.run(doc, false, false);
                        }
                        if ui.push_button("Cancel").clicked() {
                            outcome = ExportOutcome::Closed;
                        }
                        if ui.add_enabled(can, push(egui::Button::new("OK"))).clicked() {
                            outcome = self.run(doc, true, false);
                        }
                    });
                });
            });
        if let Some(command) = self.themes.prompt_ui(ctx) {
            self.theme_command(command);
        }
        if self.show_preview {
            let stale = self.preview.as_ref().is_none_or(|(_, k)| *k != self.settings_key(doc));
            if want_preview || (self.auto_preview && stale) {
                self.make_preview(ctx, doc);
            }
        }
        if !open {
            return ExportOutcome::Closed;
        }
        outcome
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn substitution_replaces_tokens_and_falls_back_to_the_short_name() {
        assert_eq!(substitute("<long name>", "Graph1", "CV scan", 1, true), "CV scan");
        assert_eq!(substitute("<long name>", "Graph1", "", 1, true), "Graph1");
        assert_eq!(substitute("fig_<short name>_<index>", "Graph2", "x", 2, true), "fig_Graph2_2");
        assert_eq!(substitute("<name>-a", "Graph3", "x", 3, true), "Graph3-a");
        // Off: used as typed (characters a file cannot hold still go).
        assert_eq!(substitute("<long name>", "Graph1", "CV", 1, false), "_long name_");
        assert_eq!(substitute("a/b:c", "G", "", 1, true), "a_b_c");
        assert_eq!(substitute("  ", "G", "", 1, true), "G");
    }

    /// A document with two graphs, long names "CV scan" and "EIS", and a dialog on the second
    /// one exporting all graphs as one PDF into a fresh folder.
    fn two_graphs(tag: &str) -> (Document, ExportDialog, PathBuf) {
        let mut project = argos_core::Project::new();
        let a = project.add_graph(argos_core::template::Template::Line);
        let b = project.add_graph(argos_core::template::Template::Line);
        project.graph_mut(a).unwrap().long_name = "CV scan".into();
        project.graph_mut(b).unwrap().long_name = "EIS".into();
        let dir = std::env::temp_dir().join(format!("argos-export-multipage-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut d = ExportDialog::new(b, Some(dir.clone()));
        d.format = ExportFormat::Pdf;
        d.which = Which::AllGraphs;
        d.multipage = true;
        (Document::new(project), d, dir)
    }

    #[test]
    fn the_graph_tab_outlines_the_exported_area_on_the_page() {
        // T251: fractions of the page.
        let page = argos_plot::Rect { x: 0.0, y: 0.0, w: 400.0, h: 200.0 };
        let area = argos_plot::Rect { x: 40.0, y: 20.0, w: 200.0, h: 100.0 };
        assert_eq!(area_on_page(page, area), Some([0.1, 0.1, 0.6, 0.6]));
        assert_eq!(area_on_page(page, argos_plot::Rect { w: 0.0, ..area }), None);
        // A Tight area can reach past the page.
        let wide = argos_plot::Rect { x: -40.0, y: 0.0, w: 480.0, h: 200.0 };
        assert_eq!(area_on_page(page, wide), Some([-0.1, 0.0, 1.1, 1.0]));
        // The tab is part of what makes a preview stale.
        let mut d = ExportDialog::new(WindowId(1), None);
        let doc = Document::new(argos_core::Project::new());
        let image = d.settings_key(&doc);
        d.preview_tab = PreviewTab::Graph;
        assert_ne!(d.settings_key(&doc), image);
    }

    #[test]
    fn a_tick_on_an_earlier_graph_makes_the_preview_stale() {
        // T05: the preview draws the first chosen graph, so the key follows the ticks, not only the active graph.
        let mut project = argos_core::Project::new();
        let line = || argos_core::template::Template::Line;
        let (g1, g2, g3) = (project.add_graph(line()), project.add_graph(line()), project.add_graph(line()));
        let doc = Document::new(project);
        let mut d = ExportDialog::new(g3, None);
        d.which = Which::Specified;
        d.specified = vec![(g1, false), (g2, false), (g3, true)];
        let before = d.settings_key(&doc);
        assert_eq!(d.first_graph(&doc), g3);
        d.specified[0].1 = true;
        assert_eq!(d.first_graph(&doc), g1);
        assert_ne!(d.settings_key(&doc), before);
    }

    #[test]
    fn the_folder_choices_export_the_graphs_of_the_explorer_folder() {
        // T250: All in Active Folder and its Recursive form, in Merge Graph Windows' measured order.
        use argos_core::project::Folder;
        let mut project = argos_core::Project::new();
        let line = || argos_core::template::Template::Line;
        let (root_g, runs_b, runs_a, deep) = (
            project.add_graph(line()),
            project.add_graph(line()),
            project.add_graph(line()),
            project.add_graph(line()),
        );
        let zulu = Folder { name: "Zulu".into(), windows: vec![deep], ..Folder::default() };
        let alpha = Folder { name: "alpha".into(), ..Folder::default() };
        project.root.folders.push(Folder {
            name: "Runs".into(),
            windows: vec![runs_b, runs_a],
            folders: vec![zulu, alpha],
            ..Folder::default()
        });
        let doc = Document::new(project);
        let mut d = ExportDialog::new(runs_a, None).with_explorer_folder(doc.project(), &[0]);
        d.which = Which::ActiveFolder;
        assert_eq!(d.graph_ids(&doc), vec![runs_b, runs_a], "the folder's own graphs, in project order");
        d.which = Which::ActiveFolderRecursive;
        assert_eq!(d.graph_ids(&doc), vec![runs_b, runs_a, deep]);
        assert!(!d.graph_ids(&doc).contains(&root_g));
        // The root folder: only the graphs no folder lists.
        let mut r = ExportDialog::new(root_g, None).with_explorer_folder(doc.project(), &[]);
        r.which = Which::ActiveFolder;
        assert_eq!(r.graph_ids(&doc), vec![root_g]);
        // A folder tree changed after opening gives no graphs (nothing is written).
        let mut changed = doc.project().clone();
        changed.root.folders.clear();
        assert!(d.graph_ids(&Document::new(changed)).is_empty());
    }

    #[test]
    fn the_open_folder_choice_keeps_the_shown_graphs_of_the_folder() {
        // T250: All in Active Folder (Open) is the folder's own graphs that were shown and not minimised.
        use argos_core::project::Folder;
        let mut project = argos_core::Project::new();
        let line = || argos_core::template::Template::Line;
        let (root_g, runs_b, runs_a, deep) = (
            project.add_graph(line()),
            project.add_graph(line()),
            project.add_graph(line()),
            project.add_graph(line()),
        );
        let zulu = Folder { name: "Zulu".into(), windows: vec![deep], ..Folder::default() };
        project.root.folders.push(Folder {
            name: "Runs".into(),
            windows: vec![runs_b, runs_a],
            folders: vec![zulu],
            ..Folder::default()
        });
        let doc = Document::new(project);
        let mut d = ExportDialog::new(runs_a, None).with_explorer_folder(doc.project(), &[0]);
        d.which = Which::ActiveFolderOpen;
        // runs_b was hidden or minimised when the window opened; the root and subfolder graphs never count.
        d.open = vec![runs_a, deep, root_g];
        assert_eq!(d.graph_ids(&doc), vec![runs_a]);
        d.open = vec![runs_b, runs_a];
        assert_eq!(d.graph_ids(&doc), vec![runs_b, runs_a]);
    }

    #[test]
    fn specified_exports_the_ticked_graphs_in_project_order() {
        // T05: the ticks decide, the project order gives the order; a deleted graph is left out.
        let mut project = argos_core::Project::new();
        let line = || argos_core::template::Template::Line;
        let (a, b, c) = (project.add_graph(line()), project.add_graph(line()), project.add_graph(line()));
        let doc = Document::new(project);
        let dir = std::env::temp_dir().join(format!("argos-export-specified-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut d = ExportDialog::new(c, Some(dir.clone()));
        d.which = Which::Specified;
        d.specified = vec![(c, true), (b, true), (a, false)];
        assert_eq!(d.graph_ids(&doc), vec![b, c]);
        assert_eq!(d.plan(&doc).0.len(), 2, "one file per ticked graph");
        d.specified.push((WindowId(999), true));
        assert_eq!(d.graph_ids(&doc), vec![b, c], "a graph no longer in the project is ignored");
        // A multi-page PDF is one file, named from the first ticked graph in project order.
        d.format = ExportFormat::Pdf;
        d.multipage = true;
        assert!(d.multipage_on(&doc));
        let (jobs, _) = d.plan(&doc);
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].0, b);
        // Nothing ticked: no jobs, and Apply and OK stay disabled.
        for (_, on) in d.specified.iter_mut() {
            *on = false;
        }
        assert!(d.graph_ids(&doc).is_empty());
        assert!(d.plan(&doc).0.is_empty());
        assert!(!d.can_apply(&doc));
    }

    #[test]
    fn multipage_plan_is_one_file_named_from_the_first_graph() {
        let (doc, mut d, dir) = two_graphs("plan");
        assert!(d.multipage_on(&doc));
        let (jobs, asks) = d.plan(&doc);
        let first = doc.project().graphs().next().unwrap().id;
        assert_eq!(jobs, vec![(first, dir.join("CV scan.pdf"))]);
        assert!(!asks);
        // An existing file asks, as for one file.
        std::fs::write(dir.join("CV scan.pdf"), b"old").unwrap();
        assert!(d.plan(&doc).1);
        // Unticked, another type or one graph: a file per graph, as without the option.
        d.multipage = false;
        assert_eq!(d.plan(&doc).0.len(), 2);
        d.multipage = true;
        d.format = ExportFormat::Svg;
        assert!(!d.multipage_on(&doc));
        assert_eq!(d.plan(&doc).0.len(), 2);
        d.format = ExportFormat::Pdf;
        d.which = Which::ActivePage;
        assert!(!d.multipage_on(&doc));
        assert_eq!(d.plan(&doc).0, vec![(d.graph, dir.join("EIS.pdf"))]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn multipage_plan_renames_or_skips_an_existing_file() {
        let (doc, mut d, dir) = two_graphs("overwrite");
        std::fs::write(dir.join("CV scan.pdf"), b"old").unwrap();
        std::fs::write(dir.join("CV scan_1.pdf"), b"old").unwrap();
        d.overwrite = Overwrite::Rename;
        let (jobs, asks) = d.plan(&doc);
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].1, dir.join("CV scan_2.pdf"));
        assert!(!asks);
        d.overwrite = Overwrite::Skip;
        assert_eq!(d.plan(&doc), (vec![], false));
        d.overwrite = Overwrite::Replace;
        assert_eq!(d.plan(&doc), (vec![(jobs[0].0, dir.join("CV scan.pdf"))], false));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn multipage_run_writes_one_pdf_with_a_page_per_graph() {
        let (doc, mut d, dir) = two_graphs("run");
        let ExportOutcome::Applied(text) = d.run(&doc, false, false) else { panic!("Apply reports") };
        let file = dir.join("CV scan.pdf");
        assert_eq!(text, format!("Wrote 2 graphs to {}", file.display()));
        let pdfs = std::fs::read_dir(&dir).unwrap().count();
        assert_eq!(pdfs, 1, "one file");
        let bytes = std::fs::read(&file).unwrap();
        assert!(String::from_utf8_lossy(&bytes).contains("/Count 2"));
        std::fs::remove_file(&file).unwrap();
        let ExportOutcome::Saved(path) = d.run(&doc, true, false) else { panic!("OK saves") };
        assert_eq!(path, file);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn every_format_has_a_depth_it_can_store() {
        for f in ExportFormat::ALL {
            assert_eq!(f.is_raster(), !f.depths().is_empty(), "{f:?}");
        }
    }
}
