//! Menu bar.

use crate::common::{highlight, row_span, sized};
use cpui::accesskit::Role;
use cpui::{App, Color, Key, Ui};
use cpui_test::{Harness, Setup};

#[derive(Default)]
struct Editor {
    open: Vec<&'static str>,
    chosen: Option<&'static str>,
}

impl App for Editor {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        self.open.clear();
        ui.menu_bar().children(|ui| {
            for (menu, items) in [
                ("File", ["New", "Open"]),
                ("Edit", ["Undo", "Redo"]),
                ("Help", ["About", "Docs"]),
            ] {
                let shown = ui.menu(menu).children(|ui| {
                    for item in items {
                        if ui.menu_item(item).clicked() {
                            self.chosen = Some(item);
                        }
                    }
                });
                if shown.is_some() {
                    self.open.push(menu);
                }
            }
        });
        ui.column().p(20).children(|ui| {
            ui.text("Document");
        });
    }
}

fn editor() -> Harness<Editor> {
    sized(Editor::default(), 500.0, 300.0)
}

#[test]
fn clicking_a_title_opens_its_menu_and_choosing_closes_it() {
    let mut harness = editor();
    assert!(harness.app.open.is_empty());
    harness.click(Role::MenuItem, "File");
    assert_eq!(harness.app.open, ["File"]);
    assert_eq!(
        harness.get(Role::MenuItem, "File").node.is_expanded(),
        Some(true)
    );
    assert!(!harness.all(Role::MenuBar).is_empty());
    harness.click(Role::MenuItem, "Open");
    assert_eq!(harness.app.chosen, Some("Open"));
    harness.frame();
    assert!(
        harness.app.open.is_empty(),
        "closes after an item is chosen"
    );
}

#[test]
fn hovering_another_title_switches_only_while_a_menu_is_open() {
    let mut harness = editor();
    harness.hover(Role::MenuItem, "Edit");
    harness.frame();
    assert!(
        harness.app.open.is_empty(),
        "hover opens nothing while no menu is open"
    );
    harness.click(Role::MenuItem, "File");
    harness.hover(Role::MenuItem, "Edit");
    harness.frame();
    assert_eq!(harness.app.open, ["Edit"]);
    harness.hover(Role::MenuItem, "Help");
    harness.frame();
    assert_eq!(harness.app.open, ["Help"]);
    harness.click(Role::MenuItem, "Help");
    assert!(harness.app.open.is_empty());
}

#[test]
fn clicking_another_title_directly_opens_it() {
    let mut harness = editor();
    harness.click(Role::MenuItem, "File");
    // A click without prior hover (touch, fast click) switches menus.
    let at = harness.get(Role::MenuItem, "Help").center();
    harness.click_at(at);
    assert_eq!(harness.app.open, ["Help"]);
}

#[test]
fn left_and_right_move_between_menus_and_wrap() {
    let mut harness = editor();
    harness.click(Role::MenuItem, "File");
    harness.key(Key::Right);
    assert_eq!(harness.app.open, ["Edit"]);
    harness.key(Key::Left);
    harness.key(Key::Left);
    assert_eq!(
        harness.app.open,
        ["Help"],
        "left from the first wraps to the last"
    );
}

#[test]
fn escape_or_a_press_outside_closes_the_menu() {
    let mut harness = editor();
    harness.click(Role::MenuItem, "Edit");
    harness.key(Key::Escape);
    assert!(harness.app.open.is_empty());
    harness.click(Role::MenuItem, "Edit");
    harness.click_at((250.0, 250.0));
    assert!(harness.app.open.is_empty());
}

#[test]
fn the_keyboard_opens_a_menu_and_chooses_an_item() {
    let mut harness = editor();
    harness.key(Key::Tab);
    harness.key(Key::Down);
    assert_eq!(harness.app.open, ["File"]);
    harness.key(Key::Down);
    harness.key(Key::Enter);
    assert_eq!(harness.app.chosen, Some("Open"));
}

/// Menus whose titles are in `off` are disabled.
struct Partly {
    off: &'static [&'static str],
    open: Vec<&'static str>,
}

impl App for Partly {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        self.open.clear();
        ui.menu_bar().children(|ui| {
            for menu in ["File", "Edit", "View", "Help"] {
                let off = self.off.contains(&menu);
                let shown = ui.row().disabled(off).children(|ui| {
                    ui.menu(menu).children(|ui| {
                        ui.menu_item("Item");
                    })
                });
                if shown.is_some() {
                    self.open.push(menu);
                }
            }
        });
    }
}

#[test]
fn left_and_right_skip_disabled_menus() {
    let partly = Partly {
        off: &["Edit", "View"],
        open: Vec::new(),
    };
    let mut harness = sized(partly, 500.0, 300.0);
    harness.click(Role::MenuItem, "File");
    harness.key(Key::Right);
    assert_eq!(harness.app.open, ["Help"]);
    harness.key(Key::Left);
    assert_eq!(harness.app.open, ["File"]);
    harness.key(Key::Left);
    assert_eq!(harness.app.open, ["Help"], "wrapping skips them too");

    harness.app.off = &["Edit", "View", "Help"];
    harness.click(Role::MenuItem, "File");
    harness.key(Key::Right);
    assert_eq!(
        harness.app.open,
        ["File"],
        "with no other enabled menu it stays"
    );
    harness.key(Key::Left);
    assert_eq!(harness.app.open, ["File"]);
}

#[test]
fn switching_menus_snaps_the_highlight_to_the_new_one() {
    let mut harness = Harness::with(Setup::new().size(500, 300).motion(true), Editor::default());
    harness.click(Role::MenuItem, "File");
    harness.settle();
    harness.key(Key::Down);
    let new = harness.get(Role::MenuItem, "New").rect();
    let file = harness.only(Role::Menu).rect();
    let x = new.x + 5.0;
    assert_eq!(highlight(&harness, x, file.y, file.bottom()), row_span(new));
    harness.key(Key::Right);
    harness.settle();
    harness.key(Key::Down);
    let undo = harness.get(Role::MenuItem, "Undo").rect();
    let edit = harness.only(Role::Menu).rect();
    assert_eq!(
        highlight(&harness, undo.x + 5.0, edit.y, edit.bottom()),
        row_span(undo),
        "the highlight starts on the new menu's first item at once"
    );
}

/// Pixels of `rect` close to `color`, allowing for text antialiasing.
fn color_count(harness: &Harness<impl App>, rect: cpui::Rect, color: u32) -> usize {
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

#[derive(Default)]
struct Colored;

impl App for Colored {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        ui.menu_bar()
            .bg(Color::hex(0x7a0010))
            .text_color(Color::hex(0xffe0a0))
            .hover_bg(Color::hex(0x0040ff))
            .border(Color::hex(0x00ff00))
            .children(|ui| {
                ui.menu("File").children(|ui| {
                    ui.menu_item("Open");
                });
            });
    }
}

#[test]
fn a_menu_bar_takes_its_background_text_hover_and_border_colors() {
    let mut harness = sized(Colored, 300.0, 120.0);
    let image = harness.snapshot();
    let px = |image: &cpui::Snapshot, x: usize, y: usize| {
        image.pixels[y * image.width as usize + x] & 0x00ff_ffff
    };
    assert_eq!(px(image, 250, 10), 0x7a0010, "the bar background");
    let file = harness.get(Role::MenuItem, "File").rect();
    assert!(
        color_count(&harness, file, 0xffe0a0) > 8,
        "menu titles use the text color"
    );
    let border = (20..45).find(|&y| px(image, 250, y) == 0x00ff00);
    assert!(
        border.is_some(),
        "the line below the bar uses the border color"
    );

    harness.hover(Role::MenuItem, "File");
    harness.frame();
    let image = harness.snapshot();
    let y = (file.y + file.h / 2.0) as usize;
    let x = (file.right() - 4.0) as usize;
    assert_eq!(
        px(image, x, y),
        0x0040ff,
        "hovering a title uses the hover color"
    );
}
