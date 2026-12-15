//! The service: reads sensors and settings, renders, sends to the cooler.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};

use crate::display;
use crate::log::note;
use crate::settings::{Settings, Status, Metric, settings_file, now};
use crate::usb::Cooler;
use crate::sensors::Sensors;

/// Often enough when nothing moves
const IDLE_PERIOD: Duration = Duration::from_millis(200);
const SEARCH_PERIOD: Duration = Duration::from_secs(3);

pub fn run() {
    crate::log::catch_panics();
    let Some(_only) = crate::rivals::OnlyInstance::claim() else {
        note("Another RightSaidDisplay service is already running, this one stops.");
        return;
    };
    note(&format!("RightSaidDisplay {} started", env!("CARGO_PKG_VERSION")));
    let stop = Arc::new(AtomicBool::new(false));
    let e2 = stop.clone();
    if let Err(e) = ctrlc::set_handler(move || e2.store(true, Ordering::SeqCst)) {
        note(&format!("Cannot catch the termination signal: {e}"));
    }

    let layout = display::Layout::new();
    let mut animation = display::Animation::default();
    let mut measured_at: Option<Instant> = None;
    let mut trail: [Option<(Metric, f32)>; 4] = [None; 4];
    let mut sensors = Sensors::new();
    let mut e = Settings::default();
    let mut state: Option<Option<SystemTime>> = None;
    let mut status = Status::default();
    let mut cooler: Option<Cooler> = None;
    let mut next_reading = Instant::now();
    let mut next_search = Instant::now();
    let mut last_frame: Option<(Vec<display::Color>, u16, bool)> = None;
    let mut last_sent = Instant::now();
    let mut gpu_source = None;
    let mut next_rival_check = Instant::now();
    let mut sensor_hint = None;

    while !stop.load(Ordering::SeqCst) {
        let start = Instant::now();

        let new = std::fs::metadata(settings_file()).and_then(|m| m.modified()).ok();
        if state != Some(new) {
            state = Some(new);
            match Settings::read() {
                Ok(x) => {
                    e = x;
                    next_reading = start; // a new interval applies immediately
                }
                Err(f) => note(&format!("Settings unreadable, keeping the previous ones: {f}")),
            }
        }

        if cooler.is_none() && start >= next_search {
            next_search = start + SEARCH_PERIOD;
            let message = match Cooler::open() {
                Ok(k) => {
                    cooler = Some(k);
                    last_frame = None;
                    "Connected".to_string()
                }
                Err(f) => f,
            };
            if message != status.message {
                note(&message);
                status.message = message;
            }
        }

        if start >= next_reading {
            next_reading = start + Duration::from_secs_f32(e.interval);
            let dt = measured_at.replace(start).map_or(f32::MAX, |g| (start - g).as_secs_f32());
            let k = if e.smoothing > 0.0 { 1.0 - (-dt / e.smoothing).exp() } else { 1.0 };
            status.cpu.smooth(sensors.cpu(), k);
            // Only wake the graphics card if it is shown somewhere
            if e.needs_gpu() {
                status.gpu.smooth(sensors.gpu(), k);
            } else {
                status.gpu = Default::default();
            }
            status.misc = sensors.misc();
            status.cores = sensors.cores();
            for (i, old) in trail.iter_mut().enumerate() {
                let z = e.zone(i);
                let what = (z.metric, z.full_scale);
                if old.replace(what) != Some(what) {
                    status.history[i].clear();
                }
                status.history[i].insert(0, display::share(z, &status));
                status.history[i].truncate(display::HISTORY);
            }
            status.gpu_name = sensors.gpu_name();
            status.sensor_hint = sensors.hint(&status.cpu);
            // Note changes of the sources once, not every second
            if e.needs_gpu() && gpu_source.as_ref() != Some(&sensors.gpu_source()) {
                let s = sensors.gpu_source();
                note(&if s.is_empty() { "No graphics card readings".to_string() } else { format!("Graphics card: {s}") });
                gpu_source = Some(s);
            }
            if sensor_hint.as_ref() != Some(&status.sensor_hint) {
                if !status.sensor_hint.is_empty() {
                    note(&status.sensor_hint);
                }
                sensor_hint = Some(status.sensor_hint.clone());
            }
            if start >= next_rival_check {
                next_rival_check = start + Duration::from_secs(10);
                let rivals = crate::rivals::find();
                if rivals != status.rivals && !rivals.is_empty() {
                    note(&format!("Also driving the display, it will flicker: {}", rivals.join(", ")));
                }
                status.rivals = rivals;
            }
            status.connected = cooler.is_some();
            status.time = now();
            status.write();
        }

        if let Some(k) = &mut cooler {
            let time = now();
            animation.advance(&e, &status, time);
            let new = (display::render(&layout, &e, &status, &animation, time), display::brightness(&e), e.color_correction);
            // Refresh an unchanged frame once a second, too
            if last_frame.as_ref() != Some(&new) || last_sent.elapsed() >= Duration::from_secs(1) {
                match k.show(&new.0, new.1, new.2) {
                    Ok(()) => {
                        last_frame = Some(new);
                        last_sent = Instant::now();
                    }
                    Err(f) => {
                        note(&format!("Connection lost: {f}"));
                        status.message = format!("Connection lost: {f}");
                        cooler = None;
                        next_search = Instant::now() + Duration::from_secs(1);
                    }
                }
            }
        }

        let clock = if e.on && e.moves() { Duration::from_secs_f32(1.0 / e.fps as f32) } else { IDLE_PERIOD };
        std::thread::sleep(clock.saturating_sub(start.elapsed()));
    }

    if let Some(mut k) = cooler {
        let _ = k.show(&vec![[0; 3]; display::COUNT], 0, false);
    }
    note("RightSaidDisplay stopped");
}
