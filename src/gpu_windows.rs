//! Graphics cards without NVML on Windows, above all AMD Radeon.
//!
//! First choice is the AMD Display Library of the Radeon driver (atiadlxx.dll), the same source
//! LibreHardwareMonitor uses. If it is missing or delivers nothing, the readings come from the
//! graphics kernel interface of Windows (D3DKMT), which Task Manager uses as well. It knows
//! temperature, clock and load for every vendor, but not the power in watts.

use std::ffi::c_void;
use std::fmt::Write as _;
use std::mem::{size_of, zeroed};
use std::ptr::null_mut;
use std::time::{Duration, Instant};

use windows_sys::Wdk::Graphics::Direct3D::*;
use windows_sys::Win32::Foundation::{HMODULE, LUID};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::System::Memory::{GetProcessHeap, HEAP_ZERO_MEMORY, HeapAlloc};

use super::super::{GpuReading, Readings, is_amd_adapter};
use super::wide;

/// Retry a source that failed after this long, e.g. after a driver update
const RETRY: Duration = Duration::from_secs(30);

pub struct Gpu {
    adl: Option<Adl>,
    adl_attempt: Option<Instant>,
    adl_error: String,
    kmt: Option<Kmt>,
    kmt_attempt: Option<Instant>,
    kmt_error: String,
}

fn due(attempt: &mut Option<Instant>) -> bool {
    let due = attempt.is_none_or(|a| a.elapsed() > RETRY);
    if due {
        *attempt = Some(Instant::now());
    }
    due
}

impl Gpu {
    pub fn new() -> Self {
        Self {
            adl: None,
            adl_attempt: None,
            adl_error: String::new(),
            kmt: None,
            kmt_attempt: None,
            kmt_error: String::new(),
        }
    }

    pub fn read(&mut self) -> Option<GpuReading> {
        if self.adl.is_none() && due(&mut self.adl_attempt) {
            match Adl::open(&mut String::new()) {
                Ok(a) => self.adl = Some(a),
                Err(e) => self.adl_error = e,
            }
        }
        if let Some(a) = &self.adl {
            match a.read() {
                // Fill in from Windows what ADL does not deliver
                Some(mut r) => {
                    if (r.readings.temperature.is_none() || r.readings.clock.is_none() || r.readings.load.is_none())
                        && let Some(w) = self.windows()
                    {
                        r.readings.temperature = r.readings.temperature.or(w.readings.temperature);
                        r.readings.clock = r.readings.clock.or(w.readings.clock);
                        r.readings.load = r.readings.load.or(w.readings.load);
                    }
                    return Some(r);
                }
                None => {
                    self.adl_error = "ADL stopped delivering readings".into();
                    self.adl = None;
                }
            }
        }
        self.windows()
    }

    fn windows(&mut self) -> Option<GpuReading> {
        if self.kmt.is_none() && due(&mut self.kmt_attempt) {
            match Kmt::open(&mut String::new()) {
                Ok(k) => self.kmt = Some(k),
                Err(e) => self.kmt_error = e,
            }
        }
        if let Some(k) = &mut self.kmt {
            match k.read() {
                Some(r) => return Some(r),
                None => {
                    self.kmt_error = "D3DKMT stopped delivering readings".into();
                    self.kmt = None;
                }
            }
        }
        None
    }

    /// Everything both sources find, for `rightsaiddisplay sensors`
    pub fn report(&mut self) -> String {
        let mut out = String::from("AMD Display Library (atiadlxx.dll):\n");
        if let Err(e) = Adl::open(&mut out) {
            let _ = writeln!(out, "  not usable: {e}");
        }
        out.push_str("Windows graphics kernel (D3DKMT):\n");
        match Kmt::open(&mut out) {
            Ok(mut k) => {
                // Load needs two samples
                k.read();
                std::thread::sleep(Duration::from_millis(500));
                let reading = k.read().map(|r| r.readings);
                let _ = writeln!(out, "  chosen: {}\n  reading: {reading:?}", k.name);
            }
            Err(e) => {
                let _ = writeln!(out, "  not usable: {e}");
            }
        }
        out
    }
}

// ---------------------------------------------------------------------------------------------
// AMD Display Library

const ADL_DISCRETE: i32 = 1;
const PMLOG_MAX: usize = 256;
const CLK_GFX: usize = 1;
const TEMP_EDGE: usize = 8;
const FAN_PERCENT: usize = 15;
const ACTIVITY_GFX: usize = 19;
const ASIC_POWER: usize = 23;
const TEMP_HOTSPOT: usize = 27;
const TEMP_GFX: usize = 28;
const BOARD_POWER: usize = 73;

#[repr(C)]
struct AdapterInfo {
    size: i32,
    index: i32,
    udid: [u8; 256],
    bus: i32,
    device: i32,
    function: i32,
    vendor: i32,
    name: [u8; 256],
    display_name: [u8; 256],
    present: i32,
    exist: i32,
    driver_path: [u8; 256],
    driver_path_ext: [u8; 256],
    pnp: [u8; 256],
    os_display_index: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Sensor {
    supported: i32,
    value: i32,
}

#[repr(C)]
struct PmLog {
    size: i32,
    sensors: [Sensor; PMLOG_MAX],
}

#[repr(C)]
struct MemoryInfo {
    size: i64,
    kind: [u8; 256],
    bandwidth: i64,
    hyper: i64,
    invisible: i64,
    visible: i64,
    vendor: i64,
    bandwidth_x2: i64,
    bitrate_x2: i64,
}

type Alloc = unsafe extern "C" fn(i32) -> *mut c_void;
type Create = unsafe extern "C" fn(Alloc, i32, *mut *mut c_void) -> i32;
type Destroy = unsafe extern "C" fn(*mut c_void) -> i32;
type Count = unsafe extern "C" fn(*mut c_void, *mut i32) -> i32;
type Infos = unsafe extern "C" fn(*mut c_void, *mut AdapterInfo, i32) -> i32;
type Query = unsafe extern "C" fn(*mut c_void, i32, *mut PmLog) -> i32;
type IntOut = unsafe extern "C" fn(*mut c_void, i32, *mut i32) -> i32;
type Memory = unsafe extern "C" fn(*mut c_void, i32, *mut MemoryInfo) -> i32;
type AsicType = unsafe extern "C" fn(*mut c_void, i32, *mut i32, *mut i32) -> i32;

/// ADL hands out memory it allocated through this callback.
unsafe extern "C" fn adl_alloc(size: i32) -> *mut c_void {
    unsafe { HeapAlloc(GetProcessHeap(), HEAP_ZERO_MEMORY, size.max(0) as usize) }
}

fn symbol<T: Copy>(lib: HMODULE, name: &str) -> Option<T> {
    let c = std::ffi::CString::new(name).ok()?;
    let p = unsafe { GetProcAddress(lib, c.as_ptr().cast()) }?;
    // SAFETY: T is the matching function pointer type for this export
    Some(unsafe { std::mem::transmute_copy(&p) })
}

fn text(c: &[u8]) -> String {
    let end = c.iter().position(|b| *b == 0).unwrap_or(c.len());
    String::from_utf8_lossy(&c[..end]).trim().to_string()
}

struct Adl {
    context: *mut c_void,
    destroy: Option<Destroy>,
    query: Query,
    vram_used: Option<IntOut>,
    index: i32,
    name: String,
    total_mb: Option<f32>,
}

// The context is only used by the thread that owns `Sensors`.
unsafe impl Send for Adl {}

impl Adl {
    fn open(report: &mut String) -> Result<Self, String> {
        let lib = unsafe { LoadLibraryW(wide("atiadlxx.dll").as_ptr()) };
        if lib.is_null() {
            return Err("atiadlxx.dll not found, no Radeon driver installed".into());
        }
        let need = |name: &str| format!("{name} missing in atiadlxx.dll");
        let create: Create = symbol(lib, "ADL2_Main_Control_Create").ok_or_else(|| need("ADL2_Main_Control_Create"))?;
        let count: Count = symbol(lib, "ADL2_Adapter_NumberOfAdapters_Get").ok_or_else(|| need("NumberOfAdapters"))?;
        let infos: Infos = symbol(lib, "ADL2_Adapter_AdapterInfo_Get").ok_or_else(|| need("AdapterInfo_Get"))?;
        let query: Query = symbol(lib, "ADL2_New_QueryPMLogData_Get").ok_or_else(|| need("New_QueryPMLogData_Get"))?;
        let destroy: Option<Destroy> = symbol(lib, "ADL2_Main_Control_Destroy");
        let active: Option<IntOut> = symbol(lib, "ADL2_Adapter_Active_Get");
        let asic: Option<AsicType> = symbol(lib, "ADL2_Adapter_ASICFamilyType_Get");
        let memory: Option<Memory> = symbol(lib, "ADL2_Adapter_MemoryInfoX4_Get");
        let vram_used: Option<IntOut> = symbol(lib, "ADL2_Adapter_DedicatedVRAMUsage_Get");

        let mut context = null_mut();
        let status = unsafe { create(adl_alloc, 1, &mut context) };
        if status < 0 || context.is_null() {
            return Err(format!("ADL2_Main_Control_Create failed ({status})"));
        }
        // From here on Drop cleans up
        let mut adl = Adl { context, destroy, query, vram_used, index: -1, name: String::new(), total_mb: None };

        let mut n = 0;
        unsafe { count(context, &mut n) };
        let _ = writeln!(report, "  adapters: {n}");
        if n <= 0 {
            return Err("ADL reports no adapters".into());
        }
        let mut list: Vec<AdapterInfo> = (0..n).map(|_| unsafe { zeroed() }).collect();
        let status = unsafe { infos(context, list.as_mut_ptr(), n * size_of::<AdapterInfo>() as i32) };
        if status < 0 {
            return Err(format!("ADL2_Adapter_AdapterInfo_Get failed ({status})"));
        }

        // One card appears once per output; rank by (has readings, discrete, memory)
        let mut best: Option<((bool, bool, i64), usize)> = None;
        let mut seen = Vec::new();
        for (i, a) in list.iter().enumerate() {
            if seen.contains(&(a.bus, a.device, a.function)) {
                continue;
            }
            if !is_amd_adapter(a.vendor, &text(&a.udid), &text(&a.pnp)) {
                let _ = writeln!(report, "  #{} {}: vendor {:#x}, id {:?}, not AMD", a.index, text(&a.name), a.vendor, text(&a.udid));
                continue;
            }
            seen.push((a.bus, a.device, a.function));
            let mut log: PmLog = unsafe { zeroed() };
            let ok = unsafe { query(context, a.index, &mut log) } >= 0;
            let has = ok && [TEMP_EDGE, TEMP_GFX, CLK_GFX, ACTIVITY_GFX].iter().any(|s| log.sensors[*s].supported != 0);
            let discrete = asic.is_some_and(|f| {
                let (mut types, mut valid) = (0, 0);
                unsafe { f(context, a.index, &mut types, &mut valid) >= 0 && types & valid & ADL_DISCRETE != 0 }
            });
            let mem = memory.map_or(0, |f| {
                let mut m: MemoryInfo = unsafe { zeroed() };
                if unsafe { f(context, a.index, &mut m) } >= 0 { m.size } else { 0 }
            });
            let is_active = active.map(|f| {
                let mut x = 0;
                unsafe { f(context, a.index, &mut x) };
                x
            });
            let _ = writeln!(
                report,
                "  #{} {} (bus {}): readings {}, discrete {}, memory {} MB, active {:?}",
                a.index,
                text(&a.name),
                a.bus,
                has,
                discrete,
                mem / 1024 / 1024,
                is_active
            );
            if has {
                let s = log.sensors;
                let v = |k: usize| (s[k].supported != 0).then_some(s[k].value);
                let _ = writeln!(
                    report,
                    "     edge {:?} °C, hotspot {:?} °C, clock {:?} MHz, load {:?} %, board {:?} W, asic {:?} W, fan {:?} %",
                    v(TEMP_EDGE),
                    v(TEMP_HOTSPOT),
                    v(CLK_GFX),
                    v(ACTIVITY_GFX),
                    v(BOARD_POWER),
                    v(ASIC_POWER),
                    v(FAN_PERCENT)
                );
                let all: Vec<String> = s.iter().enumerate().filter(|(_, x)| x.supported != 0).map(|(k, x)| format!("{k}={}", x.value)).collect();
                let _ = writeln!(report, "     all sensors: {}", all.join(" "));
            }
            let rank = (has, discrete, mem);
            if best.as_ref().is_none_or(|b| rank > b.0) {
                best = Some((rank, i));
            }
        }
        match best {
            Some(((true, ..), i)) => {
                let a = &list[i];
                adl.index = a.index;
                adl.name = text(&a.name);
                let mem = memory.map_or(0, |f| {
                    let mut m: MemoryInfo = unsafe { zeroed() };
                    if unsafe { f(context, a.index, &mut m) } >= 0 { m.size } else { 0 }
                });
                adl.total_mb = (mem > 0).then(|| mem as f32 / 1024.0 / 1024.0);
                let _ = writeln!(report, "  chosen: #{} {}", adl.index, adl.name);
                Ok(adl)
            }
            Some(_) => Err("Radeon found, but it delivers no readings".into()),
            None => Err("no AMD graphics card".into()),
        }
    }

    fn read(&self) -> Option<GpuReading> {
        let mut log: PmLog = unsafe { zeroed() };
        if unsafe { (self.query)(self.context, self.index, &mut log) } < 0 {
            return None;
        }
        let s = log.sensors;
        let v = |k: usize| (s[k].supported != 0).then_some(s[k].value as f32);
        let readings = Readings {
            temperature: v(TEMP_EDGE).or(v(TEMP_GFX)).or(v(TEMP_HOTSPOT)),
            power: v(BOARD_POWER).or(v(ASIC_POWER)),
            clock: v(CLK_GFX),
            load: v(ACTIVITY_GFX),
        };
        if readings == Readings::default() {
            return None;
        }
        let memory = self.vram_used.zip(self.total_mb).and_then(|(f, total)| {
            let mut used = 0;
            (unsafe { f(self.context, self.index, &mut used) } >= 0).then(|| used as f32 / total * 100.0)
        });
        Some(GpuReading { readings, name: self.name.clone(), memory, fan: v(FAN_PERCENT), source: "ADL" })
    }
}

impl Drop for Adl {
    fn drop(&mut self) {
        if let Some(d) = self.destroy {
            unsafe { d(self.context) };
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Windows graphics kernel

const MICROSOFT: u32 = 0x1414;

fn kmt_query<T>(adapter: u32, kind: KMTQUERYADAPTERINFOTYPE, data: &mut T) -> bool {
    let mut q = D3DKMT_QUERYADAPTERINFO {
        hAdapter: adapter,
        Type: kind,
        pPrivateDriverData: (data as *mut T).cast(),
        PrivateDriverDataSize: size_of::<T>() as u32,
    };
    unsafe { D3DKMTQueryAdapterInfo(&mut q) >= 0 }
}

fn kmt_close(adapter: u32) {
    let c = D3DKMT_CLOSEADAPTER { hAdapter: adapter };
    unsafe { D3DKMTCloseAdapter(&c) };
}

fn statistics(luid: LUID, fill: impl FnOnce(&mut D3DKMT_QUERYSTATISTICS)) -> Option<D3DKMT_QUERYSTATISTICS> {
    let mut q: D3DKMT_QUERYSTATISTICS = unsafe { zeroed() };
    q.AdapterLuid = luid;
    fill(&mut q);
    // The kernel writes the result into the very struct it is given
    let p = &raw mut q;
    (unsafe { D3DKMTQueryStatistics(p.cast_const()) } >= 0).then_some(q)
}

struct Kmt {
    adapter: u32,
    luid: LUID,
    name: String,
    nodes: u32,
    last: Vec<Option<(i64, Instant)>>,
}

impl Kmt {
    fn open(report: &mut String) -> Result<Self, String> {
        let mut e = D3DKMT_ENUMADAPTERS2 { NumAdapters: 0, pAdapters: null_mut() };
        let status = unsafe { D3DKMTEnumAdapters2(&mut e) };
        if status < 0 {
            return Err(format!("D3DKMTEnumAdapters2 failed ({status:#x})"));
        }
        let mut list: Vec<D3DKMT_ADAPTERINFO> = (0..e.NumAdapters).map(|_| unsafe { zeroed() }).collect();
        e.pAdapters = list.as_mut_ptr();
        let status = unsafe { D3DKMTEnumAdapters2(&mut e) };
        if status < 0 {
            return Err(format!("D3DKMTEnumAdapters2 failed ({status:#x})"));
        }
        list.truncate(e.NumAdapters as usize);

        let mut best: Option<((bool, u64), Kmt)> = None;
        for a in &list {
            let mut ids: D3DKMT_QUERY_DEVICE_IDS = unsafe { zeroed() };
            let vendor =
                if kmt_query(a.hAdapter, KMTQAITYPE_PHYSICALADAPTERDEVICEIDS, &mut ids) { ids.DeviceIds.VendorID } else { 0 };
            let mut reg: D3DKMT_ADAPTERREGISTRYINFO = unsafe { zeroed() };
            let name = if kmt_query(a.hAdapter, KMTQAITYPE_ADAPTERREGISTRYINFO, &mut reg) {
                let end = reg.AdapterString.iter().position(|c| *c == 0).unwrap_or(260);
                String::from_utf16_lossy(&reg.AdapterString[..end])
            } else {
                String::new()
            };
            let mut seg: D3DKMT_SEGMENTSIZEINFO = unsafe { zeroed() };
            let memory = if kmt_query(a.hAdapter, KMTQAITYPE_GETSEGMENTSIZE, &mut seg) {
                seg.DedicatedVideoMemorySize
            } else {
                0
            };
            let nodes = statistics(a.AdapterLuid, |q| q.Type = D3DKMT_QUERYSTATISTICS_ADAPTER)
                .map_or(0, |q| unsafe { q.QueryResult.AdapterInformation.NodeCount });
            let k = Kmt { adapter: a.hAdapter, luid: a.AdapterLuid, name, nodes, last: Vec::new() };
            let temperature = k.temperature();
            let _ = writeln!(
                report,
                "  {} (vendor {vendor:04x}): memory {} MB, engines {nodes}, temperature {temperature:?} °C, clock {:?} MHz",
                k.name,
                memory / 1024 / 1024,
                k.clock()
            );
            let rank = (temperature.is_some(), memory);
            if vendor != MICROSOFT && best.as_ref().is_none_or(|b| rank > b.0) {
                if let Some((_, old)) = best.replace((rank, k)) {
                    kmt_close(old.adapter);
                }
            } else {
                kmt_close(k.adapter);
            }
        }
        best.map(|b| b.1).ok_or_else(|| "only the Microsoft basic display adapter".into())
    }

    fn temperature(&self) -> Option<f32> {
        let mut p: D3DKMT_ADAPTER_PERFDATA = unsafe { zeroed() };
        // Tenths of a degree Celsius
        (kmt_query(self.adapter, KMTQAITYPE_ADAPTERPERFDATA, &mut p) && p.Temperature > 0)
            .then(|| p.Temperature as f32 / 10.0)
    }

    fn clock(&self) -> Option<f32> {
        // Engine 0 is the 3D engine
        let mut p: D3DKMT_NODE_PERFDATA = unsafe { zeroed() };
        (kmt_query(self.adapter, KMTQAITYPE_NODEPERFDATA, &mut p) && p.Frequency > 0)
            .then(|| p.Frequency as f32 / 1e6)
    }

    /// Busiest engine in percent, like Task Manager
    fn load(&mut self) -> Option<f32> {
        self.last.resize(self.nodes as usize, None);
        let mut busiest: Option<f32> = None;
        for node in 0..self.nodes {
            let Some(q) = statistics(self.luid, |q| {
                q.Type = D3DKMT_QUERYSTATISTICS_NODE;
                q.Anonymous.QueryNode.NodeId = node;
            }) else {
                continue;
            };
            let running = unsafe { q.QueryResult.NodeInformation.GlobalInformation.RunningTime };
            let now = Instant::now();
            if let Some((before, at)) = self.last[node as usize].replace((running, now)) {
                // Running time counts in units of 100 ns
                let wall = now.duration_since(at).as_nanos() as f64 / 100.0;
                if wall > 0.0 {
                    let p = ((running - before) as f64 / wall * 100.0).clamp(0.0, 100.0) as f32;
                    busiest = Some(busiest.map_or(p, |b| b.max(p)));
                }
            }
        }
        busiest
    }

    fn read(&mut self) -> Option<GpuReading> {
        let load = self.load();
        let readings = Readings { temperature: self.temperature(), power: None, clock: self.clock(), load };
        // The first round has no load yet, but answered statistics prove the adapter works
        let answers =
            readings.temperature.is_some() || readings.clock.is_some() || self.last.iter().any(Option::is_some);
        answers.then(|| GpuReading { readings, name: self.name.clone(), memory: None, fan: None, source: "Windows" })
    }
}

impl Drop for Kmt {
    fn drop(&mut self) {
        kmt_close(self.adapter);
    }
}
