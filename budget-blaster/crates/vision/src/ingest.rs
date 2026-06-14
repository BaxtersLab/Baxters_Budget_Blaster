use core::error::BudgetError;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct ImageInput {
    pub path: PathBuf,
    pub crop_rect: Option<CropRect>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CropRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

pub fn load_image_bytes(input: &ImageInput) -> Result<Vec<u8>, BudgetError> {
    let ext = input
        .path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_lowercase());

    match ext.as_deref() {
        Some("png") | Some("jpg") | Some("jpeg") => {}
        _ => return Err(BudgetError::UnsupportedFormat),
    }

    if let Some(rect) = &input.crop_rect {
        let img = image::open(&input.path)
            .map_err(|e| BudgetError::IoError(e.to_string()))?;
        let cropped = img.crop_imm(rect.x, rect.y, rect.width, rect.height);
        let mut buf = Vec::new();
        cropped
            .write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
            .map_err(|e| BudgetError::IoError(e.to_string()))?;
        return Ok(buf);
    }

    Ok(std::fs::read(&input.path)?)
}

pub fn detect_mime_type(input: &ImageInput) -> &'static str {
    if input.crop_rect.is_some() {
        return "image/png";
    }
    let ext = input.path.extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_lowercase());
    match ext.as_deref() {
        Some("jpg") | Some("jpeg") => "image/jpeg",
        _ => "image/png",
    }
}
