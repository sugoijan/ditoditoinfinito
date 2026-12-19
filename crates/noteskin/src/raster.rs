//! A skin's SVG images drawn into pixels, by the same code on both
//! shells: desktop calls it on its loading threads, the web in its SVG
//! worker (`crates/svg-worker`), so an image looks the same on each and
//! the subset no longer has to be what browsers draw alike. Behind the
//! `raster` feature: the app's own wasm goes without it.

/// The most pixel work an SVG's layers may take ([`layer_work`]): sixteen
/// passes over the largest image a skin keeps (4096 pixels square).
pub const MAX_LAYER_WORK: f64 = 16.0 * 4096.0 * 4096.0;

/// What drawing `tree` at `w`×`h` pixels costs in layers, in pixels
/// visited: resvg draws every isolated group (one with an opacity, a mask,
/// a clip path or a filter) into a layer of its own, its box at that size
/// (at most five times the image each way), and passes over it once, once
/// more for its mask and its clip path, and once for each filter
/// primitive (three for a blur, a morphology's whole window for each
/// pixel, its radius scaled as resvg scales it: by the group's whole
/// transform as well as the image's size). Shapes are bounded by [`crate::svg`]'s count of drawn elements;
/// this bounds the layers, which a small file can make large.
pub fn layer_work(tree: &resvg::usvg::Tree, w: u32, h: u32) -> f64 {
    use resvg::usvg::filtra_types::Primitive;
    use resvg::usvg::{Group, Node};
    let size = tree.size();
    let (sx, sy) = (
        f64::from(w) / f64::from(size.width()),
        f64::from(h) / f64::from(size.height()),
    );
    let (w, h) = (f64::from(w), f64::from(h));
    fn group(g: &Group, sx: f64, sy: f64, w: f64, h: f64) -> f64 {
        let mut work = 0.0;
        // A group with nothing to draw has no box (resvg 0.50), and resvg
        // draws no layer for it.
        if g.should_isolate()
            && let Some(b) = g.abs_layer_bounding_box()
        {
            let (left, top) = (
                (f64::from(b.left()) * sx).max(-2.0 * w),
                (f64::from(b.top()) * sy).max(-2.0 * h),
            );
            let (right, bottom) = (
                (f64::from(b.right()) * sx).min(3.0 * w),
                (f64::from(b.bottom()) * sy).min(3.0 * h),
            );
            let area = (right - left).max(0.0) * (bottom - top).max(0.0);
            let mut passes = 1.0
                + f64::from(u8::from(g.mask().is_some()))
                + f64::from(u8::from(g.clip_path().is_some()));
            let (gx, gy) = g.abs_transform().get_scale();
            let (rx, ry) = (sx * f64::from(gx), sy * f64::from(gy));
            for f in g.filters() {
                for p in f.nodes() {
                    passes += match &p.primitive {
                        Primitive::GaussianBlur(_) | Primitive::DropShadow(_) => 3.0,
                        Primitive::Morphology(m) => {
                            (2.0 * f64::from(m.radius_x.max(0.0)) * rx + 1.0)
                                * (2.0 * f64::from(m.radius_y.max(0.0)) * ry + 1.0)
                        }
                        _ => 1.0,
                    };
                }
            }
            work += area * passes;
        }
        for child in g.children() {
            child.subroots(|root| work += group(root, sx, sy, w, h));
            if let Node::Group(child) = child {
                work += group(child, sx, sy, w, h);
            }
        }
        work
    }
    group(tree.root(), sx, sy, w, h)
}

/// SVG `text` read into resvg's tree. Nothing outside the text is read:
/// an image's reference (a file's path, a data URL) resolves to nothing,
/// as do fonts (the build has no text). [`crate::svg`] refuses images and
/// every reference outside the file before; this keeps a file unread
/// even where a caller draws an SVG it did not check.
pub fn parse(text: &str) -> Result<resvg::usvg::Tree, String> {
    read(text, false)
}

/// [`parse`], with images given as data URLs in the text drawn (the
/// game's own icon embeds its color field so); still no file read.
fn read(text: &str, embedded_images: bool) -> Result<resvg::usvg::Tree, String> {
    use resvg::usvg::{ImageHrefResolver, Resolvers};
    let resolvers = Resolvers {
        image_href: ImageHrefResolver {
            resolve_data: if embedded_images {
                ImageHrefResolver::default_data_resolver()
            } else {
                Box::new(|_, _, _, _| None)
            },
            resolve_string: Box::new(|_, _, _| None),
        },
    };
    resvg::usvg::Tree::from_str(text, &resvg::usvg::Options::default(), &resolvers)
        .map_err(|e| e.to_string())
}

/// SVG `text` (checked) drawn at `w`×`h` pixels, stretched to them: RGBA
/// rows, not premultiplied. Refused when its layers would cost more than
/// [`MAX_LAYER_WORK`].
pub fn rasterize(text: &str, w: u32, h: u32) -> Result<Vec<u8>, String> {
    draw(read(text, false)?, w, h)
}

/// [`rasterize`] for the game's own SVG with images embedded as data URLs
/// (the window's icon), drawn; never a file.
pub fn rasterize_with_embedded_images(text: &str, w: u32, h: u32) -> Result<Vec<u8>, String> {
    draw(read(text, true)?, w, h)
}

fn draw(tree: resvg::usvg::Tree, w: u32, h: u32) -> Result<Vec<u8>, String> {
    let work = layer_work(&tree, w, h);
    if work > MAX_LAYER_WORK {
        return Err(format!(
            "its layers and filters would take {:.0} passes over the largest image, at most {:.0}",
            work / (4096.0 * 4096.0),
            MAX_LAYER_WORK / (4096.0 * 4096.0)
        ));
    }
    let mut pixmap = resvg::tiny_skia::Pixmap::new(w, h).ok_or("an empty SVG")?;
    let tree_size = tree.size();
    let transform = resvg::tiny_skia::Transform::from_scale(
        w as f32 / tree_size.width(),
        h as f32 / tree_size.height(),
    );
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    // tiny-skia's pixels are premultiplied; images are not.
    let mut data = pixmap.take();
    for px in data.as_chunks_mut::<4>().0 {
        let a = px[3];
        if a != 0 && a != 255 {
            for c in &mut px[..3] {
                *c = ((u32::from(*c) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8;
            }
        }
    }
    Ok(data)
}

/// An SVG drawn by [`decode`].
pub struct Drawn {
    /// RGBA rows, not premultiplied.
    pub pixels: Vec<u8>,
    /// Their size.
    pub size: (u32, u32),
    /// The size the skin sees: the SVG's own, as a bitmap's.
    pub own: (u32, u32),
}

/// An SVG file checked and drawn at `scale` times its size
/// ([`crate::build::svg_scale`]; at most its `data-raster-scale`,
/// [`crate::svg::Checked::raster_size`]).
pub fn decode(bytes: &[u8], scale: f64) -> Result<Drawn, String> {
    if bytes.len() > crate::svg::MAX_SVG {
        return Err("the SVG is too large".into());
    }
    let text = std::str::from_utf8(bytes).map_err(|_| "the SVG is not text")?;
    let checked = crate::svg::check_svg(text)?;
    let (w, h) = checked.raster_size(scale);
    Ok(Drawn {
        pixels: rasterize(text, w, h)?,
        size: (w, h),
        own: checked.size,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawn_at_four_times_unpremultiplied() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="4"><rect width="8" height="4" fill="#ff8000" fill-opacity="0.5"/></svg>"##;
        let Drawn {
            pixels: px,
            size: at,
            own,
        } = decode(svg.as_bytes(), crate::build::SVG_SCALE).unwrap();
        assert_eq!((at, own), ((32, 16), (8, 4)));
        assert_eq!(px.len(), 32 * 16 * 4);
        let mid = &px[(8 * 32 + 16) * 4..][..4];
        assert!(
            mid[0] == 255 && mid[1].abs_diff(128) <= 1 && mid[2] == 0,
            "{mid:?}"
        );
        assert!(mid[3].abs_diff(128) <= 1, "{mid:?}");
        assert_eq!(crate::svg::raster_size((4096, 100), 4.0), (4096, 100));
        assert_eq!(crate::svg::raster_size((2000, 10), 4.0), (4096, 20));
    }

    #[test]
    fn a_shadow_is_drawn_and_layers_are_bounded() {
        // A square's blurred shadow reaches past it.
        let shadow = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><filter id="s"><feGaussianBlur stdDeviation="1.5"/></filter><rect x="4" y="4" width="8" height="8" filter="url(#s)"/></svg>"##;
        let Drawn { pixels, size, .. } = decode(shadow.as_bytes(), 4.0).unwrap();
        let alpha = |x: u32, y: u32| pixels[((y * size.0 + x) * 4 + 3) as usize];
        assert!(alpha(32, 32) >= 250, "{}", alpha(32, 32));
        assert!((1..255).contains(&alpha(14, 32)), "{}", alpha(14, 32));
        assert_eq!(alpha(0, 0), 0);
        // One small file asking for a huge layer, many times over.
        let mut big = String::from(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024"><defs><filter id="m"><feMorphology radius="8"/></filter></defs>"##,
        );
        for _ in 0..4 {
            big.push_str(
                r##"<rect x="-2000" y="-2000" width="5000" height="5000" filter="url(#m)"/>"##,
            );
        }
        big.push_str("</svg>");
        assert!(crate::svg::check(&big).is_ok());
        let err = decode(big.as_bytes(), 4.0).err().unwrap();
        assert!(err.contains("passes over the largest image"), "{err}");
        // A small morphology radius made large by a group's scale: resvg
        // scales the radius by it, so the window is counted at that size.
        let scaled = r##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"><defs><filter id="m"><feMorphology radius="8"/></filter></defs><g transform="scale(64)"><rect width="0.5" height="0.5" filter="url(#m)"/></g></svg>"##;
        assert!(crate::svg::check(scaled).is_ok());
        let tree = parse(scaled).unwrap();
        let work = layer_work(&tree, 256, 256);
        assert!(work > MAX_LAYER_WORK, "{work}");
    }

    /// `body` in a 1024-unit SVG the checker lets through, refused when
    /// drawn four times its size (the largest image, one pass a layer
    /// over it): its layers' work is over [`MAX_LAYER_WORK`].
    fn refused(body: &str) {
        let svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024">{body}</svg>"##
        );
        assert!(crate::svg::check(&svg).is_ok(), "{svg}");
        let err = decode(svg.as_bytes(), 4.0).err().unwrap();
        assert!(err.contains("passes over the largest image"), "{err}");
    }

    /// Each term of the bound, by a small file whose layers cost more
    /// than it allows.
    #[test]
    fn every_term_of_the_bound_refuses_a_small_file() {
        let full = r##"<rect width="1024" height="1024"/>"##;
        // A layer for each group with an opacity, over the whole image.
        refused(&format!(r#"<g opacity="0.5">{full}</g>"#).repeat(17));
        // A layer's box counted up to five times the image each way.
        refused(r#"<g opacity="0.5"><rect x="-2048" y="-2048" width="5120" height="5120"/></g>"#);
        // One more pass for a mask, and one for a clip path.
        let mask = r##"<defs><mask id="m"><rect width="1024" height="1024" fill="#fff"/></mask><clipPath id="c"><rect width="1024" height="1024"/></clipPath></defs>"##;
        refused(&format!(
            "{mask}{}",
            r#"<rect width="1024" height="1024" mask="url(#m)"/>"#.repeat(9)
        ));
        refused(&format!(
            "{mask}{}",
            r#"<rect width="1024" height="1024" clip-path="url(#c)"/>"#.repeat(9)
        ));
        // One for each filter primitive, three for a blur.
        let filters = r#"<defs><filter id="o" x="0" y="0" width="1" height="1"><feOffset dx="1"/><feOffset dx="1"/><feOffset dx="1"/><feOffset dx="1"/><feOffset dx="1"/><feOffset dx="1"/><feOffset dx="1"/><feOffset dx="1"/></filter><filter id="b" x="0" y="0" width="1" height="1"><feGaussianBlur stdDeviation="1"/></filter></defs>"#;
        refused(&format!(
            "{filters}{}",
            r#"<rect width="1024" height="1024" filter="url(#o)"/>"#.repeat(2)
        ));
        refused(&format!(
            "{filters}{}",
            r#"<rect width="1024" height="1024" filter="url(#b)"/>"#.repeat(5)
        ));
        // A morphology's whole window, its radius scaled by the image's
        // size.
        refused(
            r#"<defs><filter id="m" x="0" y="0" width="1" height="1"><feMorphology radius="1"/></filter></defs><rect width="1024" height="1024" filter="url(#m)"/>"#,
        );
    }
}
