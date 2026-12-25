//! The Project Explorer folder's Properties... (T100): Origin 2016's "Folder Properties - <name>" window.
//! << Previous, Next >> and Window..., the tabs Properties (Name, Comments, Page Info) and User Tree,
//! and OK, Cancel, Apply. Rules in `docs/spec/workbook-model.md`, "Folders".
//!
//! Size is the one figure that cannot be Origin's: Origin counts the bytes of its own stored windows,
//! Argos those of its own (each window's description and column or matrix values).

use crate::buttons::PushButton as _;
use crate::panels::explorer;
use argos_core::column::ColumnData;
use argos_core::folder_info::{NodeKind, TreeNode, folder_order};
use argos_core::project::{Folder, Window};
use argos_core::{Project, WindowId};
use eframe::egui::{self, Color32, RichText};

pub enum FolderOutcome {
    Open,
    Closed,
    /// OK (`close`) or Apply: the folder takes these values.
    Set {
        path: Vec<usize>,
        name: String,
        comments: String,
        user_tree: Vec<TreeNode>,
        close: bool,
    },
    /// << Previous or Next >>: the window shows this folder, which becomes the active one.
    Go(Vec<usize>),
    /// Window...: this window's properties take the folder's place.
    Window(WindowId),
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Tab {
    Properties,
    UserTree,
}

/// What the Add Tree Node window is making or renaming.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NodeEdit {
    /// A branch under the node at this path (the empty path is the User Tree itself).
    AddTree(Vec<usize>),
    /// A node of a chosen type under the branch at this path.
    AddNode(Vec<usize>),
    Rename(Vec<usize>),
}

pub struct NodeDialog {
    pub what: NodeEdit,
    pub name: String,
    pub label: String,
    pub kind: NodeKind,
}

pub struct FolderPropsDialog {
    pub path: Vec<usize>,
    pub name: String,
    pub comments: String,
    pub user_tree: Vec<TreeNode>,
    pub tab: Tab,
    pub node: Option<NodeDialog>,
}

/// The children of the branch at `path` of the tree.
fn children_at<'a>(tree: &'a mut Vec<TreeNode>, path: &[usize]) -> Option<&'a mut Vec<TreeNode>> {
    match path.split_first() {
        None => Some(tree),
        Some((&i, rest)) => children_at(&mut tree.get_mut(i)?.children, rest),
    }
}

/// Origin's way of writing a size: three figures and the unit, then the whole count of bytes
/// (`10.9KB ( 11,167 bytes )`; measured in Origin 2016). The figures are written with as many decimals as
/// the unrounded value asks for, so 99.967 reads `100.0`; above 1000 they are `1.00E+03`, and the next
/// unit starts at 1025 of the smaller one (measured for KB to MB, assumed for the other units).
/// Ties are rounded up (10,496 bytes, 10.25KB, read `10.3KB`), unlike `{:.1}`, which rounds them to even;
/// the form is still chosen on the unrounded value.
pub fn format_size(bytes: u64) -> String {
    let (mut value, mut unit) = (bytes as f64, "bytes");
    for bigger in ["KB", "MB", "GB"] {
        if value < 1025.0 {
            break;
        }
        value /= 1024.0;
        unit = bigger;
    }
    let half_up = |scale: f64| (value / scale).round() * scale;
    let figures = if value > 1000.0 {
        let text = format!("{:.2E}", half_up(10f64.powi(value.log10() as i32 - 2)));
        match text.split_once('E') {
            Some((m, e)) => format!("{m}E+{:0>2}", e),
            None => text,
        }
    } else if value >= 100.0 {
        format!("{:.0}", value.round())
    } else if value >= 10.0 {
        format!("{:.1}", (value * 10.0).round() / 10.0)
    } else {
        format!("{:.2}", (value * 100.0).round() / 100.0)
    };
    let gap = if unit == "bytes" { " " } else { "" };
    let digits = bytes.to_string();
    let mut count = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            count.push(',');
        }
        count.push(c);
    }
    format!("{figures}{gap}{unit} ( {count} bytes )")
}

/// Created and Modified as Origin writes them (`3/3/2026 15:00`); empty when unknown.
pub fn format_day(day: Option<f64>) -> String {
    day.map_or_else(String::new, |v| {
        let p = argos_core::datetime::parts(v);
        format!("{}/{}/{} {:02}:{:02}", p.month, p.day, p.year, p.hour, p.minute)
    })
}

fn data_bytes(data: &ColumnData) -> u64 {
    let n = match data {
        ColumnData::Numeric(v) => v.len() * 8,
        ColumnData::Text(v) => v.iter().map(String::len).sum(),
        ColumnData::Mixed { numbers, texts } => numbers.len() * 8 + texts.values().map(String::len).sum::<usize>(),
    };
    n as u64
}

/// What a window takes in Argos's own format.
fn window_bytes(w: &Window) -> u64 {
    let description = serde_json::to_vec(w).map_or(0, |v| v.len() as u64);
    let values: u64 = match w {
        Window::Workbook(b) => b.sheets.iter().flat_map(|s| &s.columns).map(|c| data_bytes(&c.data)).sum(),
        Window::Matrix(m) => m.sheets.iter().map(|s| data_bytes(&s.data)).sum(),
        Window::Graph(_) | Window::Notes(_) | Window::Layout(_) => 0,
    };
    description + values
}

/// The windows of the folder and of every folder in it, and how many folders that is.
fn contents(project: &Project, path: &[usize]) -> (Vec<WindowId>, usize) {
    let windows = project
        .windows
        .iter()
        .map(Window::id)
        .filter(|id| explorer::home(&project.root, *id).starts_with(path))
        .collect();
    let folders = folder_order(&project.root).iter().filter(|p| p.len() > path.len() && p.starts_with(path)).count();
    (windows, folders)
}

/// Contains: `2 Windows, 4 Folders`, a part with none left out.
fn contains_text(windows: usize, folders: usize) -> String {
    let parts = [(windows, "Windows"), (folders, "Folders")];
    parts.iter().filter(|(n, _)| *n > 0).map(|(n, what)| format!("{n} {what}")).collect::<Vec<_>>().join(", ")
}

/// `/` for the root, else the parent's path from the root (`/UNTITLED/Runs/`).
fn location(project: &Project, root_name: &str, path: &[usize]) -> String {
    let Some((_, parent)) = path.split_last() else { return "/".to_string() };
    let mut folder = &project.root;
    let mut out = format!("/{root_name}/");
    for &i in parent {
        let Some(child) = folder.folders.get(i) else { break };
        folder = child;
        out.push_str(&folder.name);
        out.push('/');
    }
    out
}

impl FolderPropsDialog {
    pub fn new(path: Vec<usize>, folder: &Folder) -> Self {
        FolderPropsDialog {
            path,
            name: folder.name.clone(),
            comments: folder.comments.clone(),
            user_tree: folder.user_tree.clone(),
            tab: Tab::Properties,
            node: None,
        }
    }

    /// Whether the window holds something the folder does not have yet (Apply's rule).
    fn changed(&self, folder: &Folder) -> bool {
        (!self.path.is_empty() && self.name != folder.name)
            || self.comments != folder.comments
            || self.user_tree != folder.user_tree
    }

    fn set(&self, close: bool) -> FolderOutcome {
        FolderOutcome::Set {
            path: self.path.clone(),
            name: self.name.clone(),
            comments: self.comments.clone(),
            user_tree: self.user_tree.clone(),
            close,
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, project: &Project, root_name: &str) -> FolderOutcome {
        let Some(folder) = explorer::folder_at(&project.root, &self.path) else { return FolderOutcome::Closed };
        let mut outcome = FolderOutcome::Open;
        let mut open = true;
        let is_root = self.path.is_empty();
        let order = folder_order(&project.root);
        let at = order.iter().position(|p| *p == self.path).unwrap_or(0);
        let direct = if is_root { project.root_windows() } else { folder.windows.clone() };
        let title = if is_root { root_name } else { folder.name.as_str() };
        egui::Window::new(format!("Folder Properties - {title}"))
            .id(egui::Id::new("folder_properties"))
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.add_enabled(at > 0, egui::Button::new("<< Previous")).clicked() {
                        outcome = FolderOutcome::Go(order[at - 1].clone());
                    }
                    if ui.add_enabled(at + 1 < order.len(), egui::Button::new("Next >>")).clicked() {
                        outcome = FolderOutcome::Go(order[at + 1].clone());
                    }
                    let first = direct.first().copied();
                    if ui.add_enabled(first.is_some(), egui::Button::new("Window...")).clicked()
                        && let Some(id) = first
                    {
                        outcome = FolderOutcome::Window(id);
                    }
                });
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.tab, Tab::Properties, "Properties");
                    ui.selectable_value(&mut self.tab, Tab::UserTree, "User Tree");
                });
                ui.separator();
                ui.set_width(380.0);
                match self.tab {
                    Tab::Properties => self.properties(ui, project, folder, root_name),
                    Tab::UserTree => self.tree_tab(ui),
                }
                ui.separator();
                ui.horizontal(|ui| {
                    let changed = self.changed(folder);
                    if ui.push_button("OK").clicked() {
                        outcome = self.set(true);
                    }
                    if ui.push_button("Cancel").clicked() {
                        outcome = FolderOutcome::Closed;
                    }
                    if ui.add_enabled(changed, egui::Button::new("Apply")).clicked() {
                        outcome = self.set(false);
                    }
                });
                if self.node.is_none() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    outcome = FolderOutcome::Closed;
                }
            });
        self.node_window(ctx);
        if !open { FolderOutcome::Closed } else { outcome }
    }

    fn properties(&mut self, ui: &mut egui::Ui, project: &Project, folder: &Folder, root_name: &str) {
        egui::Grid::new("folder_props_grid").num_columns(2).show(ui, |ui| {
            let label = ui.label("Name:");
            // Origin leaves the root folder's name blank.
            let mut blank = String::new();
            let name = if self.path.is_empty() { &mut blank } else { &mut self.name };
            ui.add_enabled(!self.path.is_empty(), egui::TextEdit::singleline(name).desired_width(280.0))
                .labelled_by(label.id);
            ui.end_row();
            let label = ui.label("Comments:");
            ui.add(egui::TextEdit::multiline(&mut self.comments).desired_width(280.0).desired_rows(6))
                .labelled_by(label.id);
            ui.end_row();
        });
        let (windows, folders) = contents(project, &self.path);
        let size = windows.iter().filter_map(|id| project.window(*id)).map(window_bytes).sum();
        ui.group(|ui| {
            ui.label("Page Info");
            egui::Grid::new("folder_props_info").num_columns(4).show(ui, |ui| {
                ui.label("Type:");
                ui.label("Folder");
                ui.end_row();
                ui.label("Size:");
                ui.label(format_size(size));
                if !(windows.is_empty() && folders == 0) {
                    ui.label("Contains:");
                    ui.label(contains_text(windows.len(), folders));
                }
                ui.end_row();
                ui.label("Created:");
                ui.label(format_day(folder.created));
                ui.label("Modified:");
                ui.label(format_day(folder.modified));
                ui.end_row();
                ui.label("Location:");
                ui.label(location(project, root_name, &self.path));
                ui.end_row();
            });
        });
    }

    fn tree_tab(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Right-click on the node to edit").strong().color(Color32::from_rgb(0, 0, 200)));
        let mut edit = None;
        let mut delete = None;
        egui::ScrollArea::vertical().max_height(260.0).min_scrolled_height(260.0).show(ui, |ui| {
            let head =
                egui::CollapsingHeader::new("User Tree").id_salt("user_tree").default_open(true).show(ui, |ui| {
                    if self.user_tree.is_empty() {
                        ui.colored_label(Color32::from_rgb(0, 0, 200), "No User Tree");
                    }
                    show_nodes(ui, &mut self.user_tree, &mut Vec::new(), &mut edit, &mut delete);
                });
            // The tree itself takes only new branches.
            head.header_response.context_menu(|ui| {
                ui.add_enabled(false, egui::Button::new("Rename"));
                ui.add_enabled(false, egui::Button::new("Delete"));
                if ui.button("Add Tree").clicked() {
                    edit = Some(NodeEdit::AddTree(Vec::new()));
                    ui.close();
                }
                ui.add_enabled(false, egui::Button::new("Add Node"));
            });
        });
        if let Some(path) = delete
            && let Some((&last, parent)) = path.split_last()
            && let Some(list) = children_at(&mut self.user_tree, parent)
            && last < list.len()
        {
            list.remove(last);
        }
        if let Some(what) = edit {
            self.open_node(what);
        }
    }

    pub fn open_node(&mut self, what: NodeEdit) {
        let mut d = NodeDialog { name: String::new(), label: String::new(), kind: NodeKind::Text, what };
        if let NodeEdit::Rename(path) = &d.what
            && let Some((&last, parent)) = path.split_last()
            && let Some(n) = children_at(&mut self.user_tree, parent).and_then(|l| l.get(last))
        {
            (d.name, d.label, d.kind) = (n.name.clone(), n.label.clone(), n.kind);
        }
        self.node = Some(d);
    }

    /// Whether the node window's name can be used: Origin's rule, and no other node beside it has it.
    fn name_free(&mut self) -> bool {
        let Some(d) = &self.node else { return false };
        if !TreeNode::valid_name(&d.name) {
            return false;
        }
        let (parent, own) = match &d.what {
            NodeEdit::AddTree(p) | NodeEdit::AddNode(p) => (p.clone(), None),
            NodeEdit::Rename(p) => match p.split_last() {
                Some((&last, parent)) => (parent.to_vec(), Some(last)),
                None => return false,
            },
        };
        let name = d.name.clone();
        children_at(&mut self.user_tree, &parent).is_some_and(|list| {
            !list.iter().enumerate().any(|(i, n)| Some(i) != own && n.name.eq_ignore_ascii_case(&name))
        })
    }

    /// Makes or renames the node the window describes.
    pub fn apply_node(&mut self) {
        if !self.name_free() {
            return;
        }
        let Some(d) = self.node.take() else { return };
        match d.what {
            NodeEdit::AddTree(parent) => {
                if let Some(list) = children_at(&mut self.user_tree, &parent) {
                    list.push(TreeNode { name: d.name, label: d.label, kind: NodeKind::Branch, ..TreeNode::default() });
                }
            }
            NodeEdit::AddNode(parent) => {
                if let Some(list) = children_at(&mut self.user_tree, &parent) {
                    list.push(TreeNode { name: d.name, label: d.label, kind: d.kind, ..TreeNode::default() });
                }
            }
            NodeEdit::Rename(path) => {
                if let Some((&last, parent)) = path.split_last()
                    && let Some(n) = children_at(&mut self.user_tree, parent).and_then(|l| l.get_mut(last))
                {
                    (n.name, n.label) = (d.name, d.label);
                }
            }
        }
    }

    fn node_window(&mut self, ctx: &egui::Context) {
        if self.node.is_none() {
            return;
        }
        let ok = self.name_free();
        let Some(d) = &mut self.node else { return };
        let (mut apply, mut close) = (false, false);
        let mut open = true;
        egui::Window::new("Add Tree Node")
            .id(egui::Id::new("add_tree_node"))
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.colored_label(
                    Color32::from_rgb(0, 0, 200),
                    "Name only supports letters and numbers. First character should be a letter.",
                );
                egui::Grid::new("add_tree_node_grid").num_columns(2).show(ui, |ui| {
                    let label = ui.label("Name");
                    ui.text_edit_singleline(&mut d.name).labelled_by(label.id);
                    ui.end_row();
                    let label = ui.label("Label");
                    ui.text_edit_singleline(&mut d.label).labelled_by(label.id);
                    ui.end_row();
                    if matches!(d.what, NodeEdit::AddNode(_)) {
                        let label = ui.label("Type");
                        egui::ComboBox::from_id_salt("node_type")
                            .selected_text(d.kind.name())
                            .show_ui(ui, |ui| {
                                for kind in NodeKind::ALL {
                                    ui.selectable_value(&mut d.kind, kind, kind.name());
                                }
                            })
                            .response
                            .labelled_by(label.id);
                        ui.end_row();
                    }
                });
                ui.horizontal(|ui| {
                    apply = ui.add_enabled(ok, crate::buttons::push(egui::Button::new("OK"))).clicked()
                        || (ok && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                    close = ui.push_button("Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape));
                });
            });
        if apply {
            self.apply_node();
        } else if close || !open {
            self.node = None;
        }
    }
}

/// The nodes of a User Tree: branches open and close, leaves carry their value in a field.
fn show_nodes(
    ui: &mut egui::Ui,
    nodes: &mut [TreeNode],
    path: &mut Vec<usize>,
    edit: &mut Option<NodeEdit>,
    delete: &mut Option<Vec<usize>>,
) {
    for (i, node) in nodes.iter_mut().enumerate() {
        path.push(i);
        let branch = node.kind == NodeKind::Branch;
        let here = path.clone();
        let mut menu = |ui: &mut egui::Ui| {
            if ui.button("Rename").clicked() {
                *edit = Some(NodeEdit::Rename(here.clone()));
                ui.close();
            }
            if ui.button("Delete").clicked() {
                *delete = Some(here.clone());
                ui.close();
            }
            if ui.add_enabled(branch, egui::Button::new("Add Tree")).clicked() {
                *edit = Some(NodeEdit::AddTree(here.clone()));
                ui.close();
            }
            if ui.add_enabled(branch, egui::Button::new("Add Node")).clicked() {
                *edit = Some(NodeEdit::AddNode(here.clone()));
                ui.close();
            }
        };
        if branch {
            let mut inner = (None, None);
            let head = egui::CollapsingHeader::new(node.shown().to_string())
                .id_salt(path.clone())
                .default_open(true)
                .show(ui, |ui| show_nodes(ui, &mut node.children, path, &mut inner.0, &mut inner.1));
            head.header_response.context_menu(menu);
            if inner.0.is_some() {
                *edit = inner.0;
            }
            if inner.1.is_some() {
                *delete = inner.1;
            }
        } else {
            ui.horizontal(|ui| {
                let label = ui.add(egui::Label::new(node.shown()).sense(egui::Sense::click()));
                label.context_menu(&mut menu);
                ui.text_edit_singleline(&mut node.value).labelled_by(label.id);
            });
        }
        path.pop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_as_origin_writes_them() {
        // bytes and the text Origin 2016 gave for them, folder Properties' Size
        for (bytes, text) in [
            (0, "0.00 bytes"),
            (10_919, "10.7KB"),
            (11_167, "10.9KB"),
            (12_527, "12.2KB"),
            (20_527, "20.0KB"),
            (22_334, "21.8KB"),
            (70_527, "68.9KB"),
            (102_347, "99.9KB"),
            (102_367, "100.0KB"),
            (102_387, "100.0KB"),
            (102_407, "100KB"),
            (110_527, "108KB"),
            (1_008_527, "985KB"),
            (1_022_527, "999KB"),
            (1_023_487, "999KB"),
            (1_023_488, "1000KB"),
            (1_023_999, "1000KB"),
            (1_024_000, "1000KB"),
            (1_024_001, "1.00E+03KB"),
            (1_026_527, "1.00E+03KB"),
            (1_030_527, "1.01E+03KB"),
            (1_048_527, "1.02E+03KB"),
            (1_048_575, "1.02E+03KB"),
            (1_048_576, "1.02E+03KB"),
            (1_049_599, "1.02E+03KB"),
            (1_049_600, "1.00MB"),
            (1_052_527, "1.00MB"),
            (2_010_527, "1.92MB"),
            (10_010_527, "9.55MB"),
            (10_236, "10.00KB"),
            (10_240, "10.0KB"),
            (102_399, "100.0KB"),
            (102_400, "100KB"),
            (10_480_517, "9.99MB"),
            (10_485_760, "10.0MB"),
            (20_010_527, "19.1MB"),
            (80_010_527, "76.3MB"),
            (166_136_041, "158MB"),
            // ties and their neighbours: Origin rounds them up
            (10_234, "9.99KB"),
            (10_495, "10.2KB"),
            (10_496, "10.3KB"),
            (11_008, "10.8KB"),
            (12_544, "12.3KB"),
            (20_736, "20.3KB"),
            (51_456, "50.3KB"),
            (87_296, "85.3KB"),
            (102_912, "101KB"),
            (103_936, "102KB"),
            (256_512, "251KB"),
            (1_029_119, "1.00E+03KB"),
            (1_029_120, "1.01E+03KB"),
            (1_179_647, "1.12MB"),
            (1_179_648, "1.13MB"),
            (2_228_224, "2.13MB"),
            (5_898_240, "5.63MB"),
            (10_485_759, "10.00MB"),
            (10_747_904, "10.3MB"),
            (12_845_056, "12.3MB"),
            (10_235, "10.00KB"),
            (102_348, "99.9KB"),
            (500_000, "488KB"),
            (1_000_000, "977KB"),
            (1_039_360, "1.02E+03KB"),
            (1_234_567, "1.18MB"),
            (5_000_000, "4.77MB"),
            (10_120, "9.88KB"),
        ] {
            let got = format_size(bytes);
            assert_eq!(got.split(" (").next(), Some(text), "{bytes}");
        }
        assert_eq!(format_size(0), "0.00 bytes ( 0 bytes )");
        assert_eq!(format_size(166_136_041), "158MB ( 166,136,041 bytes )");
        assert_eq!(format_size(11_167), "10.9KB ( 11,167 bytes )");
    }

    #[test]
    fn dates_and_contains_read_as_origin_writes_them() {
        // 2461397.336875 is the stored time of a folder made on 2026-12-23 at 08:05
        assert_eq!(format_day(Some(2_461_397.336_875)), "12/23/2026 08:05");
        assert_eq!(format_day(Some(2_461_102.625)), "3/3/2026 15:00");
        assert_eq!(format_day(None), "");
        assert_eq!(contains_text(2, 4), "2 Windows, 4 Folders");
        assert_eq!(contains_text(0, 2), "2 Folders");
        assert_eq!(contains_text(1, 0), "1 Windows");
    }
}
