//! Two programs driving the display at the same time make it flicker. Earlier versions of
//! this program ran under other names, and the vendor software may still sit in the tray.

/// Lower case process names without ".exe"; a name matches if it starts with one of these
const OTHERS: [&str; 4] = ["rightdisplay", "kuehlerdisplay", "trcc", "thermalright"];

fn is_other(name: &str) -> bool {
    let name = name.to_lowercase();
    let name = name.strip_suffix(".exe").unwrap_or(&name);
    OTHERS.iter().any(|o| name.starts_with(o))
}

/// Names of other running programs that may drive the display
pub fn find() -> Vec<String> {
    let mut found: Vec<String> = processes().into_iter().filter(|n| is_other(n)).collect();
    found.sort();
    found.dedup();
    found
}

#[cfg(not(windows))]
fn processes() -> Vec<String> {
    std::fs::read_dir("/proc")
        .map(|d| {
            d.flatten()
                .filter_map(|e| std::fs::read_to_string(e.path().join("comm")).ok())
                .map(|c| c.trim().to_string())
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(windows)]
fn processes() -> Vec<String> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
    let mut names = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return names;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(snap, &mut entry);
        while ok != 0 {
            let end = entry.szExeFile.iter().position(|c| *c == 0).unwrap_or(entry.szExeFile.len());
            names.push(String::from_utf16_lossy(&entry.szExeFile[..end]));
            ok = Process32NextW(snap, &mut entry);
        }
        CloseHandle(snap);
    }
    names
}

/// Makes sure only one service of this program runs. The answer has to be kept for as long
/// as the service runs, dropping it releases the claim.
pub struct OnlyInstance(#[allow(dead_code)] Option<Claim>);

#[cfg(not(windows))]
type Claim = std::fs::File;
#[cfg(windows)]
type Claim = windows_sys::Win32::Foundation::HANDLE;

impl OnlyInstance {
    /// None if another service of this program is already running
    #[cfg(not(windows))]
    pub fn claim() -> Option<Self> {
        use std::os::fd::AsRawFd;
        // Without the runtime directory (e.g. started by hand) there is nothing to guard
        let Ok(f) = std::fs::OpenOptions::new().create(true).write(true).open(crate::settings::lock_file()) else {
            return Some(OnlyInstance(None));
        };
        let locked = unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0;
        locked.then_some(OnlyInstance(Some(f)))
    }

    #[cfg(windows)]
    pub fn claim() -> Option<Self> {
        use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
        use windows_sys::Win32::System::Threading::CreateMutexW;
        let name: Vec<u16> = r"Global\RightSaidDisplay-service".encode_utf16().chain([0]).collect();
        let h = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
        if h.is_null() {
            return Some(OnlyInstance(None));
        }
        (unsafe { GetLastError() } != ERROR_ALREADY_EXISTS).then_some(OnlyInstance(Some(h)))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn names() {
        assert!(super::is_other("Kuehlerdisplay.exe"));
        assert!(super::is_other("TRCC.exe"));
        assert!(super::is_other("rightdisplay"));
        assert!(!super::is_other("rightsaiddisplay.exe"));
        assert!(!super::is_other("explorer.exe"));
    }
}
