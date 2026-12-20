// SPDX-License-Identifier: MIT
// Copyright (C) 1982 Bill Budge; Copyright (C) 2026 Stormwindsky
//! Tiny software renderer in the spirit of the Apple II hi-res screen (280x192).

pub const W: i32 = 280;
pub const H: i32 = 192;

// Palette indices (Apple II hi-res flavoured)
pub const BLACK: u8 = 0;
pub const WHITE: u8 = 1;
pub const GREEN: u8 = 2;
pub const VIOLET: u8 = 3;
pub const ORANGE: u8 = 4;
pub const BLUE: u8 = 5;
pub const GRAY: u8 = 6;
pub const DGRAY: u8 = 7;

pub const PALETTE: [u32; 8] = [
    0x000000, 0xFFFFFF, 0x14F53C, 0xFF44FD, 0xFF6A3C, 0x14CFFD, 0x9A9A9A, 0x3A3A3A,
];

pub struct Fb {
    pub px: Vec<u8>,
}

impl Fb {
    pub fn new() -> Self {
        Fb { px: vec![0; (W * H) as usize] }
    }
    pub fn clear(&mut self, c: u8) {
        for p in self.px.iter_mut() {
            *p = c;
        }
    }
    #[inline]
    pub fn put(&mut self, x: i32, y: i32, c: u8) {
        if x >= 0 && y >= 0 && x < W && y < H {
            self.px[(y * W + x) as usize] = c;
        }
    }
    pub fn get(&self, x: i32, y: i32) -> u8 {
        if x >= 0 && y >= 0 && x < W && y < H {
            self.px[(y * W + x) as usize]
        } else {
            0
        }
    }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u8) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.put(xx, yy, c);
            }
        }
    }
    pub fn frame(&mut self, x: i32, y: i32, w: i32, h: i32, c: u8) {
        for xx in x..x + w {
            self.put(xx, y, c);
            self.put(xx, y + h - 1, c);
        }
        for yy in y..y + h {
            self.put(x, yy, c);
            self.put(x + w - 1, yy, c);
        }
    }
    pub fn line(&mut self, mut x0: i32, mut y0: i32, x1: i32, y1: i32, c: u8) {
        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            self.put(x0, y0, c);
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }
    /// Scanline polygon fill (even-odd).
    pub fn fill_poly(&mut self, pts: &[(i32, i32)], c: u8) {
        poly_scan(pts, |x, y| self.put(x, y, c));
    }
    pub fn text(&mut self, x: i32, y: i32, s: &str, c: u8) {
        let mut cx = x;
        for ch in s.chars() {
            self.glyph(cx, y, ch, c);
            cx += 6;
        }
    }
    pub fn text_c(&mut self, cx: i32, y: i32, s: &str, c: u8) {
        let w = s.chars().count() as i32 * 6 - 1;
        self.text(cx - w / 2, y, s, c);
    }
    pub fn glyph(&mut self, x: i32, y: i32, ch: char, c: u8) {
        let (base, acc) = decompose(ch);
        let g = glyph_rows(base);
        for (ry, row) in g.iter().enumerate() {
            for bx in 0..5 {
                if row & (0x10 >> bx) != 0 {
                    self.put(x + bx, y + ry as i32, c);
                }
            }
        }
        let dots: &[(i32, i32)] = match acc {
            1 => &[(3, -2), (2, -1)],
            2 => &[(1, -2), (2, -1)],
            3 => &[(2, -2), (1, -1), (3, -1)],
            4 => &[(1, -1), (3, -1)],
            5 => &[(2, 7), (1, 7)],
            _ => &[],
        };
        for (dx, dy) in dots {
            self.put(x + dx, y + dy, c);
        }
    }
    /// Word-wrapped text; returns the number of lines drawn.
    pub fn text_wrap(&mut self, x: i32, y: i32, s: &str, cols: usize, c: u8, max_lines: usize) -> usize {
        let mut lines: Vec<String> = vec![];
        let mut cur = String::new();
        for w in s.split_whitespace() {
            let need = if cur.is_empty() { w.chars().count() } else { cur.chars().count() + 1 + w.chars().count() };
            if need > cols && !cur.is_empty() {
                lines.push(std::mem::take(&mut cur));
                cur = w.to_string();
            } else {
                if !cur.is_empty() {
                    cur.push(' ');
                }
                cur.push_str(w);
            }
        }
        if !cur.is_empty() {
            lines.push(cur);
        }
        let n = lines.len().min(max_lines);
        for (i, l) in lines.iter().take(n).enumerate() {
            self.text(x, y + i as i32 * 9, l, c);
        }
        n
    }
    pub fn to_rgb(&self, out: &mut [u32]) {
        for (i, p) in self.px.iter().enumerate() {
            out[i] = PALETTE[(*p & 7) as usize];
        }
    }
}

/// Calls `f` for each covered pixel of a polygon (even-odd rule, pixel centres).
pub fn poly_scan<F: FnMut(i32, i32)>(pts: &[(i32, i32)], mut f: F) {
    if pts.len() < 3 {
        // degenerate: draw as dots
        for p in pts {
            f(p.0, p.1);
        }
        return;
    }
    let miny = pts.iter().map(|p| p.1).min().unwrap();
    let maxy = pts.iter().map(|p| p.1).max().unwrap();
    let n = pts.len();
    for y in miny..=maxy {
        let yc = y as f32 + 0.5;
        let mut xs: Vec<f32> = Vec::new();
        for i in 0..n {
            let (x0, y0) = (pts[i].0 as f32, pts[i].1 as f32);
            let (x1, y1) = (pts[(i + 1) % n].0 as f32, pts[(i + 1) % n].1 as f32);
            if (y0 <= yc && y1 > yc) || (y1 <= yc && y0 > yc) {
                let t = (yc - y0) / (y1 - y0);
                xs.push(x0 + t * (x1 - x0));
            }
        }
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let mut i = 0;
        while i + 1 < xs.len() {
            let a = (xs[i] - 0.5).ceil() as i32;
            let b = (xs[i + 1] - 0.5).floor() as i32;
            for x in a..=b {
                f(x, y);
            }
            i += 2;
        }
    }
    // make sure thin polygons never vanish: draw the outline too
    for i in 0..n {
        let (mut x0, mut y0) = pts[i];
        let (x1, y1) = pts[(i + 1) % n];
        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            f(x0, y0);
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }
}

/// Splits an accented capital into (base letter, accent kind):
/// 1 acute, 2 grave, 3 circumflex, 4 diaeresis, 5 cedilla.
pub fn decompose(ch: char) -> (char, u8) {
    let u = ch.to_uppercase().next().unwrap_or(ch);
    match u {
        'É' => ('E', 1),
        'È' => ('E', 2),
        'Ê' => ('E', 3),
        'Ë' => ('E', 4),
        'À' => ('A', 2),
        'Â' => ('A', 3),
        'Ä' => ('A', 4),
        'Î' => ('I', 3),
        'Ï' => ('I', 4),
        'Ô' => ('O', 3),
        'Ö' => ('O', 4),
        'Ù' => ('U', 2),
        'Û' => ('U', 3),
        'Ü' => ('U', 4),
        'Ç' => ('C', 5),
        '\u{2019}' => ('\'', 0),
        '\u{2026}' => ('.', 0),
        _ => (u, 0),
    }
}

/// 5x7 font rows (5 bits each).
pub fn glyph_rows(ch: char) -> [u8; 7] {
    let ch = ch.to_ascii_uppercase();
    match ch {
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'D' => [0x1C, 0x12, 0x11, 0x11, 0x11, 0x12, 0x1C],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0C],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
        '3' => [0x1E, 0x01, 0x01, 0x0E, 0x01, 0x01, 0x1E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        '.' => [0, 0, 0, 0, 0, 0x0C, 0x0C],
        ',' => [0, 0, 0, 0, 0x0C, 0x04, 0x08],
        ':' => [0, 0x0C, 0x0C, 0, 0x0C, 0x0C, 0],
        ';' => [0, 0x0C, 0x0C, 0, 0x0C, 0x04, 0x08],
        '-' => [0, 0, 0, 0x1F, 0, 0, 0],
        '+' => [0, 0x04, 0x04, 0x1F, 0x04, 0x04, 0],
        '/' => [0x01, 0x01, 0x02, 0x04, 0x08, 0x10, 0x10],
        '!' => [0x04, 0x04, 0x04, 0x04, 0x04, 0, 0x04],
        '?' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0, 0x04],
        '(' => [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02],
        ')' => [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08],
        '[' => [0x0E, 0x08, 0x08, 0x08, 0x08, 0x08, 0x0E],
        ']' => [0x0E, 0x02, 0x02, 0x02, 0x02, 0x02, 0x0E],
        '=' => [0, 0, 0x1F, 0, 0x1F, 0, 0],
        '%' => [0x19, 0x19, 0x02, 0x04, 0x08, 0x13, 0x13],
        '<' => [0x02, 0x04, 0x08, 0x10, 0x08, 0x04, 0x02],
        '>' => [0x08, 0x04, 0x02, 0x01, 0x02, 0x04, 0x08],
        '_' => [0, 0, 0, 0, 0, 0, 0x1F],
        '*' => [0, 0x04, 0x15, 0x0E, 0x15, 0x04, 0],
        '#' => [0x0A, 0x0A, 0x1F, 0x0A, 0x1F, 0x0A, 0x0A],
        '$' => [0x04, 0x0F, 0x14, 0x0E, 0x05, 0x1E, 0x04],
        '\'' => [0x04, 0x04, 0x08, 0, 0, 0, 0],
        '"' => [0x0A, 0x0A, 0, 0, 0, 0, 0],
        '^' => [0x04, 0x0A, 0x11, 0, 0, 0, 0],
        '&' => [0x0C, 0x12, 0x14, 0x08, 0x15, 0x12, 0x0D],
        '@' => [0x0E, 0x11, 0x17, 0x15, 0x17, 0x10, 0x0E],
        _ => [0; 7],
    }
}
