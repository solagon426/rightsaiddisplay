#![cfg_attr(windows, windows_subsystem = "windows")]

mod display;
mod lang;
mod log;
mod service;
mod settings;
mod window;
mod clock;
mod usb;
mod presets;
mod rivals;
mod sensors;
mod update;

/// A GUI program on Windows has no console; borrow the one it was started from.
#[cfg(windows)]
fn attach_console() {
    use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

/// Report that the window cannot open. On Windows nobody sees stderr, so show a message box.
fn fail(error: &str) -> ! {
    let text = format!("{}\n\n{error}", lang::tr("The settings window cannot open."));
    eprintln!("{text}");
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        unsafe { MessageBoxW(std::ptr::null_mut(), wide(&text).as_ptr(), wide("RightSaidDisplay").as_ptr(), MB_OK | MB_ICONERROR) };
    }
    std::process::exit(1);
}

fn main() {
    #[cfg(windows)]
    if std::env::args().nth(1).is_some_and(|a| a != "service") {
        attach_console();
    }
    match std::env::args().nth(1).as_deref() {
        Some("service") => service::run(),
        Some("sensors") => {
            let mut f = sensors::Sensors::new();
            f.cpu();
            f.gpu();
            f.misc();
            std::thread::sleep(std::time::Duration::from_secs(1));
            println!("RightSaidDisplay {}", env!("CARGO_PKG_VERSION"));
            println!("CPU: {:?}", f.cpu());
            println!("GPU: {:?}  {}", f.gpu(), f.gpu_source());
            println!("{:?}\nCores: {:.0?}\n", f.misc(), f.cores());
            println!("{}", f.gpu_report());
        }
        // The uninstaller stops the service first, then leaves the display dark this way
        Some("off") => {
            let dark = vec![[0; 3]; display::COUNT];
            match usb::Cooler::open().and_then(|mut k| k.show(&dark, 0, false)) {
                Ok(()) => println!("The display is dark."),
                Err(e) => {
                    eprintln!("{e}");
                    std::process::exit(1);
                }
            }
        }
        Some("--version") => println!("RightSaidDisplay {}", env!("CARGO_PKG_VERSION")),
        None | Some("--renderer") => {
            let wgpu = std::env::args().nth(2).as_deref() == Some("wgpu");
            match window::open(wgpu) {
                Ok(()) => {}
                // Without usable OpenGL try once more in a fresh process: the window
                // system cannot be started twice in the same one.
                Err(e) if !wgpu => {
                    let again = std::env::current_exe()
                        .and_then(|exe| std::process::Command::new(exe).args(["--renderer", "wgpu"]).status());
                    match again {
                        Ok(s) if s.success() => {}
                        Ok(_) => std::process::exit(1),
                        Err(_) => fail(&e),
                    }
                }
                Err(e) => fail(&e),
            }
        }
        Some(_) => println!(
            "Usage:\n  rightsaiddisplay           settings window (--renderer wgpu without OpenGL)\n  rightsaiddisplay service   drive the display\n  rightsaiddisplay sensors   print all readings and graphics sources once\n  rightsaiddisplay off       switch the display dark (stop the service first)"
        ),
    }
}
