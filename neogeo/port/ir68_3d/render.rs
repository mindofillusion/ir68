//! Outils de construction 3D. Caméra orthonormée, découpage au plan proche,
//! profondeur inverse, surfaces planes opaques et ombres projetées.
use std::{vec, vec::Vec};
#[derive(Clone, Copy, Debug)]
pub struct V(pub f64, pub f64, pub f64);
impl std::ops::Add for V {
    type Output = Self;
    fn add(self, q: Self) -> Self {
        V(self.0 + q.0, self.1 + q.1, self.2 + q.2)
    }
}
impl std::ops::Sub for V {
    type Output = Self;
    fn sub(self, q: Self) -> Self {
        V(self.0 - q.0, self.1 - q.1, self.2 - q.2)
    }
}
impl std::ops::Mul<f64> for V {
    type Output = Self;
    fn mul(self, k: f64) -> Self {
        V(self.0 * k, self.1 * k, self.2 * k)
    }
}
impl V {
    pub fn dot(self, q: Self) -> f64 {
        self.0 * q.0 + self.1 * q.1 + self.2 * q.2
    }
    pub fn cross(self, q: Self) -> Self {
        V(
            self.1 * q.2 - self.2 * q.1,
            self.2 * q.0 - self.0 * q.2,
            self.0 * q.1 - self.1 * q.0,
        )
    }
    pub fn unit(self) -> Self {
        let len = self.dot(self).sqrt();
        assert!(len > 1e-10);
        self * (1. / len)
    }
    pub fn yaw(self, a: f64) -> Self {
        V(
            self.0 * a.cos() + self.2 * a.sin(),
            self.1,
            self.2 * a.cos() - self.0 * a.sin(),
        )
    }
    pub fn roll(self, a: f64) -> Self {
        V(
            self.0 * a.cos() - self.1 * a.sin(),
            self.0 * a.sin() + self.1 * a.cos(),
            self.2,
        )
    }
    pub fn pitch(self, a: f64) -> Self {
        V(
            self.0,
            self.1 * a.cos() + self.2 * a.sin(),
            self.2 * a.cos() - self.1 * a.sin(),
        )
    }
    pub fn shadow(self, light: Self) -> Self {
        self - light * (self.1 / light.1)
    }
}
#[derive(Clone, Copy)]
pub struct Camera {
    pub eye: V,
    pub right: V,
    pub up: V,
    pub forward: V,
    pub focal: f64,
    pub cx: f64,
    pub cy: f64,
}
impl Camera {
    pub fn look(eye: V, target: V, focal: f64, cx: f64, cy: f64) -> Self {
        let forward = (target - eye).unit();
        let right = V(0., 1., 0.).cross(forward).unit();
        let up = forward.cross(right);
        Self {
            eye,
            right,
            up,
            forward,
            focal,
            cx,
            cy,
        }
    }
    pub fn view(&self, w: V) -> V {
        let p = w - self.eye;
        V(p.dot(self.right), p.dot(self.up), p.dot(self.forward))
    }
    pub fn pixel(&self, v: V) -> V {
        let z = 1. / v.2;
        V(
            self.cx + self.focal * v.0 * z,
            self.cy - self.focal * v.1 * z,
            z,
        )
    }
    pub fn ray(&self, x: f64, y: f64) -> V {
        self.forward
            + self.right * ((x - self.cx) / self.focal)
            + self.up * ((self.cy - y) / self.focal)
    }
}
pub struct Canvas {
    pub w: usize,
    pub h: usize,
    pub camera: Camera,
    pub buf: Vec<u8>,
    pub depth: Vec<f64>,
}
impl Canvas {
    pub fn new(w: usize, h: usize, camera: Camera) -> Self {
        Self {
            w,
            h,
            camera,
            buf: vec![0; w * h],
            depth: vec![0.; w * h],
        }
    }
    pub fn tri(&mut self, a: V, b: V, c: V, col: u8) {
        let ab = b - a;
        let ac = c - a;
        let area = ab.0 * ac.1 - ac.0 * ab.1;
        if area.abs() < 0.035 {
            return;
        }
        let lx = a.0.min(b.0).min(c.0).max(0.) as usize;
        let rx = (a.0.max(b.0).max(c.0) + 1.).min(self.w as f64) as usize;
        let ly = a.1.min(b.1).min(c.1).max(0.) as usize;
        let ry = (a.1.max(b.1).max(c.1) + 1.).min(self.h as f64) as usize;
        let inv = 1. / area;
        for y in ly..ry {
            let dy = y as f64 + 0.5 - a.1;
            for x in lx..rx {
                let dx = x as f64 + 0.5 - a.0;
                let u = (dx * ac.1 - dy * ac.0) * inv;
                let v = (ab.0 * dy - ab.1 * dx) * inv;
                if u >= -1e-6 && v >= -1e-6 && u + v <= 1.000001 {
                    let z = a.2 + u * ab.2 + v * ac.2;
                    let k = y * self.w + x;
                    if z >= self.depth[k] - 1e-10 {
                        self.buf[k] = col;
                        self.depth[k] = z;
                    }
                }
            }
        }
    }
    pub fn poly(&mut self, p: &[V], col: u8) {
        const NEAR: f64 = 0.35;
        assert!(p.len() >= 3 && p.len() <= 16);
        let mut q = [V(0., 0., 0.); 32];
        let mut n = 0;
        let mut last = self.camera.view(*p.last().unwrap());
        for &point in p {
            let cur = self.camera.view(point);
            if (cur.2 >= NEAR) != (last.2 >= NEAR) {
                q[n] = self
                    .camera
                    .pixel(last + (cur - last) * ((NEAR - last.2) / (cur.2 - last.2)));
                n += 1;
            }
            if cur.2 >= NEAR {
                q[n] = self.camera.pixel(cur);
                n += 1;
            }
            last = cur;
        }
        for i in 2..n {
            self.tri(q[0], q[i - 1], q[i], col);
        }
    }
    pub fn quad(&mut self, a: V, b: V, c: V, d: V, k: u8) {
        self.poly(&[a, b, c, d], k);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn cam() -> Camera {
        Camera::look(V(0., 0., 0.), V(0., 0., 1.), 60., 32., 32.)
    }
    #[test]
    fn projection() {
        let c = cam();
        let p = c.pixel(c.view(c.ray(21., 41.) * 5.));
        assert!((p.0 - 21.).abs() + (p.1 - 41.).abs() < 1e-6);
    }
    #[test]
    fn hidden() {
        let mut f = Canvas::new(64, 64, cam());
        for z in [2, 3] {
            let t = z as f64;
            f.poly(&[V(-1., -1., t), V(1., -1., t), V(0., 1., t)], z);
        }
        assert_eq!(f.buf[32 * 64 + 32], 2);
    }
    #[test]
    fn clipped() {
        let mut f = Canvas::new(64, 64, cam());
        f.poly(&[V(-1., -1., 2.), V(1., -1., 2.), V(0., 1., -0.1)], 1);
        assert!(f.buf.contains(&1));
    }
    #[test]
    fn ground_contact() {
        for h in 0..64 {
            let p = V(3., h as f64, -2.);
            assert_eq!(p.shadow(V(1., 1., 1.)).1, 0.);
        }
    }
}
