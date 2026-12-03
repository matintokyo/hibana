//! Pictures and glyphs are rasterized once, while the game is loading.
//! Drawing later only places rectangles.

use std::collections::HashMap;

pub struct Image {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Copy)]
pub struct Glyph {
    pub uv: [f32; 4],
    pub w: f32,
    pub h: f32,
    pub advance: f32,
    pub x0: f32,
    pub y0: f32,
}

pub struct Art {
    pub props: Image,
    pub prop_uv: HashMap<&'static str, [f32; 4]>,
    pub font: Image,
    pub glyphs: HashMap<(char, u16), Glyph>,
    pub line_height: HashMap<u16, f32>,
    pub tiles: [Image; 4],
    pub arches: [Image; 4],
    pub ridge_far: Image,
    pub ridge_near: Image,
    pub mist: Image,
}

const SCALE: f32 = 3.0;
const SIZES: [u16; 7] = [16, 20, 22, 26, 32, 48, 64];

pub fn load() -> Art {
    let mut shelf = Shelf::new(2048, 2048);
    let mut prop_uv = HashMap::new();
    for (name, bytes) in PROPS {
        let img = decode(bytes);
        let uv = shelf.blit_image(&img).unwrap_or([0.0, 0.0, 1.0, 1.0]);
        prop_uv.insert(*name, uv);
    }
    // A white pixel for flat panels.
    let white = Image { w: 4, h: 4, rgba: vec![255; 4 * 16] };
    let uv = shelf.blit_image(&white).unwrap_or([0.0, 0.0, 1.0, 1.0]);
    prop_uv.insert("white", uv);
    let props = shelf.finish();

    let bold = fontdue::Font::from_bytes(
        include_bytes!("../assets/fonts/Inter-Bold.ttf") as &[u8],
        fontdue::FontSettings::default(),
    )
    .expect("bold font");
    let med = fontdue::Font::from_bytes(
        include_bytes!("../assets/fonts/Inter-Medium.ttf") as &[u8],
        fontdue::FontSettings::default(),
    )
    .expect("medium font");

    let mut font_shelf = Shelf::new(2048, 2048);
    let mut glyphs = HashMap::new();
    let mut line_height = HashMap::new();
    let chars: Vec<char> = CHARSET.chars().collect();
    let digits: Vec<char> = "0123456789×.+-% ".chars().collect();
    for size in SIZES {
        let font = if size >= 32 { &bold } else { &med };
        let px = size as f32 * SCALE;
        if let Some(m) = font.horizontal_line_metrics(px) {
            line_height.insert(size, m.new_line_size / SCALE);
        }
        let set = if size >= 64 { &digits } else { &chars };
        for ch in set {
            let (metrics, bitmap) = font.rasterize(*ch, px);
            if metrics.width == 0 || metrics.height == 0 {
                glyphs.insert(
                    (*ch, size),
                    Glyph {
                        uv: [0.0; 4],
                        w: 0.0,
                        h: 0.0,
                        advance: metrics.advance_width / SCALE,
                        x0: 0.0,
                        y0: 0.0,
                    },
                );
                continue;
            }
            let mut rgba = vec![0u8; metrics.width * metrics.height * 4];
            for (i, cov) in bitmap.iter().enumerate() {
                rgba[i * 4] = 255;
                rgba[i * 4 + 1] = 255;
                rgba[i * 4 + 2] = 255;
                rgba[i * 4 + 3] = *cov;
            }
            let img = Image {
                w: metrics.width as u32,
                h: metrics.height as u32,
                rgba,
            };
            if let Some(uv) = font_shelf.blit_image(&img) {
                glyphs.insert(
                    (*ch, size),
                    Glyph {
                        uv,
                        w: metrics.width as f32 / SCALE,
                        h: metrics.height as f32 / SCALE,
                        advance: metrics.advance_width / SCALE,
                        x0: metrics.xmin as f32 / SCALE,
                        y0: metrics.ymin as f32 / SCALE,
                    },
                );
            }
        }
    }

    Art {
        props,
        prop_uv,
        font: font_shelf.finish(),
        glyphs,
        line_height,
        tiles: [
            decode(include_bytes!("../assets/sprites/tile_night.png")),
            decode(include_bytes!("../assets/sprites/tile_tide.png")),
            decode(include_bytes!("../assets/sprites/tile_storm.png")),
            decode(include_bytes!("../assets/sprites/tile_ember.png")),
        ],
        arches: [
            decode(include_bytes!("../assets/sprites/arch_night.png")),
            decode(include_bytes!("../assets/sprites/arch_tide.png")),
            decode(include_bytes!("../assets/sprites/arch_storm.png")),
            decode(include_bytes!("../assets/sprites/arch_ember.png")),
        ],
        ridge_far: decode(include_bytes!("../assets/sprites/ridge_far.png")),
        ridge_near: decode(include_bytes!("../assets/sprites/ridge_near.png")),
        mist: decode(include_bytes!("../assets/sprites/mist.png")),
    }
}

const CHARSET: &str = " ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789.,'\"!?-:;/&+×·%()[]—–…";

const PROPS: &[(&str, &[u8])] = &[
    ("spark", include_bytes!("../assets/sprites/spark.png")),
    ("glow", include_bytes!("../assets/sprites/glow.png")),
    ("gem", include_bytes!("../assets/sprites/gem.png")),
    ("bomb_rock", include_bytes!("../assets/sprites/bomb_rock.png")),
    ("bomb_glow", include_bytes!("../assets/sprites/bomb_glow.png")),
    ("stone_rim", include_bytes!("../assets/sprites/stone_rim.png")),
    ("tether_face", include_bytes!("../assets/sprites/tether_face.png")),
    ("lantern_off", include_bytes!("../assets/sprites/lantern_off.png")),
    ("lantern_on", include_bytes!("../assets/sprites/lantern_on.png")),
    ("shadow", include_bytes!("../assets/sprites/shadow.png")),
    ("ring", include_bytes!("../assets/sprites/ring.png")),
    ("mote", include_bytes!("../assets/sprites/mote.png")),
    ("kanji", include_bytes!("../assets/sprites/kanji.png")),
    ("moon", include_bytes!("../assets/sprites/moon.png")),
    ("vignette", include_bytes!("../assets/sprites/vignette.png")),
];

fn decode(bytes: &[u8]) -> Image {
    let img = image::load_from_memory(bytes).expect("png").to_rgba8();
    Image { w: img.width(), h: img.height(), rgba: img.into_raw() }
}

struct Shelf {
    w: u32,
    h: u32,
    x: u32,
    y: u32,
    row_h: u32,
    px: Vec<u8>,
}

impl Shelf {
    fn new(w: u32, h: u32) -> Self {
        Self { w, h, x: 1, y: 1, row_h: 0, px: vec![0; (w * h * 4) as usize] }
    }

    fn blit_image(&mut self, img: &Image) -> Option<[f32; 4]> {
        let (x, y) = self.alloc(img.w, img.h)?;
        for row in 0..img.h {
            let src = (row * img.w * 4) as usize;
            let dst = ((y + row) * self.w * 4 + x * 4) as usize;
            let n = (img.w * 4) as usize;
            self.px[dst..dst + n].copy_from_slice(&img.rgba[src..src + n]);
        }
        Some([
            x as f32 / self.w as f32,
            y as f32 / self.h as f32,
            (x + img.w) as f32 / self.w as f32,
            (y + img.h) as f32 / self.h as f32,
        ])
    }

    fn alloc(&mut self, w: u32, h: u32) -> Option<(u32, u32)> {
        if w == 0 || h == 0 {
            return Some((0, 0));
        }
        if self.x + w + 1 > self.w {
            self.y += self.row_h + 1;
            self.x = 1;
            self.row_h = 0;
        }
        if self.y + h + 1 > self.h {
            return None;
        }
        let at = (self.x, self.y);
        self.x += w + 1;
        self.row_h = self.row_h.max(h);
        Some(at)
    }

    fn finish(self) -> Image {
        Image { w: self.w, h: self.h, rgba: self.px }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_title_and_lesson_glyph_is_packed() {
        let art = load();
        let needed = "HIBANA Tap to veer Start How to play Scores Rifts Tethers The spark runs along the stones. One tap veers it. ×1";
        for size in [16u16, 20, 22, 26, 32, 48] {
            for ch in needed.chars() {
                assert!(art.glyphs.contains_key(&(ch, size)), "missing {ch:?} at {size}");
            }
        }
        for ch in "0123456789×".chars() {
            assert!(art.glyphs.contains_key(&(ch, 64)), "missing score glyph {ch:?}");
        }
    }

    #[test]
    fn every_picture_fits_in_the_atlas() {
        let art = load();
        for (name, _) in PROPS {
            assert_ne!(art.prop_uv[name], [0.0, 0.0, 1.0, 1.0], "{name} did not fit");
        }
    }
}
