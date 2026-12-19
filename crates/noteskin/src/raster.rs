//! A skin's SVG images drawn into pixels, by the same code on both
//! shells: desktop calls it on its loading threads, the web in its SVG
//! worker (`crates/svg-worker`), so an image looks the same on each and
//! the subset no longer has to be what browsers draw alike. Behind the
//! `raster` feature: the app's own wasm goes without it.

/// The most pixel work an SVG's layers may take ([`layer_work`]): sixteen
/// passes over the largest image a skin keeps (4096 pixels square).
pub const MAX_LAYER_WORK: f64 = 16.0 * 4096.0 * 4096.0;

/// What drawing `tree` at `w`×`h` pixels costs in layers, in pixels
/// visited: the larger of two counts. The first is [`coarse`], the count
/// this bound began with, kept so that it never lets through what it
/// refused. The second follows resvg (0.51) as it draws ([`Layers`]): a
/// layer for each isolated group (one with an opacity, a mask, a clip path
/// or a filter), its box as resvg makes it (one with a filter in the
/// group's own frame, its rotation and skew left for later, at most five
/// times the image each way in that frame; one without, two pixels wider
/// each side and cut to what its target shows), counted once, once more
/// for every mask and clip path it is drawn through (each one a mask or a
/// clip path names in turn, and each group inside a clip path that has its
/// own), and for each filter primitive once, a blur or a drop shadow three
/// times, a merge once for each of its inputs, a morphology for its whole
/// window, its radius scaled by the layer's scale and rounded as resvg
/// rounds it. Shapes are bounded by [`crate::svg`]'s count of drawn
/// elements; this bounds the layers, which a small file can make large.
pub fn layer_work(tree: &resvg::usvg::Tree, w: u32, h: u32) -> f64 {
    let mut layers = Layers { work: 0.0 };
    layers.tree(tree, scale_to(tree, w, h), w, h);
    coarse(tree, w, h).max(layers.work)
}

/// The transform drawing `tree` at `w`×`h` pixels.
fn scale_to(tree: &resvg::usvg::Tree, w: u32, h: u32) -> resvg::tiny_skia::Transform {
    let size = tree.size();
    resvg::tiny_skia::Transform::from_scale(w as f32 / size.width(), h as f32 / size.height())
}

/// The pixels resvg draws a tree's layers in, counted as it makes them
/// (resvg 0.51's `render.rs`, `clip.rs`, `mask.rs`, `filter.rs` and
/// filtra's planner), without drawing.
struct Layers {
    work: f64,
}

/// Where a layer is drawn: what resvg's `Context` holds, the box a
/// layer with filters is cut to and the pixels of its target.
#[derive(Clone, Copy)]
struct Target {
    widest: resvg::tiny_skia::IntRect,
    shown: resvg::tiny_skia::IntRect,
}

impl Target {
    /// A target of `w`×`h` pixels: a layer with filters may reach two
    /// such sizes past each of its sides.
    fn new(w: u32, h: u32) -> Option<Target> {
        use resvg::tiny_skia::IntRect;
        let side = |n: u32| i32::try_from(n).unwrap_or(i32::MAX).saturating_mul(-2);
        let widest = IntRect::from_xywh(side(w), side(h), w.saturating_mul(5), h.saturating_mul(5))
            .or_else(|| {
                IntRect::from_ltrb(i32::MIN / 2, i32::MIN / 2, i32::MAX / 2, i32::MAX / 2)
            })?;
        Some(Target {
            widest,
            shown: IntRect::from_xywh(0, 0, w, h)?,
        })
    }
}

/// `r` cut to `to`.
fn cut(
    r: resvg::tiny_skia::IntRect,
    to: resvg::tiny_skia::IntRect,
) -> Option<resvg::tiny_skia::IntRect> {
    resvg::tiny_skia::IntRect::from_ltrb(
        r.left().max(to.left()),
        r.top().max(to.top()),
        r.right().min(to.right()),
        r.bottom().min(to.bottom()),
    )
}

fn area(r: resvg::tiny_skia::IntRect) -> f64 {
    f64::from(r.width()) * f64::from(r.height())
}

impl Layers {
    fn over(&self) -> bool {
        self.work > MAX_LAYER_WORK
    }

    fn tree(&mut self, tree: &resvg::usvg::Tree, ts: resvg::tiny_skia::Transform, w: u32, h: u32) {
        if let Some(target) = Target::new(w, h) {
            self.nodes(tree.root(), target, ts);
        }
    }

    fn nodes(
        &mut self,
        parent: &resvg::usvg::Group,
        target: Target,
        ts: resvg::tiny_skia::Transform,
    ) {
        use resvg::usvg::Node;
        for node in parent.children() {
            if self.over() {
                return;
            }
            match node {
                Node::Group(g) => self.group(g, target, ts),
                Node::Text(text) => self.group(text.flattened(), target, ts),
                // A pattern's tile (the subset has none).
                Node::Path(_) => node.subroots(|root| self.nodes(root, target, ts)),
                // An image, over its target; an SVG one is a tree of its
                // own the target's size (the subset has none; the game's
                // icon embeds a bitmap).
                Node::Image(image) => {
                    self.work += area(target.shown);
                    if let resvg::usvg::ImageKind::SVG(tree) = image.kind() {
                        self.work += area(target.shown);
                        self.tree(tree, ts, target.shown.width(), target.shown.height());
                    }
                }
            }
        }
    }

    fn group(&mut self, g: &resvg::usvg::Group, target: Target, ts: resvg::tiny_skia::Transform) {
        use resvg::tiny_skia::Transform;
        let ts = ts.pre_concat(g.transform());
        if !g.should_isolate() {
            return self.nodes(g, target, ts);
        }
        // A layer with filters is drawn in the group's frame without its
        // rotation and skew, which are left for drawing it onto the target.
        let rest = if g.filters().is_empty() {
            Transform::identity()
        } else {
            let (sx, sy) = (ts.sx.hypot(ts.ky), ts.kx.hypot(ts.sy));
            Transform::from_row(ts.sx / sx, ts.ky / sx, ts.kx / sy, ts.sy / sy, 0.0, 0.0)
        };
        let Some(back) = rest.invert() else { return };
        let framed = |r: resvg::tiny_skia::IntRect| r.to_rect().transform(back)?.round_out();
        let (Some(widest), Some(shown)) = (framed(target.widest), framed(target.shown)) else {
            return;
        };
        self.layer(g, Target { widest, shown }, back.pre_concat(ts));
    }

    fn layer(&mut self, g: &resvg::usvg::Group, target: Target, ts: resvg::tiny_skia::Transform) {
        use resvg::tiny_skia::{IntRect, Transform};
        use resvg::usvg::filtra_types::Primitive;
        let Some(b) = g.layer_bounding_box().and_then(|b| b.transform(ts)) else {
            return;
        };
        let layer = if g.filters().is_empty() {
            // Two pixels more each side for anti-aliasing, cut to what
            // the target shows.
            let (x, y) = (b.x().floor() as i32, b.y().floor() as i32);
            let (w, h) = (b.width().ceil() as u32, b.height().ceil() as u32);
            x.checked_sub(2)
                .zip(y.checked_sub(2))
                .zip(w.checked_add(4).zip(h.checked_add(4)))
                .and_then(|((x, y), (w, h))| IntRect::from_xywh(x, y, w, h))
                .and_then(|r| cut(r, target.shown))
        } else {
            IntRect::from_xywh(
                b.x().floor() as i32,
                b.y().floor() as i32,
                b.width().ceil().max(1.0) as u32,
                b.height().ceil().max(1.0) as u32,
            )
            .and_then(|r| cut(r, target.widest))
        };
        let Some(layer) = layer else { return };
        let ts = Transform::from_translate(
            -(b.x() - (b.x() - layer.x() as f32)),
            -(b.y() - (b.y() - layer.y() as f32)),
        )
        .pre_concat(ts);
        let inner = target
            .widest
            .translate(-layer.x(), -layer.y())
            .zip(IntRect::from_xywh(0, 0, layer.width(), layer.height()));
        let Some((widest, shown)) = inner else { return };
        let inner = Target { widest, shown };
        let a = area(layer);
        self.work += a;
        self.nodes(g, inner, ts);
        let (sx, sy) = ts.get_scale();
        for f in g.filters() {
            for node in f.nodes() {
                self.work += a * match &node.primitive {
                    Primitive::GaussianBlur(_) | Primitive::DropShadow(_) => 3.0,
                    // filtra visits each pixel's window in a few passes
                    // whatever its radius; counted whole, as 0.50 did.
                    Primitive::Morphology(m) => {
                        let side = |r: f32, s: f32| {
                            let r = f64::from(r.max(0.0) * s.abs());
                            2.0 * r.max(r.round()) + 1.0
                        };
                        side(m.radius_x, sx) * side(m.radius_y, sy)
                    }
                    Primitive::Merge(_) => node.inputs.len().max(1) as f64,
                    // Refused by the subset; counted all the same.
                    Primitive::ConvolveMatrix(c) => match (c.order_x, c.order_y) {
                        (0, _) | (_, 0) => 9.0,
                        (x, y) => f64::from(x) * f64::from(y),
                    },
                    Primitive::Turbulence(t) => 8.0 * f64::from(t.num_octaves.max(1)),
                    Primitive::DiffuseLighting(_) | Primitive::SpecularLighting(_) => 8.0,
                    Primitive::Image(root) => {
                        self.nodes(root, inner, ts);
                        1.0
                    }
                    _ => 1.0,
                };
            }
        }
        if let Some(c) = g.clip_path() {
            self.clip(c, a);
        }
        if let Some(m) = g.mask() {
            self.mask(m, inner, ts, a);
        }
    }

    /// A clip path over a layer of `a` pixels: a pass for it, one for each
    /// group inside with a clip path of its own (and that one's), and the
    /// clip path it names in turn.
    fn clip(&mut self, c: &resvg::usvg::ClipPath, a: f64) {
        if self.over() {
            return;
        }
        self.work += a;
        self.clipped_groups(c.root(), a);
        if let Some(c) = c.clip_path() {
            self.clip(c, a);
        }
    }

    fn clipped_groups(&mut self, g: &resvg::usvg::Group, a: f64) {
        use resvg::usvg::Node;
        for node in g.children() {
            if self.over() {
                return;
            }
            match node {
                Node::Group(g) => {
                    if let Some(c) = g.clip_path() {
                        self.work += a;
                        self.clip(c, a);
                    }
                    self.clipped_groups(g, a);
                }
                Node::Text(text) => self.clipped_groups(text.flattened(), a),
                _ => {}
            }
        }
    }

    /// A mask over a layer of `a` pixels: a pass for it (a mask with
    /// nothing in it clears the layer), one more for luminance in linear
    /// RGB, its content's layers, and the mask it names in turn.
    fn mask(
        &mut self,
        m: &resvg::usvg::Mask,
        target: Target,
        ts: resvg::tiny_skia::Transform,
        a: f64,
    ) {
        use resvg::usvg::{ColorInterpolation, MaskType};
        if self.over() {
            return;
        }
        self.work += a;
        if m.root().children().is_empty() {
            return;
        }
        if m.kind() == MaskType::Luminance
            && m.color_interpolation() == ColorInterpolation::LinearRGB
        {
            self.work += a;
        }
        self.nodes(m.root(), target, ts);
        if let Some(m) = m.mask() {
            self.mask(m, target, ts, a);
        }
    }
}

/// The count the bound began with (resvg 0.50), kept under
/// [`layer_work`]'s so that nothing it refused is let through: every
/// isolated group (one with an opacity, a mask, a clip path or a filter)
/// a layer of its own, its box on the image at that size (at most five
/// times the image each way), passed over once, once more for its mask
/// and its clip path, and once for each filter primitive (three for a
/// blur, a morphology's whole window for each pixel, its radius scaled by
/// the group's whole transform as well as the image's size).
fn coarse(tree: &resvg::usvg::Tree, w: u32, h: u32) -> f64 {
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
    resvg::render(&tree, scale_to(&tree, w, h), &mut pixmap.as_mut());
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

    /// `body` in a 1024-unit SVG the checker lets through, drawn four times
    /// its size: its layers' work in passes over that image, not drawn.
    fn passes(body: &str) -> f64 {
        let svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024">{body}</svg>"##
        );
        assert!(crate::svg::check(&svg).is_ok(), "{svg}");
        layer_work(&parse(&svg).unwrap(), 4096, 4096) / (4096.0 * 4096.0)
    }

    /// What resvg draws past what the bound first counted, counted: a
    /// merge's every input, every mask and clip path named in turn, a
    /// group with a clip path inside a clip path (a layer each, the size
    /// of the one clipped), a layer with a filter in its group's own frame
    /// (a skew makes it larger than its box on the image), a morphology's
    /// radius as rounded.
    #[test]
    fn layers_are_counted_as_resvg_draws_them() {
        let full = r#"<rect width="1024" height="1024""#;
        // One group with an opacity over the image: a pass.
        let one = passes(&format!(r#"<g opacity="0.5">{full}/></g>"#));
        assert!((1.0..1.01).contains(&one), "{one}");
        let merge = format!(
            r#"<defs><filter id="m" x="0" y="0" width="1" height="1"><feMerge>{}</feMerge></filter></defs>{full} filter="url(#m)"/>"#,
            "<feMergeNode/>".repeat(40)
        );
        assert!(passes(&merge) > 16.0, "{}", passes(&merge));
        let chain = |element: &str, attribute: &str| {
            let mut defs = String::new();
            for i in 0..20 {
                let next = if i < 19 {
                    format!(r#" {attribute}="url(#x{})""#, i + 1)
                } else {
                    String::new()
                };
                defs.push_str(&format!(
                    r##"<{element} id="x{i}"{next}>{full} fill="#fff"/></{element}>"##
                ));
            }
            passes(&format!(
                r#"<defs>{defs}</defs>{full} {attribute}="url(#x0)"/>"#
            ))
        };
        assert!(chain("mask", "mask") > 16.0, "{}", chain("mask", "mask"));
        assert!(
            chain("clipPath", "clip-path") > 16.0,
            "{}",
            chain("clipPath", "clip-path")
        );
        let clipped = format!(
            r#"<defs><clipPath id="d"><rect width="1" height="1"/></clipPath><clipPath id="c">{full}/>{}</clipPath></defs>{full} clip-path="url(#c)"/>"#,
            r#"<rect width="1" height="1" clip-path="url(#d)"/>"#.repeat(20)
        );
        assert!(passes(&clipped) > 16.0, "{}", passes(&clipped));
        let skewed = r#"<defs><filter id="f" x="0" y="0" width="1" height="1"><feOffset dx="1"/></filter></defs><g transform="matrix(1 0 0.99 0.01 0 0)"><rect width="5120" height="5120" filter="url(#f)"/></g>"#;
        assert!(passes(skewed) > 16.0, "{}", passes(skewed));
        // A radius of half a pixel rounds to one: a window of three.
        let rounded = passes(
            r#"<defs><filter id="m" x="0" y="0" width="1" height="1"><feMorphology radius="0.125"/></filter></defs><rect width="1024" height="1024" filter="url(#m)"/>"#,
        );
        assert!(rounded >= 10.0, "{rounded}");
    }

    /// Nothing outside the text is read: an image's file or data URL
    /// resolves to nothing; the icon's way reads data URLs alone.
    #[test]
    fn no_file_and_no_data_url_is_read() {
        use resvg::usvg::Node;
        let png = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/icon/color.png");
        let data = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGNgYGD4DwABBAEAwS2OUAAAAABJRU5ErkJggg==";
        let images = |text: &str, embedded: bool| {
            let tree = read(text, embedded).unwrap();
            fn count(g: &resvg::usvg::Group) -> usize {
                g.children()
                    .iter()
                    .map(|n| match n {
                        Node::Image(_) => 1,
                        Node::Group(g) => count(g),
                        _ => 0,
                    })
                    .sum()
            }
            count(tree.root())
        };
        let svg = |href: &str| {
            format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"><image href="{href}" width="4" height="4"/></svg>"#
            )
        };
        assert!(std::path::Path::new(png).exists());
        assert_eq!(images(&svg(png), false), 0);
        assert_eq!(images(&svg(data), false), 0);
        assert_eq!(images(&svg(png), true), 0);
        assert_eq!(images(&svg(data), true), 1);
        // The checker refuses them before.
        assert!(crate::svg::check(&svg(png)).is_err());
        assert!(crate::svg::check(&svg(data)).is_err());
    }
}
