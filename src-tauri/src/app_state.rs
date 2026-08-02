use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::audio::RecordingSession;
use crate::whisper::WhisperEngine;
use crate::window_target::WindowTarget;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FsmState {
    Idle,
    Recording,
    Transcribing,
}

pub const HOTKEY: &str = "Ctrl+Alt+Space";

pub struct AppState {
    pub fsm: Arc<Mutex<FsmState>>,
    pub whisper: Arc<WhisperEngine>,
    pub recording: Arc<Mutex<Option<RecordingSession>>>,
    pub target: Arc<Mutex<Option<WindowTarget>>>,
}

pub fn default_model_path() -> PathBuf {
    if let Ok(p) = std::env::var("WHISPER_MODEL_PATH") {
        return PathBuf::from(p);
    }
    let data_dir = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("."));
    data_dir
        .join("WhisperSpeech")
        .join("models")
        .join("ggml-base.bin")
}