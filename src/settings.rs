//! Settings and status report: the files through which window and service talk.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::display::{COUNT, Color};
use crate::sensors::{Readings, Misc};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Effect {
    Off,
    Solid,
    Breathe,
    ColorCycle,
    Rainbow,
    Gradient,
    Wave,
    Comet,
    Scanner,
    Sparkle,
    Confetti,
    Fire,
    Aurora,
    Plasma,
    Rain,
    Heartbeat,
    Temperature,
    Load,
    PerValue,
    Meter,
    Duel,
    History,
    Cores,
    Painted,
}

impl Effect {
    pub const LIGHTING: &'static [(Effect, &'static str, &'static str)] = &[
        (Effect::Off, "Off", "Zone stays dark"),
        (Effect::Solid, "Solid", "One fixed color"),
        (Effect::Painted, "Painted", "Every LED on its own: pick a color and paint in the preview"),
        (Effect::Gradient, "Gradient", "Two colors flowing into each other"),
        (Effect::Breathe, "Breathe", "Slowly brightens and dims"),
        (Effect::Heartbeat, "Heartbeat", "Double beat"),
        (Effect::ColorCycle, "Color cycle", "All LEDs move through the colors together"),
        (Effect::Rainbow, "Rainbow", "All colors side by side"),
        (Effect::Wave, "Wave", "Bright waves on a darker background"),
        (Effect::Comet, "Comet", "Bright head with a tail"),
        (Effect::Scanner, "Scanner", "A spot of light moving back and forth"),
        (Effect::Sparkle, "Sparkle", "Single LEDs flash up"),
        (Effect::Confetti, "Confetti", "A colorful mix"),
        (Effect::Rain, "Rain", "Drops falling from the top"),
        (Effect::Fire, "Fire", "Flames from below"),
        (Effect::Aurora, "Aurora", "Green and violet veils"),
        (Effect::Plasma, "Plasma", "Drifting areas of color"),
    ];
    pub const DRIVEN: &'static [(Effect, &'static str, &'static str)] = &[
        (Effect::Temperature, "Temperature", "Color follows the temperature of the current page"),
        (Effect::Load, "Load", "Color follows the load of the current page"),
        (Effect::PerValue, "Per value", "Every number is colored by its own value"),
        (Effect::Meter, "Meter", "A bar that grows with a reading"),
        (Effect::Duel, "Duel", "CPU load to the left, GPU load to the right"),
        (Effect::History, "History", "The latest readings as a moving trail of colors"),
        (Effect::Cores, "Cores", "Every LED shows the load of one CPU core"),
    ];

    pub fn moves(self) -> bool {
        use Effect::*;
        !matches!(
            self,
            Off | Solid | Painted | Temperature | Load | PerValue | Meter | Duel | History | Cores
        )
    }

    /// How many colors the effect needs
    pub fn colors(self) -> u8 {
        use Effect::*;
        match self {
            Solid | Breathe | Heartbeat | Painted => 1,
            Gradient | Wave | Comet | Scanner | Sparkle | Rain | Duel => 2,
            _ => 0,
        }
    }

    pub fn directional(self) -> bool {
        use Effect::*;
        matches!(self, Rainbow | Gradient | Wave | Comet | Scanner | Meter)
    }

    pub fn measures(self) -> bool {
        matches!(self, Effect::Meter | Effect::History)
    }

    pub fn uses_stages(self) -> bool {
        use Effect::*;
        matches!(self, Temperature | Load | PerValue | Meter | History | Cores)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Direction {
    Diagonal,
    Right,
    Left,
    Down,
    Up,
    Outward,
    Inward,
    Clockwise,
    Counterclockwise,
}

impl Direction {
    pub const ALL: [(Direction, &'static str); 9] = [
        (Direction::Diagonal, "diagonal"),
        (Direction::Right, "to the right"),
        (Direction::Left, "to the left"),
        (Direction::Down, "downwards"),
        (Direction::Up, "upwards"),
        (Direction::Outward, "from the center outwards"),
        (Direction::Inward, "from outside to the center"),
        (Direction::Clockwise, "clockwise"),
        (Direction::Counterclockwise, "counterclockwise"),
    ];
}

/// Everything that can be shown as a number
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Metric {
    Empty,
    CpuTemperature,
    CpuPower,
    CpuClock,
    CpuLoad,
    GpuTemperature,
    GpuPower,
    GpuClock,
    GpuLoad,
    GpuMemory,
    GpuFan,
    RamPercent,
    RamGb,
    SsdTemperature,
    DiskPercent,
    DiskSpeed,
    NetDown,
    NetUp,
    Time,
    Seconds,
    Day,
    Month,
    Text,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Unit {
    Unitless,
    Degrees,
    Watt,
    Megahertz,
    Percent,
}

impl Metric {
    pub const ALL: [(Metric, &'static str); 23] = [
        (Metric::Empty, "empty"),
        (Metric::CpuTemperature, "CPU temperature"),
        (Metric::CpuPower, "CPU power (W)"),
        (Metric::CpuClock, "CPU clock (MHz)"),
        (Metric::CpuLoad, "CPU load (%)"),
        (Metric::GpuTemperature, "GPU temperature"),
        (Metric::GpuPower, "GPU power (W)"),
        (Metric::GpuClock, "GPU clock (MHz)"),
        (Metric::GpuLoad, "GPU load (%)"),
        (Metric::GpuMemory, "GPU memory (%)"),
        (Metric::GpuFan, "GPU fan (%)"),
        (Metric::RamPercent, "RAM used (%)"),
        (Metric::RamGb, "RAM used (GB)"),
        (Metric::SsdTemperature, "SSD temperature"),
        (Metric::DiskPercent, "Disk used (%)"),
        (Metric::DiskSpeed, "Disk (MB/s)"),
        (Metric::NetDown, "Download (Mbit/s)"),
        (Metric::NetUp, "Upload (Mbit/s)"),
        (Metric::Time, "Time"),
        (Metric::Seconds, "Seconds"),
        (Metric::Day, "Day"),
        (Metric::Month, "Month"),
        (Metric::Text, "Custom text"),
    ];

    pub fn name(self) -> &'static str {
        Self::ALL.iter().find(|(w, _)| *w == self).map_or("", |(_, n)| n)
    }

    pub fn unit(self) -> Unit {
        use Metric::*;
        match self {
            CpuTemperature | GpuTemperature | SsdTemperature => Unit::Degrees,
            CpuPower | GpuPower => Unit::Watt,
            CpuClock | GpuClock => Unit::Megahertz,
            CpuLoad | GpuLoad | GpuMemory | GpuFan | RamPercent | DiskPercent => Unit::Percent,
            _ => Unit::Unitless,
        }
    }

    pub fn is_gpu(self) -> bool {
        use Metric::*;
        matches!(self, GpuTemperature | GpuPower | GpuClock | GpuLoad | GpuMemory | GpuFan)
    }

    pub fn is_cpu(self) -> bool {
        matches!(self, Metric::CpuTemperature | Metric::CpuPower | Metric::CpuClock | Metric::CpuLoad)
    }

    /// Sensible full scale for meter and history
    pub fn full_scale(self) -> f32 {
        use Metric::*;
        match self {
            CpuPower | GpuPower => 150.0,
            CpuClock => 5000.0,
            GpuClock => 2000.0,
            RamGb => 32.0,
            DiskSpeed => 1000.0,
            NetDown | NetUp => 250.0,
            Seconds => 60.0,
            _ => 100.0,
        }
    }

    /// Works as a bar
    pub fn is_measurable(self) -> bool {
        !matches!(self, Metric::Empty | Metric::Time | Metric::Day | Metric::Month | Metric::Text)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Page {
    Cpu,
    Gpu,
    Memory,
    Network,
    Disk,
    Clock,
    Text,
    Custom,
}

impl Page {
    pub const ALL: [(Page, &'static str, &'static str); 8] = [
        (Page::Cpu, "Processor", "Temperature, power, clock, load"),
        (Page::Gpu, "Graphics card", "Temperature, power, clock, load"),
        (Page::Memory, "Memory", "Used GB and percent"),
        (Page::Disk, "SSD", "Temperature, MB/s, used"),
        (Page::Network, "Network", "Large: download, small: upload, in Mbit/s"),
        (Page::Clock, "Clock and date", "Time, seconds, day and month"),
        (Page::Text, "Custom text", "Ticker in the large field"),
        (Page::Custom, "Custom page", "Assign every field as you like"),
    ];

    /// Assignment of the four fields: temperature, power, clock, load
    pub fn fields(self, custom: &[Metric; 4]) -> [Metric; 4] {
        use Metric::*;
        match self {
            Page::Cpu => [CpuTemperature, CpuPower, CpuClock, CpuLoad],
            Page::Gpu => [GpuTemperature, GpuPower, GpuClock, GpuLoad],
            Page::Memory => [Empty, RamGb, Empty, RamPercent],
            Page::Network => [Empty, NetUp, NetDown, Empty],
            Page::Disk => [SsdTemperature, Empty, DiskSpeed, DiskPercent],
            Page::Clock => [Day, Month, Time, Seconds],
            Page::Text => [Empty, Empty, Text, Empty],
            Page::Custom => *custom,
        }
    }

    /// Short name for the four-digit field where the CPU/GPU icons do not fit
    pub fn title(self) -> Option<&'static str> {
        match self {
            Page::Memory => Some("RAM"),
            Page::Network => Some("NET"),
            Page::Disk => Some("SSD"),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Transition {
    Cut,
    Fade,
    Wipe,
}

/// Lighting of one zone
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Zone {
    pub effect: Effect,
    pub color: Color,
    pub color2: Color,
    /// 1.0 = one cycle in ten seconds
    pub speed: f32,
    /// The busier the CPU, the faster
    pub speed_follows_load: bool,
    pub direction: Direction,
    /// 0-100 %, on top of the master brightness
    pub brightness: u8,
    pub metric: Metric,
    pub full_scale: f32,
}

impl Default for Zone {
    fn default() -> Self {
        Self {
            effect: Effect::Rainbow,
            color: [0, 160, 255],
            color2: [220, 0, 255],
            speed: 1.0,
            speed_follows_load: false,
            direction: Direction::Diagonal,
            brightness: 100,
            metric: Metric::CpuLoad,
            full_scale: 100.0,
        }
    }
}

pub const DIGITS: usize = 0;
pub const TOP_BAR: usize = 1;
pub const LINE: usize = 2;
pub const CORNER: usize = 3;
pub const ZONES: [&str; 4] = ["Digits", "Top bar", "Double line", "Corner"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub on: bool,
    /// 100 = maximum of the vendor software, 250 = LEDs fully driven
    pub brightness: u16,
    pub color_correction: bool,

    /// All zones use the first one's lighting, patterns run across the whole display
    pub uniform: bool,
    pub zones: [Zone; 4],
    pub painted: Vec<Color>,
    pub stage_limits: [f32; 4],
    pub stage_colors: [Color; 5],
    pub stage_smooth: bool,

    pub pages: Vec<Page>,
    pub page_seconds: u32,
    pub transition: Transition,
    pub title: bool,
    pub show_units: bool,
    pub custom: [Metric; 4],
    pub text: String,
    pub fahrenheit: bool,

    /// Seconds between two readings
    pub interval: f32,
    /// Inertia of the numbers in seconds, 0 = off
    pub smoothing: f32,
    pub fps: u8,

    pub heat_warning: bool,
    pub heat_cpu: f32,
    pub heat_gpu: f32,
    pub night: bool,
    pub night_from: u8,
    pub night_until: u8,
    pub night_brightness: u16,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            on: true,
            brightness: 65,
            color_correction: false,
            uniform: true,
            zones: Default::default(),
            painted: vec![[0, 160, 255]; COUNT],
            stage_limits: [30.0, 50.0, 70.0, 90.0],
            stage_colors: [[0, 220, 255], [0, 255, 0], [255, 230, 0], [255, 110, 0], [255, 0, 0]],
            stage_smooth: true,
            pages: vec![Page::Cpu, Page::Gpu],
            page_seconds: 5,
            transition: Transition::Fade,
            title: true,
            show_units: true,
            custom: [Metric::CpuTemperature, Metric::GpuTemperature, Metric::Time, Metric::CpuLoad],
            text: "HELLO".into(),
            fahrenheit: false,
            interval: 1.0,
            smoothing: 0.0,
            fps: 25,
            heat_warning: false,
            heat_cpu: 90.0,
            heat_gpu: 85.0,
            night: false,
            night_from: 22,
            night_until: 7,
            night_brightness: 10,
        }
    }
}

/// Catch NaN and outliers
fn limit(x: f32, low: f32, high: f32) -> f32 {
    if x.is_finite() { x.clamp(low, high) } else { low }
}

impl Settings {
    /// The file may have been edited by hand, so enforce limits.
    pub fn validated(mut self) -> Self {
        self.brightness = self.brightness.min(250);
        self.night_brightness = self.night_brightness.min(250);
        self.night_from = self.night_from.min(23);
        self.night_until = self.night_until.min(23);
        self.painted.resize(COUNT, [0, 0, 0]);
        for i in 0..4 {
            let bottom = if i == 0 { 0.0 } else { self.stage_limits[i - 1] };
            self.stage_limits[i] = limit(self.stage_limits[i], bottom, 200.0);
        }
        for z in &mut self.zones {
            z.speed = limit(z.speed, 0.1, 10.0);
            z.brightness = z.brightness.min(100);
            z.full_scale = limit(z.full_scale, 1.0, 100_000.0);
        }
        self.pages.truncate(16);
        self.page_seconds = self.page_seconds.clamp(1, 3600);
        self.text = self.text.chars().take(60).collect();
        self.interval = limit(self.interval, 0.25, 10.0);
        self.smoothing = limit(self.smoothing, 0.0, 10.0);
        self.fps = self.fps.clamp(5, 30);
        self.heat_cpu = limit(self.heat_cpu, 30.0, 120.0);
        self.heat_gpu = limit(self.heat_gpu, 30.0, 120.0);
        self
    }

    pub fn zone(&self, i: usize) -> &Zone {
        &self.zones[if self.uniform { DIGITS } else { i }]
    }

    pub fn moves(&self) -> bool {
        (0..4).any(|i| self.zone(i).effect.moves()) || self.pages.len() > 1 || self.heat_warning
    }

    /// Only query the graphics card if its readings are needed somewhere
    pub fn needs_gpu(&self) -> bool {
        self.heat_warning
            || self.pages.iter().any(|s| s.fields(&self.custom).iter().any(|w| w.is_gpu()))
            || (0..4).map(|i| self.zone(i)).any(|z| {
                z.effect == Effect::Duel || z.effect.measures() && z.metric.is_gpu()
            })
    }

    pub fn read() -> Result<Self, String> {
        let path = settings_file();
        match std::fs::read(&path) {
            Ok(content) => serde_json::from_slice::<Self>(without_bom(&content))
                .map(Self::validated)
                .map_err(|e| format!("{}: {e}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    pub fn save(&self) -> Result<(), String> {
        store_json(settings_file(), self)
    }
}

/// Windows Notepad likes to put a byte order mark in front of UTF-8
fn without_bom(data: &[u8]) -> &[u8] {
    data.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(data)
}

fn store_json(target: PathBuf, what: &impl Serialize) -> Result<(), String> {
    let new = target.with_extension("new");
    let content = serde_json::to_vec_pretty(what).map_err(|e| e.to_string())?;
    std::fs::write(&new, content)
        .and_then(|()| std::fs::rename(&new, &target))
        .map_err(|e| format!("{}: {e}", target.display()))
}

pub type Profile = BTreeMap<String, Settings>;

/// No file means no profiles yet; a broken one must not be overwritten.
pub fn read_profiles() -> Result<Profile, String> {
    let path = data_dir().join("profiles.json");
    match std::fs::read(&path) {
        Ok(i) => serde_json::from_slice::<Profile>(without_bom(&i))
            .map(|p| p.into_iter().map(|(n, e)| (n, e.validated())).collect())
            .map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Profile::new()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

pub fn save_profiles(p: &Profile) -> Result<(), String> {
    store_json(data_dir().join("profiles.json"), p)
}

/// Reported by the service after every reading, for the preview in the window.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Status {
    /// Unix time of the report
    pub time: f64,
    pub connected: bool,
    pub message: String,
    pub cpu: Readings,
    pub gpu: Readings,
    pub misc: Misc,
    /// Load per logical core in percent
    pub cores: Vec<f32>,
    /// Per zone the latest shares 0..1 of the selected reading, newest first
    pub history: [Vec<f32>; 4],
    pub gpu_name: String,
    /// Not empty if CPU temperature or power cannot be read
    pub sensor_hint: String,
    /// Other running programs that may drive the display as well
    pub rivals: Vec<String>,
}

impl Status {
    pub fn read() -> Option<Self> {
        serde_json::from_slice(&std::fs::read(status_file()).ok()?).ok()
    }

    pub fn write(&self) {
        // No rename: whoever reads during a write keeps the previous state.
        if let Ok(content) = serde_json::to_vec(self) {
            let mut o = std::fs::OpenOptions::new();
            o.write(true).create(true).truncate(true);
            #[cfg(windows)]
            {
                use std::os::windows::fs::OpenOptionsExt;
                o.attributes(0x100); // FILE_ATTRIBUTE_TEMPORARY: keep in memory if possible
            }
            if let Ok(mut f) = o.open(status_file()) {
                let _ = std::io::Write::write_all(&mut f, &content);
            }
        }
    }
}

/// For experiments without an installed service the directory can be redirected.
fn override_dir() -> Option<PathBuf> {
    std::env::var_os("RIGHTSAIDDISPLAY_DIR").map(PathBuf::from)
}

#[cfg(windows)]
fn program_data() -> PathBuf {
    let base = std::env::var_os("ProgramData").unwrap_or_else(|| "C:\\ProgramData".into());
    PathBuf::from(base).join("RightSaidDisplay")
}

fn data_dir() -> PathBuf {
    #[cfg(windows)]
    let directory = program_data();
    #[cfg(not(windows))]
    let directory = PathBuf::from("/var/lib/rightsaiddisplay");
    override_dir().unwrap_or(directory)
}

/// Guards against a second service on Linux (Windows uses a named mutex)
#[cfg(not(windows))]
pub fn lock_file() -> PathBuf {
    status_file().with_file_name("service.lock")
}

/// Log of the service on Windows (Linux uses the journal)
#[cfg(windows)]
pub fn log_file() -> PathBuf {
    data_dir().join("service.log")
}

pub fn settings_file() -> PathBuf {
    data_dir().join("settings.json")
}

fn status_file() -> PathBuf {
    #[cfg(windows)]
    let directory = program_data();
    #[cfg(not(windows))]
    let directory = PathBuf::from("/run/rightsaiddisplay");
    override_dir().unwrap_or(directory).join("status.json")
}

pub fn now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_file_with_bom() {
        let json = b"\xEF\xBB\xBF{\"brightness\": 40}";
        let s = serde_json::from_slice::<Settings>(without_bom(json)).unwrap();
        assert_eq!(s.brightness, 40);
    }

    #[test]
    fn survives_saving() {
        let s = Settings { pages: vec![Page::Clock], ..Default::default() };
        let json = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<Settings>(&json).unwrap().validated(), s);
    }

    #[test]
    fn nonsense_is_limited() {
        let e = serde_json::from_str::<Settings>(
            r#"{"brightness":9999,"interval":0.0,"fps":200,"painted":[],"stage_limits":[50,10,70,90]}"#,
        )
        .unwrap()
        .validated();
        assert_eq!((e.brightness, e.interval, e.fps), (250, 0.25, 30));
        assert_eq!(e.painted.len(), COUNT);
        assert_eq!(e.stage_limits, [50.0, 50.0, 70.0, 90.0]);
    }
}
