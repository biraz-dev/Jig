use jig::{
    documents::{read_ods, save_ods},
    model::{State, TaskColor, MAX_NOTE_BYTES, MAX_TASK_LISTS},
};
use serde_json::{json, Value};
use std::collections::HashSet;

fn snapshot(state: &State) -> Value {
    serde_json::to_value(state).unwrap()
}

fn fixture() -> State {
    let mut state = State::default();
    let home = state.add_task_list("Home").unwrap();
    let first = state.add_task("Photograph work").unwrap();
    state
        .set_task_schedule(
            first,
            Some("2026-11-15T09:00:13Z"),
            Some("2026-11-20T18:00:37Z"),
        )
        .unwrap();
    state
        .set_task_details(first, Some("Bring the camera\nKeep every detail\tZ"))
        .unwrap();
    state.set_task_color(first, Some(TaskColor::Rose)).unwrap();
    state.feature_task(first).unwrap();
    state
        .add_task_to_list(home, "Hidden household task")
        .unwrap();
    let done = state.add_task("Order clay").unwrap();
    state
        .set_task_deadline(done, Some("2026-11-19T12:00:00Z"))
        .unwrap();
    state.set_task_color(done, Some(TaskColor::Sage)).unwrap();
    state.toggle_task(done).unwrap();
    state
        .set_deadline(None, "Legacy opening", "2026-11-21T18:00:00Z")
        .unwrap();
    state.add_note("Independent note").unwrap();
    state
}

#[test]
fn saving_a_template_copies_visible_text_in_order_without_changing_live_records() {
    let mut state = fixture();
    let before = snapshot(&state);
    let id = state
        .save_task_list_template(state.default_list_id(), "  Studio opening  ")
        .unwrap();
    let mut expected = before;
    expected["task_list_templates"] = json!([{
        "id": id, "name": "Studio opening", "tasks": [
            { "text": "Photograph work", "details": "Bring the camera\nKeep every detail\tZ", "color": "rose" },
            { "text": "Order clay", "color": "sage" },
            { "text": "Legacy opening" }
        ]
    }]);
    assert_eq!(
        snapshot(&state),
        expected,
        "Saving must not change tasks, dates, completion, notes or the countdown"
    );
    let hidden = state
        .task_lists
        .iter()
        .find(|list| list.name == "Home")
        .unwrap()
        .id;
    let hidden_template = state
        .save_task_list_template(hidden, "Home checklist")
        .unwrap();
    assert_eq!(
        state
            .task_list_templates
            .iter()
            .find(|item| item.id == hidden_template)
            .unwrap()
            .tasks
            .len(),
        1,
        "A nondefault list must not copy standalone deadlines"
    );
    state.validate().unwrap();
}

#[test]
fn instantiation_creates_fresh_unchecked_unscheduled_tasks_and_roundtrips() {
    let mut state = fixture();
    let template = state
        .save_task_list_template(state.default_list_id(), "Studio opening")
        .unwrap();
    let before = snapshot(&state);
    let old_ids: HashSet<_> = state
        .tasks
        .iter()
        .map(|task| task.id)
        .chain(state.deadlines.iter().map(|deadline| deadline.id))
        .chain(state.notes.iter().map(|note| note.id))
        .collect();
    let old_count = state.tasks.len();
    let list = state
        .instantiate_task_list_template(template, "Next opening")
        .unwrap();
    assert_eq!(
        state.tasks[old_count..]
            .iter()
            .map(|task| task.text.as_str())
            .collect::<Vec<_>>(),
        ["Photograph work", "Order clay", "Legacy opening"]
    );
    for (index, task) in state.tasks[old_count..].iter().enumerate() {
        assert!(old_ids.iter().all(|old| task.id > *old));
        assert_eq!(task.list_id, list);
        assert!(!task.complete);
        assert!(task.start.is_none() && task.deadline.is_none());
        assert_eq!(task.color, state.task_list_templates[0].tasks[index].color);
        assert_eq!(
            task.details,
            state.task_list_templates[0].tasks[index].details
        );
    }
    assert_eq!(
        state.tasks[old_count..]
            .iter()
            .map(|task| task.id)
            .collect::<HashSet<_>>()
            .len(),
        3
    );
    let after = snapshot(&state);
    for field in [
        "deadlines",
        "featured",
        "notes",
        "task_list_templates",
        "entries",
        "preferences",
    ] {
        assert_eq!(after[field], before[field], "{field}");
    }
    assert_eq!(
        &after["tasks"].as_array().unwrap()[..old_count],
        before["tasks"].as_array().unwrap()
    );
    for restored in [
        State::from_json(&after.to_string()).unwrap(),
        read_ods(&save_ods(&state).unwrap())
            .unwrap()
            .embedded_state
            .unwrap(),
    ] {
        assert_eq!(snapshot(&restored), after);
    }
    let undo = State::from_json(&before.to_string()).unwrap();
    assert_eq!(
        snapshot(&undo),
        before,
        "An Undo snapshot removes the entire instantiated list together"
    );
}

#[test]
fn template_operations_validate_before_mutation_and_instantiation_rolls_back_partial_work() {
    let mut state = fixture();
    let source = state.default_list_id();
    let template = state.save_task_list_template(source, "ÉTUDES").unwrap();
    let before = snapshot(&state);
    for (list, name) in [
        (999, "Missing"),
        (source, ""),
        (source, "Line\nbreak"),
        (source, "études"),
    ] {
        assert!(state.save_task_list_template(list, name).is_err());
        assert_eq!(snapshot(&state), before);
    }
    assert!(state
        .save_task_list_template(source, &"x".repeat(65))
        .is_err());
    for (id, name) in [
        (999, "New list"),
        (template, ""),
        (template, "tasks"),
        (template, "Line\nbreak"),
    ] {
        assert!(state.instantiate_task_list_template(id, name).is_err());
        assert_eq!(snapshot(&state), before);
    }
    assert!(state.remove_task_list_template(999).is_err());
    assert_eq!(snapshot(&state), before);

    state.notes[0].id = u64::MAX - 1;
    state.validate().unwrap();
    let exhausted = snapshot(&state);
    assert!(state
        .instantiate_task_list_template(template, "Cannot finish")
        .is_err());
    assert_eq!(
        snapshot(&state),
        exhausted,
        "If a later task cannot get an ID, no partial list or first task may remain"
    );
}

#[test]
fn templates_are_independent_snapshots_and_do_not_count_toward_the_five_live_lists() {
    let mut state = fixture();
    let source = state.default_list_id();
    for index in state.task_lists.len()..MAX_TASK_LISTS {
        state.add_task_list(&format!("List {index}")).unwrap();
    }
    let templates: Vec<_> = (0..6)
        .map(|index| {
            state
                .save_task_list_template(source, &format!("Template {index}"))
                .unwrap()
        })
        .collect();
    assert_eq!(state.task_list_templates.len(), 6);
    let capped = snapshot(&state);
    assert!(state
        .instantiate_task_list_template(templates[0], "Sixth live list")
        .is_err());
    assert_eq!(snapshot(&state), capped);
    state
        .edit_task(state.tasks[0].id, "Changed source title")
        .unwrap();
    let home = state
        .task_lists
        .iter()
        .find(|list| list.name == "Home")
        .unwrap()
        .id;
    state.remove_task_list(source, home).unwrap();
    let new_list = state
        .instantiate_task_list_template(templates[0], "Restored checklist")
        .unwrap();
    assert_eq!(
        state
            .tasks
            .iter()
            .find(|task| task.list_id == new_list)
            .unwrap()
            .text,
        "Photograph work"
    );
    let before_remove = snapshot(&state);
    state.remove_task_list_template(templates[0]).unwrap();
    let after_remove = snapshot(&state);
    assert_eq!(after_remove["tasks"], before_remove["tasks"]);
    assert_eq!(after_remove["task_lists"], before_remove["task_lists"]);
    assert_eq!(state.task_list_templates.len(), 5);
}

#[test]
fn legacy_files_and_empty_checklist_templates_remain_portable() {
    let mut state = State::default();
    let old = snapshot(&state);
    assert!(old.get("task_list_templates").is_none());
    assert_eq!(snapshot(&State::from_json(&old.to_string()).unwrap()), old);
    let template = state
        .save_task_list_template(state.default_list_id(), "Empty checklist")
        .unwrap();
    let list = state
        .instantiate_task_list_template(template, "Empty live list")
        .unwrap();
    assert!(state.task_list(list).is_some());
    assert!(state.tasks.is_empty());
    state.remove_task_list_template(template).unwrap();
    assert!(snapshot(&state).get("task_list_templates").is_none());
}

#[test]
fn imports_reject_malformed_templates_without_touching_existing_state() {
    let mut state = fixture();
    let id = state
        .save_task_list_template(state.default_list_id(), "Checklist")
        .unwrap();
    let valid = snapshot(&state);
    for template in [
        json!({"id": 0, "name": "Zero", "tasks": []}),
        json!({"id": 2, "name": " Bad name ", "tasks": []}),
        json!({"id": 2, "name": "x".repeat(65), "tasks": []}),
        json!({"id": 2, "name": "Blank task", "tasks": [{"text": " "}]}),
        json!({"id": 2, "name": "Control", "tasks": [{"text": "Line\nbreak"}]}),
        json!({"id": 2, "name": "Details", "tasks": [{"text": "Task", "details": "\u{0}"}]}),
        json!({"id": 2, "name": "Large", "tasks": [{"text": "Task", "details": "x".repeat(MAX_NOTE_BYTES + 1)}]}),
        json!({"id": 2, "name": "Color", "tasks": [{"text": "Task", "color": "unknown"}]}),
        json!({"id": id, "name": "Duplicate ID", "tasks": []}),
        json!({"id": 2, "name": "CHECKLIST", "tasks": []}),
    ] {
        let mut invalid = valid.clone();
        invalid["task_list_templates"]
            .as_array_mut()
            .unwrap()
            .push(template);
        assert!(State::from_json(&invalid.to_string()).is_err());
        assert_eq!(snapshot(&state), valid);
    }
}
