// SPDX-License-Identifier: MIT
// Copyright (C) 1982 Bill Budge; Copyright (C) 2026 Stormwindsky
use crate::gfx::*;
use crate::sim::*;
use crate::table::*;

pub fn save_ppm(fb: &Fb, path: &str, scale: usize) {
    let mut out = format!("P6\n{} {}\n255\n", W as usize * scale, H as usize * scale).into_bytes();
    for y in 0..H as usize * scale {
        for x in 0..W as usize * scale {
            let c = PALETTE[(fb.px[(y / scale) * W as usize + x / scale] & 7) as usize];
            out.extend_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, c as u8]);
        }
    }
    std::fs::write(path, out).unwrap();
}

pub fn run(args: &[String]) {
    let table = Table::default_table();
    let mut s = Sim::new(table, 1, 3);
    let shot_at: i64 = args.iter().position(|a| a == "--shot-at").and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()).unwrap_or(-1);
    let mut seed = 77u32;
    let mut maxy_after_launch = 999;
    let mut shots = 0;
    for t in 0..120_000i64 {
        // scripted player
        let ph = (t % 700) as i32;
        s.inp.plunge = ph < 45 + (seed % 15) as i32;
        let mut l = false;
        let mut r = false;
        for b in &s.balls {
            if b.alive && b.y > 140 && b.x < 150 {
                if b.x < 74 && (t % 90) < 25 { l = true }
                if b.x >= 74 && (t % 90) < 25 { r = true }
            }
        }
        if args.iter().any(|a| a=="--noflip") { l=false; r=false; }
        s.inp.l = l; s.inp.r = r;
        if s.state == GState::Playing && t % 7 == 0 { if let Some(b) = s.balls.first() { if b.y < maxy_after_launch && !b.waiting { maxy_after_launch = b.y; } } }
        s.step();
        s.sfx.clear();
        if t % 1500 == 0 && args.iter().any(|a| a=="--trace") { let b=&s.balls[0]; println!("t={} ball=({},{}) v=({},{}) alive={} held={:?} wait={} stuck={}", t,b.x,b.y,b.bdx,b.bdy,b.alive,b.held,b.waiting,b.stuck); }
        if t == shot_at || (shot_at >= 0 && t > shot_at && t % 40 == 0 && shots < 4 && t < shot_at + 200) {
            let mut fb = Fb::new();
            s.draw_field(&mut fb);
            save_ppm(&fb, &format!("/home/claude/shot{}.ppm", shots), 4);
            shots += 1;
        }
        if s.state == GState::BallEnd && s.timer == 1 { println!("ball drained at tick {} score {:?}", t, s.scores[0]); }
        if s.state == GState::Over { println!("game over at tick {}", t); break; }
    }
    println!("drained {} nudges {} scores {:?} maxheight {}", s.stat_drained, s.stat_nudges, s.scores, maxy_after_launch);
}

pub fn ui_shots() {
    use crate::app::*;
    use crate::i18n::Lang;
    std::env::set_var("PCS_TABLES", "/tmp/pcs_shots");
    let mut app = App::new();
    let mut fb = Fb::new();
    for lang in Lang::ALL {
        let code = lang.code();
        app.lang = lang;
        app.mode = Mode::Title;
        app.render(&mut fb);
        save_ppm(&fb, &format!("/home/claude/ui_{}_title.ppm", code), 3);
        app.mode = Mode::Edit;
        let panels = [("bin", Panel::Bin), ("settings", Panel::Settings), ("props", Panel::Props), ("wiring", Panel::Wiring), ("disk", Panel::Disk)];
        for (name, p) in panels.iter() {
            app.panel = *p;
            app.sel = Sel::Obj(6);
            app.update(&Events::default(), 0.016);
            app.render(&mut fb);
            save_ppm(&fb, &format!("/home/claude/ui_{}_{}.ppm", code, name), 3);
        }
        app.panel = Panel::Props;
        app.sel = Sel::None;
        app.update(&Events::default(), 0.016);
        app.render(&mut fb);
        save_ppm(&fb, &format!("/home/claude/ui_{}_props0.ppm", code), 3);
        app.panel = Panel::Bin;
        // tooltip over a long part name
        app.update(&Events { mx: 190, my: 115, ..Default::default() }, 0.016);
        app.render(&mut fb);
        save_ppm(&fb, &format!("/home/claude/ui_{}_tip.ppm", code), 3);
        app.update(&Events { keys: vec![minifb::Key::F1], ..Default::default() }, 0.016);
        app.render(&mut fb);
        save_ppm(&fb, &format!("/home/claude/ui_{}_help.ppm", code), 3);
        app.update(&Events { keys: vec![minifb::Key::F1], ..Default::default() }, 0.016);
        app.mode = Mode::Setup;
        app.render(&mut fb);
        save_ppm(&fb, &format!("/home/claude/ui_{}_setup.ppm", code), 3);
        app.mode = Mode::Edit;
        app.start_play();
        let ev = Events { plunge: true, ..Default::default() };
        for _ in 0..30 {
            app.update(&ev, 0.0083);
        }
        app.render(&mut fb);
        save_ppm(&fb, &format!("/home/claude/ui_{}_play.ppm", code), 3);
        app.mode = Mode::Edit;
        app.sim = None;
    }
}

pub fn edit_test() {
    use crate::app::*;
    use minifb::Key;
    std::env::set_var("PCS_TABLES", "/tmp/pcs_t");
    let _ = std::fs::remove_dir_all("/tmp/pcs_t");
    let mut app = App::new();
    let mut ev = Events::default();
    ev.press = true;
    app.update(&ev, 0.01); // leave title
    let n0 = app.table.objs.len();
    // drag BUMPER A from bin (170,52) to the field (50,60)
    let mut e = Events { mx: 170, my: 52, press: true, down: true, ..Default::default() };
    app.update(&e, 0.01);
    e = Events { mx: 100, my: 60, down: true, ..Default::default() };
    app.update(&e, 0.01);
    e = Events { mx: 50, my: 60, down: false, release: true, ..Default::default() };
    app.update(&e, 0.01);
    println!("objs {} -> {}", n0, app.table.objs.len());
    // drag a wall block
    e = Events { mx: 170, my: 30, press: true, down: true, ..Default::default() };
    app.update(&e, 0.01);
    e = Events { mx: 120, my: 130, down: false, release: true, ..Default::default() };
    app.update(&e, 0.01);
    println!("polys {}", app.table.polys.len());
    // save as TEST1
    let e = Events { keys: vec![Key::S], ..Default::default() };
    app.update(&e, 0.01);
    let e = Events { chars: "test1".chars().collect(), ..Default::default() };
    app.update(&e, 0.01);
    let e = Events { keys: vec![Key::Enter], ..Default::default() };
    app.update(&e, 0.01);
    println!("file exists: {}", std::path::Path::new("/tmp/pcs_t/TEST1.pct").exists());
    let txt = std::fs::read_to_string("/tmp/pcs_t/TEST1.pct").unwrap();
    let t2 = crate::table::Table::from_text(&txt).unwrap();
    println!("roundtrip objs {} polys {} name {}", t2.objs.len(), t2.polys.len(), t2.name);
    // delete selection
    let e = Events { keys: vec![Key::Delete], ..Default::default() };
    app.update(&e, 0.01);
    println!("after delete polys {}", app.table.polys.len());
    // start play
    app.start_play();
    println!("playing: {}", app.sim.is_some());
}

pub fn lang_test() {
    use crate::app::*;
    use crate::i18n::Lang;
    std::env::set_var("PCS_TABLES", "/tmp/pcs_lang");
    let _ = std::fs::remove_dir_all("/tmp/pcs_lang");
    let mut app = App::new();
    println!("default: {}", app.lang.code());
    app.update(&Events { press: true, ..Default::default() }, 0.01); // leave title
    app.panel = Panel::Settings;
    for _ in 0..3 {
        app.update(&Events { mx: 246, my: 153, press: true, down: true, ..Default::default() }, 0.01);
        app.update(&Events { mx: 0, my: 0, release: true, ..Default::default() }, 0.01);
        println!("after click: {}", app.lang.code());
    }
    let app2 = App::new();
    println!("reloaded: {} (expected fr-CA) ok={}", app2.lang.code(), app2.lang == Lang::FrCa);
    println!("sample: {} | {}", app2.tr("GAME OVER"), app2.tr("NO BALL ON TABLE!"));
}
