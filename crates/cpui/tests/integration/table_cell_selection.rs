//! Selecting cells in a table by clicking, modifiers and dragging.

use std::collections::BTreeSet;

use crate::common::window;

use cpui::{App, Rect, TableColumn, Ui};
use cpui_test::Harness;

#[derive(Default)]
struct Page {
    picked: BTreeSet<(usize, usize)>,
    cells: [[Option<Rect>; 3]; 3],
    changed: u32,
}

impl App for Page {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        let columns = [
            TableColumn::new("A").w(80),
            TableColumn::new("B").w(80),
            TableColumn::new("C").w(80),
        ];
        let table = ui.table(&columns, 3).row_height(20).cell_selection(&mut self.picked).show(
            |row, index| {
                for column in 0..3 {
                    row.text(format_args!("{index},{column}"));
                }
            },
        );
        self.changed += u32::from(table.changed());
        for (row, cells) in self.cells.iter_mut().enumerate() {
            for (column, cell) in cells.iter_mut().enumerate() {
                *cell = ui.table_cell_rect(&table, row, column);
            }
        }
    }
}

fn page() -> Harness<Page> {
    let mut harness = window(Page::default());
    harness.frame();
    harness.frame();
    harness
}

fn center(harness: &Harness<Page>, row: usize, column: usize) -> (f32, f32) {
    let rect = harness.app.cells[row][column].expect("cell laid out");
    (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0)
}

fn picked(harness: &Harness<Page>) -> Vec<(usize, usize)> {
    harness.app.picked.iter().copied().collect()
}

#[test]
fn clicking_selects_one_cell_and_modifiers_toggle_or_extend() {
    let mut harness = page();
    harness.click_at(center(&harness, 0, 0));
    assert_eq!(picked(&harness), [(0, 0)]);

    harness.hold_command(true);
    harness.click_at(center(&harness, 2, 2));
    harness.hold_command(false);
    assert_eq!(picked(&harness), [(0, 0), (2, 2)]);

    harness.hold_command(true);
    harness.click_at(center(&harness, 0, 0));
    harness.hold_command(false);
    assert_eq!(picked(&harness), [(2, 2)]);

    harness.click_at(center(&harness, 1, 1));
    harness.hold_shift(true);
    harness.click_at(center(&harness, 2, 2));
    harness.hold_shift(false);
    assert_eq!(
        picked(&harness),
        [(1, 1), (1, 2), (2, 1), (2, 2)],
        "Shift extends a rectangle from the last plain click"
    );
    assert!(harness.app.changed > 0);
}

#[test]
fn dragging_selects_a_rectangle() {
    let mut harness = page();
    let from = center(&harness, 2, 2);
    let to = center(&harness, 0, 0);
    harness.press_at(from);
    assert_eq!(picked(&harness), [(2, 2)]);
    harness.move_to(center(&harness, 1, 1));
    assert_eq!(
        picked(&harness),
        [(1, 1), (1, 2), (2, 1), (2, 2)],
        "the rectangle follows the pointer"
    );
    harness.move_to(to);
    harness.release_at(to);
    assert_eq!(
        picked(&harness),
        [
            (0, 0),
            (0, 1),
            (0, 2),
            (1, 0),
            (1, 1),
            (1, 2),
            (2, 0),
            (2, 1),
            (2, 2),
        ]
    );
}

#[test]
fn a_secondary_click_keeps_a_selection_it_lands_on() {
    let mut harness = page();
    harness.click_at(center(&harness, 0, 0));
    harness.hold_shift(true);
    harness.click_at(center(&harness, 1, 1));
    harness.hold_shift(false);
    harness.secondary_click_at(center(&harness, 0, 1));
    assert_eq!(picked(&harness), [(0, 0), (0, 1), (1, 0), (1, 1)]);
    harness.secondary_click_at(center(&harness, 2, 2));
    assert_eq!(picked(&harness), [(2, 2)]);
}
