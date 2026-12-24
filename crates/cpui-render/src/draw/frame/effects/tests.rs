//! Tests of fades, captures, checkerboards and backdrop blurs.

use crate::{Capture, Color, Frame, Rect, Renderer};

fn renderer(width: f32, height: f32) -> Renderer {
    Renderer::offscreen(width, height, 1.0, Color::hex(0x000000)).expect("a font is installed")
}

/// However large or small its squares, a translucent checkerboard draws them as the opaque one
/// does: from a pixel wide to as wide as the area.
#[test]
fn translucent_checker_squares_are_at_least_a_pixel_and_at_most_the_area() {
    let (first, second) = (
        Color::hex(0xff0000).alpha(0.5),
        Color::hex(0x0000ff).alpha(0.5),
    );
    let (area, clip) = (
        Rect::new(-2.0, -2.0, 12.0, 12.0),
        Rect::new(2.0, 2.0, 4.0, 4.0),
    );
    let draw = |paint: &dyn Fn(&mut Frame<'_>)| {
        let mut renderer = renderer(8.0, 8.0);
        renderer.draw(|frame| paint(frame));
        renderer.snapshot().unwrap().pixels.clone()
    };
    let checker =
        |cell: f32| draw(&|f: &mut Frame<'_>| f.checker(area, cell, (first, second), clip));
    let one_square = draw(&|f: &mut Frame<'_>| {
        f.rect_clipped(area, 0.0, second, clip);
        f.rect_clipped(area, 0.0, first, clip);
    });
    assert!(checker(f32::INFINITY) == one_square);
    let pixels = checker(1.0);
    for cell in [0.01, 0.0, -1.0, f32::NAN] {
        assert!(checker(cell) == pixels, "cell {cell}");
    }
}

/// A translucent checkerboard draws only the squares inside the clip, colored by their place in
/// the whole rectangle.
#[test]
fn translucent_checkers_draw_only_the_visible_cells() {
    let (first, second) = (Color::hex(0xff0000), Color::hex(0x0000ff));
    let draw = |rect: Rect| {
        let mut renderer = renderer(8.0, 8.0);
        renderer.draw(|frame| {
            let clip = Rect::new(2.0, 2.0, 4.0, 4.0);
            frame.with_opacity(0.5, |frame| frame.checker(rect, 2.0, (first, second), clip));
        });
        renderer.snapshot().unwrap().pixels.clone()
    };
    // Two squares above and left of the clip: (2, 2) is in row 2, column 2, so `first`.
    let pixels = draw(Rect::new(-2.0, -2.0, 12.0, 12.0));
    let at = |x: usize, y: usize| pixels[y * 8 + x] & 0xff_ffff;
    // `second` covers the rectangle and `first` goes on top, so only `first` squares are red.
    let (red, blue) = (at(2, 2), at(4, 2));
    assert!(red >> 16 > 0, "{red:06x}");
    assert!(blue & 0xff > 0 && blue >> 16 == 0, "{blue:06x}");
    assert_eq!((at(4, 4), at(2, 4)), (red, blue));
    assert_eq!((at(1, 2), at(6, 2), at(2, 6)), (0, 0, 0));
    // A rectangle of about a hundred million squares draws the same, at once.
    let huge = Rect::new(-20_002.0, -20_002.0, 40_012.0, 40_012.0);
    assert_eq!(draw(huge), pixels);
}

#[test]
fn fading_toward_a_backdrop_keeps_overlaps_opaque() {
    let mut renderer = renderer(4.0, 1.0);
    renderer.draw(|frame| {
        frame.with_fade(Color::hex(0xffffff), 0.5, |frame| {
            frame.rect(Rect::new(0.0, 0.0, 2.0, 1.0), Color::hex(0x000000));
            frame.rect(Rect::new(1.0, 0.0, 2.0, 1.0), Color::hex(0x000000));
        });
    });
    let pixels = &renderer.snapshot().unwrap().pixels;
    // Halfway from white to black, overlap included; outside stays black.
    let grey = pixels[0] & 0xff;
    assert!(grey.abs_diff(128) <= 1, "{grey}");
    assert_eq!(pixels[..3], [pixels[0]; 3]);
    assert_eq!(pixels[3] & 0xff_ffff, 0);
}

/// A backdrop blur softens the split under the panel and leaves everything outside it alone.
#[test]
fn backdrop_blur_softens_the_backdrop_only_inside_its_box() {
    let mut renderer = renderer(12.0, 6.0);
    renderer.draw(|frame| {
        frame.rect(Rect::new(0.0, 0.0, 6.0, 6.0), Color::hex(0x000000));
        frame.rect(Rect::new(6.0, 0.0, 6.0, 6.0), Color::hex(0xffffff));
        frame.backdrop_blur(Rect::new(3.0, 0.0, 6.0, 6.0), 0.0, 2.0, frame.bounds());
    });
    let image = renderer.snapshot().unwrap();
    let px = |x: usize, y: usize| image.pixels[y * 12 + x] & 0xff_ffff;
    assert_eq!(px(0, 3), 0x000000, "left of the panel stays black");
    assert_eq!(px(11, 3), 0xffffff, "right of the panel stays white");
    let edge = px(6, 3) & 0xff;
    assert!(edge > 10 && edge < 245, "the split is blurred: {edge}");
    assert_eq!(px(3, 0), px(3, 5), "the blur is uniform down the panel");
}

/// The rounded corners of a blur panel keep the backdrop outside the arcs sharp.
#[test]
fn backdrop_blur_respects_rounded_corners() {
    let mut renderer = renderer(12.0, 12.0);
    let panel = Rect::new(2.0, 2.0, 8.0, 8.0);
    renderer.draw(|frame| {
        frame.rect(frame.bounds(), Color::hex(0x000000));
        frame.rect(Rect::new(5.0, 2.0, 2.0, 8.0), Color::hex(0xffffff));
        frame.backdrop_blur(panel, 5.0, 3.0, frame.bounds());
    });
    let image = renderer.snapshot().unwrap();
    let px = |x: usize, y: usize| image.pixels[y * 12 + x] & 0xff_ffff;
    assert_eq!(px(2, 2), 0x000000, "the corner outside the arc stays sharp");
    assert_ne!(px(6, 6), 0x000000, "the middle of the panel is blurred");
    assert_eq!(px(0, 0), 0x000000, "outside the panel is untouched");
}

/// A blur under a translucent background composites the rounded panel as one layer.
#[test]
fn backdrop_blur_shows_through_a_translucent_background() {
    let mut renderer = renderer(8.0, 6.0);
    renderer.draw(|frame| {
        frame.rect(Rect::new(0.0, 0.0, 4.0, 6.0), Color::hex(0x000000));
        frame.rect(Rect::new(4.0, 0.0, 4.0, 6.0), Color::hex(0xffffff));
        let panel = Rect::new(2.0, 1.0, 4.0, 4.0);
        frame.backdrop_blur(panel, 0.0, 1.0, frame.bounds());
        frame.rounded(panel, 0.0, Color::hex(0xff0000).alpha(0.5));
    });
    let image = renderer.snapshot().unwrap();
    let px = |x: usize, y: usize| image.pixels[y * 8 + x] & 0xff_ffff;
    // Blurred greys under half-transparent red: the red channel stays near 255, green/blue
    // reflect the blurred backdrop rather than a hard black or white.
    let (left, right) = (px(3, 3), px(4, 3));
    assert_ne!(left, right, "the split still shows through the panel");
    assert!(left >> 16 > 100 && right >> 16 > 100);
    assert!((left & 0xff) > 10 && (left & 0xff) < 245, "{left:06x}");
}

#[test]
fn captures_restore_where_they_were_taken() {
    let mut renderer = renderer(6.0, 2.0);
    renderer.draw(|frame| {
        let card = Rect::new(1.0, 0.0, 2.0, 2.0);
        frame.rect(card, Color::hex(0x2040ff));
        let mut saved = Capture::default();
        frame.capture_into(card, &mut saved);
        assert!(saved.covers(card, 1.0));
        frame.rect(frame.bounds(), Color::hex(0x000000));
        frame.restore(&saved, Color::hex(0x000000).alpha(0.0));
    });
    let pixels = &renderer.snapshot().unwrap().pixels;
    let row: Vec<u32> = pixels[..6].iter().map(|p| p & 0xff_ffff).collect();
    assert_eq!(row, [0, 0x2040ff, 0x2040ff, 0, 0, 0]);
}
