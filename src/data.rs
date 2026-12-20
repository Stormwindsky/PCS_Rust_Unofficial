// SPDX-License-Identifier: MIT
// Copyright (C) 1982 Bill Budge; Copyright (C) 2026 Stormwindsky
//! Parts library, transcribed from the original Apple II "PINBALL PARTS LIBRARY"
//! (RUN.S). Bin positions are the original coordinates; time masks and the
//! score/sound byte come straight from the original descriptors.

use crate::gfx::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Launcher,
    Flip { left: bool, small: bool },
    Ball,
    Bumper(u8),
    KickL,
    KickR,
    Knock1,
    Knock2,
    Roll(u8),
    Target(u8),
    Lane(u8),
    Gate(u8),
    Drop1,
    Drop2,
    Catch1,
    Catch2,
    Spin,
    Mag,
    PolyTpl(u8),
}

pub struct Def {
    pub name: &'static str,
    pub short: &'static str,
    pub kind: Kind,
    /// original bin bounding box (inclusive)
    pub x0: i32,
    pub x1: i32,
    pub y0: i32,
    pub y1: i32,
    pub color: u8,
    /// run when (tick & mask) == 0
    pub mask: u8,
    /// original score/sound byte: high nibble = sound, low nibble = score index,
    /// bit 7 = "no scoring"
    pub ss: u8,
}

impl Def {
    pub fn w(&self) -> i32 {
        self.x1 - self.x0 + 1
    }
    pub fn h(&self) -> i32 {
        self.y1 - self.y0 + 1
    }
}

macro_rules! d {
    ($n:expr, $s:expr, $k:expr, $x0:expr, $x1:expr, $y0:expr, $y1:expr, $c:expr, $m:expr, $ss:expr) => {
        Def { name: $n, short: $s, kind: $k, x0: $x0, x1: $x1, y0: $y0, y1: $y1, color: $c, mask: $m, ss: $ss }
    };
}

pub const SCORE_TBL: [i32; 16] = [0, 1, 2, 3, 4, 5, 10, 15, 20, 25, 30, 40, 50, 75, 100, 150];
pub const BONUS_TBL: [i32; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 20, 30, 40, 50, 100];
pub const GRAV_MASK: [i32; 8] = [0xFF, 0x7F, 0x3F, 0x1F, 0x0F, 0x07, 0x03, 0x01];
pub const KICK_TBL: [i32; 8] = [0x04, 0x08, 0x0C, 0x10, 0x18, 0x20, 0x28, 0x38];
pub const TICK_RATE: [f64; 8] = [60.0, 75.0, 90.0, 105.0, 120.0, 140.0, 170.0, 200.0];
/// Elasticity: cos(angle) tables of the original (C84375 .. C05625)
pub const ELAST_TBL: [f32; 8] = [0.098, 0.195, 0.383, 0.383, 0.707, 0.924, 0.981, 0.995];
pub const SND_TBL: [usize; 7] = [0, 4, 12, 20, 36, 56, 76];

pub static DEFS: [Def; 43] = [
    d!("PLUNGER", "PLNG", Kind::Launcher, 240, 246, 73, 84, WHITE, 0x07, 0x80),
    d!("LEFT FLIPPER", "LFLP", Kind::Flip { left: true, small: false }, 202, 220, 2, 17, WHITE, 0x03, 0x80),
    d!("RIGHT FLIPPER", "RFLP", Kind::Flip { left: false, small: false }, 218, 236, 2, 17, WHITE, 0x03, 0x80),
    d!("BALL", "BALL", Kind::Ball, 245, 249, 5, 9, WHITE, 0x00, 0x80),
    d!("BUMPER A", "BMPA", Kind::Bumper(0), 166, 183, 48, 61, VIOLET, 0x0F, 0x11),
    d!("BUMPER B", "BMPB", Kind::Bumper(1), 184, 197, 49, 59, GREEN, 0x0F, 0x11),
    d!("BUMPER C", "BMPC", Kind::Bumper(2), 200, 204, 48, 63, ORANGE, 0x0F, 0x11),
    d!("BUMPER D", "BMPD", Kind::Bumper(3), 207, 225, 53, 57, BLUE, 0x0F, 0x11),
    d!("BUMPER E", "BMPE", Kind::Bumper(4), 227, 239, 48, 60, VIOLET, 0x0F, 0x11),
    d!("BUMPER F", "BMPF", Kind::Bumper(5), 241, 253, 48, 60, GREEN, 0x0F, 0x11),
    d!("LEFT SLINGSHOT", "LSLG", Kind::KickL, 166, 184, 68, 93, ORANGE, 0x0F, 0x22),
    d!("RIGHT SLINGSHOT", "RSLG", Kind::KickR, 190, 209, 68, 93, ORANGE, 0x0F, 0x22),
    d!("KICKER VERTICAL", "KCKV", Kind::Knock1, 213, 218, 74, 83, GREEN, 0x0F, 0x33),
    d!("KICKER HORIZONTAL", "KCKH", Kind::Knock2, 223, 235, 78, 83, GREEN, 0x0F, 0x33),
    d!("ROLLOVER 1", "ROL1", Kind::Roll(0), 169, 173, 160, 164, GREEN, 0x3F, 0x44),
    d!("ROLLOVER 2", "ROL2", Kind::Roll(1), 176, 180, 160, 164, GREEN, 0x3F, 0x44),
    d!("ROLLOVER 3", "ROL3", Kind::Roll(2), 183, 187, 160, 164, GREEN, 0x3F, 0x44),
    d!("TARGET 1", "TGT1", Kind::Target(0), 192, 198, 160, 162, BLUE, 0x3F, 0x55),
    d!("TARGET 2", "TGT2", Kind::Target(1), 203, 209, 160, 162, ORANGE, 0x3F, 0x55),
    d!("TARGET 3", "TGT3", Kind::Target(2), 214, 220, 160, 162, VIOLET, 0x3F, 0x55),
    d!("TARGET 4", "TGT4", Kind::Target(3), 227, 229, 160, 166, BLUE, 0x3F, 0x55),
    d!("TARGET 5", "TGT5", Kind::Target(4), 234, 236, 160, 166, ORANGE, 0x3F, 0x55),
    d!("TARGET 6", "TGT6", Kind::Target(5), 241, 243, 160, 166, VIOLET, 0x3F, 0x55),
    d!("SMALL LEFT FLIPPER", "LFL2", Kind::Flip { left: true, small: true }, 166, 178, 5, 14, WHITE, 0x03, 0x80),
    d!("SMALL RIGHT FLIPPER", "RFL2", Kind::Flip { left: false, small: true }, 179, 191, 5, 14, WHITE, 0x03, 0x80),
    d!("WALL BLOCK", "WALL", Kind::PolyTpl(0), 166, 181, 27, 42, BLUE, 0, 0x80),
    d!("WALL BAR 1", "WAL1", Kind::PolyTpl(1), 198, 199, 27, 44, GREEN, 0, 0x80),
    d!("WALL BAR 2", "WAL2", Kind::PolyTpl(2), 204, 205, 32, 44, ORANGE, 0, 0x80),
    d!("WALL SLANT 1", "WAL3", Kind::PolyTpl(3), 210, 243, 35, 44, VIOLET, 0, 0x80),
    d!("WALL SLANT 2", "WAL4", Kind::PolyTpl(4), 210, 243, 22, 31, BLUE, 0, 0x80),
    d!("GUIDE POST 1", "GPS1", Kind::Lane(0), 169, 173, 144, 153, WHITE, 0xFF, 0x80),
    d!("GUIDE POST 2", "GPS2", Kind::Lane(1), 179, 183, 144, 151, WHITE, 0xFF, 0x80),
    d!("GUIDE POST 3", "GPS3", Kind::Lane(2), 189, 193, 144, 148, WHITE, 0xFF, 0x80),
    d!("GATE UP-ONLY A", "GATA", Kind::Gate(0), 201, 207, 144, 152, GRAY, 0xFF, 0x80),
    d!("GATE UP-ONLY B", "GATB", Kind::Gate(1), 215, 221, 144, 152, GRAY, 0xFF, 0x80),
    d!("GATE RIGHT-ONLY", "GATR", Kind::Gate(2), 229, 235, 144, 152, GRAY, 0xFF, 0x80),
    d!("GATE LEFT-ONLY", "GATL", Kind::Gate(3), 243, 249, 144, 152, GRAY, 0xFF, 0x80),
    d!("DROP TARGETS H", "DRPH", Kind::Drop1, 182, 213, 100, 103, BLUE, 0x1F, 0x55),
    d!("DROP TARGETS V", "DRPV", Kind::Drop2, 169, 172, 100, 131, BLUE, 0x1F, 0x55),
    d!("CUP", "CUP ", Kind::Catch1, 186, 196, 108, 126, ORANGE, 0x0F, 0x55),
    d!("HOLE TRAP", "HOLE", Kind::Catch2, 203, 213, 112, 120, VIOLET, 0x0F, 0x05),
    d!("SPINNER", "SPIN", Kind::Spin, 230, 236, 100, 104, BLUE, 0x07, 0x11),
    d!("MAGNET", "MAGN", Kind::Mag, 230, 239, 116, 122, ORANGE, 0x0F, 0x03),
];

/// Number of real (visible) library entries.
pub const NDEFS: usize = 43;

/// Polygon templates (relative to the bin bbox origin), original shapes.
pub fn poly_template(i: u8) -> Vec<(i32, i32)> {
    match i {
        0 => vec![(0, 0), (15, 0), (15, 15), (0, 15)],
        1 => vec![(0, 0), (1, 0), (1, 17), (0, 17)],
        2 => vec![(0, 0), (1, 0), (1, 12), (0, 12)],
        3 => vec![(33, 2), (0, 9), (0, 7), (33, 0)],
        _ => vec![(0, 0), (33, 7), (33, 9), (0, 2)],
    }
}
