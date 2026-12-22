//! Export preference wells through the existing atomic file writer, without editing the document.
use super::*;
use crate::buttons::{PushButton as _, push};

fn export(path: &Path) -> Result<usize, String> {
    let (values, settings) = STORE.with(|store| {
        let store = store.borrow();
        (store.colors.clone(), store.file.clone())
    });
    if values.is_empty() {
        return Err("Add a custom color before exporting a palette.".into());
    }
    if settings
        .as_deref()
        .and_then(|file| fs::canonicalize(file).ok())
        .zip(fs::canonicalize(path).ok())
        .is_some_and(|(settings, target)| settings == target)
    {
        return Err("Choose a different file from the Custom color preferences.".into());
    }
    let mut text = format!("JASC-PAL\r\n0100\r\n{}\r\n", values.len());
    for color in &values {
        text.push_str(&format!("{} {} {}\r\n", color.r, color.g, color.b));
    }
    write_bytes(path, text.as_bytes()).map_err(|error| error.to_string())?;
    Ok(values.len())
}

#[derive(Clone, Default)]
struct Draft {
    open: bool,
    path: String,
    message: Option<Result<usize, String>>,
}

pub(super) fn show(ui: &mut egui::Ui, prefix: &str) {
    let id = ui.make_persistent_id(("custom_palette_export", prefix));
    let mut draft = ui.data_mut(|data| data.get_temp::<Draft>(id)).unwrap_or_default();
    let enabled = !colors().is_empty();
    let response = ui.add_enabled(enabled, push(egui::Button::new("Export JASC-PAL...")));
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, format!("{prefix}: Export JASC-PAL..."))
    });
    if response.clicked() {
        draft.open = !draft.open;
        draft.message = None;
    }
    if draft.open {
        ui.set_max_width(260.0);
        ui.label("Save Custom colors as JASC-PAL");
        let response = ui.add(
            egui::TextEdit::singleline(&mut draft.path)
                .id(id.with("path"))
                .desired_width(220.0)
                .hint_text("Palette file"),
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, format!("{prefix}: Export file"))
        });
        let browse = ui.push_button("Browse...");
        browse.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{prefix}: Browse export file"))
        });
        if browse.clicked()
            && let Some(path) = crate::file_dialog::FileDialog::new()
                .add_filter("JASC-PAL palette", &["pal"])
                .set_file_name("custom-colors.pal")
                .save_file()
        {
            draft.path = path.to_string_lossy().into_owned();
            draft.message = None;
        }
        let enabled = !draft.path.trim().is_empty() && !colors().is_empty();
        let accept = ui.add_enabled(enabled, push(egui::Button::new("Export colors")));
        accept.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, format!("{prefix}: Export colors"))
        });
        if accept.clicked() {
            draft.message = Some(export(Path::new(draft.path.trim())));
        }
        let cancel = ui.push_button("Cancel palette export");
        cancel.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{prefix}: Cancel palette export"))
        });
        if cancel.clicked() {
            draft.open = false;
            draft.path.clear();
            draft.message = None;
        }
        match &draft.message {
            Some(Ok(count)) => {
                ui.label(format!("Exported {count} custom colors."));
            }
            Some(Err(error)) => {
                ui.label("Could not export palette.");
                ui.label(error);
            }
            None => {}
        }
    }
    ui.data_mut(|data| data.insert_temp(id, draft));
}
