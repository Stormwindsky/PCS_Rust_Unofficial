// SPDX-License-Identifier: MIT
// Copyright (C) 1982 Bill Budge; Copyright (C) 2026 Stormwindsky
//! Game simulation. Ball physics follow the original MOVEBALL routine:
//! integer velocities (32 units = 1 pixel/tick), fractional accumulators,
//! gravity applied every (mask+1) ticks with terminal velocity -47, 5x5 ball,
//! pixel-exact collision against the playfield, and BOUNCE-style reflection
//! using a quantised (5.625 degree) surface angle.

use crate::data::*;
use crate::gfx::*;
use crate::sprites;
use crate::table::*;

const BALL_ROWS: [u8; 5] = [0x0E, 0x1F, 0x1F, 0x1F, 0x0E];
const FLP_VCTR: [i32; 20] = [1, 1, 1, 1, 4, 8, 12, 16, 20, 24, 32, 36, 40, 44, 48, 52, 56, 60, 63, 63];

fn ball_px(px: i32, py: i32) -> bool {
    px >= 0 && py >= 0 && px < 5 && py < 5 && BALL_ROWS[py as usize] & (0x10 >> px) != 0
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Clone, Debug)]
pub struct Ball {
    pub x: i32,
    pub y: i32,
    pub bdx: i32,
    pub bdy: i32,
    pub bxacc: i32,
    pub byacc: i32,
    pub alive: bool,
    pub held: Option<(usize, i32)>,
    pub waiting: bool,
    pub stuck: i32,
    pub last: (i32, i32),
    pub on_plunger: bool,
    pub start: (i32, i32),
    pub cool: i32,
}

#[derive(Clone, Copy, Default)]
pub struct Input {
    pub l: bool,
    pub r: bool,
    pub plunge: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum GState {
    Playing,
    BallEnd,
    Over,
}

pub struct Sim {
    pub table: Table,
    pub balls: Vec<Ball>,
    cmap: Vec<u8>,
    pub tick: u32,
    pub inp: Input,
    pub players: usize,
    pub cur: usize,
    pub ball_no: [i32; 4],
    pub balls_per: i32,
    pub scores: [i64; 4],
    pub bonus: i64,
    pub bmult: i32,
    pub state: GState,
    pub timer: i32,
    pub msg: String,
    pub sfx: Vec<u8>,
    pub no_ball: bool,
    pub stat_drained: i32,
    pub stat_nudges: i32,
    pub last_bonus: i64,
    pub last_mult: i32,
    rng: u32,
    gmask: i32,
    wkick: i32,
    elast: f32,
    last_nx: f32,
    last_ny: f32,
}

impl Sim {
    pub fn new(table: Table, players: usize, balls_per: i32) -> Sim {
        let w = table.wset;
        let mut s = Sim {
            gmask: GRAV_MASK[w[0] as usize],
            wkick: KICK_TBL[w[2] as usize],
            elast: ELAST_TBL[w[3] as usize],
            table,
            balls: vec![],
            cmap: vec![0; (FW * FH) as usize],
            tick: 0,
            inp: Input::default(),
            players: players.clamp(1, 4),
            cur: 0,
            ball_no: [0; 4],
            balls_per,
            scores: [0; 4],
            bonus: 0,
            bmult: 1,
            state: GState::Playing,
            timer: 0,
            msg: String::new(),
            sfx: vec![],
            no_ball: false,
            stat_drained: 0,
            stat_nudges: 0,
            last_bonus: 0,
            last_mult: 1,
            rng: 0x1234_5678,
            last_nx: 0.0,
            last_ny: -1.0,
        };
        s.ball_no[0] = 1;
        s.start_ball();
        s
    }

    pub fn tick_rate(&self) -> f64 {
        TICK_RATE[self.table.wset[1] as usize]
    }

    fn rnd(&mut self) -> i32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng >> 8) as i32 & 0xFFFF
    }

    fn start_ball(&mut self) {
        for o in self.table.objs.iter_mut() {
            o.reset();
        }
        self.balls.clear();
        for o in &self.table.objs {
            if o.kind() == Kind::Ball {
                self.balls.push(Ball {
                    x: o.x,
                    y: o.y,
                    bdx: 0,
                    bdy: 0,
                    bxacc: 0,
                    byacc: 0,
                    alive: true,
                    held: None,
                    waiting: true,
                    stuck: 0,
                    last: (o.x, o.y),
                    on_plunger: false,
                    start: (o.x, o.y),
                    cool: 0,
                });
            }
        }
        self.no_ball = self.balls.is_empty();
        self.bonus = 0;
        self.bmult = 1;
        self.state = GState::Playing;
        self.msg.clear();
        self.rebuild();
    }

    // ---------------------------------------------------------------- map

    fn rebuild(&mut self) {
        for c in self.cmap.iter_mut() {
            *c = 0;
        }
        for p in self.table.polys.iter().filter(|p| p.solid) {
            let cm = &mut self.cmap;
            poly_scan(&p.pts, |x, y| {
                if x >= 0 && y >= 0 && x < FW && y < FH {
                    cm[(y * FW + x) as usize] = 1;
                }
            });
        }
        for (i, o) in self.table.objs.iter().enumerate() {
            let solid = matches!(
                o.kind(),
                Kind::Launcher
                    | Kind::Flip { .. }
                    | Kind::Bumper(_)
                    | Kind::KickL
                    | Kind::KickR
                    | Kind::Knock1
                    | Kind::Knock2
                    | Kind::Target(_)
                    | Kind::Lane(_)
                    | Kind::Gate(_)
                    | Kind::Drop1
                    | Kind::Drop2
                    | Kind::Catch1
            );
            if !solid {
                continue;
            }
            let s = o.sprite();
            let id = (i + 2).min(255) as u8;
            for yy in 0..s.h {
                for xx in 0..s.w {
                    if s.px[(yy * s.w + xx) as usize] != 0 {
                        let (x, y) = (o.x + xx, o.y + yy);
                        if x >= 0 && y >= 0 && x < FW && y < FH {
                            self.cmap[(y * FW + x) as usize] = id;
                        }
                    }
                }
            }
        }
    }

    fn cell(&self, x: i32, y: i32) -> u8 {
        if x < 0 || x >= FW || y < 0 {
            1
        } else if y >= FH {
            0
        } else {
            self.cmap[(y * FW + x) as usize]
        }
    }

    fn probe(&self, ox: i32, oy: i32, nx: i32, ny: i32) -> Vec<u8> {
        let mut ids: Vec<u8> = vec![];
        for py in 0..5 {
            for px in 0..5 {
                if !ball_px(px, py) {
                    continue;
                }
                if ball_px(px + nx - ox, py + ny - oy) {
                    // still covered by the old footprint -> not a leading pixel
                    // (old footprint pixel at same screen position)
                }
                let (sx, sy) = (nx + px, ny + py);
                let (rx, ry) = (sx - ox, sy - oy);
                if ball_px(rx, ry) {
                    continue;
                }
                let id = self.cell(sx, sy);
                if id != 0 && !ids.contains(&id) {
                    ids.push(id);
                }
            }
        }
        // walls last so objects get their say first
        ids.sort_by_key(|&i| if i == 1 { 1 } else { 0 });
        ids
    }

    fn overlap_ids(&self, bx: i32, by: i32) -> Vec<u8> {
        let mut ids: Vec<u8> = vec![];
        for py in 0..5 {
            for px in 0..5 {
                if ball_px(px, py) {
                    let id = self.cell(bx + px, by + py);
                    if id != 0 && !ids.contains(&id) {
                        ids.push(id);
                    }
                }
            }
        }
        ids.sort_by_key(|&i| if i == 1 { 1 } else { 0 });
        ids
    }

    fn normal_for(&mut self, bx: i32, by: i32, id: u8, fallback: (f32, f32)) -> (f32, f32) {
        let (cx, cy) = (bx as f32 + 2.5, by as f32 + 2.5);
        let (mut sx, mut sy) = (0.0f32, 0.0f32);
        for dy in -6..=10 {
            for dx in -6..=10 {
                let (px, py) = (bx + dx - 2, by + dy - 2);
                if self.cell(px, py) == id {
                    let (vx, vy) = (cx - (px as f32 + 0.5), cy - (py as f32 + 0.5));
                    let d2 = vx * vx + vy * vy;
                    if d2 < 49.0 {
                        let w = 1.0 / (d2 + 0.5);
                        sx += vx / d2.sqrt().max(0.5) * w;
                        sy += vy / d2.sqrt().max(0.5) * w;
                    }
                }
            }
        }
        let l = (sx * sx + sy * sy).sqrt();
        let (mut nx, mut ny) = if l < 1e-4 { fallback } else { (sx / l, sy / l) };
        // quantise to 64 directions like the original THETA table
        let step = std::f32::consts::TAU / 64.0;
        let a = (ny.atan2(nx) / step).round() * step;
        nx = a.cos();
        ny = a.sin();
        self.last_nx = nx;
        self.last_ny = ny;
        (nx, ny)
    }

    // -------------------------------------------------------------- bounce

    fn bounce(&mut self, bi: usize, n: (f32, f32), kick: i32, bumper: bool) {
        let b = &self.balls[bi];
        let (vx, vy) = (b.bdx as f32, -(b.bdy as f32));
        let vn = vx * n.0 + vy * n.1;
        if vn >= 0.0 {
            return;
        }
        let mag = -vn;
        let newn = if bumper { mag } else { (mag * self.elast).max(1.0) } + kick as f32;
        let newn = newn.min(63.0);
        let nvx = vx - vn * n.0 + newn * n.0;
        let nvy = vy - vn * n.1 + newn * n.1;
        let b = &mut self.balls[bi];
        b.bdx = (nvx.round() as i32).clamp(-63, 63);
        b.bdy = (-nvy.round() as i32).clamp(-63, 63);
    }

    pub fn add_score(&mut self, oi: usize) {
        let (sc, sn) = (self.table.objs[oi].score, self.table.objs[oi].snd);
        self.scores[self.cur] += SCORE_TBL[sc as usize] as i64 * 10;
        if sn > 0 {
            self.sfx.push(sn);
        }
    }

    fn flash(&mut self, oi: usize, ticks: i32) {
        let o = &mut self.table.objs[oi];
        o.lit = true;
        o.timer = ticks;
    }

    /// Returns true when the part blocks the ball.
    fn hit(&mut self, bi: usize, id: u8, dir: Option<Dir>) -> bool {
        let (bx, by) = (self.balls[bi].x, self.balls[bi].y);
        let fb = match dir {
            Some(Dir::Up) => (0.0, 1.0),
            Some(Dir::Down) => (0.0, -1.0),
            Some(Dir::Left) => (1.0, 0.0),
            Some(Dir::Right) => (-1.0, 0.0),
            None => (0.0, -1.0),
        };
        if id == 1 {
            let n = self.normal_for(bx, by, 1, fb);
            self.bounce(bi, n, 0, false);
            return true;
        }
        let oi = (id - 2) as usize;
        if oi >= self.table.objs.len() {
            return false;
        }
        let kind = self.table.objs[oi].kind();
        let (ox, oy) = (self.table.objs[oi].x, self.table.objs[oi].y);
        let bdx = self.balls[bi].bdx;
        let wk = self.wkick;
        match kind {
            Kind::Bumper(_) => {
                let n = self.normal_for(bx, by, id, fb);
                self.bounce(bi, n, wk, true);
                self.flash(oi, 16);
                self.add_score(oi);
                true
            }
            Kind::KickL | Kind::KickR => {
                let n = self.normal_for(bx, by, id, fb);
                let face = if kind == Kind::KickL { (0.85, -0.53) } else { (-0.85, -0.53) };
                if n.0 * face.0 + n.1 * face.1 > 0.8 {
                    self.bounce(bi, n, wk, true);
                    self.flash(oi, 16);
                    self.add_score(oi);
                } else {
                    self.bounce(bi, n, 0, false);
                }
                true
            }
            Kind::Knock1 | Kind::Knock2 => {
                let vertical = matches!(dir, Some(Dir::Up) | Some(Dir::Down));
                let horizontal = matches!(dir, Some(Dir::Left) | Some(Dir::Right));
                if kind == Kind::Knock1 && vertical {
                    let b = &mut self.balls[bi];
                    b.bdy = if dir == Some(Dir::Up) { -wk } else { wk };
                    self.flash(oi, 32);
                    self.add_score(oi);
                } else if kind == Kind::Knock2 && horizontal {
                    let b = &mut self.balls[bi];
                    b.bdx = if dir == Some(Dir::Right) { -wk } else { wk };
                    self.flash(oi, 32);
                    self.add_score(oi);
                } else {
                    let n = self.normal_for(bx, by, id, fb);
                    self.bounce(bi, n, 0, false);
                }
                true
            }
            Kind::Target(_) => {
                let n = self.normal_for(bx, by, id, fb);
                self.bounce(bi, n, 0, false);
                self.table.objs[oi].lit = true;
                self.add_score(oi);
                true
            }
            Kind::Lane(_) | Kind::Launcher => {
                let n = self.normal_for(bx, by, id, fb);
                self.bounce(bi, n, 0, false);
                true
            }
            Kind::Gate(i) => {
                let block = match i {
                    0 | 1 => match dir {
                        Some(Dir::Up) => false,
                        _ => true,
                    },
                    2 => bdx < 0,
                    _ => bdx >= 0,
                };
                if block {
                    let n = self.normal_for(bx, by, id, fb);
                    self.bounce(bi, n, 0, false);
                }
                block
            }
            Kind::Flip { left, small } => {
                let n = self.normal_for(bx, by, id, fb);
                let o = &self.table.objs[oi];
                let frame = o.frame;
                let pressed = if left { self.inp.l } else { self.inp.r };
                let mut kick = 0;
                if frame >= 1 && frame <= 6 && pressed {
                    let (px, py, tx, ty, _, _) = sprites::flip_geom(left, small, frame);
                    let (ax, ay) = (tx - px, ty - py);
                    let len = (ax * ax + ay * ay).sqrt();
                    let (cx, cy) = (bx as f32 + 2.5 - ox as f32 - px, by as f32 + 2.5 - oy as f32 - py);
                    let d = ((cx * ax + cy * ay) / len).clamp(0.0, len);
                    let idx = ((d / len) * 19.0) as usize;
                    kick = FLP_VCTR[idx.min(19)];
                    if n.1 > 0.0 {
                        kick = -kick;
                    }
                }
                self.bounce(bi, n, kick, false);
                true
            }
            Kind::Drop1 | Kind::Drop2 => {
                let seg = if kind == Kind::Drop1 { (bx + 2 - ox) / 8 } else { (by + 2 - oy) / 8 };
                let seg = seg.clamp(0, 3);
                let n = self.normal_for(bx, by, id, fb);
                self.bounce(bi, n, 0, false);
                if self.table.objs[oi].aux & (1 << seg) == 0 {
                    self.table.objs[oi].aux |= 1 << seg;
                    self.add_score(oi);
                    if self.table.objs[oi].aux & 15 == 15 {
                        self.table.objs[oi].lit = true;
                        self.table.objs[oi].timer = 300;
                    }
                }
                true
            }
            Kind::Catch1 => {
                let n = self.normal_for(bx, by, id, fb);
                self.bounce(bi, n, 0, false);
                true
            }
            _ => false,
        }
    }

    fn hit_all(&mut self, bi: usize, ids: &[u8], dir: Option<Dir>) -> bool {
        for &id in ids {
            if self.hit(bi, id, dir) {
                return true;
            }
        }
        false
    }

    // ------------------------------------------------------------ ball move

    fn free_at(&self, bx: i32, by: i32) -> bool {
        self.overlap_ids(bx, by).is_empty()
    }

    fn resolve_embedded(&mut self, bi: usize) {
        let (bx, by) = (self.balls[bi].x, self.balls[bi].y);
        let ids = self.overlap_ids(bx, by);
        if ids.is_empty() {
            return;
        }
        let mut pushed = false;
        for id in ids {
            if self.hit(bi, id, None) {
                pushed = true;
                break;
            }
        }
        if !pushed {
            return;
        }
        let (nx, ny) = (self.last_nx, self.last_ny);
        for step in 1..=9 {
            let (tx, ty) = (bx + (nx * step as f32).round() as i32, by + (ny * step as f32).round() as i32);
            if self.free_at(tx, ty) {
                self.balls[bi].x = tx;
                self.balls[bi].y = ty;
                return;
            }
        }
        for r in 1..=9i32 {
            for (dx, dy) in [(0, -1), (1, -1), (-1, -1), (1, 0), (-1, 0), (0, 1), (1, 1), (-1, 1)] {
                if self.free_at(bx + dx * r, by + dy * r) {
                    self.balls[bi].x = bx + dx * r;
                    self.balls[bi].y = by + dy * r;
                    return;
                }
            }
        }
    }

    fn try_move(&mut self, bi: usize, dir: Dir) -> bool {
        let (ox, oy) = (self.balls[bi].x, self.balls[bi].y);
        let (nx, ny) = match dir {
            Dir::Up => (ox, oy - 1),
            Dir::Down => (ox, oy + 1),
            Dir::Left => (ox - 1, oy),
            Dir::Right => (ox + 1, oy),
        };
        let ids = self.probe(ox, oy, nx, ny);
        if !ids.is_empty() {
            if dir == Dir::Down {
                if ids.iter().any(|&i| i >= 2 && matches!(self.table.objs.get((i - 2) as usize).map(|o| o.kind()), Some(Kind::Launcher))) {
                    self.balls[bi].on_plunger = true;
                }
            }
            if self.hit_all(bi, &ids, Some(dir)) {
                return false;
            }
        }
        self.balls[bi].x = nx;
        self.balls[bi].y = ny;
        true
    }

    fn move_ball(&mut self, bi: usize) {
        if !self.balls[bi].alive {
            return;
        }
        if let Some((oi, t)) = self.balls[bi].held {
            if t > 0 {
                self.balls[bi].held = Some((oi, t - 1));
                return;
            }
            self.release_ball(bi, oi);
        }
        self.resolve_embedded(bi);
        self.balls[bi].on_plunger = false;
        if self.balls[bi].cool > 0 {
            self.balls[bi].cool -= 1;
        }
        {
            let gm = self.gmask;
            let t = self.tick as i32;
            let b = &mut self.balls[bi];
            b.bxacc += b.bdx;
            b.byacc += b.bdy;
            if t & gm == 0 {
                b.bdy -= 1;
                if b.bdy < -47 {
                    b.bdy = -47;
                }
            }
        }
        let mut guard = 0;
        loop {
            guard += 1;
            if guard > 48 {
                break;
            }
            let (ya, xa) = (self.balls[bi].byacc, self.balls[bi].bxacc);
            let dir = if ya < 0 {
                self.balls[bi].byacc += 32;
                Dir::Down
            } else if ya >= 32 {
                self.balls[bi].byacc -= 32;
                Dir::Up
            } else if xa >= 32 {
                self.balls[bi].bxacc -= 32;
                Dir::Right
            } else if xa < 0 {
                self.balls[bi].bxacc += 32;
                Dir::Left
            } else {
                break;
            };
            self.try_move(bi, dir);
            if self.balls[bi].held.is_some() {
                break;
            }
        }
        self.check_triggers(bi);
        let b = &mut self.balls[bi];
        if b.y >= FH - 2 {
            b.alive = false;
        }
        // stuck detection (not while resting on the plunger or waiting)
        if (b.x - b.last.0).abs() <= 3 && (b.y - b.last.1).abs() <= 3 && !b.on_plunger && !b.waiting && b.held.is_none() {
            b.stuck += 1;
        } else {
            b.stuck = 0;
            b.last = (b.x, b.y);
        }
        if b.stuck > 900 {
            b.stuck = 0;
            self.stat_nudges += 1;
            if std::env::var("PCS_DEBUG").is_ok() { eprintln!("nudge at ({},{}) tick {}", self.balls[bi].x, self.balls[bi].y, self.tick); }
            let r = self.rnd();
            let b = &mut self.balls[bi];
            b.bdx = if r & 1 == 0 { 14 } else { -14 };
            b.bdy = 24;
        }
    }

    fn release_ball(&mut self, bi: usize, oi: usize) {
        let r = self.rnd();
        let kind = self.table.objs[oi].kind();
        let (ox, oy) = (self.table.objs[oi].x, self.table.objs[oi].y);
        let b = &mut self.balls[bi];
        b.held = None;
        b.cool = 120;
        b.bxacc = 0;
        b.byacc = 0;
        match kind {
            Kind::Catch1 => {
                b.x = ox + 3;
                b.y = oy + 8;
                b.bdy = 40;
                b.bdx = (r % 13) - 6;
            }
            Kind::Catch2 => {
                b.x = ox + 3;
                b.y = oy + 2;
                b.bdy = 10;
                b.bdx = if r & 1 == 0 { 12 } else { -12 };
            }
            _ => {
                b.bdy = 12;
                b.bdx = (r % 21) - 10;
            }
        }
        self.table.objs[oi].lit = false;
    }

    fn check_triggers(&mut self, bi: usize) {
        if self.balls[bi].held.is_some() || !self.balls[bi].alive {
            return;
        }
        let (cx, cy) = (self.balls[bi].x + 2, self.balls[bi].y + 2);
        for oi in 0..self.table.objs.len() {
            let o = &self.table.objs[oi];
            let (w, h) = o.size();
            let inside = cx >= o.x && cx < o.x + w && cy >= o.y && cy < o.y + h;
            match o.kind() {
                Kind::Roll(_) => {
                    if inside && !o.lit {
                        self.table.objs[oi].lit = true;
                        self.add_score(oi);
                    }
                }
                Kind::Spin => {
                    if inside && self.tick % 4 == 0 {
                        let o = &mut self.table.objs[oi];
                        o.aux = (o.aux + 1).min(16);
                    }
                }
                Kind::Catch2 if self.balls[bi].cool == 0 => {
                    let (mx, my) = (o.x + w / 2, o.y + h / 2);
                    if (cx - mx).abs() <= 2 && (cy - my).abs() <= 2 {
                        self.balls[bi].held = Some((oi, 150));
                        self.balls[bi].bdx = 0;
                        self.balls[bi].bdy = 0;
                        self.balls[bi].x = mx - 2;
                        self.balls[bi].y = my - 2;
                        self.flash(oi, 150);
                        self.add_score(oi);
                    }
                }
                Kind::Catch1 if self.balls[bi].cool == 0 => {
                    if cx >= o.x + 2 && cx < o.x + w - 2 && cy >= o.y + 13 && cy < o.y + 17 {
                        self.balls[bi].held = Some((oi, 130));
                        self.balls[bi].bdx = 0;
                        self.balls[bi].bdy = 0;
                        self.flash(oi, 130);
                        self.add_score(oi);
                    }
                }
                Kind::Mag if self.balls[bi].cool == 0 => {
                    let (mx, my) = (o.x + w / 2, o.y + h / 2);
                    let (dx, dy) = (mx - cx, my - cy);
                    if dx * dx + dy * dy < 15 * 15 && self.tick % 4 == 0 {
                        let b = &mut self.balls[bi];
                        b.bdx = (b.bdx + dx.signum() * 2).clamp(-40, 40);
                        b.bdy = (b.bdy - dy.signum() * 2).clamp(-40, 40);
                        if dx * dx + dy * dy < 9 {
                            b.held = Some((oi, 90));
                            b.bdx = 0;
                            b.bdy = 0;
                            self.table.objs[oi].lit = true;
                            self.add_score(oi);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    // ---------------------------------------------------------------- parts

    fn run_parts(&mut self) {
        let t = self.tick;
        for oi in 0..self.table.objs.len() {
            let kind = self.table.objs[oi].kind();
            let mask = DEFS[self.table.objs[oi].def].mask as u32;
            match kind {
                Kind::Launcher => self.run_launcher(oi),
                Kind::Flip { left, .. } => {
                    if t & mask == 0 {
                        let pressed = if left { self.inp.l } else { self.inp.r };
                        let o = &mut self.table.objs[oi];
                        if pressed && o.frame < 7 {
                            o.frame += 1;
                        } else if !pressed && o.frame > 0 {
                            o.frame -= 1;
                        }
                    }
                }
                Kind::Bumper(_) | Kind::KickL | Kind::KickR | Kind::Knock1 | Kind::Knock2 | Kind::Catch2 => {
                    let o = &mut self.table.objs[oi];
                    if o.lit && o.timer > 0 {
                        o.timer -= 1;
                        if o.timer == 0 {
                            o.lit = false;
                        }
                    }
                }
                Kind::Catch1 => {
                    let o = &mut self.table.objs[oi];
                    if o.lit && o.timer > 0 {
                        o.timer -= 1;
                        if o.timer == 0 {
                            o.lit = false;
                        }
                    }
                }
                Kind::Roll(_) | Kind::Target(_) => {
                    // lit parts blink until the wiring or a new ball clears them
                    if t & mask == 0 && self.table.objs[oi].lit {
                        self.table.objs[oi].frame ^= 1;
                    }
                }
                Kind::Drop1 | Kind::Drop2 => {
                    let o = &mut self.table.objs[oi];
                    if o.aux & 15 == 15 {
                        if o.timer > 0 {
                            o.timer -= 1;
                        }
                        if o.timer == 0 {
                            o.aux = 0;
                            o.lit = false;
                        }
                    }
                }
                Kind::Spin => {
                    if t & mask == 0 {
                        let o = &mut self.table.objs[oi];
                        if o.aux > 0 {
                            o.aux -= 1;
                            o.frame = (o.frame + 1) % 4;
                            self.scores[self.cur] += 10;
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn run_launcher(&mut self, oi: usize) {
        let (ox, oy, frame, pull) = {
            let o = &self.table.objs[oi];
            (o.x, o.y, o.frame, o.aux)
        };
        if self.inp.plunge {
            let p = (pull + 1).min(63);
            let o = &mut self.table.objs[oi];
            o.aux = p;
            o.frame = (p * 4 + 31) / 63;
        } else if pull > 0 {
            let power = pull.max(12);
            for b in self.balls.iter_mut() {
                if !b.alive || b.held.is_some() {
                    continue;
                }
                let over = b.x + 4 >= ox && b.x <= ox + 6;
                let by = b.y + 5;
                if over && by >= oy + frame - 2 && by <= oy + frame + 2 {
                    b.bdy = power;
                    b.bdx = 0;
                    b.byacc = 0;
                    b.waiting = false;
                    self.sfx.push(1);
                }
            }
            let o = &mut self.table.objs[oi];
            o.aux = 0;
            o.frame = 0;
        }
    }

    fn wiring(&mut self) {
        for gi in 0..self.table.gates.len() {
            let g = self.table.gates[gi].clone();
            let used: Vec<usize> = g.slots.iter().filter(|&&s| s >= 0).map(|&s| s as usize).collect();
            if used.is_empty() {
                continue;
            }
            if used.iter().all(|&i| i < self.table.objs.len() && self.table.objs[i].lit) {
                self.bonus += BONUS_TBL[g.bonus as usize] as i64;
                if g.mult {
                    self.bmult = (self.bmult + 1).min(5);
                }
                if g.snd > 0 {
                    self.sfx.push(g.snd);
                }
                for &i in &used {
                    self.table.objs[i].reset();
                }
            }
        }
    }

    // ----------------------------------------------------------------- step

    pub fn step(&mut self) {
        self.tick = self.tick.wrapping_add(1);
        match self.state {
            GState::Playing => {
                self.run_parts();
                self.rebuild();
                for bi in 0..self.balls.len() {
                    self.move_ball(bi);
                }
                self.wiring();
                if !self.balls.is_empty() && self.balls.iter().all(|b| !b.alive) {
                    self.stat_drained += 1;
                    let add = self.bonus * 1000 * self.bmult as i64;
                    self.scores[self.cur] += add;
                    self.last_bonus = self.bonus * 1000;
                    self.last_mult = self.bmult;
                    self.state = GState::BallEnd;
                    self.timer = (self.tick_rate() * 2.5) as i32;
                    self.sfx.push(2);
                }
            }
            GState::BallEnd => {
                self.timer -= 1;
                if self.timer <= 0 {
                    // next turn
                    let mut next = None;
                    for k in 1..=self.players {
                        let p = (self.cur + k) % self.players;
                        if self.ball_no[p] < self.balls_per {
                            next = Some(p);
                            break;
                        }
                    }
                    match next {
                        Some(p) => {
                            self.cur = p;
                            self.ball_no[p] += 1;
                            self.start_ball();
                        }
                        None => {
                            self.state = GState::Over;
                            self.msg = "GAME OVER".into();
                        }
                    }
                }
            }
            GState::Over => {}
        }
    }

    pub fn draw_field(&self, fb: &mut Fb) {
        draw_table(fb, &self.table);
        for b in &self.balls {
            if !b.alive {
                continue;
            }
            if let Some((oi, _)) = b.held {
                if self.table.objs[oi].kind() == Kind::Catch2 {
                    continue;
                }
            }
            for py in 0..5 {
                for px in 0..5 {
                    if ball_px(px, py) {
                        fb.put(b.x + px, b.y + py, WHITE);
                    }
                }
            }
        }
    }
}
