//! The UV unwrap of a mesh as a picture: every triangle drawn as lines in the unit square.
//! Used by `adv geom uv`; it shows how a texture is laid over a model.

use crate::error::{Error, Result};
use crate::geometry::Geometry;
use crate::texture::write_png;

const MAX_SIDE: u32 = 8192;

fn line(px: &mut [u8], side: usize, a: (i64, i64), b: (i64, i64)) {
    let (mut x0, mut y0) = a;
    let (x1, y1) = b;
    let dx = (x1 - x0).abs();
    let dy = -(y1 - y0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        if x0 >= 0 && y0 >= 0 && (x0 as usize) < side && (y0 as usize) < side {
            let o = (y0 as usize * side + x0 as usize) * 4;
            px[o..o + 4].copy_from_slice(&[255, 255, 255, 255]);
        }
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x0 += sx;
        }
        if e2 <= dx {
            err += dx;
            y0 += sy;
        }
    }
}

/// A square PNG of `side` pixels: a dark picture with the triangle edges in white and the
/// unit square framed in grey. Coordinates outside 0..1 are drawn when they fit, else cut.
///
/// # Errors
/// When `side` is 0 or more than 8192, or the mesh has no triangles.
pub fn uv_png(g: &Geometry, side: u32) -> Result<Vec<u8>> {
    if side == 0 || side > MAX_SIDE {
        return Err(Error::format("the picture side is from 1 to 8192"));
    }
    if g.indices.len() < 3 {
        return Err(Error::format("the mesh has no triangles"));
    }
    let n = side as usize;
    let mut px = vec![0u8; n * n * 4];
    for p in px.as_chunks_mut::<4>().0 {
        p.copy_from_slice(&[16, 16, 20, 255]);
    }
    let edge = n as i64 - 1;
    for i in 0..n {
        for (x, y) in [(i, 0), (i, n - 1), (0, i), (n - 1, i)] {
            px[(y * n + x) * 4..(y * n + x) * 4 + 3].copy_from_slice(&[90, 90, 90]);
        }
    }
    let v = g.vertices();
    let at = |i: u16| -> Option<(i64, i64)> {
        let uv = v.get(usize::from(i))?.uv;
        if !uv[0].is_finite() || !uv[1].is_finite() {
            return None;
        }
        let clamp = |f: f32| f64::from(f).mul_add(edge as f64, 0.0).clamp(-1e6, 1e6) as i64;
        Some((clamp(uv[0]), clamp(uv[1])))
    };
    for t in g.indices.as_chunks::<3>().0 {
        let (Some(a), Some(b), Some(c)) = (at(t[0]), at(t[1]), at(t[2])) else {
            continue;
        };
        line(&mut px, n, a, b);
        line(&mut px, n, b, c);
        line(&mut px, n, c, a);
    }
    write_png(side, side, &px)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tri() -> Geometry {
        let mut vd = Vec::new();
        for uv in [[0.0f32, 0.0], [1.0, 0.0], [0.0, 1.0]] {
            for f in [0.0f32, 0.0, 0.0, uv[0], uv[1], 0.0, 0.0, 0.0] {
                vd.extend_from_slice(&f.to_le_bytes());
            }
        }
        Geometry {
            vertex_data: vd,
            stride: 32,
            indices: vec![0, 1, 2],
            tail_block: 0,
            tail: vec![],
        }
    }

    #[test]
    fn draws_a_triangle_and_refuses_bad_sizes() {
        let png = uv_png(&tri(), 64).unwrap();
        assert_eq!(&png[..4], b"\x89PNG");
        assert!(uv_png(&tri(), 0).is_err());
        assert!(uv_png(&tri(), 9000).is_err());
        let mut empty = tri();
        empty.indices.clear();
        assert!(uv_png(&empty, 8).is_err());
        // An index past the vertices and non-finite coordinates are skipped, not a panic.
        let mut bad = tri();
        bad.indices = vec![0, 1, 99];
        assert!(uv_png(&bad, 8).is_ok());
    }
}
