//! Desktop file-drop preferences for the import filters listed in Filter Manager (T106).

use crate::{IoError, batch::wildcard_match, chi, chi_bin, decode_text, excel, save};
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropFilter {
    Ascii,
    Csv,
    Chi,
    Excel,
}

impl DropFilter {
    pub const ALL: [Self; 4] = [Self::Ascii, Self::Csv, Self::Chi, Self::Excel];

    pub fn label(self) -> &'static str {
        match self {
            Self::Ascii => "ASCII",
            Self::Csv => "CSV",
            Self::Chi => "CH Instruments",
            Self::Excel => "Excel",
        }
    }

    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            Self::Ascii => &["txt", "dat", "asc", "tsv", "prn"],
            Self::Csv => &["csv"],
            Self::Chi => &["txt", "bin"],
            Self::Excel => &excel::EXTENSIONS,
        }
    }

    fn for_path(path: &Path) -> Option<Self> {
        let extension = path.extension()?.to_str()?;
        if extension.eq_ignore_ascii_case("txt") && has_chi_header(path) {
            return Some(Self::Chi);
        }
        let filter =
            Self::ALL.into_iter().find(|f| f.extensions().iter().any(|e| e.eq_ignore_ascii_case(extension)))?;
        (filter != Self::Excel || excel::is_excel_workbook(path)).then_some(filter)
    }
}

/// TXT is shared by ASCII and CH Instruments. Inspect a bounded prefix for the CHI signature.
fn has_chi_header(path: &Path) -> bool {
    let mut bytes = Vec::new();
    let Ok(file) = std::fs::File::open(path) else { return false };
    if file.take(256 * 1024).read_to_end(&mut bytes).is_err() {
        return false;
    }
    chi_bin::looks_like_chi_bin(&bytes) || decode_text(&bytes, path).is_ok_and(|text| chi::looks_like_chi(&text))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DropRule {
    pub enabled: bool,
    /// Semicolon-separated file names and wildcard patterns.
    pub exclusions: String,
}

impl Default for DropRule {
    fn default() -> Self {
        Self { enabled: true, exclusions: String::new() }
    }
}

/// Profile preferences. Absent rules retain their default of accepting drops.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DropSettings {
    ascii: DropRule,
    csv: DropRule,
    chi: DropRule,
    excel: DropRule,
}

impl DropSettings {
    fn rule(&self, filter: DropFilter) -> &DropRule {
        match filter {
            DropFilter::Ascii => &self.ascii,
            DropFilter::Csv => &self.csv,
            DropFilter::Chi => &self.chi,
            DropFilter::Excel => &self.excel,
        }
    }

    pub fn rule_mut(&mut self, filter: DropFilter) -> &mut DropRule {
        match filter {
            DropFilter::Ascii => &mut self.ascii,
            DropFilter::Csv => &mut self.csv,
            DropFilter::Chi => &mut self.chi,
            DropFilter::Excel => &mut self.excel,
        }
    }

    pub fn allows(&self, path: &Path) -> bool {
        if *self == Self::default() {
            return true;
        }
        let Some(filter) = DropFilter::for_path(path) else { return true };
        let rule = self.rule(filter);
        rule.enabled
            && !path.file_name().and_then(|name| name.to_str()).is_some_and(|name| {
                rule.exclusions
                    .split(';')
                    .map(str::trim)
                    .any(|pattern| !pattern.is_empty() && wildcard_match(pattern, name))
            })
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
            member: "import filter settings".into(),
            source,
        })?;
        save::write_atomically(path, &json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_extensions_follow_the_detected_import_filter() {
        let dir = std::env::temp_dir().join(format!("argos-import-filter-types-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ascii = dir.join("run.txt");
        let chi = dir.join("sweep.TXT");
        let excel = dir.join("run.XLSX");
        let text_xls = dir.join("run.XLS");
        std::fs::write(&ascii, "x,y\n1,2\n").unwrap();
        std::fs::write(&chi, "Potential/V, Current/A\n1,2\n").unwrap();
        std::fs::write(&excel, b"PK\x03\x04").unwrap();
        std::fs::write(&text_xls, "x\ty\n1\t2\n").unwrap();

        let mut settings = DropSettings::default();
        settings.rule_mut(DropFilter::Chi).enabled = false;
        settings.rule_mut(DropFilter::Excel).enabled = false;
        assert!(settings.allows(&ascii));
        assert!(!settings.allows(&chi));
        assert!(!settings.allows(&excel));
        assert!(settings.allows(&text_xls));
        assert!(settings.allows(&dir.join("project.opju")));
        let _ = std::fs::remove_dir_all(dir);
    }
}
