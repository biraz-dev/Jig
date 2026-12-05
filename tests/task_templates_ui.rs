//! Exercise the template menu and its draft form through real egui input.
extern crate self as eframe;
pub use egui;
#[allow(dead_code)]
#[path = "../src/task_templates_ui.rs"]
mod task_templates_ui;
#[allow(dead_code)]
#[path = "../src/text_input.rs"]
mod text_input;

use egui::{Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect};
use jig::model::State;
use std::collections::HashMap;
use task_templates_ui::{available_list_name, TaskTemplatesUi, TemplateAction};

struct Harness {
    ctx: Context,
    panel: TaskTemplatesUi,
    state: State,
    labels: HashMap<String, Pos2>,
    time: f64,
}

impl Harness {
    fn new(state: State) -> Self {
        let mut harness = Self {
            ctx: Context::default(),
            panel: TaskTemplatesUi::default(),
            state,
            labels: HashMap::new(),
            time: 0.0,
        };
        harness.frame(vec![]);
        harness.frame(vec![]);
        harness
    }

    fn frame(&mut self, events: Vec<Event>) -> Vec<TemplateAction> {
        self.time += 0.1;
        let mut actions = Vec::new();
        let output = self.ctx.run(
            RawInput {
                focused: true,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(500.0, 700.0))),
                time: Some(self.time),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        if let Some(action) =
                            self.panel
                                .menu(ui, &self.state, self.state.default_list_id())
                        {
                            actions.push(action);
                        }
                    });
                    if let Some(action) = self.panel.show_save_form(ui, &self.state) {
                        actions.push(action);
                    }
                });
            },
        );
        self.labels.clear();
        for shape in output.shapes {
            if let egui::Shape::Text(text) = shape.shape {
                self.labels.insert(
                    text.galley.job.text.clone(),
                    text.pos + text.galley.mesh_bounds.center().to_vec2(),
                );
            }
        }
        actions
    }

    fn click(&mut self, label: &str) -> Vec<TemplateAction> {
        let pos = *self
            .labels
            .get(label)
            .unwrap_or_else(|| panic!("Missing {label:?}; visible labels: {:?}", self.labels));
        let mut actions = self.frame(vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ]);
        actions.extend(self.frame(vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }]));
        actions.extend(self.frame(vec![]));
        actions
    }

    fn press(&mut self, key: Key) -> Vec<TemplateAction> {
        self.frame(
            [true, false]
                .into_iter()
                .map(|pressed| Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                })
                .collect(),
        )
    }

    fn open_save(&mut self) {
        assert!(self.click("+").is_empty());
        assert!(self.click("Save current list as template…").is_empty());
        assert!(self.panel.has_form());
    }

    fn focus(&mut self, label: &str) {
        for _ in 0..16 {
            let pos = self.labels[label];
            if self
                .ctx
                .memory(|memory| memory.focused())
                .and_then(|id| self.ctx.read_response(id))
                .is_some_and(|response| response.rect.contains(pos))
            {
                return;
            }
            assert!(self.press(Key::Tab).is_empty());
        }
        panic!("Could not focus {label}");
    }
}

#[test]
fn save_opens_an_unsaved_form_and_enter_requests_one_snapshot() {
    let mut h = Harness::new(State::default());
    let original = serde_json::to_value(&h.state).unwrap();
    assert!(h.click("+").is_empty());
    h.focus("Save current list as template…");
    assert!(
        h.press(Key::Enter).is_empty(),
        "Opening Enter must not save the new form"
    );
    assert!(h.panel.has_form());
    assert_eq!(
        h.press(Key::Enter),
        [TemplateAction::SaveTemplate {
            list_id: h.state.default_list_id(),
            name: "Tasks".into(),
        }]
    );
    assert!(
        h.panel.has_form(),
        "Only the application confirms a successful save"
    );
    assert_eq!(serde_json::to_value(&h.state).unwrap(), original);
    assert!(h.panel.cancel());
    h.frame(vec![]);
    h.open_save();
    assert!(h.press(Key::Escape).is_empty());
    assert!(!h.panel.has_form());
    assert_eq!(serde_json::to_value(&h.state).unwrap(), original);
}

#[test]
fn duplicate_names_stay_in_the_form_without_overwriting_a_template() {
    let mut state = State::default();
    state
        .save_task_list_template(state.default_list_id(), "Tasks")
        .unwrap();
    let original = serde_json::to_value(&state).unwrap();
    let mut h = Harness::new(state);
    h.open_save();
    // The initial generated name is selected, ready for replacement.
    assert!(h.frame(vec![Event::Text("Tasks".into())]).is_empty());
    assert!(h.press(Key::Enter).is_empty());
    assert!(h.panel.has_form());
    assert_eq!(serde_json::to_value(&h.state).unwrap(), original);
}

#[test]
fn menu_opening_space_does_not_type_into_the_new_template_name() {
    for text_first in [true, false] {
        let mut h = Harness::new(State::default());
        assert!(h.click("+").is_empty());
        h.focus("Save current list as template…");
        let mut events = vec![Event::Key {
            key: Key::Space,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }];
        events.insert(usize::from(!text_first), Event::Text(" ".into()));
        assert!(h.frame(events).is_empty());
        assert!(h.panel.has_form());
        h.frame(vec![]);
        assert_eq!(
            h.press(Key::Enter),
            [TemplateAction::SaveTemplate {
                list_id: h.state.default_list_id(),
                name: "Tasks".into(),
            }]
        );
    }
}

#[test]
fn five_live_lists_disable_creation_but_keep_template_save_and_delete_available() {
    let mut state = State::default();
    let template = state
        .save_task_list_template(state.default_list_id(), "Daily")
        .unwrap();
    for name in ["Studio", "Home", "Show", "Packing"] {
        state.add_task_list(name).unwrap();
    }
    let original = serde_json::to_value(&state).unwrap();
    let mut h = Harness::new(state);
    assert!(h.click("+").is_empty());
    assert!(h.click("New blank list").is_empty());
    if !h.labels.contains_key("Daily") {
        assert!(h.click("+").is_empty());
    }
    assert!(h.click("Daily").is_empty());
    if !h.labels.contains_key("Save current list as template…") {
        assert!(h.click("+").is_empty());
    }
    assert!(h.click("Save current list as template…").is_empty());
    assert!(h.panel.has_form());
    assert_eq!(
        h.press(Key::Enter),
        [TemplateAction::SaveTemplate {
            list_id: h.state.default_list_id(),
            name: "Tasks".into(),
        }]
    );
    h.panel.cancel();
    h.frame(vec![]);
    assert!(h.click("+").is_empty());
    assert_eq!(h.click("×"), [TemplateAction::RemoveTemplate(template)]);
    assert_eq!(serde_json::to_value(&h.state).unwrap(), original);
}

#[test]
fn reused_list_names_skip_case_collisions_and_preserve_the_unicode_limit() {
    let mut state = State::default();
    state.add_task_list("DAILY").unwrap();
    state.add_task_list("daily (2)").unwrap();
    assert_eq!(available_list_name(&state, "Daily"), "Daily (3)");
    let long = "é".repeat(64);
    state.add_task_list(&long).unwrap();
    let next = available_list_name(&state, &long);
    assert_eq!(next.chars().count(), 64);
    assert!(next.ends_with(" (2)"));
    state.add_task_list(&next).unwrap();
    assert_eq!(state.task_lists.len(), 5);
}
