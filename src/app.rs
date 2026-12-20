// SPDX-License-Identifier: MIT
// Copyright (C) 1982 Bill Budge; Copyright (C) 2026 Stormwindsky
//! Editor + game front end.

use crate::audio::Audio;
use crate::data::*;
use crate::gfx::*;
use crate::i18n::{tr, Lang};
use crate::sim::*;
use crate::table::*;
use minifb::Key;
use std::path::PathBuf;

pub const TITLE: &str = "Pinball Construction Rust Edition Unofficial";

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Title,
    Edit,
    Setup,
    Play,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Panel {
    Bin,
    Settings,
    Props,
    Wiring,
    Disk,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Tool {
    Hand,
    Pliers,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Sel {
    None,
    Obj(usize),
    Poly(usize),
}

#[derive(Clone)]
enum Drag {
    NewObj { def: usize, gx: i32, gy: i32 },
    NewPoly { def: usize, gx: i32, gy: i32 },
    Move { i: usize, gx: i32, gy: i32 },
    MovePoly { i: usize, lx: i32, ly: i32 },
    Vertex { p: usize, v: usize },
}

#[derive(Default)]
pub struct Events {
    pub mx: i32,
    pub my: i32,
    pub press: bool,
    pub down: bool,
    pub release: bool,
    pub rpress: bool,
    pub keys: Vec<Key>,
    pub chars: Vec<char>,
    pub shift: bool,
    pub l: bool,
    pub r: bool,
    pub plunge: bool,
}

pub struct App {
    pub mode: Mode,
    pub panel: Panel,
    pub tool: Tool,
    pub table: Table,
    pub sel: Sel,
    drag: Option<Drag>,
    pub sim: Option<Sim>,
    pub audio: Audio,
    pub status: String,
    pub quit: bool,
    confirm_quit: bool,
    help: bool,
    wire_sel: Option<(usize, usize)>,
    name_input: Option<String>,
    files: Vec<String>,
    setup_players: usize,
    setup_balls: i32,
    pub tick_acc: f64,
    pub frames: u32,
    ev_mx: i32,
    ev_my: i32,
    pub lang: Lang,
}

pub fn tables_dir() -> PathBuf {
    if let Ok(p) = std::env::var("PCS_TABLES") {
        return PathBuf::from(p);
    }
    let base = if cfg!(windows) {
        std::env::var("APPDATA").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("."))
    } else if let Ok(x) = std::env::var("XDG_DATA_HOME") {
        PathBuf::from(x)
    } else if let Ok(h) = std::env::var("HOME") {
        PathBuf::from(h).join(".local").join("share")
    } else {
        PathBuf::from(".")
    };
    base.join("PinballConstructionRustEdition")
}

fn load_lang() -> Lang {
    if let Ok(t) = std::fs::read_to_string(tables_dir().join("settings.cfg")) {
        for l in t.lines() {
            if let Some(v) = l.strip_prefix("lang=") {
                if let Some(l) = Lang::from_code(v) {
                    return l;
                }
            }
        }
    }
    Lang::EnUs
}

fn list_tables() -> Vec<String> {
    let mut v: Vec<String> = vec![];
    if let Ok(rd) = std::fs::read_dir(tables_dir()) {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) == Some("pct") {
                if let Some(s) = p.file_stem().and_then(|s| s.to_str()) {
                    v.push(s.to_string());
                }
            }
        }
    }
    v.sort();
    v
}

fn hit(x: i32, y: i32, rx: i32, ry: i32, rw: i32, rh: i32) -> bool {
    x >= rx && y >= ry && x < rx + rw && y < ry + rh
}

fn point_in_poly(pts: &[(i32, i32)], x: i32, y: i32) -> bool {
    let mut found = false;
    poly_scan(pts, |px, py| {
        if px == x && py == y {
            found = true;
        }
    });
    found
}

const TOOLS_X: i32 = 260;

impl App {
    pub fn new() -> App {
        App {
            mode: Mode::Title,
            panel: Panel::Bin,
            tool: Tool::Hand,
            table: Table::default_table(),
            sel: Sel::None,
            drag: None,
            sim: None,
            audio: Audio::new(),
            status: String::new(),
            quit: false,
            confirm_quit: false,
            help: false,
            wire_sel: None,
            name_input: None,
            files: vec![],
            setup_players: 1,
            setup_balls: 3,
            tick_acc: 0.0,
            frames: 0,
            ev_mx: 0,
            ev_my: 0,
            lang: load_lang(),
        }
    }

    pub fn tr(&self, s: &'static str) -> &'static str {
        tr(self.lang, s)
    }

    fn set_lang(&mut self, l: Lang) {
        self.lang = l;
        let dir = tables_dir();
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("settings.cfg"), format!("lang={}\n", l.code()));
    }

    pub fn start_play(&mut self) {
        self.sim = Some(Sim::new(self.table.clone(), self.setup_players, self.setup_balls));
        self.mode = Mode::Play;
        self.tick_acc = 0.0;
    }

    // ------------------------------------------------------------ updating

    pub fn update(&mut self, ev: &Events, dt: f64) {
        self.frames += 1;
        self.ev_mx = ev.mx;
        self.ev_my = ev.my;
        match self.mode {
            Mode::Title => {
                if ev.press || !ev.keys.is_empty() {
                    self.mode = Mode::Edit;
                    self.status = self.tr("DRAG PARTS ONTO THE TABLE").into();
                }
            }
            Mode::Edit => self.update_edit(ev),
            Mode::Setup => self.update_setup(ev),
            Mode::Play => self.update_play(ev, dt),
        }
    }

    fn update_setup(&mut self, ev: &Events) {
        for k in &ev.keys {
            match k {
                Key::Key1 | Key::NumPad1 => self.setup_players = 1,
                Key::Key2 | Key::NumPad2 => self.setup_players = 2,
                Key::Key3 | Key::NumPad3 => self.setup_players = 3,
                Key::Key4 | Key::NumPad4 => self.setup_players = 4,
                Key::Up | Key::Equal | Key::NumPadPlus => self.setup_balls = (self.setup_balls + 1).min(9),
                Key::Down | Key::Minus | Key::NumPadMinus => self.setup_balls = (self.setup_balls - 1).max(1),
                Key::Enter | Key::NumPadEnter | Key::Space => self.start_play(),
                Key::Escape => self.mode = Mode::Edit,
                _ => {}
            }
        }
        if ev.press {
            if hit(ev.mx, ev.my, 170, 90, 100, 12) {
                self.start_play();
            }
            for p in 0..4 {
                if hit(ev.mx, ev.my, 170 + p * 24, 44, 20, 12) {
                    self.setup_players = p as usize + 1;
                }
            }
            if hit(ev.mx, ev.my, 164, 60, 14, 12) {
                self.setup_balls = (self.setup_balls - 1).max(1);
            }
            if hit(ev.mx, ev.my, 242, 60, 14, 12) {
                self.setup_balls = (self.setup_balls + 1).min(9);
            }
        }
    }

    fn update_play(&mut self, ev: &Events, dt: f64) {
        let mut back = false;
        for k in &ev.keys {
            if *k == Key::Escape {
                back = true;
            }
            if *k == Key::F2 {
                let m = self.audio.toggle_mute();
                self.status = if m { self.tr("SOUND OFF").into() } else { self.tr("SOUND ON").into() };
            }
        }
        if let Some(sim) = self.sim.as_mut() {
            sim.inp = Input { l: ev.l, r: ev.r, plunge: ev.plunge };
            if sim.state == GState::Over && ev.keys.iter().any(|k| matches!(k, Key::Enter | Key::Space | Key::NumPadEnter)) {
                back = true;
            }
            if sim.no_ball {
                if ev.keys.iter().any(|_| true) {
                    back = true;
                }
            } else {
                self.tick_acc += dt;
                let rate = sim.tick_rate();
                let mut n = 0;
                while self.tick_acc >= 1.0 / rate && n < 12 {
                    self.tick_acc -= 1.0 / rate;
                    sim.step();
                    n += 1;
                    for s in sim.sfx.drain(..) {
                        self.audio.play(s);
                    }
                }
                if n == 12 {
                    self.tick_acc = 0.0;
                }
            }
        }
        if back {
            self.mode = Mode::Edit;
            self.sim = None;
            self.status = self.tr("BACK TO THE WORKSHOP").into();
        }
    }

    fn clamp_obj(&self, i: usize, x: i32, y: i32) -> (i32, i32) {
        let (w, h) = self.table.objs[i].size();
        (x.clamp(0, FW - w), y.clamp(0, FH - h))
    }

    fn update_edit(&mut self, ev: &Events) {
        // quit confirmation
        if self.confirm_quit {
            for k in &ev.keys {
                match k {
                    Key::Y | Key::O => self.quit = true,
                    Key::N | Key::Escape => self.confirm_quit = false,
                    _ => {}
                }
            }
            return;
        }
        // text entry
        if let Some(buf) = self.name_input.as_mut() {
            for c in &ev.chars {
                let c = c.to_ascii_uppercase();
                if (c.is_ascii_alphanumeric() || c == '_' || c == '-') && buf.len() < 15 {
                    buf.push(c);
                }
            }
            let mut done = false;
            let mut cancel = false;
            for k in &ev.keys {
                match k {
                    Key::Backspace => {
                        buf.pop();
                    }
                    Key::Enter | Key::NumPadEnter => done = true,
                    Key::Escape => cancel = true,
                    _ => {}
                }
            }
            if done {
                let name = buf.clone();
                self.name_input = None;
                if !name.is_empty() {
                    self.table.name = name;
                    self.save_table();
                }
            } else if cancel {
                self.name_input = None;
            }
            return;
        }

        for k in &ev.keys {
            match k {
                Key::Escape => {
                    if self.help {
                        self.help = false;
                    } else if self.wire_sel.is_some() {
                        self.wire_sel = None;
                    } else if self.panel != Panel::Bin {
                        self.panel = Panel::Bin;
                    } else {
                        self.confirm_quit = true;
                    }
                }
                Key::F1 | Key::H => self.help = !self.help,
                Key::P => {
                    self.mode = Mode::Setup;
                }
                Key::S => self.save_or_ask(),
                Key::L => self.open_disk(),
                Key::N => {
                    self.table = Table::empty();
                    self.sel = Sel::None;
                    self.status = self.tr("NEW EMPTY TABLE").into();
                }
                Key::F2 => {
                    let m = self.audio.toggle_mute();
                    self.status = if m { self.tr("SOUND OFF").into() } else { self.tr("SOUND ON").into() };
                }
                Key::Delete | Key::Backspace => self.delete_sel(),
                Key::C => {
                    if let Sel::Poly(i) = self.sel {
                        let p = &mut self.table.polys[i];
                        p.color = (p.color % 5) + 1;
                    }
                }
                Key::B => {
                    if let Sel::Poly(i) = self.sel {
                        let p = &mut self.table.polys[i];
                        p.solid = !p.solid;
                        self.status = if p.solid { tr(self.lang, "WALL: SOLID").into() } else { tr(self.lang, "WALL: BACKGROUND ONLY").into() };
                    }
                }
                Key::Left | Key::Right | Key::Up | Key::Down => {
                    let (dx, dy) = match k {
                        Key::Left => (-1, 0),
                        Key::Right => (1, 0),
                        Key::Up => (0, -1),
                        _ => (0, 1),
                    };
                    match self.sel {
                        Sel::Obj(i) => {
                            let (x, y) = (self.table.objs[i].x + dx, self.table.objs[i].y + dy);
                            let (x, y) = self.clamp_obj(i, x, y);
                            self.table.objs[i].x = x;
                            self.table.objs[i].y = y;
                        }
                        Sel::Poly(i) => {
                            for p in self.table.polys[i].pts.iter_mut() {
                                p.0 += dx;
                                p.1 += dy;
                            }
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }

        // hover status
        if !ev.down {
            self.status = self.hover_text(ev.mx, ev.my);
        }

        // continuing drags
        if let Some(d) = self.drag.clone() {
            match d {
                Drag::Move { i, gx, gy } => {
                    let (x, y) = self.clamp_obj(i, ev.mx - gx, ev.my - gy);
                    self.table.objs[i].x = x;
                    self.table.objs[i].y = y;
                }
                Drag::MovePoly { i, lx, ly } => {
                    let (dx, dy) = (ev.mx - lx, ev.my - ly);
                    for p in self.table.polys[i].pts.iter_mut() {
                        p.0 += dx;
                        p.1 += dy;
                    }
                    self.drag = Some(Drag::MovePoly { i, lx: ev.mx, ly: ev.my });
                }
                Drag::Vertex { p, v } => {
                    self.table.polys[p].pts[v] = (ev.mx.clamp(0, FW), ev.my.clamp(0, FH));
                }
                _ => {}
            }
            if ev.release || !ev.down {
                self.finish_drag(ev);
            }
            return;
        }

        if ev.rpress {
            self.right_click(ev);
        }
        if ev.press {
            self.left_click(ev);
        }
    }

    fn finish_drag(&mut self, ev: &Events) {
        let d = self.drag.take();
        match d {
            Some(Drag::NewObj { def, gx, gy }) => {
                if ev.mx < FW {
                    let sz = DEFS[def].w().max(1);
                    let _ = sz;
                    let o = Obj::new(def, 0, 0);
                    let (w, h) = o.size();
                    let x = (ev.mx - gx).clamp(0, FW - w);
                    let y = (ev.my - gy).clamp(0, FH - h);
                    let mut o = o;
                    o.x = x;
                    o.y = y;
                    self.table.objs.push(o);
                    self.sel = Sel::Obj(self.table.objs.len() - 1);
                }
            }
            Some(Drag::NewPoly { def, gx, gy }) => {
                if ev.mx < FW {
                    let tpl = match DEFS[def].kind {
                        Kind::PolyTpl(k) => poly_template(k),
                        _ => vec![],
                    };
                    let (ox, oy) = (ev.mx - gx, ev.my - gy);
                    let pts: Vec<(i32, i32)> = tpl.iter().map(|p| (p.0 + ox, p.1 + oy)).collect();
                    self.table.polys.push(Poly { pts, color: DEFS[def].color, solid: true });
                    self.sel = Sel::Poly(self.table.polys.len() - 1);
                }
            }
            Some(Drag::Move { i, .. }) => {
                if ev.mx >= FW {
                    self.table.remove_obj(i);
                    self.sel = Sel::None;
                    self.status = self.tr("PART REMOVED").into();
                }
            }
            Some(Drag::MovePoly { i, .. }) => {
                if ev.mx >= FW {
                    self.table.polys.remove(i);
                    self.sel = Sel::None;
                    self.status = self.tr("WALL REMOVED").into();
                }
            }
            _ => {}
        }
    }

    fn delete_sel(&mut self) {
        match self.sel {
            Sel::Obj(i) => {
                self.table.remove_obj(i);
            }
            Sel::Poly(i) => {
                self.table.polys.remove(i);
            }
            _ => {}
        }
        self.sel = Sel::None;
    }

    fn hover_text(&self, mx: i32, my: i32) -> String {
        if mx >= TOOLS_X {
            for i in 0..7 {
                if hit(mx, my, TOOLS_X, 4 + i * 22, 18, 18) {
                    return self.tr(["HAND: MOVE PARTS", "PLIERS: REMOVE PARTS", "SETTINGS", "SCORE AND SOUND", "WIRING (AND GATES)", "DISK: SAVE / LOAD", "PLAY THE TABLE"][i as usize]).into();
                }
            }
        } else if mx >= FW && self.panel == Panel::Bin {
            for d in DEFS.iter().take(NDEFS) {
                if hit(mx, my, d.x0 - 1, d.y0 - 1, d.w() + 2, d.h() + 2) {
                    return self.tr(d.name).into();
                }
            }
        } else if mx < FW {
            for o in self.table.objs.iter().rev() {
                let (w, h) = o.size();
                if hit(mx, my, o.x - 1, o.y - 1, w + 2, h + 2) {
                    return self.tr(DEFS[o.def].name).into();
                }
            }
        }
        self.status.clone()
    }

    fn open_disk(&mut self) {
        self.files = list_tables();
        self.panel = Panel::Disk;
    }

    fn save_or_ask(&mut self) {
        if self.table.name == "UNTITLED" || self.table.name == "STARTER TABLE" {
            self.name_input = Some(String::new());
            self.panel = Panel::Disk;
        } else {
            self.save_table();
        }
    }

    fn save_table(&mut self) {
        let dir = tables_dir();
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join(format!("{}.pct", self.table.name));
        match std::fs::write(&path, self.table.to_text()) {
            Ok(_) => self.status = format!("{} {}", self.tr("SAVED"), self.table.name),
            Err(_) => self.status = self.tr("SAVE FAILED").into(),
        }
        self.files = list_tables();
    }

    fn load_table(&mut self, name: &str) {
        let path = tables_dir().join(format!("{}.pct", name));
        match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| Table::from_text(&t)) {
            Ok(mut t) => {
                t.name = name.to_string();
                self.table = t;
                self.sel = Sel::None;
                self.status = format!("{} {}", self.tr("LOADED"), name);
            }
            Err(_) => self.status = self.tr("LOAD FAILED").into(),
        }
    }

    fn right_click(&mut self, ev: &Events) {
        if let Sel::Poly(i) = self.sel {
            let pts = &self.table.polys[i].pts;
            if pts.len() > 3 {
                if let Some(v) = pts.iter().position(|p| (p.0 - ev.mx).abs() <= 3 && (p.1 - ev.my).abs() <= 3) {
                    self.table.polys[i].pts.remove(v);
                    return;
                }
            }
        }
        if self.panel == Panel::Wiring {
            self.wiring_click(ev, true);
        }
    }

    fn left_click(&mut self, ev: &Events) {
        let (mx, my) = (ev.mx, ev.my);
        // tool column
        if mx >= TOOLS_X {
            for i in 0..7 {
                if hit(mx, my, TOOLS_X, 4 + i * 22, 18, 18) {
                    match i {
                        0 => self.tool = Tool::Hand,
                        1 => self.tool = Tool::Pliers,
                        2 => self.panel = if self.panel == Panel::Settings { Panel::Bin } else { Panel::Settings },
                        3 => self.panel = if self.panel == Panel::Props { Panel::Bin } else { Panel::Props },
                        4 => {
                            self.panel = if self.panel == Panel::Wiring { Panel::Bin } else { Panel::Wiring };
                            self.wire_sel = None;
                        }
                        5 => {
                            if self.panel == Panel::Disk {
                                self.panel = Panel::Bin;
                            } else {
                                self.open_disk();
                            }
                        }
                        _ => self.mode = Mode::Setup,
                    }
                    if i >= 2 {
                        self.tool = Tool::Hand;
                    }
                    return;
                }
            }
            return;
        }
        // right-hand panel
        if mx >= FW {
            match self.panel {
                Panel::Bin => {
                    for (di, d) in DEFS.iter().enumerate().take(NDEFS) {
                        if hit(mx, my, d.x0 - 1, d.y0 - 1, d.w() + 2, d.h() + 2) {
                            let (gx, gy) = (mx - d.x0, my - d.y0);
                            if let Kind::PolyTpl(_) = d.kind {
                                self.drag = Some(Drag::NewPoly { def: di, gx, gy });
                            } else {
                                self.drag = Some(Drag::NewObj { def: di, gx, gy });
                            }
                            return;
                        }
                    }
                }
                Panel::Settings => self.settings_click(ev),
                Panel::Props => self.props_click(ev),
                Panel::Wiring => self.wiring_click(ev, false),
                Panel::Disk => self.disk_click(ev),
            }
            return;
        }
        // playfield
        if mx < FW && my < FH {
            // wiring assignment
            if self.panel == Panel::Wiring {
                if let Some((g, s)) = self.wire_sel {
                    for i in (0..self.table.objs.len()).rev() {
                        let o = &self.table.objs[i];
                        let (w, h) = o.size();
                        if hit(mx, my, o.x - 1, o.y - 1, w + 2, h + 2) && o.kind() != Kind::Ball {
                            self.table.gates[g].slots[s] = i as i32;
                            self.wire_sel = None;
                            return;
                        }
                    }
                    return;
                }
            }
            // vertex handles / edge insert of the selected polygon
            if let Sel::Poly(pi) = self.sel {
                let pts = self.table.polys[pi].pts.clone();
                if let Some(v) = pts.iter().position(|p| (p.0 - mx).abs() <= 3 && (p.1 - my).abs() <= 3) {
                    self.drag = Some(Drag::Vertex { p: pi, v });
                    return;
                }
                if ev.shift {
                    let n = pts.len();
                    for k in 0..n {
                        let (a, b) = (pts[k], pts[(k + 1) % n]);
                        if dist_seg(mx, my, a, b) <= 3.0 {
                            self.table.polys[pi].pts.insert(k + 1, (mx, my));
                            self.drag = Some(Drag::Vertex { p: pi, v: k + 1 });
                            return;
                        }
                    }
                }
            }
            for i in (0..self.table.objs.len()).rev() {
                let o = &self.table.objs[i];
                let (w, h) = o.size();
                if hit(mx, my, o.x - 1, o.y - 1, w + 2, h + 2) {
                    if self.tool == Tool::Pliers {
                        self.table.remove_obj(i);
                        self.sel = Sel::None;
                    } else {
                        self.sel = Sel::Obj(i);
                        self.drag = Some(Drag::Move { i, gx: mx - o.x, gy: my - o.y });
                    }
                    return;
                }
            }
            for i in (0..self.table.polys.len()).rev() {
                if point_in_poly(&self.table.polys[i].pts, mx, my) {
                    if self.tool == Tool::Pliers {
                        self.table.polys.remove(i);
                        self.sel = Sel::None;
                    } else {
                        self.sel = Sel::Poly(i);
                        self.drag = Some(Drag::MovePoly { i, lx: mx, ly: my });
                    }
                    return;
                }
            }
            self.sel = Sel::None;
        }
    }

    fn settings_click(&mut self, ev: &Events) {
        if hit(ev.mx, ev.my, 164, 148, 14, 14) {
            let l = self.lang.next(-1);
            self.set_lang(l);
        }
        if hit(ev.mx, ev.my, 242, 148, 14, 14) {
            let l = self.lang.next(1);
            self.set_lang(l);
        }
        for r in 0..4 {
            let y = 20 + r * 30;
            if hit(ev.mx, ev.my, 166, y + 12, 12, 12) {
                self.table.wset[r as usize] = self.table.wset[r as usize].saturating_sub(1);
            }
            if hit(ev.mx, ev.my, 238, y + 12, 12, 12) {
                self.table.wset[r as usize] = (self.table.wset[r as usize] + 1).min(7);
            }
            if hit(ev.mx, ev.my, 180, y + 12, 56, 12) {
                self.table.wset[r as usize] = (((ev.mx - 180) * 8) / 56).clamp(0, 7) as u8;
            }
        }
    }

    fn props_click(&mut self, ev: &Events) {
        let i = match self.sel {
            Sel::Obj(i) => i,
            _ => return,
        };
        for k in 0..16 {
            let (x, y) = (166 + (k % 4) * 22, 50 + (k / 4) * 14);
            if hit(ev.mx, ev.my, x, y, 21, 13) {
                self.table.objs[i].score = k as u8;
            }
        }
        for k in 0..8 {
            let (x, y) = (166 + (k % 8) * 11, 128);
            if hit(ev.mx, ev.my, x, y, 10, 13) {
                self.table.objs[i].snd = k as u8;
                self.audio.play(k as u8);
            }
        }
    }

    fn wiring_click(&mut self, ev: &Events, right: bool) {
        for g in 0..6usize {
            let y = 12 + g as i32 * 26;
            for s in 0..3usize {
                if hit(ev.mx, ev.my, 164 + s as i32 * 29, y, 27, 10) {
                    if right || self.wire_sel == Some((g, s)) {
                        self.table.gates[g].slots[s] = -1;
                        self.wire_sel = None;
                    } else {
                        self.wire_sel = Some((g, s));
                    }
                    return;
                }
            }
            let ga = &mut self.table.gates[g];
            if hit(ev.mx, ev.my, 164, y + 12, 32, 9) {
                ga.bonus = if right { (ga.bonus + 15) % 16 } else { (ga.bonus + 1) % 16 };
            }
            if hit(ev.mx, ev.my, 200, y + 12, 18, 9) {
                ga.mult = !ga.mult;
            }
            if hit(ev.mx, ev.my, 222, y + 12, 28, 9) {
                ga.snd = if right { (ga.snd + 7) % 8 } else { (ga.snd + 1) % 8 };
                self.audio.play(ga.snd);
            }
        }
    }

    fn disk_click(&mut self, ev: &Events) {
        if hit(ev.mx, ev.my, 162, 145, 96, 12) {
            self.table = Table::empty();
            self.sel = Sel::None;
            self.status = self.tr("NEW EMPTY TABLE").into();
        }
        if hit(ev.mx, ev.my, 162, 159, 96, 12) {
            self.save_or_ask();
        }
        if hit(ev.mx, ev.my, 162, 131, 96, 12) {
            self.name_input = Some(String::new());
        }
        if hit(ev.mx, ev.my, 164, 18, 94, 10) {
            self.table = Table::default_table();
            self.sel = Sel::None;
            self.status = self.tr("LOADED STARTER TABLE").into();
        }
        for (k, f) in self.files.clone().iter().enumerate().take(8) {
            if hit(ev.mx, ev.my, 164, 30 + k as i32 * 11, 94, 10) {
                self.load_table(f);
            }
        }
    }

    // ------------------------------------------------------------ drawing

    pub fn render(&self, fb: &mut Fb) {
        fb.clear(BLACK);
        match self.mode {
            Mode::Title => self.draw_title(fb),
            Mode::Edit | Mode::Setup => {
                self.draw_edit(fb);
                if self.mode == Mode::Setup {
                    self.draw_setup(fb);
                }
            }
            Mode::Play => self.draw_play(fb),
        }
    }

    fn draw_title(&self, fb: &mut Fb) {
        let cols = [VIOLET, GREEN, ORANGE, BLUE];
        for (i, l) in ["PINBALL", "CONSTRUCTION", "RUST EDITION", "UNOFFICIAL"].iter().enumerate() {
            fb.text_c(140, 22 + i as i32 * 12, l, cols[i]);
        }
        fb.rect(40, 76, 200, 1, WHITE);
        fb.text_c(140, 88, self.tr("ORIGINAL GAME BY BILL BUDGE (1982)"), WHITE);
        fb.text_c(140, 100, self.tr("FOR THE APPLE II"), WHITE);
        fb.text_c(140, 116, self.tr("RUST PORT BY STORMWINDSKY (2026)"), WHITE);
        fb.text_c(140, 128, self.tr("MIT LICENSE - UNOFFICIAL FAN PORT"), GRAY);
        // little ball animation
        let t = self.frames as f32 / 30.0;
        let bx = 140.0 + (t.sin() * 90.0);
        let by = 150.0 + ((t * 2.0).sin().abs() * -14.0);
        for py in 0..5 {
            for px in 0..5 {
                if [0x0E, 0x1F, 0x1F, 0x1F, 0x0E][py as usize] & (0x10 >> px) != 0 {
                    fb.put(bx as i32 + px, by as i32 + py, WHITE);
                }
            }
        }
        if (self.frames / 30) % 2 == 0 {
            fb.text_c(140, 176, self.tr("PRESS ANY KEY OR CLICK"), GREEN);
        }
    }

    fn draw_tools(&self, fb: &mut Fb) {
        for i in 0..7i32 {
            let (x, y) = (TOOLS_X, 4 + i * 22);
            let active = (i == 0 && self.tool == Tool::Hand)
                || (i == 1 && self.tool == Tool::Pliers)
                || (i == 2 && self.panel == Panel::Settings)
                || (i == 3 && self.panel == Panel::Props)
                || (i == 4 && self.panel == Panel::Wiring)
                || (i == 5 && self.panel == Panel::Disk);
            fb.rect(x, y, 18, 18, if active { DGRAY } else { BLACK });
            fb.frame(x, y, 18, 18, if active { WHITE } else { GRAY });
            let c = [WHITE, ORANGE, GREEN, VIOLET, BLUE, WHITE, GREEN][i as usize];
            let (cx, cy) = (x + 9, y + 9);
            match i {
                0 => {
                    fb.line(cx - 3, cy - 5, cx - 3, cy + 3, c);
                    fb.line(cx, cy - 6, cx, cy + 3, c);
                    fb.line(cx + 3, cy - 5, cx + 3, cy + 3, c);
                    fb.line(cx - 4, cy + 3, cx + 4, cy + 3, c);
                    fb.line(cx - 3, cy + 6, cx + 3, cy + 6, c);
                }
                1 => {
                    fb.line(cx - 5, cy - 5, cx + 3, cy + 3, c);
                    fb.line(cx + 5, cy - 5, cx - 3, cy + 3, c);
                    fb.line(cx - 6, cy + 6, cx - 2, cy + 2, WHITE);
                    fb.line(cx + 6, cy + 6, cx + 2, cy + 2, WHITE);
                }
                2 => {
                    fb.line(cx - 5, cy + 5, cx + 3, cy - 3, c);
                    fb.rect(cx + 2, cy - 6, 4, 4, WHITE);
                }
                3 => {
                    fb.rect(cx - 3, cy + 1, 4, 4, c);
                    fb.line(cx + 1, cy + 2, cx + 1, cy - 6, c);
                    fb.line(cx + 1, cy - 6, cx + 4, cy - 4, c);
                }
                4 => {
                    fb.line(cx - 5, cy - 5, cx, cy - 5, c);
                    fb.line(cx - 5, cy + 5, cx, cy + 5, c);
                    fb.line(cx - 5, cy - 5, cx - 5, cy + 5, c);
                    fb.line(cx, cy - 5, cx + 4, cy - 2, c);
                    fb.line(cx + 4, cy - 2, cx + 4, cy + 2, c);
                    fb.line(cx + 4, cy + 2, cx, cy + 5, c);
                }
                5 => {
                    fb.frame(cx - 5, cy - 5, 11, 11, c);
                    fb.rect(cx - 3, cy - 5, 6, 4, c);
                    fb.rect(cx - 3, cy + 1, 6, 4, GRAY);
                }
                _ => {
                    fb.fill_poly(&[(cx - 3, cy - 5), (cx + 5, cy), (cx - 3, cy + 5)], c);
                }
            }
        }
        fb.rect(TOOLS_X, 160, 18, 1, DGRAY);
        fb.text(TOOLS_X + 3, 166, "F1", GRAY);
    }

    fn draw_edit(&self, fb: &mut Fb) {
        // playfield
        draw_table(fb, &self.table);
        for o in &self.table.objs {
            if o.kind() == Kind::Ball {
                draw_sprite(fb, &o.sprite(), o.x, o.y);
            }
        }
        fb.rect(FW, 0, 1, FH, DGRAY);
        // wiring badges
        if self.panel == Panel::Wiring {
            for (g, ga) in self.table.gates.iter().enumerate() {
                for &s in &ga.slots {
                    if s >= 0 && (s as usize) < self.table.objs.len() {
                        let o = &self.table.objs[s as usize];
                        fb.text(o.x, o.y - 8, &format!("{}", g + 1), WHITE);
                    }
                }
            }
        }
        // selection
        match self.sel {
            Sel::Obj(i) if i < self.table.objs.len() => {
                let o = &self.table.objs[i];
                let (w, h) = o.size();
                if (self.frames / 8) % 2 == 0 {
                    fb.frame(o.x - 1, o.y - 1, w + 2, h + 2, GRAY);
                }
            }
            Sel::Poly(i) if i < self.table.polys.len() => {
                let p = &self.table.polys[i];
                let n = p.pts.len();
                for k in 0..n {
                    let (a, b) = (p.pts[k], p.pts[(k + 1) % n]);
                    fb.line(a.0, a.1, b.0, b.1, WHITE);
                }
                for &(x, y) in &p.pts {
                    fb.rect(x - 1, y - 1, 3, 3, ORANGE);
                }
            }
            _ => {}
        }
        // right panel
        match self.panel {
            Panel::Bin => self.draw_bin(fb),
            Panel::Settings => self.draw_settings(fb),
            Panel::Props => self.draw_props(fb),
            Panel::Wiring => self.draw_wiring(fb),
            Panel::Disk => self.draw_disk(fb),
        }
        self.draw_tools(fb);
        // drag ghost
        if let Some(d) = &self.drag {
            match d {
                Drag::NewObj { def, gx, gy } => {
                    let o = Obj::new(*def, self.ev_mx - gx, self.ev_my - gy);
                    draw_sprite(fb, &o.sprite(), o.x, o.y);
                }
                Drag::NewPoly { def, gx, gy } => {
                    if let Kind::PolyTpl(k) = DEFS[*def].kind {
                        let pts: Vec<(i32, i32)> = poly_template(k).iter().map(|p| (p.0 + self.ev_mx - gx, p.1 + self.ev_my - gy)).collect();
                        fb.fill_poly(&pts, DEFS[*def].color);
                    }
                }
                _ => {}
            }
        }
        // status area (two lines of up to 15 characters)
        fb.rect(FW + 1, 175, 98, 17, BLACK);
        fb.text_wrap(FW + 4, 177, &self.status, 15, WHITE, 2);
        if self.confirm_quit {
            fb.rect(40, 76, 200, 38, BLACK);
            fb.frame(40, 76, 200, 38, WHITE);
            fb.text_c(140, 87, self.tr("QUIT THE WORKSHOP?"), WHITE);
            fb.text_c(140, 100, self.tr("Y = YES   N = NO"), GREEN);
        }
        if self.help {
            self.draw_help(fb);
        }
    }

    fn draw_bin(&self, fb: &mut Fb) {
        for (di, d) in DEFS.iter().enumerate().take(NDEFS) {
            if let Kind::PolyTpl(k) = d.kind {
                let pts: Vec<(i32, i32)> = poly_template(k).iter().map(|p| (p.0 + d.x0, p.1 + d.y0)).collect();
                fb.fill_poly(&pts, d.color);
            } else {
                let o = Obj::new(di, d.x0, d.y0);
                draw_sprite(fb, &o.sprite(), d.x0, d.y0);
            }
        }
    }

    fn panel_title(&self, fb: &mut Fb, t: &str) {
        fb.text_c(209, 4, t, WHITE);
        fb.rect(164, 13, 94, 1, GRAY);
    }

    fn draw_settings(&self, fb: &mut Fb) {
        self.panel_title(fb, self.tr("SETTINGS"));
        let names = ["GRAVITY", "GAME SPEED", "BUMPER KICK", "ELASTICITY"];
        for r in 0..4i32 {
            let y = 20 + r * 30;
            fb.text(166, y, self.tr(names[r as usize]), [GREEN, VIOLET, ORANGE, BLUE][r as usize]);
            fb.text(168, y + 13, "<", WHITE);
            fb.text(240, y + 13, ">", WHITE);
            let v = self.table.wset[r as usize] as i32;
            for k in 0..8 {
                let c = if k <= v { WHITE } else { DGRAY };
                fb.rect(180 + k * 7, y + 12, 6, 10, c);
            }
        }
        // language selector
        fb.rect(164, 135, 94, 1, DGRAY);
        fb.text(166, 138, self.tr("LANGUAGE"), WHITE);
        fb.text(168, 153, "<", WHITE);
        fb.text(246, 153, ">", WHITE);
        let name = self.lang.native_name();
        match name.split_once(" (") {
            Some((a, b)) => {
                fb.text_c(209, 148, a, GREEN);
                fb.text_c(209, 157, &format!("({}", b), GREEN);
            }
            None => fb.text_c(209, 152, name, GREEN),
        }
    }

    fn draw_props(&self, fb: &mut Fb) {
        self.panel_title(fb, self.tr("SCORE AND SOUND"));
        match self.sel {
            Sel::Obj(i) if i < self.table.objs.len() => {
                let o = &self.table.objs[i];
                fb.text_wrap(166, 17, self.tr(DEFS[o.def].name), 15, WHITE, 2);
                fb.text(166, 40, self.tr("POINTS"), GREEN);
                for k in 0..16i32 {
                    let (x, y) = (166 + (k % 4) * 22, 50 + (k / 4) * 14);
                    let on = o.score as i32 == k;
                    fb.rect(x, y, 21, 13, if on { WHITE } else { DGRAY });
                    let t = format!("{}", SCORE_TBL[k as usize] * 10);
                    fb.text_c(x + 10, y + 3, &t, if on { BLACK } else { WHITE });
                }
                fb.text(166, 118, self.tr("SOUND"), ORANGE);
                for k in 0..8i32 {
                    let (x, y) = (166 + k * 11, 128);
                    let on = o.snd as i32 == k;
                    fb.rect(x, y, 10, 13, if on { WHITE } else { DGRAY });
                    fb.text(x + 2, y + 3, &format!("{}", k), if on { BLACK } else { WHITE });
                }
                fb.text(166, 146, self.tr("0 = SILENT"), GRAY);
            }
            _ => {
                fb.text_wrap(166, 40, self.tr("SELECT A PART ON THE TABLE FIRST"), 15, WHITE, 5);
            }
        }
    }

    fn draw_wiring(&self, fb: &mut Fb) {
        self.panel_title(fb, self.tr("WIRING"));
        for g in 0..6usize {
            let y = 12 + g as i32 * 26;
            let ga = &self.table.gates[g];
            for s in 0..3usize {
                let x = 164 + s as i32 * 29;
                let sel = self.wire_sel == Some((g, s));
                fb.rect(x, y, 27, 10, if sel { WHITE } else { DGRAY });
                let t = if ga.slots[s] >= 0 && (ga.slots[s] as usize) < self.table.objs.len() {
                    DEFS[self.table.objs[ga.slots[s] as usize].def].short.to_string()
                } else {
                    "----".to_string()
                };
                fb.text(x + 2, y + 2, &t.chars().take(4).collect::<String>(), if sel { BLACK } else { WHITE });
            }
            fb.text(164, y + 13, &format!("B{:>2}", BONUS_TBL[ga.bonus as usize]), GREEN);
            fb.text(200, y + 13, if ga.mult { "X+" } else { "X-" }, VIOLET);
            fb.text(222, y + 13, &format!("S{}", ga.snd), ORANGE);
            fb.text(244, y + 13, &format!("{}", g + 1), WHITE);
        }
    }

    fn draw_disk(&self, fb: &mut Fb) {
        self.panel_title(fb, self.tr("DISK"));
        fb.rect(164, 18, 94, 10, DGRAY);
        fb.text(166, 20, self.tr("STARTER TABLE"), GREEN);
        for (k, f) in self.files.iter().enumerate().take(8) {
            let y = 30 + k as i32 * 11;
            fb.rect(164, y, 94, 10, DGRAY);
            fb.text(166, y + 2, &f.chars().take(15).collect::<String>(), WHITE);
        }
        if self.files.is_empty() {
            fb.text_wrap(166, 34, self.tr("NO SAVED TABLES"), 15, GRAY, 2);
        }
        fb.rect(162, 131, 96, 12, DGRAY);
        if let Some(buf) = &self.name_input {
            fb.text(166, 121, self.tr("NAME + ENTER"), ORANGE);
            let t = format!("{}{}", buf, if (self.frames / 15) % 2 == 0 { "_" } else { " " });
            fb.text(166, 134, &t, WHITE);
        } else {
            fb.text(163, 134, self.tr("SAVE AS..."), WHITE);
        }
        fb.rect(162, 145, 96, 12, DGRAY);
        fb.text_c(210, 148, self.tr("NEW"), ORANGE);
        fb.rect(162, 159, 96, 12, DGRAY);
        fb.text_c(210, 162, self.tr("SAVE"), GREEN);
    }

    fn draw_help(&self, fb: &mut Fb) {
        fb.rect(4, 2, 252, 188, BLACK);
        fb.frame(4, 2, 252, 188, WHITE);
        let lines: [(&'static str, u8); 19] = [
            ("HOW TO BUILD", WHITE),
            ("DRAG PARTS FROM THE BIN TO THE TABLE", GREEN),
            ("DROP A PART BACK IN THE BIN TO REMOVE IT", GREEN),
            ("DEL REMOVES THE SELECTED PART/WALL", GREEN),
            ("WALLS: DRAG THE CORNER HANDLES,", VIOLET),
            ("SHIFT+CLICK EDGE ADDS A CORNER,", VIOLET),
            ("RIGHT CLICK A CORNER REMOVES IT,", VIOLET),
            ("C = COLOR   B = SOLID/BACKGROUND", VIOLET),
            ("ARROW KEYS NUDGE THE SELECTION", GREEN),
            ("S = SAVE   L = LOAD", ORANGE),
            ("N = NEW TABLE   F2 = SOUND ON/OFF", ORANGE),
            ("P = PLAY THE TABLE", ORANGE),
            ("WIRING: CLICK A SLOT,", BLUE),
            ("THEN CLICK A PART", BLUE),
            ("PLAYING", WHITE),
            ("Z / LEFT = LEFT FLIPPER", BLUE),
            ("/ OR RIGHT = RIGHT FLIPPER", BLUE),
            ("SPACE / DOWN = PLUNGER (HOLD, RELEASE)", BLUE),
            ("ESC = BACK TO THE WORKSHOP", BLUE),
        ];
        for (i, (t, c)) in lines.iter().enumerate() {
            fb.text(10, 8 + i as i32 * 9, self.tr(t), *c);
        }
    }

    fn draw_setup(&self, fb: &mut Fb) {
        fb.rect(162, 20, 94, 100, BLACK);
        fb.frame(162, 20, 94, 100, WHITE);
        fb.text_c(209, 24, self.tr("NEW GAME"), WHITE);
        fb.text(170, 34, self.tr("PLAYERS"), GREEN);
        for p in 0..4i32 {
            let on = self.setup_players as i32 == p + 1;
            fb.rect(170 + p * 24, 44, 20, 12, if on { WHITE } else { DGRAY });
            fb.text(177 + p * 24, 47, &format!("{}", p + 1), if on { BLACK } else { WHITE });
        }
        fb.text(168, 63, "-", WHITE);
        fb.text(246, 63, "+", WHITE);
        fb.text_c(207, 63, &format!("{} {}", self.setup_balls, self.tr("BALLS")), VIOLET);
        fb.rect(170, 90, 80, 12, GREEN);
        fb.text_c(210, 93, self.tr("START"), BLACK);
        fb.text_c(209, 108, self.tr("ENTER = START"), GRAY);
    }

    fn draw_play(&self, fb: &mut Fb) {
        let sim = match &self.sim {
            Some(s) => s,
            None => return,
        };
        sim.draw_field(fb);
        fb.rect(FW, 0, 1, FH, DGRAY);
        let x = FW + 6;
        fb.text(x, 6, "PINBALL", VIOLET);
        fb.text(x, 15, "CONSTRUCTION", GREEN);
        fb.text(x, 24, "RUST EDITION", ORANGE);
        fb.rect(x, 34, 100, 1, DGRAY);
        for p in 0..sim.players {
            let cur = p == sim.cur && sim.state != GState::Over;
            let t = format!("P{} {:>9}", p + 1, sim.scores[p]);
            fb.text(x, 42 + p as i32 * 10, &t, if cur { WHITE } else { GRAY });
        }
        fb.text(x, 90, &format!("{} {}", self.tr("PLAYER"), sim.cur + 1), WHITE);
        fb.text(
            x,
            100,
            &format!("{} {} {} {}", self.tr("BALL"), sim.ball_no[sim.cur], self.tr("OF"), sim.balls_per),
            WHITE,
        );
        fb.text(x, 114, self.tr("BALL BONUS"), BLUE);
        fb.text(x, 123, &format!("{:>9}", sim.bonus * 1000), WHITE);
        fb.text(x, 134, &format!("BONUS X{}", sim.bmult), BLUE);
        if sim.no_ball {
            fb.text(x, 150, self.tr("NO BALL ON TABLE!"), ORANGE);
            fb.text_wrap(x, 159, self.tr("ADD A BALL PART"), 18, ORANGE, 2);
        } else if sim.state == GState::BallEnd {
            fb.text(x, 150, &format!("BONUS {} X{}", sim.last_bonus, sim.last_mult), ORANGE);
        } else if sim.state == GState::Over {
            fb.text(x, 150, self.tr("GAME OVER"), ORANGE);
            fb.text(x, 159, self.tr("ENTER = WORKSHOP"), GRAY);
        }
        fb.text(x, 164 + 9 * 0, self.tr("Z / FLIPPERS"), GRAY);
        fb.text(x, 173, self.tr("SPACE PLUNGER"), GRAY);
        fb.text(x, 182, self.tr("ESC WORKSHOP"), GRAY);
    }
}

fn dist_seg(px: i32, py: i32, a: (i32, i32), b: (i32, i32)) -> f32 {
    let (px, py) = (px as f32, py as f32);
    let (ax, ay, bx, by) = (a.0 as f32, a.1 as f32, b.0 as f32, b.1 as f32);
    let (vx, vy) = (bx - ax, by - ay);
    let l2 = vx * vx + vy * vy;
    let t = if l2 > 0.0 { (((px - ax) * vx + (py - ay) * vy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    ((px - (ax + t * vx)).powi(2) + (py - (ay + t * vy)).powi(2)).sqrt()
}
