//! The window: a toolbar, the grid, and the add/edit/delete dialogs.

use crate::db::{self, DbError, Record};
use eframe::egui::{self, Color32, RichText};
use egui_extras::{Column, TableBuilder};

/// The dialog that is currently open, if any.
enum Dialog {
    None,
    /// Add when `id` is `None`, edit when it is `Some`.
    Form {
        id: Option<String>,
        crc: String,
        frexitip: String,
        error: Option<String>,
    },
    ConfirmDelete(Record),
}

/// What the user clicked this frame. It is handled after drawing, because the
/// database calls need to change `self` while drawing is still borrowing it.
enum Action {
    Refresh,
    Open(Dialog),
    Save,
    Delete(String),
}

pub struct App {
    records: Vec<Record>,
    filter: String,
    dialog: Dialog,
    /// `Ok` is shown as normal text in the status bar, `Err` in red.
    status: Result<String, String>,
}

impl App {
    pub fn new() -> Self {
        let mut app = Self {
            records: Vec::new(),
            filter: String::new(),
            dialog: Dialog::None,
            status: Ok(String::new()),
        };
        app.reload("Data loaded.");
        app
    }

    /// Reads the table again and shows `message` if that worked.
    fn reload(&mut self, message: &str) {
        match db::connect().and_then(|conn| db::fetch_all(&conn)) {
            Ok(records) => {
                self.records = records;
                self.status = Ok(message.to_string());
            }
            Err(e) => self.status = Err(format!("Could not load data: {e}")),
        }
    }

    fn handle(&mut self, action: Action) {
        match action {
            Action::Refresh => self.reload("Data refreshed."),
            Action::Open(dialog) => self.dialog = dialog,
            Action::Save => self.save(),
            Action::Delete(id) => {
                self.dialog = Dialog::None;
                match db::connect().and_then(|conn| db::delete(&conn, &id)) {
                    Ok(()) => self.reload("Record deleted."),
                    Err(e) => self.status = Err(format!("Could not delete: {e}")),
                }
            }
        }
    }

    fn save(&mut self) {
        let Dialog::Form { id, crc, frexitip, error } = &mut self.dialog else {
            return;
        };
        match save_form(id.as_deref(), crc.trim(), frexitip.trim()) {
            Ok(message) => {
                self.dialog = Dialog::None;
                self.reload(message);
            }
            // Keep the dialog open so that nothing the user typed is lost.
            Err(message) => *error = Some(message),
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui, action: &mut Option<Action>) {
        ui.horizontal(|ui| {
            if ui.button("Add record").clicked() {
                *action = Some(Action::Open(Dialog::Form {
                    id: None,
                    crc: String::new(),
                    frexitip: String::new(),
                    error: None,
                }));
            }
            if ui.button("Refresh").clicked() {
                *action = Some(Action::Refresh);
            }
            ui.separator();
            ui.label("Filter:");
            ui.add(egui::TextEdit::singleline(&mut self.filter).desired_width(220.0));
        });
    }

    fn grid(&self, ui: &mut egui::Ui, action: &mut Option<Action>) {
        let filter = self.filter.trim().to_lowercase();
        let rows: Vec<&Record> = self
            .records
            .iter()
            .filter(|r| {
                [&r.id, &r.crc, &r.frexitip]
                    .iter()
                    .any(|value| value.to_lowercase().contains(&filter))
            })
            .collect();

        TableBuilder::new(ui)
            .striped(true)
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
            .column(Column::initial(300.0).at_least(120.0).resizable(true).clip(true))
            .column(Column::initial(170.0).at_least(80.0).resizable(true).clip(true))
            .column(Column::remainder().at_least(80.0).clip(true))
            .column(Column::exact(120.0))
            .header(26.0, |mut header| {
                for title in ["Id", "Crc", "FREXITIP", "Actions"] {
                    header.col(|ui| {
                        ui.strong(title);
                    });
                }
            })
            .body(|body| {
                // Only the visible rows are drawn, so large tables stay fast.
                body.rows(28.0, rows.len(), |mut row| {
                    let record = rows[row.index()];
                    row.col(|ui| {
                        ui.monospace(&record.id);
                    });
                    row.col(|ui| {
                        ui.label(&record.crc);
                    });
                    row.col(|ui| {
                        ui.label(&record.frexitip);
                    });
                    row.col(|ui| {
                        if ui.button("Edit").clicked() {
                            *action = Some(Action::Open(Dialog::Form {
                                id: Some(record.id.clone()),
                                crc: record.crc.clone(),
                                frexitip: record.frexitip.clone(),
                                error: None,
                            }));
                        }
                        if ui.button("Delete").clicked() {
                            *action = Some(Action::Open(Dialog::ConfirmDelete(record.clone())));
                        }
                    });
                });
            });

        if rows.is_empty() && self.status.is_ok() {
            ui.add_space(24.0);
            ui.vertical_centered(|ui| {
                ui.weak(if self.records.is_empty() {
                    "The table is empty. Use \"Add record\" to create the first row."
                } else {
                    "No records match the filter."
                });
            });
        }
    }

    fn status_bar(&self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("{} record(s)", self.records.len()));
            ui.separator();
            match &self.status {
                Ok(message) => ui.label(message),
                Err(message) => ui.colored_label(ui.visuals().error_fg_color, message),
            };
        });
    }

    fn show_dialog(&mut self, ctx: &egui::Context, action: &mut Option<Action>) {
        match &mut self.dialog {
            Dialog::None => {}
            Dialog::Form { id, crc, frexitip, error } => {
                let modal = egui::Modal::new(egui::Id::new("form")).show(ctx, |ui| {
                    ui.set_width(320.0);
                    ui.heading(if id.is_some() { "Edit record" } else { "Add record" });
                    ui.add_space(8.0);
                    egui::Grid::new("fields").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                        ui.label("Crc");
                        ui.text_edit_singleline(crc);
                        ui.end_row();
                        ui.label("FREXITIP");
                        ui.text_edit_singleline(frexitip);
                        ui.end_row();
                    });
                    if let Some(error) = error {
                        ui.colored_label(ui.visuals().error_fg_color, error.as_str());
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                        let save = ui.button("Save");
                        let cancel = ui.button("Cancel");
                        if cancel.clicked() {
                            *action = Some(Action::Open(Dialog::None));
                        } else if save.clicked() || enter {
                            *action = Some(Action::Save);
                        }
                    });
                });
                // Escape closes the form; a stray click outside must not lose input.
                if modal.should_close() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                    *action = Some(Action::Open(Dialog::None));
                }
            }
            Dialog::ConfirmDelete(record) => {
                let modal = egui::Modal::new(egui::Id::new("confirm_delete")).show(ctx, |ui| {
                    ui.set_width(340.0);
                    ui.heading("Delete this record?");
                    ui.add_space(8.0);
                    ui.label(format!("Crc: {}", record.crc));
                    ui.label(format!("FREXITIP: {}", record.frexitip));
                    ui.label("This cannot be undone.");
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let delete = egui::Button::new(RichText::new("Delete").color(Color32::WHITE))
                            .fill(Color32::from_rgb(176, 42, 42));
                        if ui.add(delete).clicked() {
                            *action = Some(Action::Delete(record.id.clone()));
                        }
                        if ui.button("Cancel").clicked() {
                            *action = Some(Action::Open(Dialog::None));
                        }
                    });
                });
                if modal.should_close() && action.is_none() {
                    *action = Some(Action::Open(Dialog::None));
                }
            }
        }
    }
}

/// Validates the form and writes it to the database.
fn save_form(id: Option<&str>, crc: &str, frexitip: &str) -> Result<&'static str, String> {
    db::validate("Crc", crc)?;
    db::validate("FREXITIP", frexitip)?;

    let write = || -> Result<&'static str, DbError> {
        let conn = db::connect()?;
        match id {
            None => {
                db::insert(&conn, crc, frexitip)?;
                Ok("Record added.")
            }
            Some(id) => {
                let record = Record {
                    id: id.to_string(),
                    crc: crc.to_string(),
                    frexitip: frexitip.to_string(),
                };
                db::update(&conn, &record)?;
                Ok("Record updated.")
            }
        }
    };
    write().map_err(|e| format!("Could not save: {e}"))
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let mut action = None;

        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            ui.add_space(6.0);
            self.toolbar(ui, &mut action);
            ui.add_space(6.0);
        });
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.add_space(4.0);
            self.status_bar(ui);
            ui.add_space(4.0);
        });
        egui::CentralPanel::default().show(ctx, |ui| self.grid(ui, &mut action));
        self.show_dialog(ctx, &mut action);

        if let Some(action) = action {
            self.handle(action);
            ctx.request_repaint();
        }
    }
}
