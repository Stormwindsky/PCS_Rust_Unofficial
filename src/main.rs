// SPDX-License-Identifier: MIT
// Copyright (C) 1982 Bill Budge; Copyright (C) 2026 Stormwindsky
#![cfg_attr(windows, windows_subsystem = "windows")]
mod app;
mod audio;
mod data;
mod gfx;
mod i18n;
mod selftest;
mod sim;
mod sprites;
mod table;

use app::*;
use gfx::*;
use minifb::{InputCallback, Key, KeyRepeat, MouseButton, MouseMode, Window, WindowOptions};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct CharCb(Arc<Mutex<Vec<u32>>>);
impl InputCallback for CharCb {
    fn add_char(&mut self, c: u32) {
        self.0.lock().unwrap().push(c);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--selftest") {
        selftest::run(&args);
        return;
    }
    if args.iter().any(|a| a == "--lang-test") {
        selftest::lang_test();
        return;
    }
    if args.iter().any(|a| a == "--edit-test") {
        selftest::edit_test();
        return;
    }
    if args.iter().any(|a| a == "--ui-shots") {
        selftest::ui_shots();
        return;
    }

    let mut win_w = 1120usize;
    let mut win_h = 768usize;
    let mut window = Window::new(
        TITLE,
        win_w,
        win_h,
        WindowOptions { resize: true, ..WindowOptions::default() },
    )
    .expect("cannot open window");
    window.set_target_fps(60);
    let chars = Arc::new(Mutex::new(Vec::new()));
    window.set_input_callback(Box::new(CharCb(chars.clone())));

    let mut app = App::new();
    let mut fb = Fb::new();
    let mut small = vec![0u32; (W * H) as usize];
    let mut buf = vec![0u32; win_w * win_h];
    let mut last = Instant::now();
    let mut prev_down = false;
    let mut prev_rdown = false;

    while window.is_open() && !app.quit {
        let now = Instant::now();
        let dt = (now - last).as_secs_f64().min(0.1);
        last = now;

        let (ww, wh) = window.get_size();
        if ww != win_w || wh != win_h {
            win_w = ww.max(1);
            win_h = wh.max(1);
            buf = vec![0u32; win_w * win_h];
        }
        let scale = (win_w as f32 / W as f32).min(win_h as f32 / H as f32);
        let ox = (win_w as f32 - W as f32 * scale) / 2.0;
        let oy = (win_h as f32 - H as f32 * scale) / 2.0;

        let (mx, my) = window.get_mouse_pos(MouseMode::Pass).unwrap_or((0.0, 0.0));
        let down = window.get_mouse_down(MouseButton::Left);
        let rdown = window.get_mouse_down(MouseButton::Right);
        let ev = Events {
            mx: ((mx - ox) / scale).floor() as i32,
            my: ((my - oy) / scale).floor() as i32,
            press: down && !prev_down,
            down,
            release: !down && prev_down,
            rpress: rdown && !prev_rdown,
            keys: window.get_keys_pressed(KeyRepeat::No),
            chars: chars.lock().unwrap().drain(..).filter_map(char::from_u32).collect(),
            shift: window.is_key_down(Key::LeftShift) || window.is_key_down(Key::RightShift),
            l: window.is_key_down(Key::Z) || window.is_key_down(Key::Left) || window.is_key_down(Key::LeftShift) || window.is_key_down(Key::A),
            r: window.is_key_down(Key::Slash) || window.is_key_down(Key::Right) || window.is_key_down(Key::RightShift) || window.is_key_down(Key::L) || window.is_key_down(Key::Period),
            plunge: window.is_key_down(Key::Space) || window.is_key_down(Key::Down),
        };
        prev_down = down;
        prev_rdown = rdown;

        app.update(&ev, dt);
        app.render(&mut fb);
        fb.to_rgb(&mut small);

        // nearest-neighbour upscale with letterboxing
        for y in 0..win_h {
            let sy = ((y as f32 - oy) / scale).floor();
            for x in 0..win_w {
                let sx = ((x as f32 - ox) / scale).floor();
                buf[y * win_w + x] = if sx >= 0.0 && sy >= 0.0 && sx < W as f32 && sy < H as f32 {
                    small[sy as usize * W as usize + sx as usize]
                } else {
                    0x101010
                };
            }
        }
        if window.update_with_buffer(&buf, win_w, win_h).is_err() {
            break;
        }
        let _ = Duration::from_millis(0);
    }
}
