use serde::Deserialize;

#[derive(Debug, Clone)]
pub struct TranscriptionRequest {
    pub audio_bytes: Vec<u8>,
    pub model: String,
    pub prompt: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TranscriptionResponse {
    pub transcript: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TranscriptionError {
    pub error: String,
}

pub fn build_transcription_request(
    audio_bytes: Vec<u8>,
    model_name: &str,
    prompt: Option<&str>,
) -> TranscriptionRequest {
    TranscriptionRequest {
        audio_bytes,
        model: model_name.to_string(),
        prompt: prompt.map(|s| s.to_string()),
    }
}
