//! Messages of the service. They go to stderr, which ends up in the journal on Linux.
//! On Windows nobody sees the output of a scheduled task, so they also go into a file.

pub fn note(text: &str) {
    eprintln!("{text}");
    #[cfg(windows)]
    to_file(text);
}

/// Write a crash into the log as well, otherwise it vanishes without a trace
pub fn catch_panics() {
    std::panic::set_hook(Box::new(|info| note(&format!("Crash: {info}"))));
}

#[cfg(windows)]
fn to_file(text: &str) {
    use std::io::Write;
    let path = crate::settings::log_file();
    // Keep two files of at most half a megabyte
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 512 * 1024) {
        let _ = std::fs::rename(&path, path.with_extension("old.log"));
    }
    let c = crate::clock::local_time();
    let line = format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}  {text}\r\n",
        c.year, c.month, c.day, c.hour, c.minute, c.second
    );
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = f.write_all(line.as_bytes());
    }
}
