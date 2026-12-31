//! IR68 3D. Opérations sur entiers signés de 16 bits, accumulateurs 32 bits.
#![no_std]
extern crate self as ir68_3d;
pub type V = [i16; 3];
pub type Wide = [i32; 3];
pub type Matrix = [V; 3];
#[inline(always)]
fn p(x: i16, y: i16) -> i32 {
    #[cfg(target_arch = "m68k")]
    unsafe {
        extern "C" {
            fn ir68_mul16(a: i32, b: i32) -> i32;
        }
        ir68_mul16(x as i32, y as i32)
    }
    #[cfg(not(target_arch = "m68k"))]
    {
        (x as i32) * (y as i32)
    }
}
#[inline(always)]
pub fn dot(a: V, b: V) -> i32 {
    p(a[0], b[0])
        .wrapping_add(p(a[1], b[1]))
        .wrapping_add(p(a[2], b[2]))
}
/// Sommes doublées modulo 2^32. Le mot haut est le résultat Q15.
#[inline(always)]
pub fn rows(m: Matrix, v: V) -> Wide {
    [
        dot(m[0], v).wrapping_mul(2),
        dot(m[1], v).wrapping_mul(2),
        dot(m[2], v).wrapping_mul(2),
    ]
}
#[inline(always)]
pub fn columns(m: Matrix, v: V) -> Wide {
    let [a, b, c] = m;
    rows(
        [[a[0], b[0], c[0]], [a[1], b[1], c[1]], [a[2], b[2], c[2]]],
        v,
    )
}
#[inline(always)]
pub fn high(v: Wide) -> V {
    [
        (v[0] >> 16) as i16,
        (v[1] >> 16) as i16,
        (v[2] >> 16) as i16,
    ]
}
/// Transformation affine, translation avant réduction et changement d'axes.
#[inline(always)]
pub fn affine(m: Matrix, v: V, t: Wide) -> Wide {
    let a = dot(m[0], v).wrapping_add(t[0]) >> 16;
    let b = dot(m[1], v).wrapping_add(t[1]) >> 16;
    let c = dot(m[2], v).wrapping_add(t[2]) >> 16;
    [c, a, -b]
}
#[inline(always)]
pub fn cross(a: V, b: V) -> Wide {
    [
        p(a[1], b[2]).wrapping_sub(p(a[2], b[1])),
        p(a[2], b[0]).wrapping_sub(p(a[0], b[2])),
        p(a[0], b[1]).wrapping_sub(p(a[1], b[0])),
    ]
}
/// Double aire orientée modulo 2^32. La retenue observée correspond à une aire <= 0.
#[inline(always)]
pub fn area(x: [i16; 6]) -> i32 {
    let [a, b, c, d, e, f] = x;
    p(a, d)
        .wrapping_sub(p(b, c))
        .wrapping_add(p(c, f))
        .wrapping_sub(p(d, e))
        .wrapping_add(p(e, b))
        .wrapping_sub(p(f, a))
}
/// Combine deux lignes d'une base avec un couple de coefficients Q14.
#[inline(always)]
pub fn basis(a: V, b: V, s: i16, c: i16) -> V {
    [
        (p(c, a[1]).wrapping_sub(p(s, b[1])) >> 14) as i16,
        (p(c, a[2]).wrapping_sub(p(s, b[2])) >> 14) as i16,
        (p(s, a[0]).wrapping_add(p(c, b[0])) >> 14) as i16,
    ]
}
/// Projection en pixels logiques. La profondeur 1…511 est vérifiée avant accès.
/// Focale de 64. Décalage de 8 bits au lieu de DIVS dans la boucle.
const fn reciprocals() -> [i16; 512] {
    let mut t = [0; 512];
    let mut k = 1;
    while k < 512 {
        t[k] = ((16384 + k / 2) / k) as i16;
        k += 1;
    }
    t
}
const INV: [i16; 512] = reciprocals();
#[inline(always)]
pub fn project(v: V) -> Option<[i16; 2]> {
    if v[2] < 1 || v[2] > 511 {
        return None;
    }
    let w = unsafe { *INV.get_unchecked(v[2] as usize) };
    let x = 80 + (p(v[0], w) >> 8);
    let y = 42 - (p(v[1], w) >> 8);
    if x < 0 || x >= 160 || y < 0 || y >= 84 {
        return None;
    }
    Some([x as i16, y as i16])
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn facing() {
        assert_eq!(area([0, 0, 1, 0, 0, 1]), 1);
        assert_eq!(area([0, 0, 0, 1, 1, 0]), -1);
        assert_eq!(area([1; 6]), 0);
    }
    #[test]
    fn handed() {
        assert_eq!(cross([1, 0, 0], [0, 1, 0]), [0, 0, 1]);
    }
    #[test]
    fn limit() {
        assert_eq!(affine([[0; 3]; 3], [0; 3], [0, i32::MIN, 0]), [0, 0, 32768]);
    }
    #[test]
    fn proj() {
        assert_eq!(project([32, 32, 64]), Some([112, 10]));
        for z in [-2, 0, 512, 32767] {
            assert_eq!(project([1, 1, z]), None)
        }
    }
    #[test]
    fn fixed() {
        assert_eq!(basis([1, 2, -3], [4, 5, 6], 0, 16384), [2, -3, 4]);
    }
    #[test]
    fn matrix() {
        let m = [[1, 2, 3], [4, 5, 6], [7, 8, 9]];
        assert_eq!(rows(m, [1, 0, 0]), [2, 8, 14]);
        assert_eq!(columns(m, [1, 0, 0]), [2, 4, 6]);
    }
}

pub mod rom24;
pub mod flat_runs;
pub mod near_cut;
pub mod placement;
pub mod projection_batch;
#[cfg(not(target_arch = "m68k"))]
pub mod vertex_plan;
#[cfg(not(target_arch = "m68k"))]
pub mod fix_search;
pub mod flight;
pub mod combat;
#[cfg(target_arch = "m68k")]
pub mod video;

#[cfg(not(target_arch = "m68k"))]
pub mod tiles;
pub mod scb1;
pub mod zoom5;
#[cfg(not(target_arch = "m68k"))]
pub mod motif;
#[cfg(not(target_arch = "m68k"))]
pub mod palette;
pub mod upload;

#[cfg(ir68_frontier)]
pub mod galaxy;
pub mod navigation;

#[cfg(not(target_arch = "m68k"))]
extern crate std;
pub mod orbit;

pub mod approach;
pub mod city;
pub mod splice;
pub mod fixpack;
pub mod tracks;
pub mod wallmarks;
pub mod surface_id;
pub mod facade;
pub mod globe;
#[cfg(not(target_arch = "m68k"))]
pub mod atlas;
pub mod edge;
pub mod landing;
#[cfg(not(target_arch = "m68k"))]
pub mod render;
pub mod model;
pub mod physics;
pub mod collision;
pub mod surface;
pub mod dock;
pub mod universe;

#[cfg(not(target_arch = "m68k"))]
pub mod compact;

pub mod director;

#[cfg(not(target_arch="m68k"))]
pub mod calculus;

pub mod polygon;
pub mod scanline;
pub mod coverage;
pub mod transfer;
pub mod visibility;
pub mod projection;
pub mod perspective;
pub mod plane_depth;
pub mod mirror;
pub mod clipping;
pub mod bands;
pub mod fixed;
#[cfg(any(not(target_arch="m68k"), ir68_batch))]
pub mod batch;
pub mod geometry;
pub mod camera;
pub mod pose;
pub mod profile;
pub mod interval;
pub mod space;

pub mod budget;
pub mod mask16;
pub mod planes;
pub mod plane_uv;
pub mod fill;

pub mod fixmap;
pub mod video_budget;

pub mod strips;
pub mod routing;

pub mod compositor;
pub mod anchor;
pub mod stream;
pub mod cover;
pub mod occlusion;
pub mod capture;
pub mod stacked;
pub mod depth;
pub mod sectors;
pub mod refine;
pub mod patterns;
pub mod witness;
pub mod angular;
pub mod replay;
pub mod layers;
pub mod domain;
pub mod prefix;
pub mod tails;
pub mod pairs;
pub mod pair_program;
pub mod pair_cart;
pub mod timeline;
pub mod pressure;
pub mod edges;
pub mod pose_index;
pub mod range_index;
pub mod detail;
pub mod trials;
pub mod contract;
pub mod reuse;
pub mod scene;
pub mod horizon;
pub mod primitives;
pub mod dictionary;
pub mod columns;
pub mod adaptive;
pub mod panels;
pub mod sortie;

pub mod pacing;
pub mod street;
pub mod ribbon;
pub mod billboard;
pub mod hold;

pub mod relight;

mod span_step;
pub mod solid;

pub mod section;
pub mod bevel;
pub mod microgrid;
pub mod raster;
pub mod columns_fine;
pub mod fine_scene;
pub mod word_table;

pub mod octant;
pub mod ground_light;

pub mod sprite_cover;
#[cfg(not(target_arch="m68k"))]
pub mod sprite_mask;
