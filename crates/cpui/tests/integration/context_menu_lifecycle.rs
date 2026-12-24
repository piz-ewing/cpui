//! Context menu open state, single-menu lifetime and dismissal when the window loses focus.

use crate::common::window;

use cpui::accesskit::Role;
use cpui::{App, Id, Ui};
use cpui_test::Harness;

#[derive(Default)]
struct Page {
    open: bool,
    target: Option<Id>,
    first: Option<Id>,
    second: Option<Id>,
    close: bool,
}

impl App for Page {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        let (first, second) = ui.column().gap(150.0).children(|ui| {
            (
                ui.button("First").response(),
                ui.button("Second").response(),
            )
        });
        self.first = Some(first.id());
        self.second = Some(second.id());
        if self.close {
            ui.close_context_menu();
        }
        ui.context_menu(&first).children(|ui| {
            ui.menu_item("First action");
        });
        ui.context_menu(&second).children(|ui| {
            ui.menu_item("Second action");
        });
        self.open = ui.context_menu_open();
        self.target = ui.context_menu_target();
    }
}

fn page() -> Harness<Page> {
    let mut harness = window(Page::default());
    harness.frame();
    harness.frame();
    harness
}

#[test]
fn open_state_and_target_follow_the_menu() {
    let mut harness = page();
    assert!(!harness.app.open);
    harness.secondary_click_at(harness.get(Role::Button, "First").center());
    assert!(harness.app.open);
    assert_eq!(harness.app.target, harness.app.first);
    harness.ctx.input.secondary = false;
    harness.frame();
    assert!(harness.app.open);
    assert_eq!(harness.app.target, harness.app.first);
}

#[test]
fn opening_another_context_menu_replaces_the_first() {
    let mut harness = page();
    harness.secondary_click_at(harness.get(Role::Button, "First").center());
    assert_eq!(harness.app.target, harness.app.first);
    let second = harness.get(Role::Button, "Second").center();
    harness.secondary_click_at(second);
    assert_eq!(harness.app.target, harness.app.second);
    harness.ctx.input.secondary = false;
    harness.frame();
    assert!(harness.app.open);
    assert_eq!(harness.app.target, harness.app.second);
}

#[test]
fn closing_programmatically_and_losing_focus_close_the_menu() {
    let mut harness = page();
    harness.secondary_click_at(harness.get(Role::Button, "First").center());
    assert!(harness.app.open);
    harness.app.close = true;
    harness.frame();
    assert!(!harness.app.open);
    assert_eq!(harness.app.target, None);
    harness.app.close = false;
    harness.frame();
    assert!(!harness.app.open);

    harness.secondary_click_at(harness.get(Role::Button, "First").center());
    assert!(harness.app.open);
    harness.ctx.set_window_focused(false);
    harness.frame();
    assert!(!harness.app.open);
    assert_eq!(harness.app.target, None);
    harness.ctx.set_window_focused(true);
    harness.frame();
    assert!(!harness.app.open);
}
