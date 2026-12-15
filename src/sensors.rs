//! Readings of processor and graphics card.

use nvml_wrapper::Nvml;
use nvml_wrapper::enum_wrappers::device::{Clock, TemperatureSensor};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Readings {
    /// °C
    pub temperature: Option<f32>,
    /// Watts
    pub power: Option<f32>,
    /// MHz
    pub clock: Option<f32>,
    /// Percent
    pub load: Option<f32>,
}

/// Readings beyond the processor and graphics pages
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Misc {
    /// Percent
    pub gpu_memory: Option<f32>,
    pub gpu_fan: Option<f32>,
    pub ram_percent: Option<f32>,
    pub ram_gb: Option<f32>,
    pub ssd_temperature: Option<f32>,
    pub disk_percent: Option<f32>,
    /// MB/s
    pub disk_speed: Option<f32>,
    /// Mbit/s
    pub net_down: Option<f32>,
    pub net_up: Option<f32>,
}

/// Growth per second of a running counter
#[derive(Default)]
struct Rate {
    previous: Option<(Instant, u64)>,
}

impl Rate {
    fn per_second(&mut self, state: u64) -> Option<f32> {
        let now = Instant::now();
        let (time, old) = self.previous.replace((now, state))?;
        // If the counter drops, a network port disappeared, for example
        let amount = state.checked_sub(old)?;
        let seconds = now.duration_since(time).as_secs_f64();
        (seconds > 0.05).then(|| (amount as f64 / seconds) as f32)
    }
}

/// Slowly pulls `old` towards `new`; `k` = 1 takes it over at once.
fn approach(old: &mut Option<f32>, new: Option<f32>, k: f32) {
    *old = match (*old, new) {
        (Some(a), Some(n)) => Some(a + (n - a) * k),
        _ => new,
    };
}

impl Readings {
    pub fn smooth(&mut self, new: Self, k: f32) {
        approach(&mut self.temperature, new.temperature, k);
        approach(&mut self.power, new.power, k);
        approach(&mut self.clock, new.clock, k);
        approach(&mut self.load, new.load, k);
    }
}

/// Converts running energy counters (µJ) to watts.
#[derive(Default)]
struct EnergyCounter {
    previous: Option<(Instant, u64)>,
}

impl EnergyCounter {
    fn watts(&mut self, microjoules: u64, wrap_at: u64) -> Option<f32> {
        let now = Instant::now();
        let (time, old) = self.previous.replace((now, microjoules))?;
        let amount = if microjoules >= old { microjoules - old } else { (wrap_at + microjoules).checked_sub(old)? };
        let seconds = now.duration_since(time).as_secs_f64();
        (seconds > 0.05).then(|| (amount as f64 / 1e6 / seconds) as f32)
    }
}

/// Load from two states of (idle, total)
#[derive(Default)]
struct LoadCounter {
    previous: Option<(u64, u64)>,
}

impl LoadCounter {
    fn percent(&mut self, idle: u64, total: u64) -> Option<f32> {
        let (l0, g0) = self.previous.replace((idle, total))?;
        let g = total.checked_sub(g0).filter(|g| *g > 0)?;
        let l = idle.saturating_sub(l0).min(g);
        Some((g - l) as f32 / g as f32 * 100.0)
    }
}

pub struct Sensors {
    cpu: system::Cpu,
    nvml: Option<Nvml>,
    nvml_attempt: Option<Instant>,
    gpu_name: String,
    gpu_memory: Option<f32>,
    gpu_fan: Option<f32>,
}

impl Sensors {
    pub fn new() -> Self {
        Self {
            cpu: system::Cpu::new(),
            nvml: None,
            nvml_attempt: None,
            gpu_name: String::new(),
            gpu_memory: None,
            gpu_fan: None,
        }
    }

    pub fn cpu(&mut self) -> Readings {
        self.cpu.measure()
    }

    pub fn cores(&self) -> Vec<f32> {
        self.cpu.cores.clone()
    }

    /// Call after `gpu()`, which provides graphics memory and fan.
    pub fn misc(&mut self) -> Misc {
        Misc { gpu_memory: self.gpu_memory, gpu_fan: self.gpu_fan, ..self.cpu.misc() }
    }

    pub fn gpu(&mut self) -> Readings {
        (self.gpu_memory, self.gpu_fan) = (None, None);
        self.nvidia().or_else(|| self.other_gpu()).unwrap_or_default()
    }

    pub fn gpu_name(&self) -> String {
        self.gpu_name.clone()
    }

    pub fn hint(&self, w: &Readings) -> String {
        if w.temperature.is_none() { system::SENSOR_HINT.into() } else { String::new() }
    }

    fn nvidia(&mut self) -> Option<Readings> {
        // While booting the driver may not be there yet, so retry
        if self.nvml.is_none()
            && self.nvml_attempt.is_none_or(|v| v.elapsed() > Duration::from_secs(30))
        {
            self.nvml_attempt = Some(Instant::now());
            self.nvml = Nvml::builder().lib_path(system::NVML.as_ref()).init().ok();
        }
        let readings = self.nvml.as_ref().and_then(|n| {
            let g = n.device_by_index(0).ok()?;
            let w = Readings {
                temperature: g.temperature(TemperatureSensor::Gpu).ok().map(|t| t as f32),
                power: g.power_usage().ok().map(|mw| mw as f32 / 1000.0),
                clock: g.clock_info(Clock::Graphics).ok().map(|t| t as f32),
                load: g.utilization_rates().ok().map(|l| l.gpu as f32),
            };
            (w != Readings::default()).then(|| {
                let memory = g.memory_info().ok().map(|m| m.used as f32 / m.total.max(1) as f32 * 100.0);
                (w, g.name().unwrap_or_default(), memory, g.fan_speed(0).ok().map(|l| l as f32))
            })
        });
        match readings {
            Some((w, name, memory, fan)) => {
                (self.gpu_memory, self.gpu_fan) = (memory, fan);
                self.gpu_name = name;
                Some(w)
            }
            None => {
                self.nvml = None; // e.g. log on again after a driver change
                None
            }
        }
    }

    fn other_gpu(&mut self) -> Option<Readings> {
        let w = system::amd_gpu();
        self.gpu_name = if w.is_some() { "AMD Radeon".into() } else { String::new() };
        w
    }
}

#[cfg(not(windows))]
#[path = "sensors_linux.rs"]
mod system;

#[cfg(windows)]
#[path = "sensors_windows.rs"]
mod system;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counter() {
        let mut l = LoadCounter::default();
        assert_eq!(l.percent(100, 200), None);
        assert_eq!(l.percent(175, 300), Some(25.0));

        let earlier = Instant::now() - Duration::from_secs(1);
        let mut e = EnergyCounter { previous: Some((earlier, 90_000_000)) };
        // The counter wrapped at 100 J: 10 J + 25 J in one second
        let w = e.watts(25_000_000, 100_000_000).unwrap();
        assert!((w - 35.0).abs() < 0.5, "{w}");
    }
}
