//! What a Project Explorer folder records about itself besides its windows (T100, measured in Origin
//! 2016; workbook-model.md 13m): when it was created and last modified, and its User Tree.
//!
//! Dates are Origin's day numbers in local time ([`crate::datetime`]). A folder counts as modified when
//! its own content changes: a window it lists is added or taken away (moved in or out, deleted), a
//! folder is made directly in it, or it is renamed. Comments, the User Tree, anything done inside a
//! window, hiding a window, deleting a subfolder and changes further down do not count.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

use crate::ids::WindowId;
use crate::project::{Folder, Project};

/// The kind of a User Tree node, the choices of Origin's Add Node in its order.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeKind {
    Numeric,
    #[default]
    Text,
    Branch,
}

impl NodeKind {
    pub const ALL: [NodeKind; 3] = [NodeKind::Numeric, NodeKind::Text, NodeKind::Branch];

    pub fn name(self) -> &'static str {
        match self {
            NodeKind::Numeric => "Numeric",
            NodeKind::Text => "Text",
            NodeKind::Branch => "Branch",
        }
    }
}

/// One node of a User Tree: a branch with children, or a leaf with a value.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TreeNode {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    #[serde(default)]
    pub kind: NodeKind,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub value: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<TreeNode>,
}

impl TreeNode {
    /// What the tree shows for the node: its label, or its name when it has none.
    pub fn shown(&self) -> &str {
        if self.label.is_empty() { &self.name } else { &self.label }
    }

    /// Origin's rule for a node name, as its Add Tree Node window states it: letters and numbers,
    /// starting with a letter.
    pub fn valid_name(name: &str) -> bool {
        name.starts_with(|c: char| c.is_ascii_alphabetic()) && name.chars().all(|c| c.is_ascii_alphanumeric())
    }
}

/// The leaves of the tree, depth first: what Find in Project's Info Variables searches.
pub fn leaves(nodes: &[TreeNode]) -> Vec<&TreeNode> {
    let mut out = Vec::new();
    for n in nodes {
        if n.kind == NodeKind::Branch {
            out.extend(leaves(&n.children));
        } else {
            out.push(n);
        }
    }
    out
}

/// A day number to the millionth of a day (86 ms), which `.argos`'s text numbers carry exactly.
pub fn round_day(day: f64) -> f64 {
    (day * 1e6).round() / 1e6
}

/// The day number of this moment in local time.
pub fn now_day() -> f64 {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
    round_day(2_440_587.0 + (secs + crate::localtime::local_utc_offset_seconds() as f64) / 86_400.0)
}

/// Paths of every folder in the order Folder Properties' << Previous and Next >> walk them: each folder
/// before its subfolders, subfolders in the order they were made (not the explorer's sorted order).
pub fn folder_order(root: &Folder) -> Vec<Vec<usize>> {
    fn walk(f: &Folder, path: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        out.push(path.clone());
        for (i, child) in f.folders.iter().enumerate() {
            path.push(i);
            walk(child, path, out);
            path.pop();
        }
    }
    let mut out = Vec::new();
    walk(root, &mut Vec::new(), &mut out);
    out
}

fn listed(f: &Folder, into: &mut BTreeSet<WindowId>) {
    for child in &f.folders {
        into.extend(child.windows.iter().copied());
        listed(child, into);
    }
}

impl Project {
    /// The windows directly in the root folder: those no subfolder lists.
    pub fn root_windows(&self) -> Vec<WindowId> {
        let mut inside = BTreeSet::new();
        listed(&self.root, &mut inside);
        self.windows.iter().map(|w| w.id()).filter(|id| !inside.contains(id)).collect()
    }

    /// An empty project whose root folder is dated now: what every front end starts a new project with.
    /// [`Project::new`] leaves the dates unknown, so that it gives the same value every time.
    pub fn made_now() -> Project {
        let mut p = Project::new();
        p.date_new_project(now_day());
        p
    }

    /// A copy without the folders' dates, to compare projects made or changed at different moments.
    pub fn without_folder_dates(&self) -> Project {
        fn clear(f: &mut Folder) {
            (f.created, f.modified) = (None, None);
            f.folders.iter_mut().for_each(clear);
        }
        let mut p = self.clone();
        clear(&mut p.root);
        p
    }

    /// Gives the root folder its dates when it has none, for a project made just now.
    pub fn date_new_project(&mut self, now: f64) {
        if self.root.created.is_none() {
            self.root.created = Some(now);
            self.root.modified = Some(now);
        }
    }

    /// Dates the folders that the change from `before` made or modified (see the module's rule).
    pub fn stamp_folders(&mut self, before: &Project, now: f64) {
        let old: BTreeSet<WindowId> = before.root_windows().into_iter().collect();
        let new: BTreeSet<WindowId> = self.root_windows().into_iter().collect();
        let added = stamp_children(&before.root, &mut self.root, now);
        if added || old != new || before.root.name != self.root.name {
            self.root.modified = Some(now);
        }
    }
}

/// Stamps the subfolders of `after`; true when a folder was made directly in it.
fn stamp_children(before: &Folder, after: &mut Folder, now: f64) -> bool {
    // A subfolder is the one of the same name before; else, with as many subfolders as before, the one
    // at the same place (renamed); else it is new.
    let same_count = before.folders.len() == after.folders.len();
    let mut used = vec![false; before.folders.len()];
    let mut matched: Vec<Option<usize>> = after
        .folders
        .iter()
        .map(|a| {
            let at = (0..before.folders.len()).find(|&i| !used[i] && before.folders[i].name == a.name)?;
            used[at] = true;
            Some(at)
        })
        .collect();
    if same_count {
        for (i, m) in matched.iter_mut().enumerate() {
            if m.is_none() && !used[i] {
                used[i] = true;
                *m = Some(i);
            }
        }
    }
    let mut added = false;
    for (child, was) in after.folders.iter_mut().zip(matched) {
        match was.map(|i| &before.folders[i]) {
            Some(b) => {
                let inner = stamp_children(b, child, now);
                let windows = |f: &Folder| f.windows.iter().copied().collect::<BTreeSet<_>>();
                if inner || b.name != child.name || windows(b) != windows(child) {
                    child.modified = Some(now);
                }
            }
            None => {
                added = true;
                stamp_new(child, now);
            }
        }
    }
    added
}

/// A folder that was not there before, with everything in it: dated unless it brings its own dates.
fn stamp_new(f: &mut Folder, now: f64) {
    if f.created.is_none() {
        f.created = Some(now);
        f.modified = Some(now);
    }
    f.folders.iter_mut().for_each(|c| stamp_new(c, now));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> Folder {
        Folder { name: name.into(), ..Folder::default() }
    }

    #[test]
    fn previous_and_next_walk_the_folders_in_the_order_they_were_made() {
        // Held-out tree of the measurement: C, A (Z, M), B were made in this order, and Origin's
        // Next >> from the root gave C, A, Z, M, B.
        let mut root = folder("UNTITLED");
        let mut a = folder("A");
        a.folders = vec![folder("Z"), folder("M")];
        root.folders = vec![folder("C"), a, folder("B")];
        let order = folder_order(&root);
        assert_eq!(order, [vec![], vec![0], vec![1], vec![1, 0], vec![1, 1], vec![2]]);
    }

    #[test]
    fn modified_follows_the_measured_rule() {
        let mut p = Project::new();
        let book = p.add_workbook("Data");
        let mut sub = folder("P");
        sub.folders = vec![folder("S")];
        p.root.folders = vec![sub, folder("Q")];
        let dated = |f: &mut Folder| stamp_new(f, 1.0);
        dated(&mut p.root);
        let step = |p: &mut Project, change: &dyn Fn(&mut Project)| {
            let before = p.clone();
            change(p);
            p.stamp_folders(&before, 2.0);
            let m = |f: &Folder| f.modified == Some(2.0);
            let out = (m(&p.root), p.root.folders.iter().map(m).collect::<Vec<_>>());
            *p = before;
            out
        };
        // comments and the User Tree do not count
        assert_eq!(step(&mut p, &|p| p.root.folders[0].comments = "x".into()), (false, vec![false, false]));
        assert_eq!(
            step(&mut p, &|p| p.root.folders[0].user_tree.push(TreeNode::default())),
            (false, vec![false, false])
        );
        // a window moved from the root into P modifies both
        assert_eq!(step(&mut p, &|p| p.root.folders[0].windows.push(book)), (true, vec![true, false]));
        // a folder made in Q modifies Q alone; a renamed folder is modified, its parent is not
        assert_eq!(step(&mut p, &|p| p.root.folders[1].folders.push(folder("N"))), (false, vec![false, true]));
        assert_eq!(step(&mut p, &|p| p.root.folders[1].name = "R".into()), (false, vec![false, true]));
        // deleting a subfolder, or moving it elsewhere, modifies neither side
        assert_eq!(step(&mut p, &|p| p.root.folders[0].folders.clear()), (false, vec![false, false]));
    }

    #[test]
    fn node_names_are_letters_and_numbers_from_a_letter() {
        for ok in ["sec1", "A", "val2b"] {
            assert!(TreeNode::valid_name(ok), "{ok}");
        }
        for bad in ["", "1a", "a b", "a_b"] {
            assert!(!TreeNode::valid_name(bad), "{bad}");
        }
    }
}
