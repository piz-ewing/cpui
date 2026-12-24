//! Frosted panels: backdrop blur follows changes beneath them.

use cpui::{App, Color, Context, Offscreen, Style, Theme, Ui};

struct Scene {
    warm: bool,
}

impl App for Scene {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        let (left, right) = if self.warm {
            (Color::hex(0x000000), Color::hex(0xffffff))
        } else {
            (Color::hex(0xff0000), Color::hex(0x0000ff))
        };
        ui.stack().w_fill().h_fill().children(|ui| {
            ui.row().w_fill().h_fill().children(|ui| {
                ui.container(Style::column().w(40).h_fill().bg(left)).children(|_| {});
                ui.container(Style::column().w_fill().h_fill().bg(right)).children(|_| {});
            });
            ui.container(
                Style::column()
                    .absolute()
                    .left(20)
                    .top(20)
                    .w(40)
                    .h(40)
                    .rounded(8)
                    .bg(Color::hex(0xffffff).alpha(0.25))
                    .backdrop_blur(4),
            )
            .children(|_| {});
        });
    }
}

fn pixel(target: &Offscreen, x: usize, y: usize) -> u32 {
    let image = target.snapshot();
    image.pixels[y * image.width as usize + x]
}

#[test]
fn a_frosted_panel_reblurs_when_the_backdrop_changes() {
    let mut target = Offscreen::new(160.0, 120.0, 1.0).unwrap().with_buffers(3);
    let mut ctx = Context::new(Theme::light());
    let mut app = Scene { warm: true };
    ctx.frame(&mut target, &mut app);
    // Under the panel's middle, across the split: the blur mixes black and white.
    let before = pixel(&target, 40, 40);
    assert!(
        (before >> 8) & 0xff > 20 && (before >> 16) & 0xff > 20,
        "the panel shows a blurred grey: {before:08x}"
    );
    // Outside the panel the split stays sharp.
    assert_eq!(pixel(&target, 40, 8) & 0x00ff_ffff, 0xff_ffff);

    app.warm = false;
    ctx.frame(&mut target, &mut app);
    let after = pixel(&target, 40, 40);
    assert_ne!(before, after, "the blurred backdrop was redrawn");
    // Red and blue blur across the split, with no green left from the old grey.
    let (r, g, b) = ((after >> 16) & 0xff, (after >> 8) & 0xff, after & 0xff);
    assert!(
        r > 40 && b > 40 && g < 180,
        "red and blue blur: {after:08x}"
    );
    assert_eq!(pixel(&target, 40, 8) & 0x00ff_ffff, 0x00_00ff);
}

struct Wash;

impl App for Wash {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        ui.stack().w_fill().h_fill().children(|ui| {
            ui.row().w_fill().h_fill().children(|ui| {
                ui.container(Style::column().w(40).h_fill().bg(Color::hex(0xff0000).alpha(0.5)))
                    .children(|_| {});
                ui.container(Style::column().w_fill().h_fill().bg(Color::hex(0x0000ff).alpha(0.5)))
                    .children(|_| {});
            });
            ui.container(
                Style::column()
                    .absolute()
                    .left(20)
                    .top(20)
                    .w(40)
                    .h(40)
                    .rounded(8)
                    .backdrop_blur(4),
            )
            .children(|_| {});
        });
    }
}

#[test]
fn backdrop_blur_keeps_alpha_on_a_transparent_frame() {
    let mut target = Offscreen::new_transparent(160.0, 120.0, 1.0).unwrap().with_buffers(3);
    let mut ctx = Context::new(Theme::light());
    ctx.frame(&mut target, &mut Wash);
    let px = pixel(&target, 40, 40);
    let alpha = px >> 24;
    assert!(
        alpha > 90 && alpha < 180,
        "the blurred halves keep their half alpha: {px:08x}"
    );
    assert!(
        (px >> 16) & 0xff > 20 && px & 0xff > 20,
        "both halves blur into the panel: {px:08x}"
    );
}
