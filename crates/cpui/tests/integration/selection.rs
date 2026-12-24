//! Selecting and copying labels, and double-click word selection in inputs.

use crate::common::window;
use cpui::{App, CursorIcon, Key, Rect, Style, Ui};
use cpui_test::Harness;

struct Page {
    name: String,
    input: Rect,
}

impl App for Page {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        ui.container(Style::column().p(20).gap(10).w(360)).children(|ui| {
            ui.text("hello world 你好").selectable();
            ui.text("不可选中的文字");
            self.input = ui.text_input(&mut self.name).response().rect();
        });
    }
}

fn page() -> Harness<Page> {
    window(Page {
        name: "alpha beta".into(),
        input: Rect::new(0.0, 0.0, 0.0, 0.0),
    })
}

fn press(harness: &mut Harness<Page>, at: (f32, f32)) {
    harness.press_at(at);
}

fn copied(harness: &mut Harness<Page>) -> Option<String> {
    harness.key(Key::Copy).clipboard
}

#[test]
fn dragging_across_a_selectable_label_selects_its_text() {
    let mut harness = page();
    press(&mut harness, (20.0, 28.0));
    harness.move_to((370.0, 28.0));
    harness.release();
    assert_eq!(copied(&mut harness).as_deref(), Some("hello world 你好"));
    press(&mut harness, (200.0, 250.0));
    harness.release();
    assert_eq!(copied(&mut harness), None);
}

#[test]
fn tracked_labels_wrap_and_copy_from_the_visible_line() {
    use cpui::{Align, Font};
    use cpui_test::Role;

    const TEXT: &str = "AA AA";
    const SPACING: f32 = 14.0;
    #[derive(Default)]
    struct Label {
        spacing: f32,
        clamp: Option<u32>,
        first_edge: f32,
    }
    impl App for Label {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            let font = Font::ui(18.0);
            let fonts = ui.font_system();
            let pair = fonts.measure(font, "AA") + SPACING;
            let ellipsis = fonts.measure(font, "…");
            let width = if self.clamp.is_some() {
                (pair + ellipsis).ceil() + 2.0
            } else {
                // Both words would fit if the gap between the break units were dropped.
                fonts.measure(font, TEXT) + 3.5 * SPACING
            };
            self.first_edge = (width - ellipsis) / 2.0;
            let label = ui
                .text(TEXT)
                .text_size(18)
                .letter_spacing(self.spacing)
                .line_height(24)
                .text_align(Align::Center)
                .w(width)
                .selectable();
            if let Some(lines) = self.clamp {
                label.line_clamp(lines);
            }
        }
    }

    let mut harness = window(Label::default());
    let rect = |h: &Harness<Label>| h.get(Role::Label, TEXT).rect();
    assert_eq!(rect(&harness).h, 24.0);
    harness.app.spacing = SPACING;
    harness.frame();
    assert_eq!(rect(&harness).h, 48.0, "spacing wraps the second word");
    harness.app.clamp = Some(1);
    harness.frame();
    let r = rect(&harness);
    assert_eq!(r.h, 24.0);
    // Begin at the first caret boundary and drag past the visible end, over the ellipsis.
    harness.press_at((r.x + harness.app.first_edge, r.y + 12.0));
    harness.move_to((r.right() - 1.0, r.y + 12.0));
    harness.release();
    assert_eq!(harness.key(Key::Copy).clipboard.as_deref(), Some("A"));
}
#[test]
fn double_click_selects_a_word_and_triple_click_everything() {
    let mut harness = page();
    for _ in 0..2 {
        press(&mut harness, (30.0, 28.0));
        harness.release();
    }
    assert_eq!(copied(&mut harness).as_deref(), Some("hello"));
    press(&mut harness, (30.0, 28.0));
    harness.release();
    assert_eq!(copied(&mut harness).as_deref(), Some("hello world 你好"));
}

#[test]
fn plain_labels_are_not_selectable() {
    let mut harness = page();
    press(&mut harness, (20.0, 55.0));
    harness.move_to((200.0, 55.0));
    harness.release();
    assert_eq!(copied(&mut harness), None);
}

#[test]
fn double_click_in_a_text_input_keeps_the_whole_word() {
    let mut harness = page();
    let at = (
        harness.app.input.x + 16.0,
        harness.app.input.y + harness.app.input.h / 2.0,
    );
    for _ in 0..2 {
        press(&mut harness, at);
        harness.release();
    }
    assert_eq!(copied(&mut harness).as_deref(), Some("alpha"));
}

#[test]
fn dragging_from_blank_space_selects_a_rich_text_area() {
    struct Note;
    impl App for Note {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            ui.column().w(300.0).h(140.0).p(10.0).selectable_text().children(|ui| {
                ui.rich_text::<()>(|t| {
                    t.text("first line\n");
                    t.text("second line");
                })
                .w_fill()
                .selectable();
            });
        }
    }
    let mut harness = window(Note);
    let moved = harness.move_to((280.0, 120.0));
    assert_eq!(moved.cursor, CursorIcon::Text);
    harness.press_at((280.0, 120.0));
    harness.move_to((5.0, 5.0));
    harness.release();
    assert_eq!(
        harness.key(Key::Copy).clipboard.as_deref(),
        Some("first line\nsecond line")
    );
}

#[test]
fn custom_context_menu_copies_selected_text_and_selects_all() {
    use cpui_test::Role;

    #[derive(Default)]
    struct MenuPage {
        rect: Rect,
        chosen: Option<String>,
        selection: Option<String>,
        open: bool,
    }

    impl App for MenuPage {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            let response = ui
                .column()
                .w(300.0)
                .h(140.0)
                .p(10.0)
                .selectable_text()
                .children(|ui| {
                    ui.rich_text::<()>(|t| {
                        t.text("hello world");
                    })
                    .w_fill()
                    .selectable()
                    .response()
                });
            self.rect = response.rect();
            let action = ui.context_menu(&response).children(|ui| {
                let select_all = ui.menu_item("Select all").clicked();
                let copy = ui.menu_item("Copy").clicked();
                if select_all {
                    Some("select_all")
                } else if copy {
                    Some("copy")
                } else {
                    None
                }
            });
            if let Some(action) = action {
                match action {
                    Some("select_all") => ui.select_all_text(&response),
                    Some("copy") => {
                        let text = ui.selected_text(&response);
                        if let Some(text) = text.clone() {
                            ui.copy_text(text);
                        }
                        self.chosen = text;
                    }
                    _ => {}
                }
            }
            self.selection = ui.selected_text(&response);
            self.open = ui.context_menu_open();
        }
    }

    let mut harness = window(MenuPage::default());
    harness.frame();
    let r = harness.app.rect;
    let y = r.y + r.h / 2.0;
    harness.press_at((r.x, y));
    harness.move_to((r.x + 50.0, y));
    harness.release();
    harness.frame();
    let selected = harness.app.selection.clone().expect("partial selection");
    assert!(selected.starts_with("hello"), "selected {selected:?}");
    assert!(selected.len() < "hello world".len());

    harness.secondary_click_at((r.x + 2.0, y));
    harness.frame();
    assert!(harness.app.open);
    harness.click_at(harness.get(Role::MenuItem, "Copy").center());
    harness.frame();
    assert_eq!(harness.app.chosen.as_deref(), Some(selected.as_str()));

    harness.secondary_click_at((r.x + 2.0, y));
    harness.frame();
    harness.click_at(harness.get(Role::MenuItem, "Select all").center());
    harness.frame();
    harness.frame();
    assert_eq!(harness.app.selection.as_deref(), Some("hello world"));
}
