//! Writes the program's icon, the store icon and a sheet of the built-in icons: `cargo run --example icons`.
#![allow(dead_code)]
#[path = "../src/draw.rs"]
mod draw;
#[path = "../src/level.rs"]
mod level;

use draw::{Look, ink, render};
use level::{ALL, Level};

fn png(w: u32, h: u32, px: &[u32]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, w, h);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    let data: Vec<u8> = px.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8, (p >> 24) as u8]).collect();
    e.write_header().unwrap().write_image_data(&data).unwrap();
    out
}

fn over(dst: u32, src: u32) -> u32 {
    let a = src >> 24;
    let m = |s: u32| ((src >> s & 255) * a + (dst >> s & 255) * (255 - a)) / 255;
    0xFF << 24 | m(16) << 16 | m(8) << 8 | m(0)
}

/// The bin on a rounded blue tile.
fn tile(size: i32) -> Vec<u32> {
    let bin = (size as f32 * 0.68).round() as i32;
    let at = (size - bin) / 2;
    let px = render(bin, Level::Half, Look::Mono { ink: ink(false) });
    let r = size as f32 * 0.22;
    let mut out = Vec::new();
    for y in 0..size {
        for x in 0..size {
            let mut hit = 0;
            for s in 0..16 {
                let (fx, fy) = (x as f32 + (s % 4) as f32 / 4.0 + 0.125, y as f32 + (s / 4) as f32 / 4.0 + 0.125);
                let edge = |v: f32| (r - v).max(v - (size as f32 - r)).max(0.0);
                hit += (edge(fx).hypot(edge(fy)) <= r) as u32;
            }
            let g = 0x78 + 0x20 - (y as u32 * 0x28 / size as u32);
            let mut c = 0x0000D4 | g << 8 | 0xFF << 24;
            if (at..at + bin).contains(&x) && (at..at + bin).contains(&y) {
                c = over(c, px[((y - at) * bin + x - at) as usize]);
            }
            out.push((c & 0xFFFFFF) | (hit * 255 / 16) << 24);
        }
    }
    out
}

fn main() {
    std::fs::create_dir_all("media").unwrap();
    std::fs::write("media/icon.png", png(256, 256, &tile(256))).unwrap();
    let sizes = [16, 20, 24, 32, 48, 64, 256];
    let images: Vec<Vec<u8>> = sizes.iter().map(|&s| png(s as u32, s as u32, &tile(s))).collect();
    let mut ico = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut at = 6 + 16 * sizes.len();
    for (s, i) in sizes.iter().zip(&images) {
        ico.extend([*s as u8, *s as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend((i.len() as u32).to_le_bytes());
        ico.extend((at as u32).to_le_bytes());
        at += i.len();
    }
    images.iter().for_each(|i| ico.extend(i));
    std::fs::write("res/app.ico", ico).unwrap();

    // both looks on both bars, large and at tray size
    let (cell, big) = (96, 64);
    let (w, h) = (cell * 5, cell * 4);
    let mut sheet = vec![0u32; (w * h) as usize];
    for (row, look) in [Look::Mono { ink: ink(false) }, Look::Color { ink: ink(false), light_bar: false }, Look::Mono { ink: ink(true) }, Look::Color { ink: ink(true), light_bar: true }].into_iter().enumerate() {
        let back = if row < 2 { 0xFF202020 } else { 0xFFF3F3F3 };
        for y in 0..cell { for x in 0..w { sheet[((row as i32 * cell + y) * w + x) as usize] = back; } }
        for (col, l) in ALL.into_iter().enumerate() {
            for (size, dx, dy) in [(big, 4, 16), (16, 74, 40)] {
                for (i, p) in render(size, l, look).into_iter().enumerate() {
                    let (x, y) = (col as i32 * cell + dx + i as i32 % size, row as i32 * cell + dy + i as i32 / size);
                    let d = &mut sheet[(y * w + x) as usize];
                    *d = over(*d, p);
                }
            }
        }
    }
    std::fs::write("media/icons.png", png(w as u32, h as u32, &sheet)).unwrap();
}
