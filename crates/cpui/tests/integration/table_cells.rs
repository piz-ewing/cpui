//! Tables without a header and the geometry of their visible cells.

use crate::common::window;

use cpui::accesskit::Role;
use cpui::{App, Rect, TableColumn, Ui};
use cpui_test::Harness;

struct Page {
    header: bool,
    column_gap: Option<f32>,
    probe: Option<(f32, f32)>,
    table_height: f32,
    first_cell: Option<Rect>,
    second_cell: Option<Rect>,
    hit: Option<(usize, usize)>,
}

impl Default for Page {
    fn default() -> Self {
        Self {
            header: true,
            column_gap: None,
            probe: None,
            table_height: 0.0,
            first_cell: None,
            second_cell: None,
            hit: None,
        }
    }
}

impl App for Page {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        let columns = [
            TableColumn::new("Name").w(120),
            TableColumn::new("Value").w(100),
        ];
        let mut table = ui.table(&columns, 3).header(self.header).row_height(20);
        if let Some(gap) = self.column_gap {
            table = table.column_gap(gap);
        }
        let table = table.show(|row, index| {
            row.text(format_args!("Name {index}"));
            row.text(format_args!("Value {index}"));
        });
        self.table_height = table.response().rect().h;
        self.first_cell = ui.table_cell_rect(&table, 0, 0);
        self.second_cell = ui.table_cell_rect(&table, 0, 1);
        self.hit = self.probe.and_then(|at| ui.table_cell_at(&table, at));
    }
}

fn page(header: bool) -> Harness<Page> {
    let mut harness = window(Page {
        header,
        ..Page::default()
    });
    harness.frame();
    harness.frame();
    harness
}

#[test]
fn hiding_the_header_leaves_only_the_rows() {
    let shown = page(true);
    let hidden = page(false);
    assert_eq!(shown.all(Role::Row).len(), 3);
    assert_eq!(hidden.all(Role::Row).len(), 3);
    let header_row = shown.app.table_height - hidden.app.table_height;
    assert!(
        (header_row - 21.0).abs() < 0.5,
        "the header and its separator take one row and a pixel, got {header_row}"
    );
}

#[test]
fn cell_geometry_finds_the_cell_under_a_point() {
    for header in [true, false] {
        let mut harness = page(header);
        let first = harness.app.first_cell.expect("a visible cell has a rectangle");
        let second = harness.app.second_cell.expect("a visible cell has a rectangle");
        let row = harness.all(Role::Row)[0].rect();
        assert!(
            (first.y - row.y).abs() < 0.5 && (first.h - row.h).abs() < 0.5,
            "the cell fills its row"
        );
        harness.app.probe = Some((second.x + second.w / 2.0, second.y + second.h / 2.0));
        harness.frame();
        assert_eq!(harness.app.hit, Some((0, 1)));
        harness.app.probe = Some((first.x + first.w / 2.0, first.y + first.h / 2.0));
        harness.frame();
        assert_eq!(harness.app.hit, Some((0, 0)));
        harness.app.probe = Some((second.x - 2.0, second.y + second.h / 2.0));
        harness.frame();
        assert_eq!(harness.app.hit, None);
        harness.app.probe = Some((first.x + first.w / 2.0, row.y - 2.0));
        harness.frame();
        assert_eq!(harness.app.hit, None);
    }
}

#[test]
fn columns_can_touch_when_the_gap_is_zero() {
    let mut harness = window(Page {
        column_gap: Some(0.0),
        ..Page::default()
    });
    harness.frame();
    harness.frame();
    let first = harness.app.first_cell.expect("a visible cell has a rectangle");
    let second = harness.app.second_cell.expect("a visible cell has a rectangle");
    assert!(
        (second.x - (first.x + first.w)).abs() < 0.5,
        "zero gap leaves no space between cells"
    );
}
