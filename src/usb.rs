//! USB part: 64-byte reports to the Nuvoton chip in the cooler (0416:8001).
//!
//! Request: DA DB DC DD, 8x00, 01. Reply: byte 5 = model.
//!          The cooler may answer only once per power cycle.
//! Frame:   DA DB DC DD, 8x00, 02, 3x00, length (u16 LE), 2x00, then R G B per LED.

use hidapi::{HidApi, HidDevice};
use std::time::{Duration, Instant};

use crate::display::Color;

const MAGIC: [u8; 4] = [0xDA, 0xDB, 0xDC, 0xDD];
const MODEL_PA140: u8 = 80;
/// Brightness 100 gives 40 % per LED like the vendor software, 250 gives the full 100 %.
const SHARE_AT_100: f32 = 0.4;
/// Sum of all color values that is not exceeded above 100 % brightness. Equals about
/// 110 white LEDs at vendor level, i.e. a normally filled display of the original
/// software. Colors get brighter that way without drawing more total current.
const SUM_LIMIT: f32 = 33_000.0;
/// Time the chip needs to take over a frame.
const FRAME_GAP: Duration = Duration::from_millis(30);

pub struct Cooler {
    device: HidDevice,
    last_time: Option<Instant>,
}

impl Cooler {
    pub fn open() -> Result<Self, String> {
        let api = HidApi::new().map_err(|e| e.to_string())?;
        if !api.device_list().any(|g| g.vendor_id() == 0x0416 && g.product_id() == 0x8001) {
            return Err("No display found (USB 0416:8001)".into());
        }
        let device = api
            .open(0x0416, 0x8001)
            .map_err(|e| format!("Display found, but cannot be opened: {e}"))?;
        let k = Self { device, last_time: None };
        match k.model()? {
            Some(MODEL_PA140) | None => Ok(k),
            Some(m) => Err(format!("Different Thermalright model (id {m}), not supported")),
        }
    }

    fn model(&self) -> Result<Option<u8>, String> {
        let mut request = [0u8; 13];
        request[..4].copy_from_slice(&MAGIC);
        request[12] = 1;
        self.message(&request)?;
        let mut response = [0u8; 64];
        let n = self.device.read_timeout(&mut response, 1000).map_err(|e| e.to_string())?;
        Ok((n >= 6 && response[..4] == MAGIC).then_some(response[5]))
    }

    fn message(&self, data: &[u8]) -> Result<(), String> {
        let mut buffer = [0u8; 65]; // byte 0 = report number 0
        buffer[1..1 + data.len()].copy_from_slice(data);
        self.device.write(&buffer).map(|_| ()).map_err(|e| e.to_string())
    }

    pub fn show(&mut self, frame: &[Color], brightness: u16, color_correction: bool) -> Result<(), String> {
        if let Some(rest) = self.last_time.and_then(|z| FRAME_GAP.checked_sub(z.elapsed())) {
            std::thread::sleep(rest);
        }
        for part in packet(frame, brightness, color_correction).chunks(64) {
            self.message(part)?;
        }
        self.last_time = Some(Instant::now());
        Ok(())
    }
}

fn packet(frame: &[Color], brightness: u16, color_correction: bool) -> Vec<u8> {
    // LEDs are linear, the eye is not: without correction mixed colors look pale.
    let curve = |k: u8| if color_correction { (k as f32 / 255.0).powf(2.2) * 255.0 } else { k as f32 };
    let values: Vec<f32> = frame.iter().flatten().map(|k| curve(*k)).collect();
    let sum: f32 = values.iter().sum();
    let factor = brightness.min(250) as f32 / 100.0 * SHARE_AT_100;
    let capped = (SUM_LIMIT / sum.max(1.0)).max(SHARE_AT_100);
    let factor = factor.min(capped);

    let mut p = vec![0u8; 20];
    p[..4].copy_from_slice(&MAGIC);
    p[12] = 2;
    p[16..18].copy_from_slice(&((frame.len() * 3) as u16).to_le_bytes());
    p.extend(values.iter().map(|k| (k * factor).round() as u8));
    p
}

#[cfg(test)]
mod tests {
    use super::packet;

    #[test]
    fn packet_layout() {
        let p = packet(&[[255, 0, 100]; 141], 100, false);
        assert_eq!(p.len(), 20 + 423);
        assert_eq!(p[..20], [0xDA, 0xDB, 0xDC, 0xDD, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0xA7, 1, 0, 0]);
        assert_eq!(p[20..23], [102, 0, 40]);
    }

    #[test]
    fn sum_stays_limited() {
        let sum = |f, h| packet(&[f; 141], h, false)[20..].iter().map(|k| *k as u32).sum::<u32>();
        // White: no more above 100 %, normal below
        assert_eq!(sum([255; 3], 250), sum([255; 3], 100));
        assert!(sum([255; 3], 50) < sum([255; 3], 100));
        // Blue may get brighter, but only up to the limit
        assert!(sum([0, 0, 255], 250) > 2 * sum([0, 0, 255], 100));
        assert!(sum([0, 255, 255], 250) <= 33_300);
        // Single LEDs reach full drive
        let mut b = vec![[0; 3]; 141];
        b[0] = [255; 3];
        assert_eq!(packet(&b, 250, false)[20], 255);
    }
}
