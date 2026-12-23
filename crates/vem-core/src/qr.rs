//! A QR code as a picture (SVG), for the phone's camera.

use crate::error::{Code, Result, VemError};

const MIN_SIZE: u32 = 280;

pub fn svg(text: &str) -> Result<String> {
    let qr = qrcode::QrCode::new(text.as_bytes()).map_err(|_| VemError::new(Code::AppCmd01).with_detail("qr"))?;
    Ok(qr.render::<qrcode::render::svg::Color>().min_dimensions(MIN_SIZE, MIN_SIZE).quiet_zone(true).build())
}
