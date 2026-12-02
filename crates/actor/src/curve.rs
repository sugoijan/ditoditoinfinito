//! Smooth curves for the 2D pass (round PX-B, `docs/plans/ui-levels.md`,
//! section 27): a curve through values at equally spaced places, as
//! pieces whose cubics meet with their slopes ([`crate::Graph`]), so that
//! what is drawn is one curve with no corner anywhere: a waveform, an
//! envelope, a level. Each piece is a sprite's quad the 2D pass cuts to the
//! curve pixel by pixel.
//!
//! The curve is the uniform Catmull–Rom spline through the values (each
//! end's value repeated beyond it): it passes through every value, and
//! with the places equally spaced its `x` is linear in each piece's
//! parameter, so each piece is a cubic `y(u)` of its own width.

use crate::{Graph, GraphFill};

/// One piece: its box (`[left, top, right, bottom]` in the caller's
/// units) and its curve from the box's middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub rect: [f32; 4],
    pub graph: Graph,
}

/// What a curve is drawn as: half its stroke's width (0: none) and its
/// fill ([`GraphFill`]); for [`GraphFill::Mirrored`] the values are
/// half-heights from `base`, for [`GraphFill::Below`] the fill runs down to
/// `base` (below the curve), for [`GraphFill::None`] `base` is unused.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub stroke: f32,
    pub fill: GraphFill,
    pub base: f32,
}

/// The cubic of the piece from `p1` to `p2` (with `p0` before and `p3`
/// after), `y(u)` for `u` from 0 to 1: uniform Catmull–Rom.
pub fn catmull_rom([p0, p1, p2, p3]: [f32; 4]) -> [f32; 4] {
    [
        p1,
        0.5 * (p2 - p0),
        0.5 * (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3),
        0.5 * (-p0 + 3.0 * p1 - 3.0 * p2 + p3),
    ]
}

/// `c` at `u`.
pub fn at(c: [f32; 4], u: f32) -> f32 {
    c[0] + u * (c[1] + u * (c[2] + u * c[3]))
}

/// The pieces of the curve through `values` (`y` in the caller's units,
/// down positive; for a mirrored fill, half-heights from `style.base`),
/// the first at `x0` and the last at `x1`. Fewer than two values: none.
pub fn pieces(values: &[f32], x0: f32, x1: f32, style: Style) -> Vec<Piece> {
    let n = values.len();
    if n < 2 || x1.is_nan() || x0.is_nan() || x1 <= x0 {
        return Vec::new();
    }
    let step = (x1 - x0) / (n - 1) as f32;
    let v = |i: isize| values[i.clamp(0, n as isize - 1) as usize];
    // Room beyond the curve for the stroke and the edge's anti-aliasing.
    let margin = style.stroke + 2.0;
    let mut out = Vec::with_capacity(n - 1);
    for i in 0..n - 1 {
        let k = i as isize;
        let c = catmull_rom([v(k - 1), v(k), v(k + 1), v(k + 2)]);
        // The cubic's reach over the piece (its ends and a few between).
        let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
        for j in 0..=8 {
            let y = at(c, j as f32 / 8.0);
            lo = lo.min(y);
            hi = hi.max(y);
        }
        let left = x0 + step * i as f32;
        let right = left + step;
        let (top, bottom, mid) = match style.fill {
            GraphFill::Mirrored => {
                let reach = lo.abs().max(hi.abs()) + margin;
                (style.base - reach, style.base + reach, style.base)
            }
            GraphFill::Below => {
                let top = lo - margin;
                let bottom = style.base.max(hi + margin);
                (top, bottom, (top + bottom) / 2.0)
            }
            GraphFill::None => (lo - margin, hi + margin, (lo + hi) / 2.0),
        };
        // From the box's middle (a mirrored curve's values already are).
        let c = match style.fill {
            GraphFill::Mirrored => c,
            _ => [c[0] - mid, c[1], c[2], c[3]],
        };
        out.push(Piece {
            rect: [left, top, right, bottom],
            graph: Graph {
                y: c,
                stroke: style.stroke,
                fill: style.fill,
            },
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pieces_pass_through_every_value_and_meet_with_their_slopes() {
        let values = [3.0, -2.0, 5.0, 1.0, 0.0, 4.0];
        let style = Style {
            stroke: 1.0,
            fill: GraphFill::None,
            base: 0.0,
        };
        let p = pieces(&values, 10.0, 60.0, style);
        assert_eq!(p.len(), 5);
        for (i, piece) in p.iter().enumerate() {
            let mid = (piece.rect[1] + piece.rect[3]) / 2.0;
            // Through its two values.
            assert!((mid + at(piece.graph.y, 0.0) - values[i]).abs() < 1e-4);
            assert!((mid + at(piece.graph.y, 1.0) - values[i + 1]).abs() < 1e-4);
            // Inside its box, with room for the stroke.
            for j in 0..=16 {
                let y = mid + at(piece.graph.y, j as f32 / 16.0);
                assert!(y - 1.0 > piece.rect[1] && y + 1.0 < piece.rect[3]);
            }
            // Side by side, no gap, no overlap.
            assert!((piece.rect[0] - (10.0 + 10.0 * i as f32)).abs() < 1e-4);
            assert!((piece.rect[2] - piece.rect[0] - 10.0).abs() < 1e-4);
        }
        // Each joint: the same slope from both sides (no corner).
        for w in p.windows(2) {
            let d = |c: [f32; 4], u: f32| c[1] + 2.0 * c[2] * u + 3.0 * c[3] * u * u;
            assert!((d(w[0].graph.y, 1.0) - d(w[1].graph.y, 0.0)).abs() < 1e-4);
        }
    }

    #[test]
    fn a_mirrored_curve_is_boxed_about_its_base() {
        let p = pieces(
            &[0.0, 8.0, 2.0],
            0.0,
            20.0,
            Style {
                stroke: 0.5,
                fill: GraphFill::Mirrored,
                base: 50.0,
            },
        );
        for piece in &p {
            assert!(((piece.rect[1] + piece.rect[3]) / 2.0 - 50.0).abs() < 1e-4);
            assert!(piece.rect[3] - 50.0 >= 8.0);
        }
        assert!(pieces(&[1.0], 0.0, 10.0, p[0].style()).is_empty());
    }

    impl Piece {
        fn style(&self) -> Style {
            Style {
                stroke: self.graph.stroke,
                fill: self.graph.fill,
                base: 0.0,
            }
        }
    }
}
