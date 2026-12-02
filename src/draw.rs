//! What a frame is allowed to draw. Empty batches are not uploaded.

use crate::marks::PlaneVert;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Cam {
    pub view: [f32; 2],
    pub cam_xz: [f32; 2],
    pub pix: [f32; 2],
    pub anchor: [f32; 2],
    pub shake: [f32; 2],
    pub zoom_pad: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Sky {
    pub resolution: [f32; 2],
    pub time: f32,
    pub pad0: f32,
    pub top: [f32; 4],
    pub bottom: [f32; 4],
    pub moon: [f32; 4],
    pub glow: [f32; 4],
    pub moon_center: [f32; 2],
    pub moon_radius: f32,
    pub grain: f32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Inst {
    pub center: [f32; 2],
    pub size: [f32; 2],
    pub uv: [f32; 4],
    pub color: [f32; 4],
    /// x rotation radians, y quiet amount or corner radius, z mode, w unused.
    pub rot_quiet_mode_pad: [f32; 4],
}

#[derive(Clone, Copy)]
pub struct Sprite {
    pub inst: Inst,
    pub tex: u8,
    pub add: bool,
}

pub struct Layer {
    pub sprites: Vec<Sprite>,
}

impl Layer {
    pub fn new() -> Self {
        Self { sprites: Vec::with_capacity(256) }
    }

    pub fn clear(&mut self) {
        self.sprites.clear();
    }
}

pub struct Frame {
    pub cam: Cam,
    pub sky: Sky,
    pub back: Layer,
    pub front: Layer,
    pub hud: Layer,
    pub plane: Vec<PlaneVert>,
    pub act: usize,
}

impl Frame {
    pub fn new() -> Self {
        Self {
            cam: bytemuck::Zeroable::zeroed(),
            sky: bytemuck::Zeroable::zeroed(),
            back: Layer::new(),
            front: Layer::new(),
            hud: Layer::new(),
            plane: Vec::with_capacity(2048),
            act: 0,
        }
    }

    pub fn clear(&mut self) {
        self.back.clear();
        self.front.clear();
        self.hud.clear();
        self.plane.clear();
    }
}

pub const TEX_PROPS: u8 = 0;
pub const TEX_FONT: u8 = 1;
pub const TEX_TILE: u8 = 2;
pub const TEX_ARCH: u8 = 3;
pub const TEX_FAR: u8 = 4;
pub const TEX_NEAR: u8 = 5;
pub const TEX_MIST: u8 = 6;
