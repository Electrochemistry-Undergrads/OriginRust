//! JASC-PAL and Adobe ACT import for preference wells; the existing bounded parser owns file validation.
use super::*;
use crate::buttons::{PushButton as _, push};

fn import(path: &Path) -> Result<usize, String> {
    let incoming = crate::dialogs::cond_format::load_palette_file(path)?.colors;
    STORE.with(|store| {
        let mut store = store.borrow_mut();
        let mut colors = store.colors.clone();
        for color in incoming {
            if !colors.contains(&color) {
                colors.push(color);
            }
        }
        if colors.len() > MAX_COLORS {
            return Err("This palette would exceed the 64 custom colors limit.".into());
        }
        let count = colors.len() - store.colors.len();
        if count != 0 {
            store.colors = colors;
            persist(&mut store);
        }
        Ok(count)
    })
}

#[derive(Clone, Default)]
struct Draft {
    open: bool,
    path: String,
    message: Option<String>,
}

pub(super) fn show(ui: &mut egui::Ui, prefix: &str) {
    let id = ui.make_persistent_id(("custom_palette_import", prefix));
    let mut draft = ui.data_mut(|data| data.get_temp::<Draft>(id)).unwrap_or_default();
    let response = ui.push_button("Import JASC-PAL...");
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{prefix}: Import JASC-PAL..."))
    });
    let jasc_clicked = response.clicked();
    let response = ui.push_button("Import Adobe ACT...");
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{prefix}: Import Adobe ACT..."))
    });
    let act_clicked = response.clicked();
    let response = ui.push_button("Import Microsoft PAL...");
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{prefix}: Import Microsoft PAL..."))
    });
    if jasc_clicked || act_clicked || response.clicked() {
        draft.open = !draft.open;
        draft.message = None;
    }
    if draft.open {
        ui.label("Add palette colors to Custom");
        let response =
            ui.add(egui::TextEdit::singleline(&mut draft.path).desired_width(220.0).hint_text("Palette file"));
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, format!("{prefix}: Palette file"))
        });
        let browse = ui.push_button("Browse...");
        browse.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{prefix}: Browse palette"))
        });
        if browse.clicked()
            && let Some(path) = crate::file_dialog::FileDialog::new()
                .add_filter("JASC-PAL, Microsoft PAL or Adobe ACT", &["pal", "act"])
                .pick_file()
        {
            draft.path = path.to_string_lossy().into_owned();
            draft.message = None;
        }
        let enabled = !draft.path.trim().is_empty();
        let accept = ui.add_enabled(enabled, push(egui::Button::new("Import colors")));
        accept.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, format!("{prefix}: Import colors"))
        });
        if accept.clicked() {
            draft.message = Some(match import(Path::new(draft.path.trim())) {
                Ok(0) => "These colors are already in Custom.".into(),
                Ok(count) => format!("Added {count} custom colors."),
                Err(message) => message,
            });
        }
        let cancel = ui.push_button("Cancel palette import");
        cancel.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{prefix}: Cancel palette import"))
        });
        if cancel.clicked() {
            draft.open = false;
            draft.path.clear();
            draft.message = None;
        }
        if let Some(message) = &draft.message {
            ui.label(message);
        }
    }
    ui.data_mut(|data| data.insert_temp(id, draft));
}
