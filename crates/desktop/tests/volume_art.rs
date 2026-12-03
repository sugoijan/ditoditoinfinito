//! The quick volume's icon (`assets/ui/volume.svg`) in the bounded SVG
//! subset both shells draw: its four cells, muted then each level with
//! one more wave.
#[test]
fn the_volume_icon_has_a_cell_per_level() {
    let text = include_str!("../../../assets/ui/volume.svg");
    assert_eq!(ddi_noteskin::svg::check(text).unwrap(), (256, 64));
    let rgba = ddi_noteskin::raster::rasterize(text, 256, 64).unwrap();
    // What is drawn right of the speaker in each cell: the mute's cross,
    // then the waves.
    let right = |cell: usize| {
        (0..64)
            .flat_map(|y| (cell * 64 + 34..(cell + 1) * 64).map(move |x| (x, y)))
            .filter(|&(x, y)| rgba[(y * 256 + x) * 4 + 3] > 128)
            .count()
    };
    assert!(right(0) > 100, "the cross");
    assert!(right(1) > 50 && right(1) < right(2) && right(2) < right(3));
    // The same speaker in every cell.
    let speaker = |cell: usize| {
        (0..64)
            .flat_map(|y| (cell * 64..cell * 64 + 32).map(move |x| (x, y)))
            .map(|(x, y)| rgba[(y * 256 + x) * 4 + 3] as u32)
            .sum::<u32>()
    };
    assert!((1..4).all(|c| speaker(c) == speaker(0)));
}

/// Settings' General tile's 語 (`assets/ui/language.svg`, round PX-B) in
/// the same subset: drawn, inside its square, about as much ink as the
/// glyph has.
#[test]
fn the_language_glyph_is_drawn_in_the_subset() {
    let text = include_str!("../../../assets/ui/language.svg");
    assert_eq!(ddi_noteskin::svg::check(text).unwrap(), (64, 64));
    let rgba = ddi_noteskin::raster::rasterize(text, 64, 64).unwrap();
    let ink = rgba.chunks(4).filter(|p| p[3] > 128).count();
    assert!((900..2600).contains(&ink), "{ink}");
    // Its four edges clear: the glyph is inside the square.
    let edge = (0..64).flat_map(|i| [(i, 0), (i, 63), (0, i), (63, i)]);
    assert!(edge.into_iter().all(|(x, y)| rgba[(y * 64 + x) * 4 + 3] < 128));
}

/// Settings' controller (`assets/ui/controller.svg`, round PX-F, made by
/// `tools/controller-design/body.py`) in the same subset: one body,
/// wider than tall, its middle filled and its notch between the grips
/// clear.
#[test]
fn the_controller_body_is_drawn_in_the_subset() {
    let text = include_str!("../../../assets/ui/controller.svg");
    let (w, h) = ddi_noteskin::svg::check(text).unwrap();
    assert!(w > h, "{w}×{h}");
    let rgba = ddi_noteskin::raster::rasterize(text, w, h).unwrap();
    let alpha = |x: u32, y: u32| rgba[((y * w + x) * 4 + 3) as usize];
    assert_eq!(alpha(w / 2, h / 3), 255, "the body");
    assert_eq!(alpha(w / 2, h - 2), 0, "the notch between the grips");
    assert_eq!(alpha(1, 1), 0, "a corner");
}
