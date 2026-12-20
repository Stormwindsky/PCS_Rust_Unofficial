// SPDX-License-Identifier: MIT
// Copyright (C) 1982 Bill Budge; Copyright (C) 2026 Stormwindsky
//! Table model: parts, polygons, wiring (AND gates), world settings, file I/O.

use crate::data::*;
use crate::gfx::*;
use crate::sprites;

pub const FW: i32 = 160; // playfield width  (original bin starts at x=166)
pub const FH: i32 = 192;

#[derive(Clone, Debug)]
pub struct Obj {
    pub def: usize,
    pub x: i32,
    pub y: i32,
    pub frame: i32,
    pub lit: bool,
    pub timer: i32,
    pub aux: i32,
    pub score: u8,
    pub snd: u8,
}

impl Obj {
    pub fn new(def: usize, x: i32, y: i32) -> Obj {
        let ss = DEFS[def].ss;
        let (score, snd) = if ss & 0x80 != 0 { (0, 0) } else { (ss & 0x0F, (ss >> 4) & 7) };
        Obj { def, x, y, frame: 0, lit: false, timer: 0, aux: 0, score, snd }
    }
    pub fn kind(&self) -> Kind {
        DEFS[self.def].kind
    }
    pub fn sprite(&self) -> sprites::Sprite {
        let d = &DEFS[self.def];
        let extra = match d.kind {
            Kind::Drop1 | Kind::Drop2 => self.aux as u32,
            Kind::Catch1 => self.lit as u32,
            _ => 0,
        };
        let fr = match d.kind {
            Kind::Flip { .. } | Kind::Launcher | Kind::Spin => self.frame as usize,
            _ => {
                if self.lit {
                    1
                } else {
                    0
                }
            }
        };
        sprites::make(d, fr, extra)
    }
    pub fn size(&self) -> (i32, i32) {
        sprites::size_of(self.kind(), &DEFS[self.def])
    }
    pub fn reset(&mut self) {
        self.frame = 0;
        self.lit = false;
        self.timer = 0;
        self.aux = 0;
    }
}

#[derive(Clone, Debug)]
pub struct Poly {
    pub pts: Vec<(i32, i32)>,
    pub color: u8,
    pub solid: bool,
}

#[derive(Clone, Debug)]
pub struct Gate {
    pub slots: [i32; 3],
    pub bonus: u8,
    pub mult: bool,
    pub snd: u8,
}

impl Gate {
    pub fn empty() -> Gate {
        Gate { slots: [-1; 3], bonus: 1, mult: false, snd: 0 }
    }
}

#[derive(Clone, Debug)]
pub struct Table {
    pub name: String,
    pub objs: Vec<Obj>,
    pub polys: Vec<Poly>,
    /// gravity, speed, kick, elasticity (indices 0..7)
    pub wset: [u8; 4],
    pub gates: Vec<Gate>,
}

pub fn def_by_name(n: &str) -> usize {
    DEFS.iter().position(|d| d.name == n).unwrap_or(0)
}

impl Table {
    pub fn empty() -> Table {
        Table { name: "UNTITLED".into(), objs: vec![], polys: vec![], wset: [5, 4, 3, 3], gates: (0..6).map(|_| Gate::empty()).collect() }
    }

    pub fn remove_obj(&mut self, i: usize) {
        self.objs.remove(i);
        for g in self.gates.iter_mut() {
            for s in g.slots.iter_mut() {
                if *s == i as i32 {
                    *s = -1;
                } else if *s > i as i32 {
                    *s -= 1;
                }
            }
        }
    }

    pub fn to_text(&self) -> String {
        let mut s = String::new();
        s.push_str("PCS-RUST 1\n");
        s.push_str(&format!("NAME {}\n", self.name));
        s.push_str(&format!("WSET {} {} {} {}\n", self.wset[0], self.wset[1], self.wset[2], self.wset[3]));
        for o in &self.objs {
            s.push_str(&format!("OBJ {} {} {} {} {}\n", DEFS[o.def].name.replace(' ', "_"), o.x, o.y, o.score, o.snd));
        }
        for p in &self.polys {
            s.push_str(&format!("POLY {} {} {}", p.color, p.solid as i32, p.pts.len()));
            for (x, y) in &p.pts {
                s.push_str(&format!(" {} {}", x, y));
            }
            s.push('\n');
        }
        for (i, g) in self.gates.iter().enumerate() {
            s.push_str(&format!("LOGIC {} {} {} {} {} {} {}\n", i, g.slots[0], g.slots[1], g.slots[2], g.bonus, g.mult as i32, g.snd));
        }
        s
    }

    pub fn from_text(txt: &str) -> Result<Table, String> {
        let mut t = Table::empty();
        let mut lines = txt.lines();
        if lines.next().map(|l| l.trim()) != Some("PCS-RUST 1") {
            return Err("NOT A TABLE FILE".into());
        }
        for l in lines {
            let mut it = l.split_whitespace();
            let key = match it.next() {
                Some(k) => k,
                None => continue,
            };
            let rest: Vec<&str> = it.collect();
            let n = |i: usize| -> i32 { rest.get(i).and_then(|v| v.parse().ok()).unwrap_or(0) };
            match key {
                "NAME" => t.name = rest.join(" "),
                "WSET" => {
                    for i in 0..4 {
                        t.wset[i] = n(i).clamp(0, 7) as u8;
                    }
                }
                "OBJ" => {
                    let name = rest.get(0).map(|s| s.replace('_', " ")).unwrap_or_default();
                    if let Some(di) = DEFS.iter().position(|d| d.name == name) {
                        let mut o = Obj::new(di, n(1), n(2));
                        o.score = (n(3) as u8).min(15);
                        o.snd = (n(4) as u8).min(7);
                        t.objs.push(o);
                    }
                }
                "POLY" => {
                    let cnt = n(2).max(0) as usize;
                    let mut pts = vec![];
                    for i in 0..cnt {
                        pts.push((n(3 + 2 * i), n(4 + 2 * i)));
                    }
                    if pts.len() >= 3 {
                        t.polys.push(Poly { color: (n(0) as u8) & 7, solid: n(1) != 0, pts });
                    }
                }
                "LOGIC" => {
                    let i = n(0) as usize;
                    if i < 6 {
                        t.gates[i] = Gate { slots: [n(1), n(2), n(3)], bonus: (n(4) as u8).min(15), mult: n(5) != 0, snd: (n(6) as u8).min(7) };
                    }
                }
                _ => {}
            }
        }
        let no = t.objs.len() as i32;
        for g in t.gates.iter_mut() {
            for s in g.slots.iter_mut() {
                if *s >= no || *s < -1 {
                    *s = -1;
                }
            }
        }
        Ok(t)
    }

    /// The table that ships with the game.
    pub fn default_table() -> Table {
        let mut t = Table::empty();
        t.name = "STARTER TABLE".into();
        let wall = |pts: Vec<(i32, i32)>, c: u8| Poly { pts, color: c, solid: true };
        // outer walls
        t.polys.push(wall(vec![(0, 0), (4, 0), (4, 192), (0, 192)], BLUE));
        t.polys.push(wall(vec![(0, 0), (160, 0), (160, 4), (0, 4)], BLUE));
        t.polys.push(wall(vec![(156, 0), (160, 0), (160, 192), (156, 192)], BLUE));
        // launch lane divider
        t.polys.push(wall(vec![(145, 38), (149, 38), (149, 180), (145, 180)], BLUE));
        // top-right deflector
        t.polys.push(wall(vec![(156, 4), (156, 34), (122, 4)], VIOLET));
        // top-left corner deflector
        t.polys.push(wall(vec![(4, 4), (22, 4), (4, 22)], VIOLET));
        // lower guides toward the flippers
        t.polys.push(wall(vec![(4, 138), (4, 145), (52, 169), (52, 162)], GREEN));
        t.polys.push(wall(vec![(145, 138), (145, 145), (97, 169), (97, 162)], GREEN));
        // mid guides above the slingshots
        t.polys.push(wall(vec![(4, 100), (4, 108), (12, 120), (12, 110)], VIOLET));
        t.polys.push(wall(vec![(145, 100), (145, 108), (137, 120), (137, 110)], VIOLET));

        let mut add = |name: &str, x: i32, y: i32| -> usize {
            t.objs.push(Obj::new(def_by_name(name), x, y));
            t.objs.len() - 1
        };
        // plunger lane
        add("PLUNGER", 150, 166);
        add("BALL", 151, 160);
        // flippers
        add("LEFT FLIPPER", 48, 158);
        add("RIGHT FLIPPER", 79, 158);
        // slingshots
        add("LEFT SLINGSHOT", 12, 112);
        add("RIGHT SLINGSHOT", 122, 112);
        // bumpers
        add("BUMPER A", 56, 42);
        add("BUMPER B", 28, 58);
        add("BUMPER B", 104, 58);
        add("BUMPER E", 24, 84);
        add("BUMPER F", 108, 84);
        add("BUMPER D", 55, 82);
        add("BUMPER C", 20, 30);
        // top rollovers
        let r1 = add("ROLLOVER 1", 52, 14);
        let r2 = add("ROLLOVER 2", 70, 14);
        let r3 = add("ROLLOVER 3", 88, 14);
        // targets
        let g1 = add("TARGET 1", 36, 26);
        let g2 = add("TARGET 2", 62, 26);
        let g3 = add("TARGET 3", 88, 26);
        // drop targets (right side) and spinner
        let dr = add("DROP TARGETS V", 134, 46);
        add("SPINNER", 126, 96);
        // hole trap
        add("HOLE TRAP", 66, 108);
        // kickers on the sides
        add("KICKER VERTICAL", 106, 36);
        // gate leaving the lane
        add("GATE LEFT-ONLY", 136, 20);
        // wiring
        t.gates[0] = Gate { slots: [r1 as i32, r2 as i32, r3 as i32], bonus: 6, mult: true, snd: 4 };
        t.gates[1] = Gate { slots: [g1 as i32, g2 as i32, g3 as i32], bonus: 5, mult: false, snd: 5 };
        t.gates[2] = Gate { slots: [dr as i32, -1, -1], bonus: 4, mult: true, snd: 3 };
        t
    }
}

/// Render the static+animated parts of a table (no UI) into the framebuffer.
pub fn draw_table(fb: &mut Fb, t: &Table) {
    // background polys first, then solid
    for p in t.polys.iter().filter(|p| !p.solid) {
        fb.fill_poly(&p.pts, p.color);
    }
    for p in t.polys.iter().filter(|p| p.solid) {
        fb.fill_poly(&p.pts, p.color);
    }
    for o in &t.objs {
        if o.kind() == Kind::Ball {
            continue;
        }
        draw_sprite(fb, &o.sprite(), o.x, o.y);
    }
}

pub fn draw_sprite(fb: &mut Fb, s: &sprites::Sprite, x: i32, y: i32) {
    for yy in 0..s.h {
        for xx in 0..s.w {
            let c = s.px[(yy * s.w + xx) as usize];
            if c != 0 {
                fb.put(x + xx, y + yy, c);
            }
        }
    }
}
