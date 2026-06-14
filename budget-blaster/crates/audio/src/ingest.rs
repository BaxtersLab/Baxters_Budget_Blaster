use core::error::BudgetError;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct AudioInput {
    pub path: PathBuf,
}

pub fn load_audio_bytes(input: &AudioInput) -> Result<Vec<u8>, BudgetError> {
    let ext = input
        .path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_lowercase());

    match ext.as_deref() {
        Some("wav") | Some("mp3") | Some("m4a") => {}
        _ => return Err(BudgetError::UnsupportedFormat),
    }

    Ok(std::fs::read(&input.path)?)
}
