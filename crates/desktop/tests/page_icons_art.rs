//! The pages' icons (`assets/ui/icons.svg`) in the bounded SVG subset
//! both shells draw: a cell each for play, stop and the eye; then, for a
//! stage's results' marks, the knockout's skull, climbed back's
//! arrow down and up again, every shock dodged's shield with a bolt cut
//! out of it and never in trouble's heart: solid shapes, told apart by
//! their outlines at a dozen pixels.
#[test]
fn the_page_icons_have_a_cell_each() {
    let text = include_str!("../../../assets/ui/icons.svg");
    assert_eq!(ddi_noteskin::svg::check(text).unwrap(), (448, 64));
    let rgba = ddi_noteskin::raster::rasterize(text, 448, 64).unwrap();
    let alpha = |x: usize, y: usize| rgba[(y * 448 + x) * 4 + 3];
    let inked = |cell: usize| {
        (0..64)
            .flat_map(|y| (cell * 64..(cell + 1) * 64).map(move |x| (x, y)))
            .filter(|&(x, y)| alpha(x, y) > 128)
            .count()
    };
    // Each cell drawn, and kept inside it.
    for cell in 0..7 {
        assert!(inked(cell) > 400, "cell {cell}: {}", inked(cell));
        for y in 0..64 {
            assert!(alpha(cell * 64, y) < 16 && alpha(cell * 64 + 63, y) < 16);
        }
    }
    // The play triangle points right: more of it left of its middle.
    let half = |from: usize| {
        (0..64)
            .flat_map(|y| (from..from + 18).map(move |x| (x, y)))
            .filter(|&(x, y)| alpha(x, y) > 128)
            .count()
    };
    assert!(half(18) > half(36));
    // The eye: its pupil filled, a ring of nothing around it, its lids.
    assert!(alpha(128 + 32, 32) > 200);
    assert!(alpha(128 + 32, 32 - 13) < 64);
    assert!(alpha(128 + 32, 13) > 128);
    // The marks': the skull filled, open at its eyes.
    let mark = |k: usize, x: usize, y: usize| alpha(192 + k * 64 + x, y);
    assert!(mark(0, 32, 14) > 200 && mark(0, 22, 31) < 64 && mark(0, 42, 31) < 64);
    // The arrow down to its low point, then up to its head at the right.
    assert!(mark(1, 24, 46) > 200 && mark(1, 52, 14) > 200 && mark(1, 24, 20) < 16);
    // The shield filled, its bolt cut out of it.
    assert!(mark(2, 14, 24) > 200 && mark(2, 31, 32) < 64);
    // The heart filled at its middle, open above its dip.
    assert!(mark(3, 32, 32) > 200 && mark(3, 32, 6) < 16);
    // Solid at the smallest size drawn on a phone (13 px at one pixel a
    // point): a third of each cell or more is ink, but the thin arrow's.
    for (k, least) in [(0, 1300), (1, 700), (2, 1300), (3, 1300)] {
        assert!(inked(3 + k) > least, "mark {k}: {}", inked(3 + k));
    }
}
