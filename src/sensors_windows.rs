//! Windows: load and clock from the system, temperature and power through PawnIO.
//!
//! PawnIO (https://pawnio.eu) is a signed kernel driver that only loads signed modules.
//! The two used here read CPU registers of AMD (Zen and later) and Intel.

#[path = "gpu_windows.rs"]
mod gpu;
pub use gpu::Gpu;

use super::{EnergyCounter, LoadCounter, Readings, Rate, Misc};
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::NetworkManagement::IpHelper::*;
use windows_sys::Win32::System::IO::DeviceIoControl;
use windows_sys::Win32::System::Ioctl::*;
use windows_sys::Win32::System::Performance::*;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::SystemInformation::*;
use windows_sys::Win32::System::Threading::*;

pub const NVML: &str = "nvml.dll";
const HINT_NO_PAWNIO: &str =
    "CPU temperature and power need the PawnIO driver (pawnio.eu) and the installed service.";
const HINT_NO_SENSOR: &str =
    "PawnIO is running, but this processor reports no temperature (virtual machine or unsupported model).";

const MODULE_AMD: &[u8] = include_bytes!("../windows/module/AMDFamily17.bin");
const MODULE_INTEL: &[u8] = include_bytes!("../windows/module/IntelMSR.bin");

/// Allow values above 100 % (boost); missing in windows-sys
const PDH_FMT_NOCAP100: PDH_FMT = 0x8000;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Connection to PawnIO with a loaded module
struct Pawn(HANDLE);

impl Pawn {
    fn load_module(module: &[u8]) -> Option<Self> {
        let name = wide(r"\\?\GLOBALROOT\Device\PawnIO");
        unsafe {
            let h = CreateFileW(
                name.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null(),
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                null_mut(),
            );
            if h == INVALID_HANDLE_VALUE {
                return None;
            }
            let p = Pawn(h);
            let mut n = 0;
            let ok = DeviceIoControl(
                h,
                (41394 << 16) | (0x821 << 2),
                module.as_ptr().cast(),
                module.len() as u32,
                null_mut(),
                0,
                &mut n,
                null_mut(),
            );
            (ok != 0).then_some(p)
        }
    }

    fn read(&self, function: &str, address: u64) -> Option<u64> {
        let mut input = [0u8; 40]; // 32 bytes name, then the address
        input[..function.len()].copy_from_slice(function.as_bytes());
        input[32..].copy_from_slice(&address.to_le_bytes());
        let (mut out, mut n) = (0u64, 0u32);
        let ok = unsafe {
            DeviceIoControl(
                self.0,
                (41394 << 16) | (0x841 << 2),
                input.as_ptr().cast(),
                input.len() as u32,
                (&raw mut out).cast(),
                8,
                &mut n,
                null_mut(),
            )
        };
        (ok != 0 && n == 8).then_some(out)
    }

    fn msr(&self, register: u64) -> Option<u64> {
        self.read("ioctl_read_msr", register)
    }
}

impl Drop for Pawn {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

/// Lock that HWiNFO, LibreHardwareMonitor and others agreed on for PCI access
struct PciLock(HANDLE);

impl PciLock {
    fn new() -> Self {
        let name = wide(r"Global\Access_PCI");
        PciLock(unsafe { CreateMutexW(null(), 0, name.as_ptr()) })
    }

    fn with<T>(&self, f: impl FnOnce() -> Option<T>) -> Option<T> {
        if self.0.is_null() {
            return None;
        }
        let acquired = unsafe { WaitForSingleObject(self.0, 100) };
        if acquired != WAIT_OBJECT_0 && acquired != WAIT_ABANDONED {
            return None;
        }
        let result = f();
        unsafe { ReleaseMutex(self.0) };
        result
    }
}

/// Clock (as share of the base clock) and load per core as well as disk throughput
/// from the Windows performance counters
struct Counters {
    query: PDH_HQUERY,
    clocks: Vec<PDH_HCOUNTER>,
    loads: Vec<PDH_HCOUNTER>,
    disk: Option<PDH_HCOUNTER>,
    base_clock: f32,
}

impl Counters {
    fn new() -> Option<Self> {
        let mut mhz = 0u32;
        let mut length = 4u32;
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        unsafe {
            let ok = RegGetValueW(
                HKEY_LOCAL_MACHINE,
                wide(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0").as_ptr(),
                wide("~MHz").as_ptr(),
                RRF_RT_REG_DWORD,
                null_mut(),
                (&raw mut mhz).cast(),
                &mut length,
            );
            let mut query: PDH_HQUERY = std::mem::zeroed();
            if ok != ERROR_SUCCESS || PdhOpenQueryW(null(), 0, &mut query) != ERROR_SUCCESS {
                return None;
            }
            let new = |path: String| {
                let mut z: PDH_HCOUNTER = std::mem::zeroed();
                let ok = PdhAddEnglishCounterW(query, wide(&path).as_ptr(), 0, &mut z);
                (ok == ERROR_SUCCESS).then_some(z)
            };
            let per_core = |what: &str| {
                (0..cores).filter_map(|i| new(format!(r"\Processor Information(0,{i})\{what}"))).collect()
            };
            let i = Self {
                query,
                clocks: per_core("% Processor Performance"),
                loads: per_core("% Processor Time"),
                disk: new(r"\PhysicalDisk(_Total)\Disk Bytes/sec".into()),
                base_clock: mhz as f32,
            };
            PdhCollectQueryData(query);
            Some(i)
        }
    }

    fn collect_data(&self) {
        unsafe { PdhCollectQueryData(self.query) };
    }

    fn value(z: PDH_HCOUNTER) -> Option<f32> {
        unsafe {
            let mut value: PDH_FMT_COUNTERVALUE = std::mem::zeroed();
            let ok =
                PdhGetFormattedCounterValue(z, PDH_FMT_DOUBLE | PDH_FMT_NOCAP100, null_mut(), &mut value);
            (ok == ERROR_SUCCESS).then_some(value.Anonymous.doubleValue as f32)
        }
    }

    /// the fastest core
    fn mhz(&self) -> Option<f32> {
        self.clocks.iter().filter_map(|z| Self::value(*z)).reduce(f32::max).map(|p| p / 100.0 * self.base_clock)
    }
}

pub struct Cpu {
    amd: bool,
    pawn: Option<Pawn>,
    attempt: Option<Instant>,
    pci: PciLock,
    counters: Option<Counters>,
    load: LoadCounter,
    counter: EnergyCounter,
    pub cores: Vec<f32>,
    net: (Rate, Rate),
}

fn is_amd() -> bool {
    let c = std::arch::x86_64::__cpuid(0);
    c.ebx.to_le_bytes() == *b"Auth"
}

impl Cpu {
    pub fn new() -> Self {
        Self {
            amd: is_amd(),
            pawn: None,
            attempt: None,
            pci: PciLock::new(),
            counters: Counters::new(),
            load: LoadCounter::default(),
            counter: EnergyCounter::default(),
            cores: Vec::new(),
            net: Default::default(),
        }
    }

    pub fn measure(&mut self) -> Readings {
        if self.pawn.is_none() && self.attempt.is_none_or(|v| v.elapsed() > Duration::from_secs(30)) {
            self.attempt = Some(Instant::now());
            self.pawn = Pawn::load_module(if self.amd { MODULE_AMD } else { MODULE_INTEL });
        }
        if let Some(i) = &self.counters {
            i.collect_data();
            self.cores =
                i.loads.iter().map(|z| Counters::value(*z).unwrap_or(0.0).clamp(0.0, 100.0)).collect();
        }
        Readings {
            temperature: self.temperature(),
            power: self.power(),
            clock: self.counters.as_ref().and_then(Counters::mhz),
            load: self.load(),
        }
    }

    fn temperature(&self) -> Option<f32> {
        let p = self.pawn.as_ref()?;
        if self.amd {
            // THM_TCON_CUR_TMP as in the Linux driver k10temp
            let r = self.pci.with(|| p.read("ioctl_read_smn", 0x59800))? as u32;
            let shifted = r & 0x80000 != 0 || r & 0x30000 == 0x30000;
            Some((r >> 21) as f32 * 0.125 - if shifted { 49.0 } else { 0.0 })
        } else {
            // Distance to the maximum temperature, whole package
            let limit = p.msr(0x1A2)? >> 16 & 0xFF;
            let distance = p.msr(0x1B1)? >> 16 & 0x7F;
            Some(limit.saturating_sub(distance) as f32)
        }
    }

    fn power(&mut self) -> Option<f32> {
        let p = self.pawn.as_ref()?;
        let (unit, state) = if self.amd { (0xC001_0299, 0xC001_029B) } else { (0x606, 0x611) };
        let divisor = 1u64 << (p.msr(unit)? >> 8 & 0x1F);
        let micro = |z: u64| (z as u128 * 1_000_000 / divisor as u128) as u64;
        // A counter that stays at 0 is not implemented, e.g. in a virtual machine
        let z = p.msr(state)? & 0xFFFF_FFFF;
        if z == 0 {
            return None;
        }
        self.counter.watts(micro(z), micro(1 << 32))
    }

    /// Why the temperature is missing
    pub fn hint(&self) -> &'static str {
        if self.pawn.is_some() { HINT_NO_SENSOR } else { HINT_NO_PAWNIO }
    }

    fn load(&mut self) -> Option<f32> {
        let z = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
        unsafe {
            let (mut idle, mut kernel, mut user) = std::mem::zeroed();
            if GetSystemTimes(&mut idle, &mut kernel, &mut user) == 0 {
                return None;
            }
            // Kernel time already includes idle time
            self.load.percent(z(idle), z(kernel) + z(user))
        }
    }
}

impl Cpu {
    pub fn misc(&mut self) -> Misc {
        let mut w = Misc::default();
        unsafe {
            let mut m: MEMORYSTATUSEX = std::mem::zeroed();
            m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
            if GlobalMemoryStatusEx(&mut m) != 0 {
                let full = (m.ullTotalPhys - m.ullAvailPhys) as f32;
                w.ram_percent = Some(full / m.ullTotalPhys as f32 * 100.0);
                w.ram_gb = Some(full / 1024f32.powi(3));
            }
            let (mut total, mut free) = (0u64, 0u64);
            let c = wide(r"C:\");
            if GetDiskFreeSpaceExW(c.as_ptr(), null_mut(), &mut total, &mut free) != 0 && total > 0 {
                w.disk_percent = Some((total - free) as f32 / total as f32 * 100.0);
            }
        }
        w.ssd_temperature = ssd_temperature();
        w.disk_speed =
            self.counters.as_ref().and_then(|i| i.disk).and_then(Counters::value).map(|b| b / 1e6);
        if let Some((rx_bytes, tx_bytes)) = net_counters() {
            w.net_down = self.net.0.per_second(rx_bytes).map(|b| b * 8.0 / 1e6);
            w.net_up = self.net.1.per_second(tx_bytes).map(|b| b * 8.0 / 1e6);
        }
        w
    }
}

/// Received and sent bytes of all real network ports
fn net_counters() -> Option<(u64, u64)> {
    unsafe {
        let mut table: *mut MIB_IF_TABLE2 = null_mut();
        if GetIfTable2(&mut table) != 0 {
            return None;
        }
        let rows = std::slice::from_raw_parts((&raw const (*table).Table).cast::<MIB_IF_ROW2>(), (*table).NumEntries as usize);
        // Bit 0: hardware, bit 1: just a filter on top of another port
        let sum = rows
            .iter()
            .filter(|z| z.InterfaceAndOperStatusFlags._bitfield & 0b11 == 0b01)
            .fold((0, 0), |s, z| (s.0 + z.InOctets, s.1 + z.OutOctets));
        FreeMibTable(table.cast());
        Some(sum)
    }
}

/// Temperature of the first drive
fn ssd_temperature() -> Option<f32> {
    unsafe {
        let h = CreateFileW(
            wide(r"\\.\PhysicalDrive0").as_ptr(),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            null(),
            OPEN_EXISTING,
            0,
            null_mut(),
        );
        if h == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut question: STORAGE_PROPERTY_QUERY = std::mem::zeroed();
        question.PropertyId = StorageDeviceTemperatureProperty;
        question.QueryType = PropertyStandardQuery;
        // Room for several sensors, u64 for alignment
        let mut response = [0u64; 64];
        let mut n = 0;
        let ok = DeviceIoControl(
            h,
            IOCTL_STORAGE_QUERY_PROPERTY,
            (&raw const question).cast(),
            size_of::<STORAGE_PROPERTY_QUERY>() as u32,
            response.as_mut_ptr().cast(),
            size_of_val(&response) as u32,
            &mut n,
            null_mut(),
        );
        CloseHandle(h);
        if ok == 0 || (n as usize) < size_of::<STORAGE_TEMPERATURE_DATA_DESCRIPTOR>() {
            return None;
        }
        let d = &*response.as_ptr().cast::<STORAGE_TEMPERATURE_DATA_DESCRIPTOR>();
        let t = d.TemperatureInfo[0].Temperature;
        (d.InfoCount > 0 && (1..150).contains(&t)).then_some(t as f32)
    }
}
