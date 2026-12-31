//! Thin lines (hairlines) of the vendored tiny-skia (third-party/tiny-skia, see its ARGOS-CHANGES.md): the pixels must be
//! the same as those of the released tiny-skia 0.11.4.
//!
//! The expected hashes were made by this very file, compiled against the released crate: a scratch program depends on
//! resvg 0.45.1 (which uses tiny-skia 0.11.4 from crates.io), includes this file unchanged and prints `group_hashes()`.
//! None of them was taken from the vendored code. To make new values after a change of the generator, do the same.

use resvg::tiny_skia::{BlendMode, Color, Paint, PathBuilder, Pixmap, Stroke, StrokeDash, Transform};

/// The number of cases; each kind gets every tenth of them.
pub const CASES: usize = 400;

/// The kinds of line, in the order of `group_hashes()`.
pub const GROUP_NAMES: [&str; 10] = [
    "steep",
    "flat",
    "diagonal",
    "closed",
    "clipped at the border",
    "alpha below 1",
    "thinner than a pixel",
    "dashed",
    "without anti-aliasing",
    "zero width",
];

/// Expected FNV-1a hashes of the pixels of each group, from the released tiny-skia 0.11.4.
const EXPECTED: [u64; 10] = [
    0x2b898b8b9ebdba74,
    0xc8c0bee4adf3dad5,
    0x94b99fb15063c6b4,
    0x7cd927b7fbb71506,
    0x8039e59eed94f741,
    0x47474128f3da1555,
    0x6c2f897f0e11720d,
    0xcf435d996ddec277,
    0x5cbceaeb6ca58470,
    0x44615df001ccfd3c,
];

/// xorshift64: the same numbers on every machine and in every build.
struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next_u64() % n
    }

    /// A number in [lo, hi), from 2^20 steps (exact in f32).
    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        let unit = self.below(1 << 20) as f32 / (1u32 << 20) as f32;
        lo + (hi - lo) * unit
    }
}

/// Draws case `i` (its kind is `i % GROUP_NAMES.len()`) and returns the kind and the pixels.
/// All coordinates are finite, and some lie outside the canvas.
pub fn render_case(i: usize) -> (usize, Pixmap) {
    let group = i % GROUP_NAMES.len();
    let mut r = Rng((i as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);

    let w = 16 + r.below(100) as u32;
    let h = 16 + r.below(100) as u32;
    let mut pixmap = Pixmap::new(w, h).unwrap();
    if r.below(2) == 0 {
        pixmap.fill(Color::WHITE);
    }

    // The box the points are drawn in: steep and flat lines stay near one column or row, clipped ones leave the canvas.
    let (wf, hf) = (w as f32, h as f32);
    let (x_lo, x_hi, y_lo, y_hi) = match group {
        0 => {
            let x0 = r.range(0.0, wf);
            (x0 - 2.0, x0 + 2.0, -10.0, hf + 10.0)
        }
        1 => {
            let y0 = r.range(0.0, hf);
            (-10.0, wf + 10.0, y0 - 2.0, y0 + 2.0)
        }
        4 => (-60.0, wf + 60.0, -60.0, hf + 60.0),
        _ => (-5.0, wf + 5.0, -5.0, hf + 5.0),
    };

    let mut pb = PathBuilder::new();
    let n = 2 + r.below(7) as usize;
    for k in 0..n {
        let x = r.range(x_lo, x_hi);
        let y = r.range(y_lo, y_hi);
        if k == 0 {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
    if group == 3 {
        pb.close();
    }
    let path = pb.finish().unwrap();

    let mut paint = Paint { anti_alias: group != 8, blend_mode: BlendMode::SourceOver, ..Paint::default() };
    let alpha = match group {
        5 => 1 + r.below(255) as u8,
        _ if r.below(2) == 0 => 255,
        _ => 1 + r.below(255) as u8,
    };
    paint.set_color_rgba8(r.below(256) as u8, r.below(256) as u8, r.below(256) as u8, alpha);

    let width = match group {
        9 => 0.0,
        6 => r.range(0.05, 0.99),
        _ if r.below(2) == 0 => 0.0,
        _ => r.range(0.1, 1.0),
    };
    let scale = if group == 6 { r.range(0.5, 1.5) } else { 1.0 };
    let mut stroke = Stroke { width, ..Stroke::default() };
    if group == 7 {
        let on = r.range(1.0, 4.0);
        let off = r.range(1.0, 4.0);
        stroke.dash = StrokeDash::new(vec![on, off], 0.0);
    }

    pixmap.stroke_path(&path, &paint, &stroke, Transform::from_scale(scale, scale), None);
    (group, pixmap)
}

/// FNV-1a over the size and pixels of every case of each group.
pub fn group_hashes() -> [u64; 10] {
    let mut hash = [0xcbf2_9ce4_8422_2325u64; 10];
    for i in 0..CASES {
        let (group, pixmap) = render_case(i);
        let mut feed = |byte: u8| {
            hash[group] ^= u64::from(byte);
            hash[group] = hash[group].wrapping_mul(0x0100_0000_01b3);
        };
        for b in pixmap.width().to_le_bytes().into_iter().chain(pixmap.height().to_le_bytes()) {
            feed(b);
        }
        for b in pixmap.data() {
            feed(*b);
        }
    }
    hash
}

#[test]
fn hairlines_keep_the_pixels_of_tiny_skia_0_11_4() {
    let got = group_hashes();
    for (g, name) in GROUP_NAMES.iter().enumerate() {
        assert_eq!(got[g], EXPECTED[g], "hairlines {name}: pixels differ from tiny-skia 0.11.4 (group {g})");
    }
}
