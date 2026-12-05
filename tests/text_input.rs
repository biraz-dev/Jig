//! Native widget regressions for the production input adapter, without a window.
extern crate self as eframe;
pub use egui;
#[path = "../src/text_input.rs"]
mod text_input;

use egui::{Context, Event, Id, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, TextEdit};

fn input(events: Vec<Event>) -> RawInput {
    RawInput {
        focused: true,
        screen_rect: Some(Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(480.0, 240.0),
        )),
        events,
        ..Default::default()
    }
}

fn key(key: Key, modifiers: Modifiers) -> Vec<Event> {
    [true, false]
        .into_iter()
        .map(|pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        })
        .collect()
}

fn click(position: Pos2) -> Vec<Event> {
    [true, false]
        .into_iter()
        .map(|pressed| Event::PointerButton {
            pos: position,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        })
        .collect()
}

#[test]
fn save_click_finishes_before_a_queued_outside_click_without_text_focus() {
    let ctx = Context::default();
    let mut ordered = text_input::OrderedInput::default();
    let mut targets = [Pos2::ZERO; 2];
    let mut save_id = Id::NULL;
    let mut actions = Vec::new();
    let mut frame = |events, time| {
        let mut raw = input(events);
        raw.time = Some(time);
        ordered.process(&ctx, &mut raw, true, false, &[]);
        let _ = ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let save = ui.button("Save");
                    let outside = ui.button("Another tool");
                    targets = [save.rect.center(), outside.rect.center()];
                    save_id = save.id;
                    if save.clicked() {
                        actions.push("save");
                    }
                    if outside.clicked() {
                        actions.push("outside");
                    }
                });
            });
        });
        (targets, save_id)
    };
    let (targets, save) = frame(vec![], 0.0);
    ctx.memory_mut(|memory| memory.request_focus(save));
    frame(vec![Event::PointerMoved(targets[0])], 0.01);
    let mut events = click(targets[0]);
    events.push(Event::PointerMoved(targets[1]));
    events.extend(click(targets[1]));
    frame(events, 0.02);
    frame(vec![], 0.03);
    frame(vec![], 0.04); // Prime the outside pointer, then deliver its press.
    assert_eq!(actions, ["save", "outside"]);
    assert!(!ordered.has_pending());
}

#[test]
fn protected_double_clicks_still_register_and_ordinary_click_batches_are_unchanged() {
    let ctx = Context::default();
    let mut ordered = text_input::OrderedInput::default();
    let mut target = Pos2::ZERO;
    let mut double_clicked = false;
    let mut frame = |events, time| {
        let mut raw = input(events);
        raw.time = Some(time);
        ordered.process(&ctx, &mut raw, true, false, &[]);
        let _ = ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let response = ui.button("Reset");
                target = response.rect.center();
                double_clicked |= response.double_clicked();
            });
        });
        target
    };
    let target = frame(vec![], 0.0);
    frame(vec![Event::PointerMoved(target)], 0.01);
    let events = [click(target), click(target)].concat();
    frame(events.clone(), 0.02);
    frame(vec![], 0.03);
    assert!(
        double_clicked,
        "Splitting clicks must preserve double-click timing"
    );
    assert!(!ordered.has_pending());

    let mut ordinary = input(events.clone());
    ordered.process(&ctx, &mut ordinary, false, false, &[]);
    assert_eq!(
        ordinary.events, events,
        "Unprotected widgets keep their existing batching"
    );
    assert!(!ordered.has_pending());
}

#[test]
fn queued_text_and_paste_reach_the_editor_before_forward_or_reverse_tab() {
    for reverse in [false, true] {
        for text in [Event::Text("12".into()), Event::Paste("12".into())] {
            let ctx = Context::default();
            let mut ordered = text_input::OrderedInput::default();
            let mut draft = String::new();
            let mut applied = None;
            let mut saw_edit = false;
            let field = Id::new("number-input");
            let mut frame = |events| {
                let mut raw = input(events);
                ordered.process(&ctx, &mut raw, true, false, &[]);
                let _ = ctx.run(raw, |ctx| {
                    saw_edit |= text_input::has_edit_events(ctx);
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let before = ui.button("Apply before").clicked();
                        ui.add(TextEdit::singleline(&mut draft).id(field).return_key(None));
                        if ui.button("Apply after").clicked() || before {
                            applied = Some(draft.clone());
                        }
                    });
                });
            };
            frame(vec![]);
            ctx.memory_mut(|memory| memory.request_focus(field));
            frame(vec![]);
            let mut events = vec![text];
            events.extend(key(
                Key::Tab,
                Modifiers {
                    shift: reverse,
                    ..Modifiers::NONE
                },
            ));
            frame(events);
            frame(vec![]); // Process the deferred focus change.
            frame(key(Key::Space, Modifiers::NONE));
            assert_eq!(draft, "12", "reverse Tab: {reverse}");
            assert_eq!(applied.as_deref(), Some("12"));
            assert!(saw_edit);
            assert!(!ordered.has_pending());
        }
    }
}

fn open_editor(
    ctx: &Context,
    events: Vec<Event>,
    open: &mut bool,
    text: &mut String,
    focus_button: bool,
) {
    let _ = ctx.run(input(events), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let button = ui.button("Open date");
            if focus_button {
                button.request_focus();
            }
            if button.clicked() {
                *open = true;
                text_input::consume_opening_keys(ctx);
                ui.memory_mut(|memory| memory.request_focus(Id::new("date-input")));
            }
            if *open {
                ui.add(
                    TextEdit::singleline(text)
                        .id(Id::new("date-input"))
                        .return_key(None),
                );
            }
        });
    });
}

#[test]
fn space_opens_the_real_button_without_typing_into_its_new_editor() {
    for text_first in [false, true] {
        let ctx = Context::default();
        let mut open = false;
        let mut text = String::new();
        open_editor(&ctx, vec![], &mut open, &mut text, true);
        let mut activation = key(Key::Space, Modifiers::NONE);
        activation.insert(usize::from(!text_first), Event::Text(" ".into()));
        open_editor(&ctx, activation, &mut open, &mut text, false);
        assert!(open);
        assert_eq!(text, "");

        open_editor(
            &ctx,
            vec![Event::Text("2030-01-17".into())],
            &mut open,
            &mut text,
            false,
        );
        let mut ordinary = key(Key::Space, Modifiers::NONE);
        ordinary.insert(1, Event::Text(" ".into()));
        ordinary.push(Event::Text("09:30".into()));
        open_editor(&ctx, ordinary, &mut open, &mut text, false);
        assert_eq!(
            text, "2030-01-17 09:30",
            "Later date separators remain ordinary input"
        );
    }
}

#[test]
fn opening_guard_removes_one_paired_space_without_discarding_other_edits() {
    let ctx = Context::default();
    let mut events = vec![Event::Text(" ".into())];
    events.extend(key(Key::Space, Modifiers::NONE).into_iter().take(1));
    events.extend([
        Event::Text(" ".into()),
        Event::Text("09:30".into()),
        Event::Paste("pasted".into()),
        Event::Ime(egui::ImeEvent::Commit("composed".into())),
    ]);
    let _ = ctx.run(input(events), |ctx| {
        text_input::consume_opening_keys(ctx);
        ctx.input(|input| {
            assert_eq!(input.events.len(), 4);
            assert!(matches!(&input.events[0], Event::Text(text) if text == " "));
            assert!(matches!(&input.events[1], Event::Text(text) if text == "09:30"));
            assert!(matches!(&input.events[2], Event::Paste(text) if text == "pasted"));
            assert!(matches!(&input.events[3], Event::Ime(egui::ImeEvent::Commit(text)) if text == "composed"));
        });
    });
}

struct Handoff {
    ctx: Context,
    ordered: text_input::OrderedInput,
    guard: text_input::ClickGuard,
    opened: bool,
    converted: bool,
    original: String,
    draft: String,
}

impl Handoff {
    fn new() -> Self {
        Self {
            ctx: Context::default(),
            ordered: text_input::OrderedInput::default(),
            guard: text_input::ClickGuard::default(),
            opened: false,
            converted: false,
            original: String::new(),
            draft: String::new(),
        }
    }

    fn target() -> Pos2 {
        egui::pos2(80.0, 50.0)
    }

    fn frame(&mut self, events: Vec<Event>, time: f64) {
        let mut raw = input(events);
        raw.time = Some(time);
        self.ordered.process(&self.ctx, &mut raw, true, false, &[]);
        self.guard.filter(&self.ctx, &mut raw);
        let _ = self.ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let control = Rect::from_center_size(Self::target(), egui::vec2(100.0, 24.0));
                let field = Rect::from_min_size(egui::pos2(10.0, 90.0), egui::vec2(200.0, 24.0));
                if self.opened {
                    self.converted |= ui.put(control, egui::Button::new("To Note")).clicked();
                    ui.put(
                        field,
                        TextEdit::singleline(&mut self.draft).id(Id::new("new-task-name")),
                    );
                } else {
                    ui.put(
                        field,
                        TextEdit::singleline(&mut self.original).id(Id::new("old-task-name")),
                    );
                    if ui.put(control, egui::Button::new("Task B")).clicked() {
                        // Closing A and opening B reflows To Note onto this
                        // same point on the next paint.
                        self.opened = true;
                        self.guard.arm(ctx);
                        ctx.memory_mut(|memory| memory.request_focus(Id::new("new-task-name")));
                    }
                }
            });
        });
    }
}

#[test]
fn handoff_continuation_never_reaches_the_new_to_note_button() {
    for coalesced in [false, true] {
        let mut app = Handoff::new();
        app.frame(vec![], 0.0);
        app.ctx
            .memory_mut(|memory| memory.request_focus(Id::new("old-task-name")));
        app.frame(vec![Event::PointerMoved(Handoff::target())], 0.01);
        if coalesced {
            let events = [
                vec![Event::Text("z".into())],
                click(Handoff::target()),
                click(Handoff::target()),
                vec![Event::Text("keep typing".into())],
            ]
            .concat();
            app.frame(events, 0.02);
            app.frame(vec![], 0.03); // First deferred click opens B.
            app.frame(vec![], 0.04); // Guard filters the restored second click.
            assert_eq!(app.original, "z");
            assert_eq!(app.draft, "keep typing");
        } else {
            app.frame(click(Handoff::target()), 0.02);
            app.frame(click(Handoff::target()), 0.10);
            app.frame(vec![Event::Text("keep typing".into())], 0.11);
            assert_eq!(app.draft, "keep typing");
        }
        assert!(app.opened);
        assert!(!app.converted, "coalesced: {coalesced}");
        assert!(!app.ordered.has_pending());

        // Only the continuation was consumed: a later intentional click works.
        app.frame(click(Handoff::target()), 0.5);
        assert!(app.converted);
    }
}

fn armed_guard() -> (Context, text_input::ClickGuard) {
    let ctx = Context::default();
    let mut raw = input(click(Handoff::target()));
    raw.time = Some(1.0);
    let mut guard = text_input::ClickGuard::default();
    let _ = ctx.run(raw, |ctx| guard.arm(ctx));
    (ctx, guard)
}

#[test]
fn continuation_guard_keeps_split_releases_and_all_other_input() {
    let (ctx, mut guard) = armed_guard();
    let continuation = click(Handoff::target());
    let edits = vec![
        Event::Text("name".into()),
        Event::Paste(" pasted".into()),
        key(Key::ArrowLeft, Modifiers::NONE).remove(0),
    ];
    let mut press = input([vec![continuation[0].clone()], edits.clone()].concat());
    press.time = Some(1.08);
    guard.filter(&ctx, &mut press);
    assert_eq!(press.events, edits);

    let mut release = input(vec![continuation[1].clone()]);
    release.time = Some(1.8); // Never leak a release when its press was removed.
    guard.filter(&ctx, &mut release);
    assert!(release.events.is_empty());

    let mut next = input(continuation.clone());
    next.time = Some(1.81);
    guard.filter(&ctx, &mut next);
    assert_eq!(next.events, continuation);
}

#[test]
fn unrelated_delayed_and_cleared_clicks_are_unchanged() {
    for case in ["elsewhere", "late", "clear"] {
        let (ctx, mut guard) = armed_guard();
        let mut events = click(Handoff::target());
        let mut time = 1.08;
        match case {
            "elsewhere" => events = click(Handoff::target() + egui::vec2(20.0, 0.0)),
            "late" => time = 1.5,
            "clear" => guard.clear(),
            _ => unreachable!(),
        }
        let mut raw = input(events.clone());
        raw.time = Some(time);
        guard.filter(&ctx, &mut raw);
        assert_eq!(raw.events, events, "{case}");

        let mut returning = input(click(Handoff::target()));
        returning.time = Some(time + 0.01);
        guard.filter(&ctx, &mut returning);
        assert_eq!(returning.events, click(Handoff::target()), "{case}");
    }
}

fn touch(id: u64, phase: egui::TouchPhase, position: Pos2) -> Event {
    Event::Touch {
        device_id: egui::TouchDeviceId(7),
        id: egui::TouchId(id),
        phase,
        pos: position,
        force: None,
    }
}

#[test]
fn touch_continuation_removes_its_whole_sequence_and_preserves_other_touches() {
    for coalesced in [false, true] {
        let ctx = Context::default();
        let mut guard = text_input::ClickGuard::default();
        let point = Handoff::target();
        let mut first = input(vec![
            click(point)[0].clone(),
            touch(1, egui::TouchPhase::Start, point),
            click(point)[1].clone(),
            Event::PointerGone,
            touch(1, egui::TouchPhase::End, point),
        ]);
        first.time = Some(1.0);
        let _ = ctx.run(first, |ctx| guard.arm(ctx));

        let pointer = click(point);
        let start = vec![pointer[0].clone(), touch(2, egui::TouchPhase::Start, point)];
        let other = touch(3, egui::TouchPhase::Start, point + egui::vec2(20.0, 0.0));
        let finish = vec![
            touch(2, egui::TouchPhase::Move, point),
            pointer[1].clone(),
            Event::PointerGone,
            touch(2, egui::TouchPhase::End, point),
            Event::Text("still editing".into()),
            other.clone(),
        ];
        if !coalesced {
            let mut raw = input(start.clone());
            raw.time = Some(1.08);
            guard.filter(&ctx, &mut raw);
            assert!(raw.events.is_empty());
            let _ = ctx.run(raw, |_| {});
        }
        let mut raw = input(if coalesced {
            [start, finish].concat()
        } else {
            finish
        });
        raw.time = Some(1.09);
        guard.filter(&ctx, &mut raw);
        assert_eq!(
            raw.events,
            [
                Event::PointerGone,
                Event::Text("still editing".into()),
                other,
            ]
        );
        let _ = ctx.run(raw, |ctx| {
            ctx.input(|input| {
                assert!(!input.pointer.primary_down());
                assert!(input.any_touches());
            });
        });
        let _ = ctx.run(input(vec![touch(3, egui::TouchPhase::End, point)]), |ctx| {
            assert!(!ctx.input(|input| input.any_touches()));
        });
    }
}

#[test]
fn focus_loss_clears_the_continuation_guard() {
    let (ctx, mut guard) = armed_guard();
    let mut blur = input(vec![]);
    blur.focused = false;
    blur.time = Some(1.04);
    guard.filter(&ctx, &mut blur);
    let events = click(Handoff::target());
    let mut raw = input(events.clone());
    raw.time = Some(1.08);
    guard.filter(&ctx, &mut raw);
    assert_eq!(raw.events, events);
}
