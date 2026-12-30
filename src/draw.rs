//! The built-in icons: a bin that fills up, drawn at the exact size the tray asks for so it is sharp at every scale.
use crate::level::Level;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// One colour (0xRRGGBB).
    Mono { ink: u32 },
    /// The bin in that colour, its contents blue, amber or red.
    Color { ink: u32, light_bar: bool },
}

/// The ink on a bar that does not name one.
pub const fn ink(light_bar: bool) -> u32 {
    if light_bar { 0x1F1F1F } else { 0xFFFFFF }
}

const GRID: f32 = 16.0; // the shapes below are laid out on a 16 x 16 grid
const SAMPLES: i32 = 8;

fn inside(x: f32, y: f32, l: f32, t: f32, r: f32, b: f32) -> bool {
    x >= l && x < r && y >= t && y < b
}

/// The outline: handle, lid, and a body that narrows towards the floor.
fn outline(x: f32, y: f32) -> bool {
    let handle = inside(x, y, 5.6, 0.6, 10.4, 3.0) && !inside(x, y, 6.8, 1.8, 9.2, 3.0);
    let lid = inside(x, y, 1.6, 2.8, 14.4, 4.2);
    handle || lid || (body(x, y, 0.0) && !body(x, y, 1.3))
}

/// The body, `inset` inwards from its outer edge on the sides and the floor.
fn body(x: f32, y: f32, inset: f32) -> bool {
    let slant = (y - 4.2) * 0.09;
    inside(x, y, 2.8 + slant + inset, 4.2, 13.2 - slant - inset, 15.4 - inset)
}

/// Top of the contents for a level.
fn surface(level: Level) -> f32 {
    const FLOOR: f32 = 13.4;
    const RIM: f32 = 5.0;
    let part = match level {
        Level::Empty => 0.0,
        Level::Quarter => 0.25,
        Level::Half => 0.5,
        Level::ThreeQuarters => 0.75,
        Level::Full => 1.0,
    };
    FLOOR - (FLOOR - RIM) * part
}

fn contents(x: f32, y: f32, level: Level) -> bool {
    level != Level::Empty && y < 13.4 && y >= surface(level) && body(x, y, 2.0)
}

/// `size` x `size` pixels, top row first, each 0xAARRGGBB with straight (not premultiplied) alpha.
pub fn render(size: i32, level: Level, look: Look) -> Vec<u32> {
    let (ink, light_bar) = match look {
        Look::Mono { ink } => (ink, false),
        Look::Color { ink, light_bar } => (ink, light_bar),
    };
    let fill: u32 = match (look, level) {
        (Look::Mono { .. }, _) => ink,
        (_, Level::Full) => if light_bar { 0xC42B1C } else { 0xFF6B5E },
        (_, Level::ThreeQuarters) => if light_bar { 0xB86E00 } else { 0xFFB340 },
        _ => if light_bar { 0x0067C0 } else { 0x4CC2FF },
    };
    let step = GRID / (size * SAMPLES) as f32;
    let mut out = Vec::with_capacity((size * size) as usize);
    for py in 0..size {
        for px in 0..size {
            let (mut a, mut b) = (0, 0); // samples on the outline, samples on the contents
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let x = ((px * SAMPLES + sx) as f32 + 0.5) * step;
                    let y = ((py * SAMPLES + sy) as f32 + 0.5) * step;
                    if outline(x, y) { a += 1 } else if contents(x, y, level) { b += 1 }
                }
            }
            let n = a + b;
            if n == 0 {
                out.push(0);
                continue;
            }
            let mix = |s: u32| ((ink >> s & 255) as i32 * a + (fill >> s & 255) as i32 * b) / n;
            let alpha = n * 255 / (SAMPLES * SAMPLES);
            out.push((alpha as u32) << 24 | (mix(16) as u32) << 16 | (mix(8) as u32) << 8 | mix(0) as u32);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::ALL;

    fn weight(size: i32, l: Level) -> u64 {
        render(size, l, Look::Mono { ink: ink(false) }).iter().map(|p| (p >> 24) as u64).sum()
    }

    #[test]
    fn every_level_shows_more_than_the_one_before() {
        for size in [16, 20, 24, 32, 48] {
            for w in ALL.windows(2) {
                assert!(weight(size, w[0]) < weight(size, w[1]), "{size} {w:?}");
            }
        }
    }

    #[test]
    fn mono_uses_one_colour_and_follows_the_bar() {
        for ink in [ink(true), ink(false), 0xFFB7C5] {
            assert!(render(16, Level::Half, Look::Mono { ink }).iter().all(|p| p >> 24 == 0 || p & 0xFFFFFF == ink));
        }
    }
}
