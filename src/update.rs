//! Updates from the GitHub releases of this repository. Nothing happens on its own: the window
//! asks GitHub only when the user presses the button. Downloading and installing exist on Windows
//! only; elsewhere the window just links to the releases.
#![cfg_attr(not(windows), allow(dead_code))]

use std::sync::{Arc, Mutex};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// "https://github.com/owner/name", from Cargo.toml
const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");
const CHECKSUMS: &str = "SHA256SUMS.txt";

pub fn releases_page() -> String {
    format!("{REPOSITORY}/releases")
}

fn latest_release_api() -> String {
    format!("https://api.github.com/repos/{}/releases/latest", REPOSITORY.trim_start_matches("https://github.com/"))
}

/// Only files attached to a release of this repository are downloaded
fn trusted_download(url: &str) -> bool {
    url.strip_prefix(REPOSITORY)
        .and_then(|rest| rest.strip_prefix("/releases/download/"))
        .is_some_and(|rest| !rest.contains(".."))
}

pub fn windows_package(version: &str) -> String {
    format!("RightSaidDisplay-{version}-windows-x64.zip")
}

/// A user-visible message: `text` gets translated, `detail` stays as it is
#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    pub text: &'static str,
    pub detail: String,
}

fn problem(text: &'static str, detail: impl Into<String>) -> Problem {
    Problem { text, detail: detail.into() }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    pub notes: String,
    pub page: String,
    pub package: Asset,
    pub checksums: Asset,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum State {
    #[default]
    Idle,
    Checking,
    Current,
    /// With the problem of the last attempt to install it, if any
    Available(Release, Option<Problem>),
    Downloading { done: u64, total: u64 },
    /// Waiting for the answer to the Windows prompt
    Confirming,
    /// The installer runs; the window closes now and is reopened by it
    Launched,
    Failed(Problem),
}

impl State {
    pub fn busy(&self) -> bool {
        matches!(self, State::Checking | State::Downloading { .. } | State::Confirming | State::Launched)
    }
}

/// Reads the answer of GitHub's "latest release" endpoint
pub fn parse_release(json: &[u8]) -> Result<Release, Problem> {
    #[derive(serde::Deserialize)]
    struct R {
        tag_name: String,
        body: Option<String>,
        html_url: String,
        assets: Vec<A>,
    }
    #[derive(serde::Deserialize)]
    struct A {
        name: String,
        browser_download_url: String,
        size: u64,
    }
    let r: R = serde_json::from_slice(json)
        .map_err(|e| problem("The answer from GitHub is not readable.", e.to_string()))?;
    let version = r.tag_name.trim_start_matches('v').to_string();
    let find = |name: &str| {
        r.assets
            .iter()
            .find(|a| a.name == name && trusted_download(&a.browser_download_url))
            .map(|a| Asset { name: a.name.clone(), url: a.browser_download_url.clone(), size: a.size })
    };
    let package = find(&windows_package(&version)).ok_or_else(|| problem("The release has no Windows package.", ""))?;
    let checksums = find(CHECKSUMS).ok_or_else(|| problem("The release has no checksums.", ""))?;
    Ok(Release { notes: clean_notes(r.body.as_deref().unwrap_or("")), version, page: r.html_url, package, checksums })
}

/// Release notes are Markdown; show them as plain text
fn clean_notes(body: &str) -> String {
    let text: String = body
        .lines()
        .map(|l| without_links(l.trim_end().trim_start_matches('#').trim_start()).replace("**", "").replace('`', ""))
        .collect::<Vec<_>>()
        .join("\n");
    let text = text.trim();
    match text.char_indices().nth(3000) {
        Some((cut, _)) => format!("{} …", &text[..cut]),
        None => text.to_string(),
    }
}

/// "[README](https://…)" becomes "README"
fn without_links(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(open) = rest.find('[') {
        let Some((text, after)) = rest[open + 1..].split_once("](") else { break };
        let Some(close) = after.find(')') else { break };
        if text.contains('[') {
            out.push_str(&rest[..=open]);
            rest = &rest[open + 1..];
            continue;
        }
        out.push_str(&rest[..open]);
        out.push_str(text);
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    out
}

/// "0.10.0" is newer than "0.9.1"; anything unreadable never is
pub fn is_newer(candidate: &str, current: &str) -> bool {
    fn parts(v: &str) -> Option<Vec<u64>> {
        v.split(['-', '+']).next()?.split('.').map(|p| p.parse().ok()).collect()
    }
    matches!((parts(candidate), parts(current)), (Some(a), Some(b)) if a > b)
}

/// The checksum for `name` from a file in the format of `sha256sum`
pub fn expected_checksum(sums: &str, name: &str) -> Option<String> {
    sums.lines()
        .find_map(|l| {
            let (hash, file) = l.trim().split_once(char::is_whitespace)?;
            (file.trim_start().trim_start_matches('*') == name).then(|| hash.to_ascii_lowercase())
        })
        .filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// SHA-256 (FIPS 180-4). Small enough to need no extra library.
pub fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] =
        [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut tail = data[data.len() / 64 * 64..].to_vec();
    tail.push(0x80);
    while tail.len() % 64 != 56 {
        tail.push(0);
    }
    tail.extend_from_slice(&(data.len() as u64).wrapping_mul(8).to_be_bytes());
    for block in data.as_chunks::<64>().0.iter().chain(tail.as_chunks::<64>().0) {
        let mut w = [0u32; 64];
        for (i, word) in block.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes(*word);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            (hh, g, f, e, d, c, b, a) = (g, f, e, d.wrapping_add(t1), c, b, a, t1.wrapping_add(t2));
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *x = x.wrapping_add(y);
        }
    }
    let mut out = [0u8; 32];
    for (chunk, word) in out.as_chunks_mut::<4>().0.iter_mut().zip(h) {
        *chunk = word.to_be_bytes();
    }
    out
}

/// Opens a web page in the default browser
pub fn open_url(url: &str) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let (verb, target) = (wide("open"), wide(url));
        let null = std::ptr::null();
        unsafe { ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), target.as_ptr(), null, null, SW_SHOWNORMAL) };
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}

#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Runs the update steps in the background and keeps their state for the window
#[derive(Clone, Default)]
pub struct Updater {
    state: Arc<Mutex<State>>,
    /// Why the uninstaller did not start, if it did not
    uninstall: Arc<Mutex<Option<Problem>>>,
}

impl Updater {
    pub fn state(&self) -> State {
        self.state.lock().unwrap().clone()
    }

    pub fn uninstall_problem(&self) -> Option<Problem> {
        self.uninstall.lock().unwrap().clone()
    }

    fn set(&self, s: State) {
        *self.state.lock().unwrap() = s;
    }

    /// Runs `job` in a thread unless something is running already; `wake` redraws the window
    fn start(&self, first: State, wake: impl Fn() + Send + 'static, job: impl FnOnce(&Updater, &dyn Fn()) + Send + 'static) {
        {
            let mut s = self.state.lock().unwrap();
            if s.busy() {
                return;
            }
            *s = first;
        }
        let me = self.clone();
        std::thread::spawn(move || {
            job(&me, &wake);
            wake();
        });
    }
}

/// Installed by the installer, which leaves its scripts next to the program
pub fn installed() -> bool {
    #[cfg(windows)]
    return installed_script("uninstall.ps1").is_some() && installed_script("update.ps1").is_some();
    #[cfg(not(windows))]
    false
}

/// The program folder holds update.ps1 and uninstall.ps1 only when installed
#[cfg(windows)]
fn installed_script(name: &str) -> Option<std::path::PathBuf> {
    let path = std::env::current_exe().ok()?.parent()?.join(name);
    path.is_file().then_some(path)
}

#[cfg(windows)]
impl Updater {
    pub fn check(&self, wake: impl Fn() + Send + 'static) {
        self.start(State::Checking, wake, |me, _| {
            let found = http::get(&latest_release_api(), "application/vnd.github+json", 1 << 20, |_, _| {})
                .and_then(|json| parse_release(&json));
            me.set(match found {
                Ok(r) if is_newer(&r.version, VERSION) => State::Available(r, None),
                Ok(_) => State::Current,
                Err(p) => State::Failed(p),
            });
        });
    }

    pub fn install(&self, release: Release, wake: impl Fn() + Send + 'static) {
        let owner = elevated::Owner::current();
        let first = State::Downloading { done: 0, total: release.package.size };
        self.start(first, wake, move |me, wake| {
            let outcome = download_and_start(me, &release, owner, wake);
            me.set(match outcome {
                Ok(()) => State::Launched,
                Err(p) => State::Available(release, Some(p)),
            });
        });
    }

    /// Starts the uninstaller, which asks by itself whether to go ahead
    pub fn uninstall(&self, wake: impl Fn() + Send + 'static) {
        let owner = elevated::Owner::current();
        let me = self.clone();
        *me.uninstall.lock().unwrap() = None;
        std::thread::spawn(move || {
            let started = match installed_script("uninstall.ps1") {
                Some(script) => elevated::powershell(&script, "", false, owner),
                None => Err(problem("Only the installed program can be uninstalled from here.", "")),
            };
            *me.uninstall.lock().unwrap() = started.err();
            wake();
        });
    }
}

#[cfg(windows)]
fn download_and_start(me: &Updater, release: &Release, owner: elevated::Owner, wake: &dyn Fn()) -> Result<(), Problem> {
    let script = installed_script("update.ps1").ok_or_else(|| {
        problem("Updating only works with the installed program. Please download the new version from GitHub.", "")
    })?;
    let sums = http::get(&release.checksums.url, "*/*", 1 << 16, |_, _| {})?;
    let expected = expected_checksum(&String::from_utf8_lossy(&sums), &release.package.name)
        .ok_or_else(|| problem("The release has no checksums.", ""))?;
    let mut shown = 0;
    let package = http::get(&release.package.url, "*/*", 256 << 20, |done, total| {
        // Redraw every 256 KiB, not for every network packet
        if done - shown >= 256 << 10 || done == total {
            shown = done;
            me.set(State::Downloading { done, total: if total > 0 { total } else { release.package.size } });
            wake();
        }
    })?;
    let actual = hex(&sha256(&package));
    if actual != expected {
        return Err(problem("The download is damaged (checksum does not match). Please try again.", ""));
    }
    let folder = std::env::temp_dir().join("RightSaidDisplay-update");
    let _ = std::fs::remove_dir_all(&folder);
    let file = folder.join(&release.package.name);
    std::fs::create_dir_all(&folder)
        .and_then(|_| std::fs::write(&file, &package))
        .map_err(|e| problem("The package cannot be saved.", e.to_string()))?;
    me.set(State::Confirming);
    wake();
    let arguments = format!("-Package \"{}\" -Sha256 {actual} -Reopen", file.display());
    elevated::powershell(&script, &arguments, true, owner).inspect_err(|_| {
        let _ = std::fs::remove_dir_all(&folder);
    })
}

#[cfg(windows)]
mod elevated {
    use super::{Problem, problem, wide};
    use std::path::Path;
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::System::Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx};
    use windows_sys::Win32::UI::Shell::{SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, SW_SHOWNORMAL};

    /// The window the Windows prompt belongs to. Without one it may open behind other windows.
    #[derive(Clone, Copy)]
    pub struct Owner(usize);

    impl Owner {
        /// Call on a click: then the foreground window is the settings window
        pub fn current() -> Self {
            Owner(unsafe { GetForegroundWindow() } as usize)
        }
    }

    /// Runs a PowerShell script with administrator rights; Windows asks the user first.
    /// Returns once the script has started. Without `console` the console window hides itself;
    /// the process still starts visible, because Windows would apply "hidden" to the first
    /// window the script opens, such as the question of the uninstaller.
    pub fn powershell(script: &Path, arguments: &str, console: bool, owner: Owner) -> Result<(), Problem> {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
        let program = format!("{root}\\System32\\WindowsPowerShell\\v1.0\\powershell.exe");
        let hidden = if console { "" } else { " -WindowStyle Hidden" };
        let parameters =
            format!("-NoProfile -ExecutionPolicy Bypass{hidden} -File \"{}\" {arguments}", script.display());
        let (verb, file, parameters) = (wide("runas"), wide(&program), wide(&parameters));
        unsafe {
            // Recommended before ShellExecuteEx; harmless if already done
            CoInitializeEx(std::ptr::null(), (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32);
            let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
            info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
            info.fMask = SEE_MASK_NOASYNC;
            info.hwnd = owner.0 as _;
            info.lpVerb = verb.as_ptr();
            info.lpFile = file.as_ptr();
            info.lpParameters = parameters.as_ptr();
            info.nShow = SW_SHOWNORMAL;
            if ShellExecuteExW(&mut info) != 0 {
                return Ok(());
            }
            match GetLastError() {
                1223 => Err(problem("Cancelled at the Windows prompt.", "")),
                code => Err(problem("Windows could not start the installer.", format!("error {code}"))),
            }
        }
    }
}

/// HTTPS through WinHTTP, which comes with Windows and uses its proxy settings and certificates
#[cfg(windows)]
mod http {
    use super::{Problem, problem, wide};
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::Networking::WinHttp::*;

    struct Handle(*mut c_void);

    impl Drop for Handle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { WinHttpCloseHandle(self.0) };
            }
        }
    }

    fn network_problem() -> Problem {
        let code = unsafe { GetLastError() };
        let reason = match code {
            12002 => " (timeout)",
            12007 => " (name not resolved)",
            12029 | 12030 => " (no connection)",
            12175 => " (secure connection failed)",
            _ => "",
        };
        problem("No connection to GitHub. Is the computer online?", format!("WinHTTP {code}{reason}"))
    }

    fn checked(h: *mut c_void) -> Result<Handle, Problem> {
        if h.is_null() { Err(network_problem()) } else { Ok(Handle(h)) }
    }

    fn number(request: &Handle, what: u32) -> Option<u32> {
        let (mut value, mut size) = (0u32, 4u32);
        let flags = what | WINHTTP_QUERY_FLAG_NUMBER;
        let ok = unsafe {
            WinHttpQueryHeaders(request.0, flags, null(), (&mut value as *mut u32).cast(), &mut size, null_mut())
        };
        (ok != 0).then_some(value)
    }

    /// GET with redirects; `progress` receives the bytes so far and the announced total (0 if unknown)
    pub fn get(url: &str, accept: &str, limit: u64, mut progress: impl FnMut(u64, u64)) -> Result<Vec<u8>, Problem> {
        let rest = url.strip_prefix("https://").ok_or_else(|| problem("GitHub answered with an error.", url))?;
        let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
        let agent = wide(&format!("RightSaidDisplay/{}", super::VERSION));
        let (host, path, verb) = (wide(host), wide(&format!("/{path}")), wide("GET"));
        let headers = wide(&format!("Accept: {accept}\r\n"));
        unsafe {
            let session = checked(WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0))?;
            WinHttpSetTimeouts(session.0, 15_000, 15_000, 30_000, 30_000);
            let connection = checked(WinHttpConnect(session.0, host.as_ptr(), INTERNET_DEFAULT_HTTPS_PORT, 0))?;
            let request = checked(WinHttpOpenRequest(
                connection.0,
                verb.as_ptr(),
                path.as_ptr(),
                null(),
                null(),
                null(),
                WINHTTP_FLAG_SECURE,
            ))?;
            if WinHttpSendRequest(request.0, headers.as_ptr(), u32::MAX, null(), 0, 0, 0) == 0
                || WinHttpReceiveResponse(request.0, null_mut()) == 0
            {
                return Err(network_problem());
            }
            match number(&request, WINHTTP_QUERY_STATUS_CODE).unwrap_or(0) {
                200 => {}
                403 | 429 => {
                    return Err(problem("GitHub limits the number of queries. Please try again in an hour.", ""));
                }
                404 => return Err(problem("No release found.", "")),
                code => return Err(problem("GitHub answered with an error.", format!("HTTP {code}"))),
            }
            let total = number(&request, WINHTTP_QUERY_CONTENT_LENGTH).unwrap_or(0) as u64;
            if total > limit {
                return Err(problem("The download is too large.", format!("{total} bytes")));
            }
            let mut data = Vec::with_capacity(total as usize);
            loop {
                let mut available = 0u32;
                if WinHttpQueryDataAvailable(request.0, &mut available) == 0 {
                    return Err(network_problem());
                }
                if available == 0 {
                    break;
                }
                let start = data.len();
                data.resize(start + available as usize, 0);
                let mut read = 0u32;
                if WinHttpReadData(request.0, data[start..].as_mut_ptr().cast(), available, &mut read) == 0 {
                    return Err(network_problem());
                }
                data.truncate(start + read as usize);
                if data.len() as u64 > limit {
                    return Err(problem("The download is too large.", ""));
                }
                progress(data.len() as u64, total);
            }
            Ok(data)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_the_standard() {
        let cases: [(&[u8], &str); 3] = [
            (b"", "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"),
            (b"abc", "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"),
            (
                b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq",
                "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
            ),
        ];
        for (input, expected) in cases {
            assert_eq!(hex(&sha256(input)), expected);
        }
        assert_eq!(
            hex(&sha256(&vec![b'a'; 1_000_000])),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
        // Lengths around the block border
        for n in 54..=66 {
            let input = vec![0x5a; n];
            assert_ne!(sha256(&input), sha256(&input[1..]));
        }
    }

    #[test]
    fn versions() {
        assert!(is_newer("0.5.0", "0.4.0"));
        assert!(is_newer("0.10.0", "0.9.9"));
        assert!(is_newer("1.0.0", "0.99.0"));
        assert!(!is_newer("0.4.0", "0.4.0"));
        assert!(!is_newer("0.3.9", "0.4.0"));
        assert!(!is_newer("latest", "0.4.0"));
        assert!(is_newer("0.5.0-beta", "0.4.0"));
    }

    #[test]
    fn checksums() {
        let a = "a".repeat(64);
        let sums = format!("{}  RightSaidDisplay-0.5.0-linux-x86_64.tar.gz\n{a}  RightSaidDisplay-0.5.0-windows-x64.zip\n", "b".repeat(64));
        assert_eq!(expected_checksum(&sums, "RightSaidDisplay-0.5.0-windows-x64.zip"), Some(a));
        assert_eq!(expected_checksum(&sums, "other.zip"), None);
        assert_eq!(expected_checksum("xyz  file.zip", "file.zip"), None);
    }

    fn answer(tag: &str, base: &str) -> String {
        let v = tag.trim_start_matches('v');
        format!(
            r#"{{"tag_name":"{tag}","html_url":"{REPOSITORY}/releases/tag/{tag}","body":"First line, see the [README](https://x/y#a).\r\n\r\n### Changes in {v}\r\n- **New:** `update` button [x]","assets":[
                {{"name":"RightSaidDisplay-{v}-windows-x64.zip","size":6000000,"browser_download_url":"{base}/releases/download/{tag}/RightSaidDisplay-{v}-windows-x64.zip"}},
                {{"name":"SHA256SUMS.txt","size":214,"browser_download_url":"{base}/releases/download/{tag}/SHA256SUMS.txt"}}]}}"#
        )
    }

    #[test]
    fn reads_a_release() {
        let r = parse_release(answer("v0.5.0", REPOSITORY).as_bytes()).unwrap();
        assert_eq!(r.version, "0.5.0");
        assert_eq!(r.package.name, "RightSaidDisplay-0.5.0-windows-x64.zip");
        assert_eq!(r.package.size, 6_000_000);
        assert_eq!(r.checksums.name, "SHA256SUMS.txt");
        assert_eq!(r.notes, "First line, see the README.\n\nChanges in 0.5.0\n- New: update button [x]");
    }

    #[test]
    fn ignores_files_from_elsewhere() {
        let foreign = parse_release(answer("v0.5.0", "https://github.com/someone/else").as_bytes());
        assert_eq!(foreign.unwrap_err().text, "The release has no Windows package.");
        assert!(!trusted_download(&format!("{REPOSITORY}/releases/download/../../x.zip")));
        assert!(!trusted_download(&format!("{REPOSITORY}evil/releases/download/v1/x.zip")));
        assert!(trusted_download(&format!("{REPOSITORY}/releases/download/v1/x.zip")));
        assert!(parse_release(b"{}").is_err());
    }
}
