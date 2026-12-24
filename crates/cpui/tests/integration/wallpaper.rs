//! Window background images.

use std::sync::Arc;

use cpui::{App, Color, Ui, Wallpaper, WallpaperFit};
use cpui_test::Harness;

use crate::common::sized;

struct Page {
    wallpaper: bool,
}

impl App for Page {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        if self.wallpaper {
            let rgba = [255, 0, 0, 255, 0, 0, 255, 255];
            let image = Wallpaper::new(2, 1, &rgba, 0.5, WallpaperFit::Stretch).unwrap();
            ui.set_wallpaper(Some(Arc::new(image)));
        } else {
            ui.set_wallpaper(None);
        }
        let surface = Color::hex(0x404040);
        ui.column().w_fill().h_fill().bg(surface).children(|_| {});
    }
}

fn page(wallpaper: bool) -> Harness<Page> {
    let mut harness = sized(Page { wallpaper }, 64.0, 32.0);
    harness.frame();
    harness.frame();
    harness
}

#[test]
fn wallpaper_shows_through_plain_surfaces_and_can_be_removed() {
    let harness = page(true);
    let image = harness.snapshot();
    let at = |x: usize, y: usize| image.pixels[y * image.width as usize + x] & 0x00ff_ffff;
    assert_eq!(at(4, 16), 0x9f2020);
    assert_eq!(at(60, 16), 0x20209f);

    let mut harness = harness;
    harness.app.wallpaper = false;
    harness.frame();
    let image = harness.snapshot();
    assert_eq!(
        image.pixels[16 * image.width as usize + 4] & 0x00ff_ffff,
        0x404040
    );
}
