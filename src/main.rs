#![cfg_attr(windows, windows_subsystem = "windows")]

mod display;
mod lang;
mod service;
mod settings;
mod window;
mod clock;
mod usb;
mod presets;
mod sensors;

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("service") => service::run(),
        Some("sensors") => {
            let mut f = sensors::Sensors::new();
            f.cpu();
            f.misc();
            std::thread::sleep(std::time::Duration::from_secs(1));
            println!("CPU: {:?}\nGPU: {:?}  {}", f.cpu(), f.gpu(), f.gpu_name());
            println!("{:?}\nCores: {:.0?}", f.misc(), f.cores());
        }
        None => {
            if let Err(e) = window::open() {
                eprintln!("Cannot open the window: {e}");
                std::process::exit(1);
            }
        }
        Some(_) => println!(
            "Usage:\n  rightdisplay           settings window\n  rightdisplay service   drive the display\n  rightdisplay sensors   print the readings once"
        ),
    }
}
