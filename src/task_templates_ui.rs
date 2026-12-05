//! Task-list creation and reusable templates share the existing + control.
use eframe::egui::{self, TextEdit, Ui};
use jig::model::{State, MAX_TASK_LISTS};

#[derive(Debug, PartialEq, Eq)]
pub enum TemplateAction {
    NewList,
    UseTemplate(u64),
    RemoveTemplate(u64),
    SaveTemplate { list_id: u64, name: String },
}

struct SaveForm {
    list_id: u64,
    name: String,
    focus: bool,
}

#[derive(Default)]
pub struct TaskTemplatesUi {
    saving: Option<SaveForm>,
}

impl TaskTemplatesUi {
    pub fn has_form(&self) -> bool {
        self.saving.is_some()
    }

    pub fn cancel(&mut self) -> bool {
        self.saving.take().is_some()
    }

    pub fn menu(&mut self, ui: &mut Ui, state: &State, active_list: u64) -> Option<TemplateAction> {
        let mut action = None;
        ui.scope(|ui| {
            ui.spacing_mut().interact_size = egui::vec2(26.0, 30.0);
            ui.menu_button("+", |ui| {
                ui.set_width((ui.ctx().screen_rect().width() - 32.0).clamp(160.0, 280.0));
                let room = state.task_lists.len() < MAX_TASK_LISTS;
                let full = "Five lists are already open. Remove one to create another.";
                if ui
                    .add_enabled(room, egui::Button::new("New blank list"))
                    .on_disabled_hover_text(full)
                    .clicked()
                {
                    self.cancel();
                    action = Some(TemplateAction::NewList);
                    ui.close_menu();
                }
                if !state.task_list_templates.is_empty() {
                    ui.separator();
                    ui.label("From template");
                    egui::ScrollArea::vertical()
                        .id_salt("task-list-templates")
                        .max_height(240.0)
                        .show(ui, |ui| {
                            for template in &state.task_list_templates {
                                ui.push_id(template.id, |ui| {
                                    ui.horizontal(|ui| {
                                        let width = (ui.available_width() - 32.0).max(60.0);
                                        if ui
                                            .add_enabled_ui(room, |ui| {
                                                ui.add_sized(
                                                    [width, 30.0],
                                                    egui::Button::new(&template.name).truncate(),
                                                )
                                            })
                                            .inner
                                            .on_hover_text(format!(
                                                "{} · {} tasks · New unchecked list without dates",
                                                template.name,
                                                template.tasks.len()
                                            ))
                                            .on_disabled_hover_text(full)
                                            .clicked()
                                        {
                                            self.cancel();
                                            action = Some(TemplateAction::UseTemplate(template.id));
                                            ui.close_menu();
                                        }
                                        if ui
                                            .small_button("×")
                                            .on_hover_text(
                                                "Delete saved template · Undo restores it",
                                            )
                                            .clicked()
                                        {
                                            action =
                                                Some(TemplateAction::RemoveTemplate(template.id));
                                            ui.close_menu();
                                        }
                                    });
                                });
                            }
                        });
                }
                ui.separator();
                if ui
                    .add_enabled(
                        state.task_list(active_list).is_some(),
                        egui::Button::new("Save current list as template…"),
                    )
                    .on_hover_text("Keeps every task, its details, color and order")
                    .clicked()
                {
                    if let Some(list) = state.task_list(active_list) {
                        self.saving = Some(SaveForm {
                            list_id: active_list,
                            name: available_name(
                                &list.name,
                                state
                                    .task_list_templates
                                    .iter()
                                    .map(|template| template.name.as_str()),
                            ),
                            focus: true,
                        });
                        crate::text_input::consume_opening_keys(ui.ctx());
                        ui.ctx().request_repaint();
                    }
                    ui.close_menu();
                }
            })
            .response
            .on_hover_text("New task list · Reusable templates");
        });
        action
    }

    /// Save leaves the form intact until the application confirms success.
    pub fn show_save_form(&mut self, ui: &mut Ui, state: &State) -> Option<TemplateAction> {
        let form = self.saving.as_mut()?;
        if state.task_list(form.list_id).is_none() {
            self.cancel();
            return None;
        }
        let id = egui::Id::new("task-template-name");
        if form.focus {
            crate::text_input::consume_opening_keys(ui.ctx());
        }
        let mut action = None;
        let mut cancel =
            ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        ui.horizontal_wrapped(|ui| {
            ui.label("Template name");
            let name = ui.add(
                TextEdit::singleline(&mut form.name)
                    .id(id)
                    .return_key(None)
                    .char_limit(64)
                    .desired_width((ui.available_width() - 125.0).clamp(100.0, 260.0)),
            );
            if form.focus {
                // Focus after drawing so the menu's activating Space cannot
                // replace the name with its paired browser text event.
                name.request_focus();
                if let Some(mut edit) = TextEdit::load_state(ui.ctx(), id) {
                    edit.cursor
                        .set_char_range(Some(egui::text::CCursorRange::two(
                            egui::text::CCursor::new(0),
                            egui::text::CCursor::new(form.name.chars().count()),
                        )));
                    TextEdit::store_state(ui.ctx(), id, edit);
                }
                form.focus = false;
                ui.ctx().request_repaint();
            }
            let value = form.name.trim();
            let folded = value.to_lowercase();
            let duplicate = state
                .task_list_templates
                .iter()
                .any(|template| template.name.to_lowercase() == folded);
            let valid = !value.is_empty() && !duplicate;
            let enter = name.has_focus()
                && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
            if ui
                .add_enabled(valid, egui::Button::new("Save"))
                .on_disabled_hover_text(if duplicate {
                    "A template with this name already exists."
                } else {
                    "Enter a template name."
                })
                .clicked()
                || valid && enter
            {
                action = Some(TemplateAction::SaveTemplate {
                    list_id: form.list_id,
                    name: value.to_owned(),
                });
            }
            cancel |= ui.button("Cancel").clicked();
        });
        ui.small("Reused tasks start unchecked, without dates.");
        if cancel {
            self.cancel();
            action = None;
        }
        action
    }
}

/// Reusing a template creates a new list rather than renaming an existing one.
pub fn available_list_name(state: &State, base: &str) -> String {
    available_name(base, state.task_lists.iter().map(|list| list.name.as_str()))
}

fn available_name<'a>(name: &str, names: impl Iterator<Item = &'a str>) -> String {
    let used: Vec<_> = names.map(str::to_lowercase).collect();
    if !used.contains(&name.to_lowercase()) {
        return name.to_owned();
    }
    for number in 2_usize.. {
        let suffix = format!(" ({number})");
        let prefix: String = name.chars().take(64 - suffix.len()).collect();
        let candidate = format!("{prefix}{suffix}");
        if !used.contains(&candidate.to_lowercase()) {
            return candidate;
        }
    }
    unreachable!()
}
