// SPDX-License-Identifier: MIT
// Copyright (C) 1982 Bill Budge; Copyright (C) 2026 Stormwindsky
//! Procedurally drawn part bitmaps (the original bitmaps are not part of the
//! open-source release, so the artwork here is redrawn in the same spirit).

use crate::data::*;
use crate::gfx::*;

#[derive(Clone)]
pub struct Sprite {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u8>,
}

impl Sprite {
    pub fn new(w: i32, h: i32) -> Self {
        Sprite { w, h, px: vec![0; (w * h) as usize] }
    }
    pub fn set(&mut self, x: i32, y: i32, c: u8) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.px[(y * self.w + x) as usize] = c;
        }
    }
    pub fn get(&self, x: i32, y: i32) -> u8 {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.px[(y * self.w + x) as usize]
        } else {
            0
        }
    }
    pub fn ellipse(&mut self, x0: i32, y0: i32, w: i32, h: i32, c: u8) {
        let cx = x0 as f32 + w as f32 / 2.0;
        let cy = y0 as f32 + h as f32 / 2.0;
        let rx = w as f32 / 2.0;
        let ry = h as f32 / 2.0;
        for y in y0..y0 + h {
            for x in x0..x0 + w {
                let dx = (x as f32 + 0.5 - cx) / rx;
                let dy = (y as f32 + 0.5 - cy) / ry;
                if dx * dx + dy * dy <= 1.0 {
                    self.set(x, y, c);
                }
            }
        }
    }
    /// Thick segment with round ends, radius interpolated (pixel centres).
    pub fn capsule(&mut self, x0: f32, y0: f32, r0: f32, x1: f32, y1: f32, r1: f32, c: u8) {
        let (vx, vy) = (x1 - x0, y1 - y0);
        let len2 = vx * vx + vy * vy;
        for y in 0..self.h {
            for x in 0..self.w {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let t = if len2 > 0.0 { (((px - x0) * vx + (py - y0) * vy) / len2).clamp(0.0, 1.0) } else { 0.0 };
                let (qx, qy) = (x0 + t * vx, y0 + t * vy);
                let r = r0 + (r1 - r0) * t;
                let d = ((px - qx).powi(2) + (py - qy).powi(2)).sqrt();
                if d <= r {
                    self.set(x, y, c);
                }
            }
        }
    }
    pub fn poly(&mut self, pts: &[(i32, i32)], c: u8) {
        let (w, h) = (self.w, self.h);
        let px = &mut self.px;
        poly_scan(pts, |x, y| {
            if x >= 0 && y >= 0 && x < w && y < h {
                px[(y * w + x) as usize] = c;
            }
        });
    }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u8) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.set(xx, yy, c);
            }
        }
    }
    pub fn mirror(&self) -> Sprite {
        let mut s = Sprite::new(self.w, self.h);
        for y in 0..self.h {
            for x in 0..self.w {
                s.set(self.w - 1 - x, y, self.get(x, y));
            }
        }
        s
    }
}

pub fn flip_dims(small: bool) -> (i32, i32) {
    if small {
        (14, 11)
    } else {
        (21, 15)
    }
}

/// Flipper geometry for a frame in sprite coordinates:
/// (pivot x, pivot y, tip x, tip y, pivot radius, tip radius)
pub fn flip_geom(left: bool, small: bool, frame: i32) -> (f32, f32, f32, f32, f32, f32) {
    let (w, _) = flip_dims(small);
    let ang = (22.5 - 5.625 * frame as f32).to_radians(); // positive = tip down
    let (px, py, len, rp, rt) = if small { (3.0, 5.0, 8.5, 2.5, 1.5) } else { (3.5, 6.0, 14.5, 3.0, 2.0) };
    let (tx, ty) = (px + len * ang.cos(), py + len * ang.sin());
    if left {
        (px, py, tx, ty, rp, rt)
    } else {
        (w as f32 - px, py, w as f32 - tx, ty, rp, rt)
    }
}

pub fn frame_count(k: Kind) -> usize {
    match k {
        Kind::Flip { .. } => 8,
        Kind::Launcher => 5,
        Kind::Spin => 4,
        Kind::Ball => 1,
        Kind::Lane(_) | Kind::Gate(_) | Kind::Mag | Kind::Catch1 | Kind::PolyTpl(_) => 1,
        _ => 2,
    }
}

pub fn size_of(k: Kind, def: &Def) -> (i32, i32) {
    match k {
        Kind::Flip { small, .. } => flip_dims(small),
        _ => (def.w(), def.h()),
    }
}

/// Draw a sprite; `extra` carries kind specific bits (e.g. dropped drop targets).
pub fn make(def: &Def, frame: usize, extra: u32) -> Sprite {
    let (w, h) = size_of(def.kind, def);
    let mut s = Sprite::new(w, h);
    let lit = frame == 1;
    let col = def.color;
    match def.kind {
        Kind::Ball => {
            let rows = [0x0E, 0x1F, 0x1F, 0x1F, 0x0E];
            for (y, r) in rows.iter().enumerate() {
                for x in 0..5 {
                    if r & (0x10 >> x) != 0 {
                        s.set(x, y as i32, WHITE);
                    }
                }
            }
        }
        Kind::Flip { left, small } => {
            let (px, py, tx, ty, rp, rt) = flip_geom(left, small, frame as i32);
            s.capsule(px, py, rp, tx, ty, rt, WHITE);
            // hub
            let hub = if left { px } else { px };
            let _ = hub;
            s.set(px.floor() as i32, py.floor() as i32, ORANGE);
        }
        Kind::Launcher => {
            let c = frame as i32;
            s.rect(0, c, 7, 2, WHITE);
            // spring zig-zag
            let mut y = c + 2;
            let mut right = true;
            while y < 12 {
                s.set(if right { 4 } else { 2 }, y, GRAY);
                s.set(3, y, GRAY);
                right = !right;
                y += 1;
            }
            s.rect(2, 11, 3, 1, GRAY);
        }
        Kind::Bumper(i) => {
            let (fill, ring) = if lit { (WHITE, col) } else { (col, WHITE) };
            match i {
                0 | 1 => {
                    s.ellipse(0, 0, w, h, ring);
                    s.ellipse(1, 1, w - 2, h - 2, fill);
                    s.ellipse(w / 2 - 3, h / 2 - 2, 6, 5, if lit { col } else { DGRAY });
                    s.ellipse(w / 2 - 1, h / 2 - 1, 2, 2, fill);
                }
                2 | 3 => {
                    let r = if i == 2 { 2.5 } else { 2.5 };
                    if i == 2 {
                        s.capsule(2.5, 2.5, r, 2.5, h as f32 - 2.5, r, fill);
                    } else {
                        s.capsule(2.5, 2.5, r, w as f32 - 2.5, 2.5, r, fill);
                    }
                    for y in 0..h {
                        for x in 0..w {
                            if s.get(x, y) != 0 && (x == 0 || y == 0 || x == w - 1 || y == h - 1) {
                                s.set(x, y, ring);
                            }
                        }
                    }
                }
                4 => {
                    s.capsule(2.0, 2.0, 2.2, w as f32 - 2.0, h as f32 - 2.0, 2.2, fill);
                    s.capsule(2.0, 2.0, 0.8, w as f32 - 2.0, h as f32 - 2.0, 0.8, ring);
                }
                _ => {
                    s.capsule(w as f32 - 2.0, 2.0, 2.2, 2.0, h as f32 - 2.0, 2.2, fill);
                    s.capsule(w as f32 - 2.0, 2.0, 0.8, 2.0, h as f32 - 2.0, 0.8, ring);
                }
            }
        }
        Kind::KickL | Kind::KickR => {
            let c = if lit { WHITE } else { col };
            let pts: Vec<(i32, i32)> = if def.kind == Kind::KickL {
                vec![(0, 0), (4, 0), (18, 22), (18, 25), (0, 21)]
            } else {
                vec![(19, 0), (15, 0), (0, 22), (0, 25), (19, 21)]
            };
            s.poly(&pts, c);
            // kicking face highlight
            let (a, b) = if def.kind == Kind::KickL { ((4, 0), (18, 22)) } else { ((15, 0), (0, 22)) };
            let mut t = Sprite::new(w, h);
            t.poly(&[a, b], 1);
            for y in 0..h {
                for x in 0..w {
                    if t.get(x, y) != 0 && s.get(x, y) != 0 {
                        s.set(x, y, if lit { col } else { WHITE });
                    }
                }
            }
        }
        Kind::Knock1 | Kind::Knock2 => {
            let c = if lit { WHITE } else { col };
            s.rect(0, 0, w, h, c);
            if def.kind == Kind::Knock1 {
                s.rect(0, 0, w, 1, WHITE);
                s.rect(0, h - 1, w, 1, WHITE);
                s.rect(2, 2, 2, h - 4, DGRAY);
            } else {
                s.rect(0, 0, 1, h, WHITE);
                s.rect(w - 1, 0, 1, h, WHITE);
                s.rect(2, 2, w - 4, 2, DGRAY);
            }
        }
        Kind::Roll(_) => {
            let c = if lit { WHITE } else { col };
            s.ellipse(0, 0, 5, 5, c);
            if !lit {
                s.set(2, 2, DGRAY);
            }
        }
        Kind::Target(_) => {
            let c = if lit { WHITE } else { col };
            s.rect(0, 0, w, h, c);
            if !lit && w > 3 {
                s.rect(1, 1, w - 2, h - 2, c);
                s.set(w / 2, h / 2, WHITE);
            }
        }
        Kind::Lane(_) => {
            s.capsule(2.5, 2.5, 2.5, 2.5, h as f32 - 2.5, 2.5, GRAY);
            s.capsule(2.5, 2.5, 1.0, 2.5, h as f32 - 2.5, 1.0, WHITE);
        }
        Kind::Gate(i) => {
            match i {
                0 => {
                    s.capsule(0.5, 7.0, 0.9, 6.0, 1.5, 0.9, GRAY);
                    s.set(0, 8, WHITE);
                    s.set(1, 8, WHITE);
                }
                1 => {
                    s.capsule(6.0, 7.0, 0.9, 0.5, 1.5, 0.9, GRAY);
                    s.set(6, 8, WHITE);
                    s.set(5, 8, WHITE);
                }
                2 => {
                    s.rect(0, 0, 2, h, GRAY);
                    for k in 0..3 {
                        s.set(3 + k, 4 - k, WHITE);
                        s.set(3 + k, 4 + k, WHITE);
                    }
                    s.set(3, 4, WHITE);
                }
                _ => {
                    s.rect(w - 2, 0, 2, h, GRAY);
                    for k in 0..3 {
                        s.set(3 - k, 4 - k, WHITE);
                        s.set(3 - k, 4 + k, WHITE);
                    }
                }
            }
        }
        Kind::Drop1 | Kind::Drop2 => {
            for i in 0..4 {
                if extra & (1 << i) != 0 {
                    continue;
                }
                let c = if i % 2 == 0 { col } else { VIOLET };
                if def.kind == Kind::Drop1 {
                    s.rect(i * 8, 0, 8, 4, c);
                    s.rect(i * 8, 0, 1, 4, WHITE);
                } else {
                    s.rect(0, i * 8, 4, 8, c);
                    s.rect(0, i * 8, 4, 1, WHITE);
                }
            }
        }
        Kind::Catch1 => {
            let c = if extra != 0 { WHITE } else { col };
            s.rect(0, 0, 2, 17, c);
            s.rect(w - 2, 0, 2, 17, c);
            s.rect(0, 17, w, 2, c);
            s.rect(1, 16, w - 2, 1, c);
            s.set(2, 15, DGRAY);
            s.set(w - 3, 15, DGRAY);
        }
        Kind::Catch2 => {
            s.ellipse(0, 0, w, h, if lit { WHITE } else { col });
            s.ellipse(2, 2, w - 4, h - 4, DGRAY);
        }
        Kind::Spin => {
            match frame % 4 {
                0 => s.rect(0, 2, 7, 1, BLUE),
                1 => s.capsule(1.0, 4.0, 0.7, 6.0, 1.0, 0.7, BLUE),
                2 => s.rect(3, 0, 1, 5, BLUE),
                _ => s.capsule(1.0, 1.0, 0.7, 6.0, 4.0, 0.7, BLUE),
            }
            s.set(3, 2, WHITE);
        }
        Kind::Mag => {
            let c = if lit { WHITE } else { col };
            s.rect(0, 0, 3, 7, c);
            s.rect(7, 0, 3, 7, c);
            s.rect(0, 4, 10, 3, c);
            s.rect(3, 4, 4, 1, 0);
            s.rect(0, 0, 3, 2, WHITE);
            s.rect(7, 0, 3, 2, WHITE);
        }
        Kind::PolyTpl(_) => {}
    }
    s
}
