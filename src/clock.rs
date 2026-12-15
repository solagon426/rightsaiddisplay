//! Local time straight from the operating system

#[derive(Clone, Copy, Debug)]
pub struct Clock {
    pub month: u32,
    pub tag: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

#[cfg(not(windows))]
pub fn local_time() -> Clock {
    unsafe extern "C" {
        fn tzset();
    }
    unsafe {
        tzset(); // also picks up a changed time zone
        let now = libc::time(std::ptr::null_mut());
        let mut t: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut t);
        Clock {
            month: t.tm_mon as u32 + 1,
            tag: t.tm_mday as u32,
            hour: t.tm_hour as u32,
            minute: t.tm_min as u32,
            second: t.tm_sec as u32,
        }
    }
}

#[cfg(windows)]
pub fn local_time() -> Clock {
    unsafe {
        let mut t = std::mem::zeroed();
        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t);
        Clock {
            month: t.wMonth as u32,
            tag: t.wDay as u32,
            hour: t.wHour as u32,
            minute: t.wMinute as u32,
            second: t.wSecond as u32,
        }
    }
}
