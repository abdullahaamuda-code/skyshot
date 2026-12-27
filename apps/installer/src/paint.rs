//! Draws the window. Everything is in points; `Scene::scale` turns them into pixels.

use fontdue::{Font, FontSettings};
use tiny_skia::*;

use crate::setup::Kind;

/// The card, and the room around it for its shadow.
pub const CARD: (f32, f32) = (340.0, 372.0);
pub const PAD: f32 = 24.0;
pub const BUTTON: [f32; 4] = [PAD + 24.0, PAD + 300.0, CARD.0 - 48.0, 44.0];
pub const CLOSE: [f32; 4] = [PAD + CARD.0 - 42.0, PAD + 8.0, 34.0, 34.0];
const SKY: f32 = 172.0;

#[derive(Clone, PartialEq)]
pub enum Stage {
    Ready,
    Busy,
    Done,
    Failed(String),
}

#[derive(Clone, Copy, PartialEq, Default)]
pub enum Spot {
    #[default]
    None,
    Button,
    Close,
}

pub struct Scene {
    pub scale: f32,
    pub stage: Stage,
    pub kind: Kind,
    pub have: String,
    pub hot: Spot,
    pub down: bool,
    /// Reached with the Tab key.
    pub focus: Spot,
    /// Seconds since the window opened.
    pub t: f32,
}

pub struct Fonts {
    text: Font,
    bold: Font,
}

impl Fonts {
    pub fn load() -> Self {
        let f = |b: &[u8]| Font::from_bytes(b, FontSettings { scale: 48.0, ..Default::default() }).expect("font");
        Self { text: f(include_bytes!("../fonts/geist-regular.ttf")), bold: f(include_bytes!("../fonts/geist-semibold.ttf")) }
    }
}

impl Scene {
    pub fn size(&self) -> (u32, u32) {
        (((CARD.0 + 2.0 * PAD) * self.scale).round() as u32, ((CARD.1 + 2.0 * PAD) * self.scale).round() as u32)
    }

    pub fn words(&self) -> (String, String, String) {
        let v = crate::setup::VERSION;
        let s = |a: &str, b: String, c: &str| (a.to_string(), b, c.to_string());
        match (&self.stage, self.kind) {
            (Stage::Ready, Kind::New) => s("Install SkyShot", format!("Version {v}. No admin rights needed."), "Install"),
            (Stage::Ready, Kind::Update) => s("Update SkyShot", format!("From {} to {v}. Your settings stay.", self.have), "Update"),
            (Stage::Ready, Kind::Same) => s("SkyShot is installed", format!("You already have version {v}."), "Install again"),
            (Stage::Ready, Kind::Older) => s("You have a newer SkyShot", format!("Yours is {}. This one is {v}.", self.have), "Go back to this one"),
            (Stage::Busy, _) => s("Installing", "This takes a few seconds.".into(), ""),
            (Stage::Done, _) => s("SkyShot is ready", "Press Ctrl Shift Space to call it up.".into(), "Open SkyShot"),
            (Stage::Failed(why), _) => s("Couldn't install SkyShot", why.clone(), "Try again"),
        }
    }

    pub fn draw(&self, fonts: &Fonts) -> Pixmap {
        let (w, h) = self.size();
        let mut p = Pixmap::new(w, h).expect("size");
        let s = self.scale;
        let at = Transform::from_scale(s, s);
        let card = round(PAD, PAD, CARD.0, CARD.1, 18.0);

        // A soft shadow, from many faint layers.
        for i in 0..14 {
            let g = i as f32 * 1.25;
            p.fill_path(&round(PAD - g, PAD - g + 6.0, CARD.0 + 2.0 * g, CARD.1 + 2.0 * g, 18.0 + g), &ink(0, 0, 0, 2), FillRule::Winding, at, None);
        }
        p.fill_path(&card, &ink(250, 250, 252, 255), FillRule::Winding, at, None);

        // The sky, cut to the card's corners.
        let mut clip = Mask::new(w, h).expect("size");
        clip.fill_path(&card, FillRule::Winding, true, at);
        let sky = Paint {
            shader: LinearGradient::new(
                Point::from_xy(0.0, PAD),
                Point::from_xy(0.0, PAD + SKY),
                vec![GradientStop::new(0.0, Color::from_rgba8(0x2f, 0x9d, 0xf5, 255)), GradientStop::new(1.0, Color::from_rgba8(0x8a, 0xd4, 0xff, 255))],
                SpreadMode::Pad,
                Transform::identity(),
            )
            .expect("gradient"),
            ..Default::default()
        };
        p.fill_rect(Rect::from_xywh(PAD, PAD, CARD.0, SKY).unwrap(), &sky, at, Some(&clip));
        // Clouds in the logo's own pixels, drifting. They hurry while it works.
        let speed = if self.stage == Stage::Busy { 26.0 } else { 7.0 };
        for (x, y, unit, alpha, pace) in [(20.0, 34.0, 5.0, 150, 1.0), (210.0, 92.0, 6.0, 190, 1.5), (120.0, 128.0, 4.0, 120, 0.7)] {
            let wide = CARD.0 + 120.0;
            let x = PAD - 100.0 + (x + 100.0 + self.t * speed * pace) % wide;
            for (cx, cy, cw) in [(3.0, 0.0, 5.0), (1.0, 1.0, 11.0), (0.0, 2.0, 15.0)] {
                let r = Rect::from_xywh(snap(x + cx * unit, s), snap(PAD + y + cy * unit, s), cw * unit, unit).unwrap();
                p.fill_rect(r, &Paint { anti_alias: false, ..ink(255, 255, 255, alpha) }, at, Some(&clip));
            }
        }
        self.logo(&mut p, PAD + CARD.0 / 2.0 - 42.0, PAD + 40.0, 3.4);

        let (title, line, button) = self.words();
        let mid = PAD + CARD.0 / 2.0;
        self.text(&mut p, &fonts.bold, &title, 21.0, mid, PAD + SKY + 45.0, (24, 24, 26));
        for (i, l) in wrap(&fonts.text, &line, 14.0, CARD.0 - 48.0).iter().take(2).enumerate() {
            self.text(&mut p, &fonts.text, l, 14.0, mid, PAD + SKY + 71.0 + 20.0 * i as f32, (96, 96, 103));
        }

        let [x, y, bw, bh] = BUTTON;
        if self.stage == Stage::Busy {
            // Setup doesn't say how far it is, so this doesn't pretend to know.
            let track = round(x, y + 19.0, bw, 6.0, 3.0);
            p.fill_path(&track, &ink(228, 228, 231, 255), FillRule::Winding, at, None);
            let mut inside = Mask::new(w, h).expect("size");
            inside.fill_path(&track, FillRule::Winding, true, at);
            let k = (self.t * 0.75).fract();
            let k = k * k * (3.0 - 2.0 * k);
            p.fill_path(&round(x - 110.0 + (bw + 110.0) * k, y + 19.0, 110.0, 6.0, 3.0), &ink(0x2f, 0x9d, 0xf5, 255), FillRule::Winding, at, Some(&inside));
        } else {
            let on = self.hot == Spot::Button;
            let g = if on && self.down { 1.0 } else { 0.0 };
            let c = if on { 52 } else { 24 };
            p.fill_path(&round(x + g, y + g, bw - 2.0 * g, bh - 2.0 * g, 12.0), &ink(c, c, c + 2, 255), FillRule::Winding, at, None);
            self.text(&mut p, &fonts.bold, &button, 15.0, mid, y + 27.3, (255, 255, 255));
        }
        if self.focus == Spot::Button && self.stage != Stage::Busy {
            ring(&mut p, round(x - 3.0, y - 3.0, bw + 6.0, bh + 6.0, 15.0), (24, 24, 26), at);
        }

        // Closing half way through would leave a broken copy behind.
        if self.stage != Stage::Busy {
            let [x, y, bw, bh] = CLOSE;
            if self.hot == Spot::Close {
                p.fill_path(&round(x, y, bw, bh, 10.0), &ink(255, 255, 255, 70), FillRule::Winding, at, None);
            }
            let mut b = PathBuilder::new();
            b.move_to(x + 12.0, y + 12.0);
            b.line_to(x + 22.0, y + 22.0);
            b.move_to(x + 22.0, y + 12.0);
            b.line_to(x + 12.0, y + 22.0);
            let pen = Stroke { width: 1.8, line_cap: LineCap::Round, ..Default::default() };
            p.stroke_path(&b.finish().unwrap(), &ink(255, 255, 255, 255), &pen, at, None);
            if self.focus == Spot::Close {
                ring(&mut p, round(x + 1.0, y + 1.0, bw - 2.0, bh - 2.0, 9.0), (255, 255, 255), at);
            }
        }
        p
    }

    /// The cursor from the app's icon, with the sparks that run round while it works.
    fn logo(&self, p: &mut Pixmap, x: f32, y: f32, unit: f32) {
        // Whole pixels per square keep it crisp.
        let u = (unit * self.scale).round().max(1.0);
        let at = Transform::from_row(u, 0.0, 0.0, u, (x * self.scale).round(), (y * self.scale).round());
        let hard = |r, g, b, a| Paint { anti_alias: false, ..ink(r, g, b, a) };
        let sparks = ["M2 12h2v-1h3v2H5v1H2z", "M1 5h3v1h2v2H3V7H1z", "M7 0h2v2h1v2H8V3H7z", "M15 1h2v2h-1v2h-2V3h1z"];
        for (i, d) in sparks.iter().enumerate() {
            let lit = match self.stage {
                Stage::Busy => (self.t / 0.2) as usize % 4 == i,
                Stage::Failed(_) => false,
                _ => true,
            };
            p.fill_path(&path(d), &hard(0x11, 0x13, 0x15, if lit { 255 } else { 40 }), FillRule::Winding, at, None);
        }
        for (d, (r, g, b)) in [
            ("M8 6h3v1h2v1h2v1h2v1h2v1h2v1h2v1h2v1h2v3h-6v1h-3v3h-1v3h-1v3h-3v-2h-1v-3h-1v-3h-1v-3h-1v-3H9v-3H8z", (0x11, 0x13, 0x15)),
            ("M10 9h3v1h2v1h2v1h2v1h2v1h2v1h-4v1h-3v4h-1v2h-1v-3h-1v-3h-1v-3h-1v-2h-1z", (255, 255, 255)),
            ("M14 16h2v4h-1v2h-1zm2-2h5v1h-2v1h-3z", (0xa4, 0xb2, 0xc8)),
        ] {
            p.fill_path(&path(d), &hard(r, g, b, 255), FillRule::Winding, at, None);
        }
    }

    /// One line of text, centred on `mid`, standing on `base`.
    fn text(&self, p: &mut Pixmap, f: &Font, s: &str, size: f32, mid: f32, base: f32, (r, g, b): (u8, u8, u8)) {
        let px = size * self.scale;
        let mut x = mid * self.scale - width(f, s, px) / 2.0;
        let y = (base * self.scale).round() as i32;
        let (w, h) = (p.width() as i32, p.height() as i32);
        let data = p.pixels_mut();
        for c in s.chars() {
            let (m, bits) = f.rasterize(c, px);
            let (left, top) = (x.round() as i32 + m.xmin, y - m.ymin - m.height as i32);
            for (i, a) in bits.iter().enumerate().filter(|(_, a)| **a > 0) {
                let (px, py) = (left + (i % m.width) as i32, top + (i / m.width) as i32);
                if px >= 0 && py >= 0 && px < w && py < h {
                    let d = &mut data[(py * w + px) as usize];
                    let mix = |n: u8, o: u8| ((n as u32 * *a as u32 + o as u32 * (255 - *a as u32) + 127) / 255) as u8;
                    let alpha = mix(255, d.alpha());
                    *d = PremultipliedColorU8::from_rgba(mix(r, d.red()), mix(g, d.green()), mix(b, d.blue()), alpha).unwrap_or(*d);
                }
            }
            x += m.advance_width;
        }
    }
}

fn width(f: &Font, s: &str, px: f32) -> f32 {
    s.chars().map(|c| f.metrics(c, px).advance_width).sum()
}

fn wrap(f: &Font, s: &str, px: f32, max: f32) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in s.split(' ') {
        let last = lines.last_mut().unwrap();
        let next = if last.is_empty() { word.to_string() } else { format!("{last} {word}") };
        if last.is_empty() || width(f, &next, px) <= max {
            *last = next;
        } else {
            lines.push(word.into());
        }
    }
    lines
}

fn ink(r: u8, g: u8, b: u8, a: u8) -> Paint<'static> {
    let mut p = Paint { anti_alias: true, ..Default::default() };
    p.set_color_rgba8(r, g, b, a);
    p
}

fn snap(v: f32, s: f32) -> f32 {
    (v * s).round() / s
}

fn ring(p: &mut Pixmap, shape: Path, (r, g, b): (u8, u8, u8), at: Transform) {
    p.stroke_path(&shape, &ink(r, g, b, 255), &Stroke { width: 1.6, ..Default::default() }, at, None);
}

fn round(x: f32, y: f32, w: f32, h: f32, r: f32) -> Path {
    let k = r * 0.447_715;
    let (x2, y2) = (x + w, y + h);
    let mut b = PathBuilder::new();
    b.move_to(x + r, y);
    b.line_to(x2 - r, y);
    b.cubic_to(x2 - k, y, x2, y + k, x2, y + r);
    b.line_to(x2, y2 - r);
    b.cubic_to(x2, y2 - k, x2 - k, y2, x2 - r, y2);
    b.line_to(x + r, y2);
    b.cubic_to(x + k, y2, x, y2 - k, x, y2 - r);
    b.line_to(x, y + r);
    b.cubic_to(x, y + k, x + k, y, x + r, y);
    b.close();
    b.finish().expect("shape")
}

/// The few path commands the logo uses: M m h H v V z.
fn path(d: &str) -> Path {
    let mut b = PathBuilder::new();
    let (mut x, mut y) = (0.0f32, 0.0f32);
    let mut start = (0.0, 0.0);
    let mut rest = d;
    while let Some(c) = rest.chars().next() {
        rest = &rest[1..];
        let end = rest.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(rest.len());
        let n: Vec<f32> = rest[..end].replace('-', " -").split_whitespace().map(|n| n.parse().expect("number")).collect();
        rest = &rest[end..];
        match c {
            'M' => (x, y) = (n[0], n[1]),
            // After a z, the pen is back where the shape began.
            'm' => (x, y) = (x + n[0], y + n[1]),
            'h' => x += n[0],
            'H' => x = n[0],
            'v' => y += n[0],
            'V' => y = n[0],
            _ => {
                b.close();
                (x, y) = start;
                continue;
            }
        }
        if c.eq_ignore_ascii_case(&'m') {
            b.move_to(x, y);
            start = (x, y);
        } else {
            b.line_to(x, y);
        }
    }
    b.finish().expect("path")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Set SHOTS to a folder to get the pictures, as raw RGBA named by size.
    #[test]
    fn draws_every_stage_at_every_size() {
        let fonts = Fonts::load();
        let stages = [
            (Stage::Ready, Kind::New),
            (Stage::Ready, Kind::Update),
            (Stage::Ready, Kind::Same),
            (Stage::Ready, Kind::Older),
            (Stage::Busy, Kind::New),
            (Stage::Done, Kind::New),
            (Stage::Failed("It couldn't start: The system cannot find the file specified.".into()), Kind::New),
        ];
        for scale in [1.0, 1.25, 1.5, 2.0] {
            for (i, (stage, kind)) in stages.iter().enumerate() {
                let s = Scene { scale, stage: stage.clone(), kind: *kind, have: "1.1.3".into(), hot: Spot::None, down: false, focus: Spot::None, t: 1.3 };
                let p = s.draw(&fonts);
                assert_eq!(p.pixel(0, 0).unwrap().alpha(), 0, "the corner stays clear");
                let mid = p.pixel(p.width() / 2, p.height() - (PAD * scale) as u32 - 8).unwrap();
                assert_eq!(mid.alpha(), 255, "the card is solid");
                if let Some(dir) = std::env::var_os("SHOTS") {
                    std::fs::write(std::path::Path::new(&dir).join(format!("{i}-{}x{}.rgba", p.width(), p.height())), p.data()).unwrap();
                }
            }
        }
    }
}
