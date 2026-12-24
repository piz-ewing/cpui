//! Taking files dropped from another program on widgets, with visible hit testing and claims.

use std::path::PathBuf;

use crate::common::window;

use cpui::{App, Rect, Style, Ui};
use cpui_test::Harness;

type Injection = (Vec<PathBuf>, Option<(f32, f32)>);

#[derive(Default)]
struct Page {
    zone_a: Rect,
    zone_b: Rect,
    hovered_a: bool,
    hovered_b: bool,
    pointer: Option<(f32, f32)>,
    taken_a: Vec<PathBuf>,
    taken_b: Vec<PathBuf>,
    unclaimed: usize,
    unclaimed_hover: bool,
    inject: Option<Injection>,
}

impl App for Page {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        let injected = self.inject.take();
        let had_inject = injected.is_some();
        if let Some((paths, at)) = injected {
            ui.push_file_drops(paths, at);
        }
        let (a, b) = ui.column().gap(120.0).children(|ui| {
            (
                ui.button("A").outline().response(),
                ui.button("B").outline().response(),
            )
        });
        self.zone_a = a.rect();
        self.zone_b = b.rect();
        {
            let mut target = ui.file_drop_target(&a);
            self.hovered_a = target.hovered();
            self.pointer = target.pointer();
            if let Some(drop) = target.drop() {
                self.taken_a.extend(drop.paths);
            }
        }
        {
            let mut target = ui.file_drop_target(&b);
            self.hovered_b = target.hovered();
            if let Some(drop) = target.drop() {
                self.taken_b.extend(drop.paths);
            }
        }
        if had_inject {
            self.unclaimed = ui.unclaimed_file_drops().len();
        }
        self.unclaimed_hover = ui.unclaimed_file_hover();
    }
}

fn page() -> Harness<Page> {
    let mut harness = window(Page::default());
    harness.frame();
    harness.frame();
    harness
}

fn center(rect: Rect) -> (f32, f32) {
    (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0)
}

#[test]
fn hover_marks_only_the_target_under_the_files() {
    let mut harness = page();
    let a = center(harness.app.zone_a);
    let b = center(harness.app.zone_b);

    harness.ctx.input.file_hover = true;
    harness.ctx.input.file_hover_at = Some(a);
    harness.frame();
    assert!(harness.app.hovered_a && !harness.app.hovered_b);
    assert_eq!(harness.app.pointer, Some(a));
    assert!(!harness.app.unclaimed_hover);

    harness.ctx.input.file_hover_at = Some(b);
    harness.frame();
    assert!(!harness.app.hovered_a && harness.app.hovered_b);

    harness.ctx.input.file_hover_at = Some((350.0, 250.0));
    harness.frame();
    assert!(!harness.app.hovered_a && !harness.app.hovered_b);
    assert!(
        harness.app.unclaimed_hover,
        "outside every target is unclaimed"
    );
}

#[test]
fn a_drop_is_taken_once_and_left_for_others_when_outside() {
    let mut harness = page();
    let a = center(harness.app.zone_a);
    let b = center(harness.app.zone_b);

    harness.app.inject = Some((vec![PathBuf::from("/tmp/a.txt")], Some(a)));
    harness.frame();
    assert_eq!(harness.app.taken_a, [PathBuf::from("/tmp/a.txt")]);
    assert!(harness.app.taken_b.is_empty());
    assert_eq!(harness.app.unclaimed, 0);

    let both = vec![PathBuf::from("/tmp/b.txt"), PathBuf::from("/tmp/c.txt")];
    harness.app.inject = Some((both.clone(), Some(b)));
    harness.frame();
    assert_eq!(harness.app.taken_b, both);
    assert_eq!(harness.app.unclaimed, 0);
    assert_eq!(harness.app.taken_a.len(), 1);

    harness.app.inject = Some((vec![PathBuf::from("/tmp/d.txt")], Some((350.0, 250.0))));
    harness.frame();
    assert_eq!(harness.app.unclaimed, 1);
    assert_eq!(harness.app.taken_a.len(), 1);
    assert_eq!(harness.app.taken_b.len(), 2);

    // Without a reported drop point the pointer decides, as on platforms without one.
    harness.ctx.input.pointer = Some(a);
    harness.app.inject = Some((vec![PathBuf::from("/tmp/e.txt")], None));
    harness.frame();
    assert_eq!(
        harness.app.taken_a,
        [PathBuf::from("/tmp/a.txt"), PathBuf::from("/tmp/e.txt")]
    );
}

#[derive(Default)]
struct Clipped {
    full: Rect,
    hovered: bool,
    taken: usize,
    unclaimed: usize,
    inject: Option<Option<(f32, f32)>>,
}

impl App for Clipped {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        let injected = self.inject.take();
        let had_inject = injected.is_some();
        if let Some(at) = injected {
            ui.push_file_drops(vec![PathBuf::from("/tmp/hidden.txt")], at);
        }
        ui.scroll().h(60).w_fill().children(|ui| {
            ui.column().w_fill().children(|ui| {
                ui.container(Style::row().w_fill().h(120.0));
                let button = ui.button("Hidden").outline().response();
                self.full = button.rect();
                let mut target = ui.file_drop_target(&button);
                self.hovered = target.hovered();
                if target.drop().is_some() {
                    self.taken += 1;
                }
            });
        });
        if had_inject {
            self.unclaimed = ui.unclaimed_file_drops().len();
        }
    }
}

#[test]
fn a_clipped_target_takes_and_hovers_nothing() {
    let mut harness = window(Clipped::default());
    harness.frame();
    harness.frame();
    let hidden = center(harness.app.full);
    harness.ctx.input.file_hover = true;
    harness.ctx.input.file_hover_at = Some(hidden);
    harness.frame();
    assert!(!harness.app.hovered, "the row is outside the scroll clip");
    harness.app.inject = Some(Some(hidden));
    harness.frame();
    assert_eq!(harness.app.taken, 0);
    assert_eq!(harness.app.unclaimed, 1);
}
