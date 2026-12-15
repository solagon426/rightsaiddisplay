//! Which LED sits where, what it means and how it should light up right now.
//!
//! The PA140 Digital (model byte 80) has 141 LEDs on one chain. `chain()` describes
//! them in exactly that order. The order comes from the project
//! Lexonight1/thermalright-trcc-linux (GPL-3.0, table LF12).

use crate::clock::local_time;

use crate::settings::{
    Effect, Unit, Settings, TOP_BAR, LINE, Direction, Page, Status, Transition, CORNER, Metric, DIGITS, Zone,
};

pub const COUNT: usize = 141;
pub const WIDTH: f32 = 790.0;
pub const HEIGHT: f32 = 770.0;

pub type Color = [u8; 3];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Field {
    Temperature,
    Power,
    Clock,
    Load,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    TopBar,
    Line,
    Corner,
    Cpu,
    Gpu,
    Celsius,
    Fahrenheit,
    Watt,
    Megahertz,
    Percent,
    /// Place counted from the right, segments 0..=6 are a..=g
    Digit { field: Field, place: u8, segment: u8 },
    /// The half digit "1" in front of the load display
    Hundred,
}

impl Part {
    pub fn zone(self) -> usize {
        match self {
            Part::TopBar => TOP_BAR,
            Part::Line => LINE,
            Part::Corner => CORNER,
            _ => DIGITS,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Led {
    pub part: Part,
    /// Area in the preview (center x/y, width, height)
    pub x: f32,
    pub y: f32,
    pub b: f32,
    pub h: f32,
}

fn led(part: Part, x: f32, y: f32, b: f32, h: f32) -> Led {
    Led { part, x, y, b, h }
}

/// Order of the segments within one digit on the chain: c d e g b a f
const SEGMENT_ORDER: [u8; 7] = [2, 3, 4, 6, 1, 0, 5];

struct DigitBlock {
    field: Field,
    /// Top left corner of the ones digit
    x: f32,
    y: f32,
    b: f32,
    h: f32,
    distance: f32,
}

impl DigitBlock {
    fn segment(&self, place: u8, segment: u8) -> Led {
        let (b, h) = (self.b, self.h);
        let x0 = self.x - self.distance * place as f32;
        let d = h * 0.10; // stroke width
        let (wide_len, tall) = (b - d, h / 2.0 - d);
        let (x, y, w, hh) = match segment {
            0 => (b / 2.0, d / 2.0, wide_len, d),
            1 => (b - d / 2.0, h * 0.27, d, tall),
            2 => (b - d / 2.0, h * 0.73, d, tall),
            3 => (b / 2.0, h - d / 2.0, wide_len, d),
            4 => (d / 2.0, h * 0.73, d, tall),
            5 => (d / 2.0, h * 0.27, d, tall),
            _ => (b / 2.0, h / 2.0, wide_len, d),
        };
        led(Part::Digit { field: self.field, place, segment }, x0 + x, self.y + y, w, hh)
    }

    fn append(&self, chain: &mut Vec<Led>, places: u8) {
        for place in 0..places {
            for s in SEGMENT_ORDER {
                chain.push(self.segment(place, s));
            }
        }
    }
}

pub fn chain() -> Vec<Led> {
    let mut k = Vec::with_capacity(COUNT);

    // Bottom right corner piece, from bottom left around the corner to the top
    for (x, y) in [
        (545.0, 732.0), (595.0, 732.0), (645.0, 732.0), (693.0, 732.0), (746.0, 726.0),
        (746.0, 668.0), (746.0, 610.0), (746.0, 552.0), (746.0, 494.0),
    ] {
        k.push(led(Part::Corner, x, y, 44.0, 46.0));
    }

    // Bottom row, right to left
    k.push(led(Part::Percent, 651.0, 547.0, 12.0, 24.0));
    k.push(led(Part::Percent, 663.0, 547.0, 12.0, 24.0));
    DigitBlock { field: Field::Load, x: 590.0, y: 495.0, b: 38.0, h: 64.0, distance: 48.0 }
        .append(&mut k, 2);
    k.push(led(Part::Hundred, 525.0, 542.0, 6.4, 25.6));
    k.push(led(Part::Hundred, 525.0, 512.0, 6.4, 25.6));
    k.push(led(Part::Megahertz, 448.0, 535.0, 56.0, 26.0));
    DigitBlock { field: Field::Clock, x: 354.0, y: 465.0, b: 52.0, h: 98.0, distance: 71.0 }
        .append(&mut k, 4);

    // Double line in the middle, left to right
    for i in 0..14 {
        k.push(led(Part::Line, 47.0 + 49.0 * (i as f32 + 0.5), 383.0, 49.0, 38.0));
    }

    // Top row, right to left
    k.push(led(Part::Watt, 631.0, 313.0, 20.0, 22.0));
    DigitBlock { field: Field::Power, x: 562.0, y: 256.0, b: 40.0, h: 74.0, distance: 47.0 }
        .append(&mut k, 3);
    k.push(led(Part::Celsius, 402.0, 259.0, 30.0, 28.0));
    k.push(led(Part::Fahrenheit, 402.0, 312.0, 30.0, 28.0));
    let temperature =
        DigitBlock { field: Field::Temperature, x: 320.0, y: 238.0, b: 52.0, h: 95.0, distance: 80.0 };
    temperature.append(&mut k, 3);
    // The GPU icon sits before the last segment (f) of the ones digit.
    let ones_f = k.len() - 15;
    k.insert(ones_f, led(Part::Gpu, 346.0, 202.0, 66.0, 28.0));
    k.push(led(Part::Cpu, 207.0, 202.0, 66.0, 28.0));

    // Top bar, left to right, interrupted in the middle
    for i in 0..24 {
        let start = if i < 12 { 37.0 } else { 437.0 - 300.0 };
        k.push(led(Part::TopBar, start + 25.0 * (i as f32 + 0.5), 46.0, 25.0, 74.0));
    }
    k
}

type Light = [f32; 3];

/// Bit 0 = a ... bit 6 = g. What seven segments cannot show is approximated.
fn glyph(c: char) -> u8 {
    match c.to_ascii_uppercase() {
        '0' | 'O' => 0x3F,
        '1' | 'I' => 0x06,
        '2' | 'Z' => 0x5B,
        '3' => 0x4F,
        '4' => 0x66,
        '5' | 'S' => 0x6D,
        '6' => 0x7D,
        '7' => 0x07,
        '8' => 0x7F,
        '9' => 0x6F,
        'A' => 0x77,
        'B' => 0x7C,
        'C' => 0x39,
        'D' => 0x5E,
        'E' => 0x79,
        'F' => 0x71,
        'G' => 0x3D,
        'H' => 0x76,
        'J' => 0x1E,
        'K' => 0x75,
        'L' => 0x38,
        'M' => 0x37,
        'N' => 0x54,
        'P' => 0x73,
        'Q' => 0x67,
        'R' => 0x50,
        'T' => 0x78,
        'U' | 'V' => 0x3E,
        'W' => 0x7E,
        'X' => 0x76,
        'Y' => 0x6E,
        'Ä' | 'ä' => 0x77,
        'Ö' | 'ö' => 0x3F,
        'Ü' | 'ü' => 0x3E,
        'ß' => 0x6D,
        '-' => 0x40,
        '_' => 0x08,
        '=' => 0x48,
        '\'' => 0x02,
        '"' => 0x22,
        '?' => 0x53,
        '!' => 0x06,
        '.' | ',' => 0x10,
        '°' => 0x63,
        _ => 0,
    }
}

/// A reading in its own unit
pub fn reading(w: Metric, s: &Status) -> Option<f32> {
    match w {
        Metric::CpuTemperature => s.cpu.temperature,
        Metric::CpuPower => s.cpu.power,
        Metric::CpuClock => s.cpu.clock,
        Metric::CpuLoad => s.cpu.load,
        Metric::GpuTemperature => s.gpu.temperature,
        Metric::GpuPower => s.gpu.power,
        Metric::GpuClock => s.gpu.clock,
        Metric::GpuLoad => s.gpu.load,
        Metric::GpuMemory => s.misc.gpu_memory,
        Metric::GpuFan => s.misc.gpu_fan,
        Metric::RamPercent => s.misc.ram_percent,
        Metric::RamGb => s.misc.ram_gb,
        Metric::SsdTemperature => s.misc.ssd_temperature,
        Metric::DiskPercent => s.misc.disk_percent,
        Metric::DiskSpeed => s.misc.disk_speed,
        Metric::NetDown => s.misc.net_down,
        Metric::NetUp => s.misc.net_up,
        Metric::Seconds => Some(local_time().second as f32),
        Metric::Empty | Metric::Time | Metric::Day | Metric::Month | Metric::Text => None,
    }
}

/// Text of a field, right-aligned to `places` characters
fn field_text(w: Metric, places: usize, e: &Settings, s: &Status, time: f64) -> Vec<char> {
    let now = local_time();
    let text = match w {
        Metric::Empty => String::new(),
        Metric::Time => format!("{:02}{:02}", now.hour, now.minute),
        Metric::Seconds => format!("{:02}", now.second),
        Metric::Day => now.day.to_string(),
        Metric::Month => now.month.to_string(),
        Metric::Text => {
            let t: Vec<char> = e.text.chars().collect();
            if t.len() <= places {
                return format!("{:<places$}", e.text).chars().collect();
            }
            // Ticker: two and a half characters per second, then a gap
            let start = (time * 2.5) as usize % (t.len() + places);
            return (0..places)
                .map(|i| t.get((start + i) % (t.len() + places)).copied().unwrap_or(' '))
                .collect();
        }
        _ => match reading(w, s) {
            None => "--".into(),
            Some(x) => {
                let x = if w.unit() == Unit::Degrees && e.fahrenheit { x * 1.8 + 32.0 } else { x };
                let at_most = if places == 2 { 100 } else { 10u32.pow(places as u32) - 1 };
                (x.round().max(0.0) as u32).min(at_most).to_string()
            }
        },
    };
    let t: Vec<char> = text.chars().collect();
    // Too long means the 100 in the load field, whose "1" has its own segment.
    let t = &t[t.len().saturating_sub(places)..];
    let mut out = vec![' '; places - t.len()];
    out.extend(t);
    out
}

/// What the segments currently show
struct Content {
    fields: [Metric; 4],
    texts: [Vec<char>; 4],
    hundred: bool,
    show_units: bool,
    fahrenheit: bool,
}

impl Content {
    fn new(page: Page, title: bool, e: &Settings, s: &Status, time: f64) -> Self {
        let fields = page.fields(&e.custom);
        let mut texts = [0, 1, 2, 3].map(|i| field_text(fields[i], [3, 3, 4, 2][i], e, s, time));
        let mut fields = fields;
        if let Some(t) = page.title().filter(|_| title || fields[2] == Metric::Empty) {
            texts[2] = format!("{t:<4}").chars().collect();
            fields[2] = Metric::Empty;
        }
        let hundred = fields[3] != Metric::Seconds && reading(fields[3], s).is_some_and(|l| l.round() >= 100.0);
        Self { fields, texts, hundred, show_units: e.show_units, fahrenheit: e.fahrenheit }
    }

    fn is_lit(&self, part: Part) -> bool {
        let unit = |i: usize, expected: Unit| self.show_units && self.fields[i].unit() == expected;
        match part {
            Part::TopBar | Part::Line | Part::Corner => true,
            Part::Cpu => self.fields.iter().any(|w| w.is_cpu()),
            Part::Gpu => self.fields.iter().any(|w| w.is_gpu()),
            Part::Celsius => !self.fahrenheit && unit(0, Unit::Degrees),
            Part::Fahrenheit => self.fahrenheit && unit(0, Unit::Degrees),
            Part::Watt => unit(1, Unit::Watt),
            Part::Megahertz => unit(2, Unit::Megahertz),
            Part::Percent => unit(3, Unit::Percent),
            Part::Hundred => self.hundred,
            Part::Digit { field, place, segment } => {
                let t = &self.texts[field as usize];
                glyph(t[t.len() - 1 - place as usize]) >> segment & 1 == 1
            }
        }
    }

    /// Which reading does this LED belong to?
    fn metric(&self, part: Part) -> Metric {
        match part {
            Part::Celsius | Part::Fahrenheit => self.fields[0],
            Part::Watt => self.fields[1],
            Part::Megahertz => self.fields[2],
            Part::Percent | Part::Hundred => self.fields[3],
            Part::Digit { field, .. } => self.fields[field as usize],
            Part::Gpu => Metric::GpuLoad,
            _ => Metric::CpuLoad,
        }
    }
}

/// Hue 0..1 (wraps around) as a saturated color
fn rainbow(h: f32) -> Light {
    let h = h.rem_euclid(1.0) * 6.0;
    let k = |n: f32| {
        let a = (n + h) % 6.0;
        1.0 - a.min(4.0 - a).clamp(0.0, 1.0)
    };
    [k(5.0), k(3.0), k(1.0)]
}

pub fn hue_color(h: f32) -> Color {
    rainbow(h).map(|k| (k * 255.0).round() as u8)
}

fn light(f: Color) -> Light {
    f.map(|k| k as f32 / 255.0)
}

fn scaled(f: Light, k: f32) -> Light {
    f.map(|x| x * k)
}

fn mix(a: Light, b: Light, t: f32) -> Light {
    let t = t.clamp(0.0, 1.0);
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// The brighter one for each channel
fn at_least(a: Light, b: Light) -> Light {
    std::array::from_fn(|i| a[i].max(b[i]))
}

fn stage_color(e: &Settings, metric: Option<f32>) -> Light {
    let Some(w) = metric else { return [0.45; 3] };
    let (g, f) = (&e.stage_limits, &e.stage_colors);
    if !e.stage_smooth {
        return light(f[g.iter().position(|g| w < *g).unwrap_or(4)]);
    }
    // Smooth: every color sits in the middle of its stage
    let center = [g[0] - (g[1] - g[0]) / 2.0, (g[0] + g[1]) / 2.0, (g[1] + g[2]) / 2.0, (g[2] + g[3]) / 2.0, g[3] + 5.0];
    for i in 0..4 {
        if w < center[i + 1] {
            let t = (w - center[i]) / (center[i + 1] - center[i]).max(0.1);
            return mix(light(f[i]), light(f[i + 1]), t);
        }
    }
    light(f[4])
}

/// For stage colors: temperatures count in °C, everything else in percent of full scale
fn stage_value(w: Metric, s: &Status) -> Option<f32> {
    let x = reading(w, s)?;
    Some(if w.unit() == Unit::Degrees { x } else { x / w.full_scale() * 100.0 })
}

/// Share 0..1 of the configured full scale
pub fn share(z: &Zone, s: &Status) -> f32 {
    (reading(z.metric, s).unwrap_or(0.0) / z.full_scale).clamp(0.0, 1.0)
}

fn random(a: u32, b: u32) -> f32 {
    let mut h = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    (h ^ (h >> 15)) as f32 / u32::MAX as f32
}

/// Smooth two-dimensional noise 0..1
fn noise(x: f64, y: f64) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let soft = |t: f64| (t * t * (3.0 - 2.0 * t)) as f32;
    let (tx, ty) = (soft(x - x0), soft(y - y0));
    let p = |dx: i64, dy: i64| random((x0 as i64 + dx) as u32, (y0 as i64 + dy) as u32 ^ 0x5A5A);
    let top = p(0, 0) + (p(1, 0) - p(0, 0)) * tx;
    let bottom = p(0, 1) + (p(1, 1) - p(0, 1)) * tx;
    top + (bottom - top) * ty
}

/// Progress of the patterns. A counter of its own instead of the time of day,
/// so nothing jumps when the speed is changed.
#[derive(Default)]
pub struct Animation {
    phase: [f64; 4],
    last_time: Option<f64>,
}

impl Animation {
    pub fn advance(&mut self, e: &Settings, s: &Status, time: f64) {
        let dt = self.last_time.replace(time).map_or(0.0, |z| (time - z).clamp(0.0, 1.0));
        for (i, p) in self.phase.iter_mut().enumerate() {
            let z = e.zone(i);
            let boost = if z.speed_follows_load { 0.3 + s.cpu.load.unwrap_or(0.0) as f64 / 100.0 * 4.0 } else { 1.0 };
            *p += dt * z.speed as f64 / 10.0 * boost;
        }
    }
}

/// Fixed position of every LED within its zone and on the whole display
pub struct Layout {
    pub chain: Vec<Led>,
    local: Vec<Point>,
    whole: Vec<Point>,
}

#[derive(Clone, Copy)]
struct Point {
    x: f32,
    y: f32,
    /// Position in the row 0..1
    row: f32,
}

impl Layout {
    pub fn new() -> Self {
        let chain = chain();
        let whole: Vec<Point> =
            chain.iter().map(|l| Point { x: l.x / WIDTH, y: l.y / HEIGHT, row: l.x / WIDTH }).collect();
        let mut local = whole.clone();
        for zone in 0..4 {
            let members: Vec<usize> = (0..chain.len()).filter(|i| chain[*i].part.zone() == zone).collect();
            let bounds = |f: fn(&Point) -> f32| {
                let v = members.iter().map(|i| f(&whole[*i]));
                (v.clone().fold(f32::MAX, f32::min), v.fold(f32::MIN, f32::max))
            };
            let (x, y) = (bounds(|p| p.x), bounds(|p| p.y));
            let norm = |v: f32, (min, max): (f32, f32)| if max - min < 0.001 { 0.5 } else { (v - min) / (max - min) };
            for (n, i) in members.iter().enumerate() {
                let p = &mut local[*i];
                p.x = norm(p.x, x);
                p.y = norm(p.y, y);
                p.row = if zone == DIGITS { p.x } else { n as f32 / (members.len() - 1) as f32 };
            }
        }
        Self { chain, local, whole }
    }
}

fn along(p: Point, r: Direction) -> f32 {
    let (dx, dy) = (p.x - 0.5, p.y - 0.5);
    let distance = (dx * dx + dy * dy).sqrt() * 1.414;
    let angle = (dx.atan2(-dy) / std::f32::consts::TAU).rem_euclid(1.0);
    match r {
        Direction::Diagonal => p.x * 0.7 + p.y * 0.3,
        Direction::Right => p.x,
        Direction::Left => 1.0 - p.x,
        Direction::Down => p.y,
        Direction::Up => 1.0 - p.y,
        Direction::Outward => distance,
        Direction::Inward => 1.0 - distance,
        Direction::Clockwise => angle,
        Direction::Counterclockwise => 1.0 - angle,
    }
}

/// Intensity 0..1 of an LED at `d` when the bar reaches up to `v`
fn bar(v: f32, d: f32, step: f32) -> f32 {
    ((v * (1.0 + step) - d) / step).clamp(0.0, 1.0)
}

#[allow(clippy::too_many_arguments)]
fn effect(
    z: &Zone, i: usize, l: &Led, p: Point, phase: f64, content: &Content, e: &Settings, s: &Status,
) -> Light {
    use std::f32::consts::TAU;
    let (f1, f2) = (light(z.color), light(z.color2));
    let zone = l.part.zone();
    let d = along(p, z.direction);
    let cycle = |scaled: f64| (phase * scaled).rem_euclid(1.0) as f32;
    let n = i as u32;
    match z.effect {
        Effect::Off => [0.0; 3],
        Effect::Solid => f1,
        Effect::Painted => light(e.painted[i]),
        Effect::Breathe => {
            let w = 0.5 - 0.5 * (cycle(2.0) * TAU).cos();
            scaled(f1, 0.06 + 0.94 * w * w)
        }
        Effect::Heartbeat => {
            let t = cycle(8.0);
            let beat = |m: f32, b: f32| (-((t - m) / b).powi(2)).exp();
            scaled(f1, 0.12 + 0.88 * (beat(0.15, 0.06) + 0.65 * beat(0.38, 0.08)).min(1.0))
        }
        Effect::ColorCycle => rainbow(cycle(1.0)),
        Effect::Rainbow => rainbow(d - cycle(1.0)),
        Effect::Gradient => mix(f1, f2, 0.5 - 0.5 * ((d - cycle(1.0)) * TAU).cos()),
        Effect::Wave => {
            let w = 0.5 + 0.5 * ((d * 2.0 - cycle(3.0)) * TAU).cos();
            mix(scaled(f2, 0.25), f1, w.powi(3))
        }
        Effect::Comet => {
            let behind = (cycle(3.0) - d).rem_euclid(1.0);
            scaled(mix(f2, f1, (-9.0 * behind).exp()), (-4.0 * behind).exp())
        }
        Effect::Scanner => {
            let t = cycle(3.0);
            let position = 1.0 - (2.0 * t - 1.0).abs();
            at_least(scaled(f1, (-((d - position) * 8.0).powi(2)).exp()), scaled(f2, 0.12))
        }
        Effect::Sparkle | Effect::Confetti => {
            let t = phase * 10.0 + random(n, 7) as f64 * 10.0;
            let draw = random(n, t.floor() as i64 as u32);
            let envelope = (t.rem_euclid(1.0) as f32 * std::f32::consts::PI).sin();
            if z.effect == Effect::Confetti {
                scaled(rainbow(draw), 0.15 + 0.85 * envelope)
            } else if draw > 0.65 {
                at_least(scaled(f1, envelope * envelope), scaled(f2, 0.12))
            } else {
                scaled(f2, 0.12)
            }
        }
        Effect::Rain => {
            let column = (p.x * 14.0) as u32;
            let own = random(column, 3);
            let t = phase * 6.0 * (0.6 + 0.8 * own as f64) + own as f64 * 5.0;
            let behind = (t - p.y as f64 * 0.8).rem_euclid(1.0) as f32;
            scaled(mix(f2, f1, (-8.0 * behind).exp()), (-4.0 * behind).exp())
        }
        Effect::Fire => {
            let r = noise(p.x as f64 * 5.0, p.y as f64 * 3.0 + phase * 22.0) * 0.65
                + noise(p.x as f64 * 11.0 + 40.0, p.y as f64 * 6.0 + phase * 40.0) * 0.35;
            let heat = (r * (0.75 + 0.75 * p.y)).clamp(0.0, 1.0);
            [(heat * 2.2).min(1.0), ((heat - 0.35) * 1.5).clamp(0.0, 0.85), ((heat - 0.85) * 1.5).max(0.0)]
        }
        Effect::Aurora => {
            let t = phase * 3.0;
            let color = noise(p.x as f64 * 1.6 + t * 0.5, p.y as f64 * 1.2 + 9.0);
            let bright = noise(p.x as f64 * 3.0 - t, p.y as f64 + t * 0.4);
            scaled(rainbow(0.30 + 0.55 * color * color), 0.18 + 0.82 * bright)
        }
        Effect::Plasma => {
            let t = (phase * 4.0) as f32 % (TAU * 1000.0);
            let (x, y) = (p.x * 5.0, p.y * 5.0);
            let v = (x + t).sin() + (y * 1.3 - t * 0.7).sin() + ((x + y) * 0.7 + t * 0.5).sin();
            rainbow(v / 6.0 + cycle(0.5))
        }
        Effect::Temperature | Effect::Load => {
            let gpu = !content.fields.iter().any(|w| w.is_cpu()) && content.fields.iter().any(|w| w.is_gpu());
            let m = if gpu { &s.gpu } else { &s.cpu };
            stage_color(e, if z.effect == Effect::Temperature { m.temperature } else { m.load })
        }
        Effect::PerValue => match content.metric(l.part) {
            w if w.is_measurable() && w != Metric::Seconds => stage_color(e, stage_value(w, s)),
            _ => [0.8; 3],
        },
        Effect::Meter => {
            let d = if zone == DIGITS || e.uniform {
                d
            } else {
                match z.direction {
                    Direction::Left | Direction::Down | Direction::Counterclockwise => 1.0 - p.row,
                    Direction::Outward => (p.row * 2.0 - 1.0).abs(),
                    Direction::Inward => 1.0 - (p.row * 2.0 - 1.0).abs(),
                    _ => p.row,
                }
            };
            scaled(stage_color(e, Some(d * 100.0)), 0.05 + 0.95 * bar(share(z, s), d, 0.06))
        }
        Effect::Duel => {
            let side = p.row * 2.0 - 1.0;
            let (f, m) = if side < 0.0 { (f1, s.cpu.load) } else { (f2, s.gpu.load) };
            scaled(f, 0.06 + 0.94 * bar(m.unwrap_or(0.0) / 100.0, side.abs(), 0.1))
        }
        Effect::History => {
            let trail = &s.history[if e.uniform { DIGITS } else { zone }];
            match trail.get((p.row * (HISTORY - 1) as f32).round() as usize) {
                Some(v) => stage_color(e, Some(v * 100.0)),
                None => [0.04; 3],
            }
        }
        Effect::Cores => {
            let k = &s.cores;
            if k.is_empty() {
                return [0.04; 3];
            }
            let load = k[((p.row * k.len() as f32) as usize).min(k.len() - 1)];
            scaled(stage_color(e, Some(load)), 0.10 + 0.90 * (load / 100.0).sqrt())
        }
    }
}

/// Number of readings the history keeps (one per LED of the top bar)
pub const HISTORY: usize = 24;

/// The whole frame in chain order, full color values without master brightness.
pub fn render(layout: &Layout, e: &Settings, s: &Status, animation: &Animation, time: f64) -> Vec<Color> {
    if !e.on {
        return vec![[0; 3]; layout.chain.len()];
    }
    let hot = |t: Option<f32>, from: f32| e.heat_warning && t.is_some_and(|t| t >= from);
    let alarm = if hot(s.cpu.temperature, e.heat_cpu) {
        Some(Page::Cpu)
    } else if hot(s.gpu.temperature, e.heat_gpu) {
        Some(Page::Gpu)
    } else {
        None
    };

    // Without pages the digits stay dark and only the lighting runs
    let duration = e.page_seconds as f64;
    let round = (time / duration) as usize;
    let count = e.pages.len();
    let switching = count > 1 && alarm.is_none();
    let in_page = if switching { (time % duration) as f32 } else { f32::MAX };
    let page = alarm.or_else(|| (count > 0).then(|| e.pages[round % count]));
    let title = e.title && in_page < 1.2 && duration >= 3.0;
    let content = Content::new(page.unwrap_or(Page::Custom), title, e, s, time);
    let previous = (switching && e.transition == Transition::Wipe && in_page < 0.5)
        .then(|| Content::new(e.pages[(round + count - 1) % count], false, e, s, time));
    let fade = if switching && e.transition == Transition::Fade {
        (in_page / 0.25).min((duration as f32 - in_page) / 0.25).clamp(0.0, 1.0)
    } else {
        1.0
    };

    layout.chain
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let zone = l.part.zone();
            let content = match &previous {
                Some(v) if l.x / WIDTH > in_page / 0.5 => v,
                _ => &content,
            };
            if zone == DIGITS && (page.is_none() || !content.is_lit(l.part)) {
                return [0; 3];
            }
            if alarm.is_some() {
                let pulse = 0.25 + 0.75 * (0.5 + 0.5 * (time.fract() as f32 * std::f32::consts::TAU).cos());
                return [(255.0 * pulse) as u8, 0, 0];
            }
            let z = e.zone(zone);
            let p = if e.uniform { layout.whole[i] } else { layout.local[i] };
            let mut f = effect(z, i, l, p, animation.phase[zone], content, e, s);
            if zone == DIGITS {
                f = scaled(readable(f, z), fade);
            }
            let bright = e.zones[zone].brightness as f32 / 100.0;
            f.map(|k| (k.clamp(0.0, 1.0) * bright * 255.0).round() as u8)
        })
        .collect()
}

/// Lowest brightness of a lit digit, so the numbers stay readable with every pattern
pub const READABLE: f32 = 0.5;

/// Lifts dark digits to `READABLE`, keeping their hue. Effects whose darkness is chosen on
/// purpose (off, breathing, a solid or painted color) stay as they are.
fn readable(f: Light, z: &Zone) -> Light {
    use Effect::*;
    if matches!(z.effect, Off | Breathe | Heartbeat | Solid | Painted) {
        return f;
    }
    let m = f[0].max(f[1]).max(f[2]);
    if m >= READABLE {
        return f;
    }
    if m > 0.03 {
        return scaled(f, READABLE / m);
    }
    let peak = |c: Light| c[0].max(c[1]).max(c[2]);
    let (c1, c2) = (light(z.color), light(z.color2));
    let base = match z.effect {
        Comet | Scanner | Sparkle | Rain | Wave | Gradient => if peak(c1) >= peak(c2) { c1 } else { c2 },
        Fire => [1.0, 0.13, 0.0],
        _ => [1.0; 3],
    };
    // Both colors black: white is the only readable choice
    let base = if peak(base) < 0.03 { [1.0; 3] } else { base };
    scaled(base, READABLE / peak(base))
}

/// Master brightness, taking night mode into account
pub fn brightness(e: &Settings) -> u16 {
    let hour = local_time().hour as u8;
    if e.night && is_night(hour, e.night_from, e.night_until) { e.night_brightness } else { e.brightness }
}

fn is_night(hour: u8, min: u8, max: u8) -> bool {
    if min <= max { (min..max).contains(&hour) } else { hour >= min || hour < max }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sensors::Readings;

    /// Table LF12 from thermalright-trcc-linux, to cross-check `chain()`.
    const LF12: [usize; COUNT] = [
        119, 120, 121, 122, 123, 122, 121, 120, 119, 6, 6, 86, 87, 88, 90, 85, 84, 89, 79, 80, 81,
        83, 78, 77, 82, 92, 91, 5, 72, 73, 74, 76, 71, 70, 75, 65, 66, 67, 69, 64, 63, 68, 58, 59,
        60, 62, 57, 56, 61, 51, 52, 53, 55, 50, 49, 54, 105, 106, 107, 108, 109, 110, 111, 112,
        113, 114, 115, 116, 117, 118, 4, 44, 45, 46, 48, 43, 42, 47, 37, 38, 39, 41, 36, 35, 40,
        30, 31, 32, 34, 29, 28, 33, 2, 3, 23, 24, 25, 27, 22, 21, 1, 26, 16, 17, 18, 20, 15, 14,
        19, 9, 10, 11, 13, 8, 7, 12, 0, 93, 93, 94, 94, 95, 95, 96, 96, 97, 97, 98, 98, 99, 99,
        100, 100, 101, 101, 102, 102, 103, 103, 104, 104,
    ];

    #[test]
    fn chain_matches_table() {
        let k = chain();
        assert_eq!(k.len(), COUNT);
        for (i, (led, expected)) in k.iter().zip(LF12).enumerate() {
            let actual = match led.part {
                Part::Cpu => 0,
                Part::Gpu => 1,
                Part::Celsius => 2,
                Part::Fahrenheit => 3,
                Part::Watt => 4,
                Part::Megahertz => 5,
                Part::Percent => 6,
                Part::Hundred => {
                    assert!(expected == 91 || expected == 92, "LED {i}");
                    continue;
                }
                Part::TopBar | Part::Line | Part::Corner => {
                    assert!(expected >= 93, "LED {i}");
                    continue;
                }
                Part::Digit { field, place, segment } => {
                    let (start, places) = match field {
                        Field::Temperature => (7, 3),
                        Field::Power => (28, 3),
                        Field::Clock => (49, 4),
                        Field::Load => (77, 2),
                    };
                    start + (places - 1 - place as usize) * 7 + segment as usize
                }
            };
            assert_eq!(actual, expected, "LED {i}");
        }
    }

    fn status(m: Readings) -> Status {
        Status { cpu: m, gpu: m, ..Default::default() }
    }

    fn texts(m: Readings) -> Vec<String> {
        let i = Content::new(Page::Cpu, false, &Settings::default(), &status(m), 0.0);
        i.texts.iter().map(|t| t.iter().collect()).collect()
    }

    #[test]
    fn numbers() {
        let m = Readings { temperature: Some(43.4), power: Some(106.0), clock: Some(3233.0), load: Some(4.0) };
        assert_eq!(texts(m), [" 43", "106", "3233", " 4"]);
        let m = Readings { load: Some(99.7), temperature: Some(0.0), ..Default::default() };
        assert_eq!(texts(m), ["  0", " --", "  --", "00"]);
        let i = Content::new(Page::Cpu, false, &Settings::default(), &status(m), 0.0);
        assert!(i.is_lit(Part::Hundred) && i.is_lit(Part::Cpu) && !i.is_lit(Part::Gpu));
        // The ones digit of the temperature shows 0: everything but g
        let seg = |segment| i.is_lit(Part::Digit { field: Field::Temperature, place: 0, segment });
        assert!((0..6).all(seg) && !seg(6));
    }

    #[test]
    fn all_effects_and_pages_run() {
        let layout = Layout::new();
        let mut s = status(Readings { temperature: Some(60.0), power: Some(50.0), clock: Some(4000.0), load: Some(100.0) });
        s.cores = vec![0.0, 50.0, 100.0];
        s.history = std::array::from_fn(|_| vec![0.5; 5]);
        let mut e = Settings { pages: Page::ALL.map(|x| x.0).to_vec(), ..Default::default() };
        for (effect, ..) in Effect::LIGHTING.iter().chain(Effect::DRIVEN) {
            for (direction, _) in Direction::ALL {
                for uniform in [true, false] {
                    e.uniform = uniform;
                    for z in &mut e.zones {
                        z.effect = *effect;
                        z.direction = direction;
                    }
                    let mut animation = Animation::default();
                    for t in 0..60 {
                        let time = 1.8e9 + t as f64 * 0.71;
                        animation.advance(&e, &s, time);
                        assert_eq!(render(&layout, &e, &s, &animation, time).len(), COUNT);
                    }
                }
            }
        }
    }

    #[test]
    fn digits_stay_readable() {
        let layout = Layout::new();
        let s = status(Readings { temperature: Some(60.0), power: Some(50.0), clock: Some(4000.0), load: Some(3.0) });
        for (effect, ..) in Effect::LIGHTING.iter().chain(Effect::DRIVEN) {
            if matches!(effect, Effect::Off | Effect::Breathe | Effect::Heartbeat | Effect::Solid | Effect::Painted) {
                continue;
            }
            let mut e = Settings { pages: vec![Page::Cpu], ..Default::default() };
            e.zones[DIGITS].effect = *effect;
            e.zones[DIGITS].color = [0, 0, 0];
            e.zones[DIGITS].color2 = [0, 0, 0];
            let content = Content::new(Page::Cpu, false, &e, &s, 0.0);
            let mut animation = Animation::default();
            for t in 0..30 {
                let time = 1.8e9 + t as f64 * 0.37;
                animation.advance(&e, &s, time);
                let frame = render(&layout, &e, &s, &animation, time);
                for (l, f) in layout.chain.iter().zip(&frame) {
                    if l.part.zone() == DIGITS && content.is_lit(l.part) {
                        assert!(f.iter().max().unwrap() >= &126, "{effect:?}: {f:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn meter_grows() {
        let layout = Layout::new();
        let mut e = Settings { uniform: false, ..Default::default() };
        e.zones[TOP_BAR] = Zone { effect: Effect::Meter, direction: Direction::Right, ..Default::default() };
        let bright = |load: f32| {
            let s = status(Readings { load: Some(load), ..Default::default() });
            let b = render(&layout, &e, &s, &Animation::default(), 0.0);
            b.iter().zip(&layout.chain).filter(|(f, l)| l.part == Part::TopBar && f.iter().any(|k| *k > 120)).count()
        };
        assert_eq!((bright(0.0), bright(50.0), bright(100.0)), (0, 12, 24));
    }

    #[test]
    fn alarm_and_night() {
        let e = Settings { heat_warning: true, ..Default::default() };
        let s = status(Readings { temperature: Some(95.0), ..Default::default() });
        let b = render(&Layout::new(), &e, &s, &Animation::default(), 0.0);
        assert!(b.iter().all(|f| f[1] == 0 && f[2] == 0) && b[0][0] == 255);
        assert!(is_night(23, 22, 7) && is_night(3, 22, 7) && !is_night(7, 22, 7) && !is_night(12, 22, 7));
        assert!(is_night(13, 12, 14) && !is_night(14, 12, 14));
    }

    #[test]
    fn colors() {
        assert_eq!(hue_color(0.0), [255, 0, 0]);
        assert_eq!(hue_color(1.0 / 3.0), [0, 255, 0]);
        assert_eq!(hue_color(2.0 / 3.0), [0, 0, 255]);
        let mut e = Settings { stage_smooth: false, ..Default::default() };
        assert_eq!(stage_color(&e, Some(29.9)), light(e.stage_colors[0]));
        assert_eq!(stage_color(&e, Some(95.0)), light(e.stage_colors[4]));
        e.stage_smooth = true;
        assert_eq!(stage_color(&e, Some(40.0)), light(e.stage_colors[1]));
        assert_eq!(stage_color(&e, Some(120.0)), light(e.stage_colors[4]));
    }
}
