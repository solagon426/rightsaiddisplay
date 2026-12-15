//! Linux: everything from /sys and /proc.

use super::{GpuReading, EnergyCounter, LoadCounter, Readings, Rate, Misc};
use std::path::{Path, PathBuf};

pub const NVML: &str = "libnvidia-ml.so.1";
const SENSOR_HINT: &str = "No CPU temperature sensor found (k10temp or coretemp).";

fn text(path: impl AsRef<Path>) -> Option<String> {
    std::fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

fn number(path: impl AsRef<Path>) -> Option<u64> {
    text(path)?.parse().ok()
}

fn directory(path: &str) -> Vec<PathBuf> {
    std::fs::read_dir(path).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default()
}

fn hwmon(names: &[&str]) -> Option<PathBuf> {
    directory("/sys/class/hwmon")
        .into_iter()
        .find(|p| text(p.join("name")).is_some_and(|n| names.contains(&n.as_str())))
}

pub struct Cpu {
    temperature: Option<PathBuf>,
    energy: Option<PathBuf>,
    clocks: Vec<PathBuf>,
    load: LoadCounter,
    counter: EnergyCounter,
    core_load: Vec<LoadCounter>,
    pub cores: Vec<f32>,
    net: (Rate, Rate),
    disk: Rate,
}

impl Cpu {
    pub fn new() -> Self {
        Self {
            temperature: None,
            energy: directory("/sys/class/powercap")
                .into_iter()
                .find(|p| text(p.join("name")).is_some_and(|n| n.starts_with("package"))),
            clocks: directory("/sys/devices/system/cpu")
                .into_iter()
                .map(|p| p.join("cpufreq/scaling_cur_freq"))
                .filter(|p| p.exists())
                .collect(),
            load: LoadCounter::default(),
            counter: EnergyCounter::default(),
            core_load: Vec::new(),
            cores: Vec::new(),
            net: Default::default(),
            disk: Rate::default(),
        }
    }

    pub fn measure(&mut self) -> Readings {
        // The driver may be loaded later or change its number
        if self.temperature.as_ref().is_none_or(|p| !p.exists()) {
            // temp1 is Tctl for k10temp and the whole package for coretemp
            self.temperature = hwmon(&["k10temp", "coretemp", "zenpower"]).map(|p| p.join("temp1_input"));
        }
        Readings {
            temperature: self.temperature.as_ref().and_then(number).map(|t| t as f32 / 1000.0),
            power: self.power(),
            // the fastest core
            clock: self.clocks.iter().filter_map(number).max().map(|k| k as f32 / 1000.0),
            load: self.load(),
        }
    }

    /// Why the temperature is missing
    pub fn hint(&self) -> &'static str {
        SENSOR_HINT
    }

    fn power(&mut self) -> Option<f32> {
        let p = self.energy.as_ref()?;
        self.counter.watts(number(p.join("energy_uj"))?, number(p.join("max_energy_range_uj"))?)
    }

    fn load(&mut self) -> Option<f32> {
        let stat = text("/proc/stat")?;
        // cpuN user nice system idle iowait irq softirq steal
        let states: Vec<(u64, u64)> = stat
            .lines()
            .take_while(|z| z.starts_with("cpu"))
            .filter_map(|z| {
                let f: Vec<u64> = z.split_whitespace().skip(1).take(8).filter_map(|z| z.parse().ok()).collect();
                Some((f.get(3)? + f.get(4)?, f.iter().sum()))
            })
            .collect();
        let (all, cores) = states.split_first()?;
        self.core_load.resize_with(cores.len(), LoadCounter::default);
        self.cores = self.core_load.iter_mut().zip(cores).map(|(z, s)| z.percent(s.0, s.1).unwrap_or(0.0)).collect();
        self.load.percent(all.0, all.1)
    }

    pub fn misc(&mut self) -> Misc {
        let mut w = Misc::default();
        if let Some(t) = text("/proc/meminfo") {
            let kb = |name: &str| -> Option<f32> {
                t.lines().find(|z| z.starts_with(name))?.split_whitespace().nth(1)?.parse().ok()
            };
            if let (Some(total), Some(free)) = (kb("MemTotal:"), kb("MemAvailable:")) {
                w.ram_percent = Some((total - free) / total * 100.0);
                w.ram_gb = Some((total - free) / 1024.0 / 1024.0);
            }
        }
        w.ssd_temperature = hwmon(&["nvme", "drivetemp"])
            .and_then(|p| number(p.join("temp1_input")))
            .map(|t| t as f32 / 1000.0);
        w.disk_percent = used_percent("/");

        // Real devices only, otherwise containers and bridges count twice
        let real_devices = |path: &str| directory(path).into_iter().filter(|p| p.join("device").exists()).collect::<Vec<_>>();
        let ports = real_devices("/sys/class/net");
        let sum = |file: &str| ports.iter().filter_map(|p| number(p.join(file))).sum::<u64>();
        let mbit = |b: f32| b * 8.0 / 1e6;
        w.net_down = self.net.0.per_second(sum("statistics/rx_bytes")).map(mbit);
        w.net_up = self.net.1.per_second(sum("statistics/tx_bytes")).map(mbit);

        // Fields 3 and 7: read and written sectors of 512 bytes
        let sectors = real_devices("/sys/block")
            .iter()
            .filter_map(|p| text(p.join("stat")))
            .map(|t| {
                let f: Vec<u64> = t.split_whitespace().filter_map(|z| z.parse().ok()).collect();
                f.get(2).unwrap_or(&0) + f.get(6).unwrap_or(&0)
            })
            .sum::<u64>();
        w.disk_speed = self.disk.per_second(sectors * 512).map(|b| b / 1e6);
        w
    }
}

fn used_percent(path: &str) -> Option<f32> {
    let path = std::ffi::CString::new(path).ok()?;
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(path.as_ptr(), &mut s) } != 0 || s.f_blocks == 0 {
        return None;
    }
    // Like `df`: the part reserved for root does not count
    let full = (s.f_blocks - s.f_bfree) as f32;
    Some(full / (full + s.f_bavail as f32) * 100.0)
}

/// AMD graphics cards through the amdgpu driver
pub struct Gpu;

impl Gpu {
    pub fn new() -> Self {
        Gpu
    }

    pub fn read(&mut self) -> Option<GpuReading> {
        let p = hwmon(&["amdgpu"])?;
        let device = p.join("device");
        let readings = Readings {
            temperature: number(p.join("temp1_input")).map(|t| t as f32 / 1000.0),
            power: number(p.join("power1_average"))
                .or_else(|| number(p.join("power1_input")))
                .map(|w| w as f32 / 1e6),
            clock: number(p.join("freq1_input")).map(|h| h as f32 / 1e6),
            load: number(device.join("gpu_busy_percent")).map(|l| l as f32),
        };
        let memory = number(device.join("mem_info_vram_used"))
            .zip(number(device.join("mem_info_vram_total")).filter(|t| *t > 0))
            .map(|(used, total)| used as f32 / total as f32 * 100.0);
        let fan = number(p.join("pwm1")).map(|f| f as f32 / 255.0 * 100.0);
        let name = text(device.join("product_name")).filter(|n| !n.is_empty()).unwrap_or_else(|| "AMD Radeon".into());
        Some(GpuReading { readings, name, memory, fan, source: "amdgpu" })
    }

    pub fn report(&mut self) -> String {
        match hwmon(&["amdgpu"]) {
            Some(p) => format!("amdgpu: {}\n  {:?}\n", p.display(), self.read().map(|r| r.readings)),
            None => "amdgpu: no AMD graphics card\n".into(),
        }
    }
}
