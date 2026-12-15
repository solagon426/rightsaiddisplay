//! Ready-made moods. They only change the lighting, not pages, interval or extras.

use crate::settings::{Effect::*, Settings, TOP_BAR, LINE, Direction, CORNER, Metric, Zone};

type Preset = (&'static str, fn() -> (bool, [Zone; 4]));

fn z(effect: crate::settings::Effect, color: [u8; 3], color2: [u8; 3], speed: f32) -> Zone {
    Zone { effect, color, color2, speed, ..Default::default() }
}

fn uniform(zone: Zone) -> (bool, [Zone; 4]) {
    (true, std::array::from_fn(|_| zone.clone()))
}

pub const PRESETS: [Preset; 12] = [
    ("Rainbow", || uniform(z(Rainbow, [255, 0, 0], [0, 0, 255], 1.0))),
    ("Cockpit", || {
        let mut q = [z(PerValue, [255; 3], [0; 3], 1.0), z(Meter, [255; 3], [0; 3], 1.0), z(Meter, [255; 3], [0; 3], 1.0), z(Meter, [255; 3], [0; 3], 1.0)];
        q[TOP_BAR].metric = Metric::CpuLoad;
        q[TOP_BAR].direction = Direction::Outward;
        q[LINE].metric = Metric::GpuLoad;
        q[LINE].direction = Direction::Outward;
        q[CORNER].metric = Metric::CpuTemperature;
        q[CORNER].direction = Direction::Right;
        (false, q)
    }),
    ("Duel", || {
        let (cpu, gpu) = ([0, 170, 255], [255, 70, 0]);
        (false, [z(PerValue, cpu, gpu, 1.0), z(Duel, cpu, gpu, 1.0), z(Gradient, cpu, gpu, 1.0), z(Gradient, gpu, cpu, 1.0)])
    }),
    ("Engine room", || {
        let mut linie = z(History, [255; 3], [0; 3], 1.0);
        linie.metric = Metric::CpuTemperature;
        let mut angle = z(Comet, [255, 120, 0], [255, 0, 0], 2.0);
        angle.speed_follows_load = true;
        (false, [z(Solid, [255, 150, 30], [0; 3], 1.0), z(Cores, [255; 3], [0; 3], 1.0), linie, angle])
    }),
    ("Campfire", || uniform(z(Fire, [255, 80, 0], [255, 0, 0], 1.0))),
    ("Aurora", || {
        let p = z(Aurora, [0, 255, 120], [120, 0, 255], 1.0);
        (false, [z(Solid, [150, 255, 210], [0; 3], 1.0), p.clone(), p.clone(), p])
    }),
    ("Neon city", || {
        let (pink, cyan) = ([255, 0, 140], [0, 230, 255]);
        let mut scan = z(Scanner, pink, cyan, 2.0);
        scan.direction = Direction::Right;
        (false, [z(Solid, cyan, pink, 1.0), scan, z(Gradient, pink, cyan, 3.0), z(Comet, cyan, pink, 2.0)])
    }),
    ("Deep sea", || {
        let mut w = z(Wave, [0, 220, 255], [0, 30, 255], 1.0);
        w.direction = Direction::Outward;
        uniform(w)
    }),
    ("Digital rain", || uniform(z(Rain, [190, 255, 190], [0, 255, 40], 1.5))),
    ("Starry sky", || {
        let f = z(Sparkle, [255, 255, 255], [40, 60, 255], 0.6);
        (false, [z(Solid, [170, 190, 255], [0; 3], 1.0), f.clone(), f.clone(), f])
    }),
    ("Party", || (false, [z(Rainbow, [255; 3], [0; 3], 5.0), z(Confetti, [255; 3], [0; 3], 3.0), z(Plasma, [255; 3], [0; 3], 4.0), z(Confetti, [255; 3], [0; 3], 3.0)])),
    ("Plain", || {
        let out = z(Off, [255; 3], [0; 3], 1.0);
        (false, [z(Solid, [255, 255, 255], [0; 3], 1.0), out.clone(), out.clone(), out])
    }),
];

pub fn apply(e: &mut Settings, v: &Preset) {
    let (uniform, zones) = v.1();
    e.uniform = uniform;
    e.zones = zones;
}
