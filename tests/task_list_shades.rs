//! A tab move must keep each list recognizable in the combined view.
extern crate self as eframe;
pub use egui;
#[allow(dead_code)]
#[path = "../src/web_theme.rs"]
mod web_theme;

use jig::{
    app_settings::{AppSettings, Theme},
    model::TaskList,
};

#[test]
fn combined_list_shades_follow_identity_across_tab_reordering() {
    for theme in [Theme::Ember, Theme::Paper, Theme::TokyoNight] {
        let ctx = egui::Context::default();
        web_theme::apply(
            &ctx,
            &AppSettings {
                theme,
                ..AppSettings::default()
            },
            None,
        );
        let mut lists: Vec<_> = [2, 9, 18, 42, 99]
            .into_iter()
            .map(|id| TaskList {
                id,
                name: format!("List {id}"),
            })
            .collect();
        let original: Vec<_> = lists
            .iter()
            .map(|list| {
                (
                    list.id,
                    web_theme::task_list_fill_for_id(&ctx, &lists, list.id),
                )
            })
            .collect();
        lists.rotate_left(2);
        lists.swap(0, 4);
        for (id, shade) in original {
            assert_eq!(
                web_theme::task_list_fill_for_id(&ctx, &lists, id),
                shade,
                "{theme:?}: list {id} changed shade after its tab moved"
            );
        }
    }
}
