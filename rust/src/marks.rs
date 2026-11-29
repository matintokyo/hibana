//! Hold marks in the stone plane. The camera shader projects them, so a moving
//! camera does not rebuild the mesh. The mesh is rebuilt only when the mark
//! itself changes.

use crate::sim::Platform;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct PlaneVert {
    pub xz: [f32; 2],
    pub color: [f32; 4],
}

pub fn paint(slots: [&Platform; 3], fade: f32, held: bool, cleared: bool) -> Vec<PlaneVert> {
    if fade < 0.05 {
        return Vec::new();
    }
    let s0 = slots[0];
    let s1 = slots[1];
    let s2 = slots[2];
    let p0 = [s0.x, s0.z];
    let p2 = [s2.x, s2.z];
    let span = [p2[0] - p0[0], p2[1] - p0[1]];
    let len2 = span[0] * span[0] + span[1] * span[1];
    if len2 < 0.01 {
        return Vec::new();
    }
    let len = len2.sqrt();
    let d = [span[0] / len, span[1] / len];
    let n = [-d[1], d[0]];
    let rad = s0.r.min(s1.r).min(s2.r);
    let scale = rad / 1.10;
    let half_g = 0.18 * scale;
    let half_i = 0.10 * scale;
    let fringe = 0.03 * scale;
    let ring_r = 0.44 * scale;
    let back = 0.36 * scale;
    let spread = 0.26 * scale;
    let point = 0.32 * scale;
    let gcol = if cleared {
        [0.20, 0.48, 0.28, 0.94 * fade]
    } else {
        [0.58, 0.30, 0.24, fade]
    };
    let icol = if cleared {
        [0.50, 0.96, 0.64, fade]
    } else if held {
        [1.0, 0.34, 0.12, fade]
    } else {
        [0.84, 0.16, 0.07, fade]
    };
    let origin = add(p0, mul(d, point));
    let tip_l = add(add(p0, mul(d, -back)), mul(n, spread));
    let tip_r = add(add(p0, mul(d, -back)), mul(n, -spread));
    let shaft_end = add(p2, mul(d, -(ring_r - half_i * 0.45)));
    let stones = [s0, s1, s2];
    let mut out = Vec::with_capacity(400);
    stroke(&mut out, tip_l, past(tip_l, origin, half_g), half_g, half_i, fringe, gcol, icol, &stones);
    stroke(&mut out, tip_r, past(tip_r, origin, half_g), half_g, half_i, fringe, gcol, icol, &stones);
    stroke(&mut out, add(origin, mul(d, -half_g)), shaft_end, half_g, half_i, fringe, gcol, icol, &stones);
    ring(&mut out, p2, ring_r, half_g, fringe, gcol);
    ring(&mut out, p2, ring_r, half_i, fringe, icol);
    out
}

fn stroke(
    out: &mut Vec<PlaneVert>,
    a: [f32; 2],
    b: [f32; 2],
    half_g: f32,
    half_i: f32,
    fringe: f32,
    gcol: [f32; 4],
    icol: [f32; 4],
    stones: &[&Platform; 3],
) {
    for stone in stones {
        let Some((c0, c1)) = clip_segment(a, b, [stone.x, stone.z], stone.r * 0.98) else {
            continue;
        };
        strip(out, c0, c1, half_g, fringe, gcol);
        strip(out, c0, c1, half_i, fringe, icol);
    }
}

fn clip_segment(a: [f32; 2], b: [f32; 2], c: [f32; 2], rad: f32) -> Option<([f32; 2], [f32; 2])> {
    let planes = [
        [1.0, 1.0, rad + c[0] + c[1]],
        [-1.0, 1.0, rad - c[0] + c[1]],
        [1.0, -1.0, rad + c[0] - c[1]],
        [-1.0, -1.0, rad - c[0] - c[1]],
    ];
    let mut seg = (a, b);
    for plane in planes {
        seg = clip_half(seg.0, seg.1, plane[0], plane[1], plane[2])?;
    }
    Some(seg)
}

fn clip_half(a: [f32; 2], b: [f32; 2], nx: f32, nz: f32, limit: f32) -> Option<([f32; 2], [f32; 2])> {
    let da = nx * a[0] + nz * a[1] - limit;
    let db = nx * b[0] + nz * b[1] - limit;
    let ain = da <= 0.0001;
    let bin = db <= 0.0001;
    if ain && bin {
        return Some((a, b));
    }
    if !ain && !bin {
        return None;
    }
    let t = (da / (da - db)).clamp(0.0, 1.0);
    let hit = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
    if ain { Some((a, hit)) } else { Some((hit, b)) }
}

fn strip(out: &mut Vec<PlaneVert>, a: [f32; 2], b: [f32; 2], half_w: f32, fringe: f32, col: [f32; 4]) {
    let dir = [b[0] - a[0], b[1] - a[1]];
    let length = (dir[0] * dir[0] + dir[1] * dir[1]).sqrt();
    if length < 0.02 {
        return;
    }
    let dir = [dir[0] / length, dir[1] / length];
    let nrm = [-dir[1], dir[0]];
    let clear = [col[0], col[1], col[2], 0.0];
    let mut pts = [[0.0; 2]; 8];
    let mut cols = [[0.0; 4]; 8];
    for (k, p) in [a, b].into_iter().enumerate() {
        let o = k * 4;
        pts[o] = add(p, mul(nrm, half_w + fringe));
        pts[o + 1] = add(p, mul(nrm, half_w));
        pts[o + 2] = add(p, mul(nrm, -half_w));
        pts[o + 3] = add(p, mul(nrm, -(half_w + fringe)));
        cols[o] = clear;
        cols[o + 1] = col;
        cols[o + 2] = col;
        cols[o + 3] = clear;
    }
    let fringe_idx = [0, 4, 5, 0, 5, 1, 3, 2, 6, 3, 6, 7];
    let core_idx = [1, 5, 6, 1, 6, 2];
    for i in fringe_idx {
        out.push(PlaneVert { xz: pts[i], color: cols[i] });
    }
    for i in core_idx {
        out.push(PlaneVert { xz: pts[i], color: cols[i] });
    }
}

fn ring(out: &mut Vec<PlaneVert>, c: [f32; 2], radius: f32, half_w: f32, fringe: f32, col: [f32; 4]) {
    let steps = 28;
    let clear = [col[0], col[1], col[2], 0.0];
    let inner = (radius - half_w - fringe).max(0.02);
    let mut pts = vec![[0.0; 2]; steps * 4];
    let mut cols = vec![[0.0; 4]; steps * 4];
    for i in 0..steps {
        let ang = std::f32::consts::TAU * i as f32 / steps as f32;
        let dir = [ang.cos(), ang.sin()];
        let o = i * 4;
        pts[o] = add(c, mul(dir, radius + half_w + fringe));
        pts[o + 1] = add(c, mul(dir, radius + half_w));
        pts[o + 2] = add(c, mul(dir, radius - half_w));
        pts[o + 3] = add(c, mul(dir, inner));
        cols[o] = clear;
        cols[o + 1] = col;
        cols[o + 2] = col;
        cols[o + 3] = clear;
    }
    for i in 0..steps {
        let a = i * 4;
        let b = ((i + 1) % steps) * 4;
        for idx in [a, b, b + 1, a, b + 1, a + 1, a + 3, a + 2, b + 2, a + 3, b + 2, b + 3, a + 1, b + 1, b + 2, a + 1, b + 2, a + 2] {
            out.push(PlaneVert { xz: pts[idx], color: cols[idx] });
        }
    }
}

fn add(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] + b[0], a[1] + b[1]]
}

fn mul(a: [f32; 2], s: f32) -> [f32; 2] {
    [a[0] * s, a[1] * s]
}

fn past(a: [f32; 2], b: [f32; 2], extra: f32) -> [f32; 2] {
    let d = [b[0] - a[0], b[1] - a[1]];
    let len = (d[0] * d[0] + d[1] * d[1]).sqrt().max(0.0001);
    [b[0] + d[0] / len * extra, b[1] + d[1] / len * extra]
}
