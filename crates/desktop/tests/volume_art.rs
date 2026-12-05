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

/// Send usage statistics' cloud (`assets/ui/cloud-upload.svg`, round
/// PX-L) in the same subset: one shape, its arrow cut out of it, the
/// arrow's tip a single point; the cloud filled about it, the corners
/// clear.
#[test]
fn the_upload_cloud_is_one_shape_with_its_arrow_cut_out() {
    let text = include_str!("../../../assets/ui/cloud-upload.svg");
    assert_eq!(ddi_noteskin::svg::check(text).unwrap(), (188, 120));
    let rgba = ddi_noteskin::raster::rasterize(text, 188, 120).unwrap();
    // The viewBox is 12 14 94 60, drawn twice its size.
    let alpha = |x: f32, y: f32| rgba[((((y - 14.0) * 2.0) as usize) * 188 + ((x - 12.0) * 2.0) as usize) * 4 + 3];
    // The arrow cut out: its shaft, its head, just under its tip.
    for (x, y) in [(56.0, 55.0), (56.0, 40.0), (50.0, 44.5), (62.0, 44.5), (56.0, 32.0)] {
        assert_eq!(alpha(x, y), 0, "the arrow at {x},{y}");
    }
    // The cloud about it: beside the shaft, under it, over the tip, the
    // three bumps.
    for (x, y) in [(45.0, 55.0), (67.0, 55.0), (56.0, 67.0), (56.0, 22.0), (25.0, 60.0), (90.0, 60.0)] {
        assert_eq!(alpha(x, y), 255, "the cloud at {x},{y}");
    }
    // Its corners and below the flat base clear.
    for (x, y) in [(13.0, 15.0), (105.0, 15.0), (13.0, 73.0), (105.0, 73.0), (56.0, 73.5)] {
        assert_eq!(alpha(x, y), 0, "clear at {x},{y}");
    }
    // One path, one fill: nothing drawn over anything else.
    assert_eq!(text.matches("<path").count(), 1);
    assert!(!text.contains("opacity"));
}

/// Twitch's Glitch (`assets/ui/twitch-glitch.svg`, round TL: Twitch's own
/// "glitch_flat_purple.svg", only what the subset refuses written as plain
/// attributes) in the same subset: its size, its two colors as Twitch
/// ships them, Twitch Purple and white, where its shapes put them, and
/// nothing else of its file's colors or effects.
#[test]
fn the_twitch_glitch_is_drawn_in_its_own_colors_in_the_subset() {
    let text = include_str!("../../../assets/ui/twitch-glitch.svg");
    assert_eq!(ddi_noteskin::svg::check(text).unwrap(), (240, 280));
    let rgba = ddi_noteskin::raster::rasterize(text, 240, 280).unwrap();
    // Its view box (2400 × 2800) a tenth: a pixel's middle.
    let px = |x: usize, y: usize| -> [u8; 4] {
        let i = (y * 240 + x) * 4;
        [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
    };
    let purple = [0x91, 0x46, 0xff, 255];
    let white = [255, 255, 255, 255];
    // The bubble's frame, an eye, the tail: purple.
    for (x, y) in [(30, 100), (125, 85), (180, 85), (65, 270), (230, 50)] {
        assert_eq!(px(x, y), purple, "purple at {x},{y}");
    }
    // Inside the bubble, beside the eyes: white.
    for (x, y) in [(80, 40), (155, 85), (200, 120)] {
        assert_eq!(px(x, y), white, "white at {x},{y}");
    }
    // The cut corners and beside the tail: clear.
    for (x, y) in [(2, 2), (237, 277), (237, 200), (30, 270)] {
        assert_eq!(px(x, y)[3], 0, "clear at {x},{y}");
    }
    // Twitch's two colors alone, no opacity or effect.
    for c in ["#9146FF", "#FFFFFF"] {
        assert!(text.contains(&format!("fill=\"{c}\"")), "{c}");
    }
    assert_eq!(text.matches("fill=\"#").count(), 4);
    for no in ["opacity", "filter", "stroke", "transform"] {
        assert!(!text.contains(no), "{no}");
    }
}
