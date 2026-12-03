//! Tether marks, cut into the stone plane. The camera shader projects
//! them, so a moving camera does not rebuild the mesh. The mesh is rebuilt
//! only when the mark itself changes.
//!
//! A line runs across three stones on a straight: a circle on the first
//! stone, where the press begins, and a square on the last, where it ends,
//! joined by a channel. All of it sits in a dark lane that spans the stones.
//! The shader sends a pulse of light from the circle to the square, and turns
//! the stretch the spark held across green.

use crate::sim::Platform;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct PlaneVert {
    pub xz: [f32; 2],
    pub color: [f32; 4],
    /// x: how far along the line, 0 at the circle to 1 past the square.
    /// y, z: the held stretch in world z, empty when y > z.
    /// w: 0 for the lane, which does not glow; 1 for lit strokes.
    pub line: [f32; 4],
}

const LANE: f32 = 0.0;
const LIT: f32 = 1.0;

pub fn paint(slots: [&Platform; 3], fade: f32, hold: Option<(f32, f32)>) -> Vec<PlaneVert> {
    if fade < 0.05 {
        return Vec::new();
    }
    let p0 = [slots[0].x, slots[0].z];
    let p2 = [slots[2].x, slots[2].z];
    let span = [p2[0] - p0[0], p2[1] - p0[1]];
    let len = (span[0] * span[0] + span[1] * span[1]).sqrt();
    if len < 0.1 {
        return Vec::new();
    }
    let d = [span[0] / len, span[1] / len];
    let n = [-d[1], d[0]];
    // A stone is a square turned to the track. This is half its side.
    let half = slots.iter().map(|s| s.r).fold(f32::MAX, f32::min) / std::f32::consts::SQRT_2;
    let circle = 0.34 * half;
    let square = 0.30 * half;
    let start = -0.86 * half;
    let end = len + 0.86 * half;
    let (from, to) = hold.unwrap_or((1.0, 0.0));
    let mut mesh = Mesh { out: Vec::with_capacity(1200), p0, d, start, length: end - start, from, to };

    let at = |s: f32, t: f32| [p0[0] + d[0] * s + n[0] * t, p0[1] + d[1] * s + n[1] * t];
    let lane = [0.05, 0.03, 0.04, 0.62 * fade];
    mesh.band(at(start, 0.0), at(end, 0.0), 0.46 * half, 0.06 * half, lane, LANE);

    let ember = [0.95, 0.30, 0.12];
    let halo = [ember[0], ember[1], ember[2], 0.26 * fade];
    let core = [ember[0], ember[1], ember[2], fade];
    let corners = [at(len - square, -square), at(len + square, -square), at(len + square, square), at(len - square, square)];
    let channel = (at(circle, 0.0), at(len - square, 0.0));
    for (w, f, col) in [(0.15 * half, 0.13 * half, halo), (0.05 * half, 0.025 * half, core)] {
        mesh.ring(p0, circle, w, f, col);
        mesh.band(channel.0, channel.1, w, f, col, LIT);
        for k in 0..4 {
            mesh.band(corners[k], corners[(k + 1) % 4], w, f, col, LIT);
        }
    }
    mesh.out
}

struct Mesh {
    out: Vec<PlaneVert>,
    p0: [f32; 2],
    d: [f32; 2],
    start: f32,
    length: f32,
    from: f32,
    to: f32,
}

impl Mesh {
    fn vert(&mut self, p: [f32; 2], color: [f32; 4], kind: f32) {
        let s = (p[0] - self.p0[0]) * self.d[0] + (p[1] - self.p0[1]) * self.d[1];
        let u = (s - self.start) / self.length;
        self.out.push(PlaneVert { xz: p, color, line: [u, self.from, self.to, kind] });
    }

    /// A straight stroke with soft edges, extended at the ends so corners close.
    fn band(&mut self, a: [f32; 2], b: [f32; 2], half_w: f32, fringe: f32, col: [f32; 4], kind: f32) {
        let dir = [b[0] - a[0], b[1] - a[1]];
        let length = (dir[0] * dir[0] + dir[1] * dir[1]).sqrt();
        if length < 0.01 {
            return;
        }
        let dir = [dir[0] / length, dir[1] / length];
        let a = add(a, mul(dir, -half_w));
        let b = add(b, mul(dir, half_w));
        let nrm = [-dir[1], dir[0]];
        let clear = [col[0], col[1], col[2], 0.0];
        let rows = [(half_w + fringe, clear), (half_w, col), (-half_w, col), (-(half_w + fringe), clear)];
        for k in 0..3 {
            let (o0, c0) = rows[k];
            let (o1, c1) = rows[k + 1];
            let quad = [
                (add(a, mul(nrm, o0)), c0),
                (add(b, mul(nrm, o0)), c0),
                (add(b, mul(nrm, o1)), c1),
                (add(a, mul(nrm, o1)), c1),
            ];
            for i in [0, 1, 2, 0, 2, 3] {
                self.vert(quad[i].0, quad[i].1, kind);
            }
        }
    }

    fn ring(&mut self, c: [f32; 2], radius: f32, half_w: f32, fringe: f32, col: [f32; 4]) {
        let steps = 32;
        let clear = [col[0], col[1], col[2], 0.0];
        let rows = [(radius + half_w + fringe, clear), (radius + half_w, col), ((radius - half_w).max(0.0), col), ((radius - half_w - fringe).max(0.0), clear)];
        for i in 0..steps {
            let a0 = std::f32::consts::TAU * i as f32 / steps as f32;
            let a1 = std::f32::consts::TAU * (i + 1) as f32 / steps as f32;
            let (u0, u1) = ([a0.cos(), a0.sin()], [a1.cos(), a1.sin()]);
            for k in 0..3 {
                let (r0, c0) = rows[k];
                let (r1, c1) = rows[k + 1];
                let quad = [(add(c, mul(u0, r0)), c0), (add(c, mul(u1, r0)), c0), (add(c, mul(u1, r1)), c1), (add(c, mul(u0, r1)), c1)];
                for j in [0, 1, 2, 0, 2, 3] {
                    self.vert(quad[j].0, quad[j].1, LIT);
                }
            }
        }
    }
}

fn add(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] + b[0], a[1] + b[1]]
}

fn mul(a: [f32; 2], s: f32) -> [f32; 2] {
    [a[0] * s, a[1] * s]
}

/// A bend's Perfect zone on the stone: a soft filled disk with a bright
/// ring at `radius` around `center`, in stone units. It breathes with `pulse`.
pub fn zone(center: [f32; 2], radius: f32, fade: f32, pulse: f32) -> Vec<PlaneVert> {
    if fade < 0.05 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(48 * 9);
    let steps = 48;
    let fill = [1.0, 0.86, 0.52, (0.16 + 0.10 * pulse) * fade];
    let edge = [1.0, 0.92, 0.70, (0.65 + 0.3 * pulse) * fade];
    let clear = [edge[0], edge[1], edge[2], 0.0];
    let flat = [0.0; 4];
    let half = 0.022;
    let soft = 0.02;
    for k in 0..steps {
        let a0 = std::f32::consts::TAU * k as f32 / steps as f32;
        let a1 = std::f32::consts::TAU * (k + 1) as f32 / steps as f32;
        let at = |a: f32, r: f32| [center[0] + a.cos() * r, center[1] + a.sin() * r];
        let v = |p: [f32; 2], c: [f32; 4]| PlaneVert { xz: p, color: c, line: flat };
        // The fill.
        out.push(v(center, fill));
        out.push(v(at(a0, radius - half), fill));
        out.push(v(at(a1, radius - half), fill));
        // The ring, with soft edges inside and out.
        let rows = [(radius - half - soft, clear), (radius - half, edge), (radius + half, edge), (radius + half + soft, clear)];
        for w in 0..3 {
            let (r0, c0) = rows[w];
            let (r1, c1) = rows[w + 1];
            out.push(v(at(a0, r0), c0));
            out.push(v(at(a1, r0), c0));
            out.push(v(at(a1, r1), c1));
            out.push(v(at(a0, r0), c0));
            out.push(v(at(a1, r1), c1));
            out.push(v(at(a0, r1), c1));
        }
    }
    out
}
