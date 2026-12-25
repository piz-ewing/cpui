//! Tables without a header and the geometry of their visible cells.

use crate::common::window;

use cpui::accesskit::Role;
use cpui::{App, Color, Rect, TableColumn, Ui};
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

struct Styled;

impl App for Styled {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        let columns = [
            TableColumn::new("Name").w(100).sortable(),
            TableColumn::new("Value").w(100),
            TableColumn::new("Extra").w(80),
        ];
        let mut selected = Some(1);
        ui.table(&columns, 3)
            .row_height(20)
            .header_bg(Color::hex(0x7a0010))
            .header_text_color(Color::hex(0xffe0a0))
            .header_divider(Color::hex(0x00ff00))
            .selected(&mut selected)
            .selected_bg(Color::hex(0x0000ff))
            .selected_text_color(Color::hex(0xffff00))
            .show(|row, i| {
                row.text(format_args!("Name {i}"));
                row.text(format_args!("Value {i}"));
                row.text("Extra");
            });
    }
}

/// Pixels of `rect` close to `color`, allowing for text antialiasing.
fn color_count(harness: &Harness<Styled>, rect: Rect, color: u32) -> usize {
    let image = harness.snapshot();
    let near = |p: u32, shift: u32| ((p >> shift) & 0xff).abs_diff((color >> shift) & 0xff) < 60;
    let mut count = 0;
    for y in rect.y.max(0.0) as u32..rect.bottom().min(image.height as f32) as u32 {
        for x in rect.x.max(0.0) as u32..rect.right().min(image.width as f32) as u32 {
            let p = image.pixels[(y * image.width + x) as usize];
            count += usize::from(near(p, 16) && near(p, 8) && near(p, 0));
        }
    }
    count
}

#[test]
fn table_header_and_selected_row_take_their_colors() {
    let harness = window(Styled);
    let image = harness.snapshot();
    let px = |x: usize, y: usize| image.pixels[y * image.width as usize + x] & 0x00ff_ffff;
    assert_eq!(px(200, 10), 0x7a0010, "the header background");
    let header = Rect::new(0.0, 0.0, 400.0, 21.0);
    assert!(
        color_count(&harness, header, 0xffe0a0) > 8,
        "the header titles use the header text color"
    );
    let dividers = (0..260).filter(|&x| px(x, 10) == 0x00ff00).count();
    assert!(
        dividers >= 2,
        "the lines between header cells use the divider color"
    );
    let underline = (18..25).any(|y| px(200, y) == 0x00ff00);
    assert!(
        underline,
        "the line below the header uses the divider color"
    );
    assert_eq!(px(200, 52), 0x0000ff, "the selected row background");
    let selected = Rect::new(0.0, 42.0, 100.0, 20.0);
    assert!(
        color_count(&harness, selected, 0xffff00) > 8,
        "the selected row text uses its text color"
    );
}
