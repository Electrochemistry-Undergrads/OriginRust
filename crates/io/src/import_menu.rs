//! What File > Import shows (Origin's "Import Menu Customization" window, T106): the file types in
//! order, the separators between them and the "Add/Remove File Types..." item.

use crate::{IoError, save};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// One of Argos's File > Import file types.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportItem {
    Wizard,
    Ascii,
    Multiple,
    Csv,
    Excel,
    Pdf,
    Image,
    Binary2d,
}

impl ImportItem {
    pub const ALL: [Self; 8] =
        [Self::Wizard, Self::Ascii, Self::Multiple, Self::Csv, Self::Excel, Self::Image, Self::Binary2d, Self::Pdf];
}

/// The menu's file types. `None` is a separator.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ImportMenu {
    pub items: Vec<Option<ImportItem>>,
    /// The "Add/Remove File Types..." item at the end of the list.
    pub add_remove: bool,
    /// "Do not show this message in the future" of the reminder shown when that item is turned off.
    pub hide_reminder: bool,
}

impl Default for ImportMenu {
    fn default() -> Self {
        use ImportItem::{Ascii, Binary2d, Csv, Excel, Image, Multiple, Pdf, Wizard};
        let items = [Some(Wizard), Some(Ascii), Some(Multiple), None, Some(Csv), Some(Excel), Some(Pdf), None];
        let items = items.into_iter().chain([Some(Image), Some(Binary2d)]).collect();
        Self { items, add_remove: true, hide_reminder: false }
    }
}

impl ImportMenu {
    pub fn contains(&self, item: ImportItem) -> bool {
        self.items.contains(&Some(item))
    }

    pub fn load(path: &Path) -> Self {
        std::fs::read(path).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), IoError> {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent).map_err(|e| IoError::io(parent, e))?;
        }
        let json = serde_json::to_vec_pretty(self).map_err(|source| IoError::Json {
            path: path.to_path_buf(),
            member: "import menu".into(),
            source,
        })?;
        save::write_atomically(path, &json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_is_saved_and_a_damaged_file_gives_the_factory_menu() {
        let dir = std::env::temp_dir().join(format!("argos-import-menu-{}", std::process::id()));
        let path = dir.join("import-menu.json");
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(ImportMenu::load(&path), ImportMenu::default());
        let menu = ImportMenu { items: vec![Some(ImportItem::Excel), None], add_remove: false, hide_reminder: true };
        menu.save(&path).unwrap();
        assert_eq!(ImportMenu::load(&path), menu);
        std::fs::write(&path, "{\"items\": [\"unknown\"]}").unwrap();
        assert_eq!(ImportMenu::load(&path), ImportMenu::default());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
