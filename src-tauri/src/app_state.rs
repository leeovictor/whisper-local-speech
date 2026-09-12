use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use tauri::{AppHandle, Emitter, Manager};

use crate::audio::RecordingSession;
use crate::whisper::WhisperEngine;
use crate::window_target::WindowTarget;

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum FsmState {
    Idle,
    Recording,
    Transcribing,
    Error,
    Cancel,
}

pub const HOTKEY: &str = "Ctrl+Alt+Space";

pub struct AppState {
    pub fsm: Arc<Mutex<FsmState>>,
    pub whisper: Arc<WhisperEngine>,
    pub recording: Arc<Mutex<Option<RecordingSession>>>,
    pub target: Arc<Mutex<Option<WindowTarget>>>,
    pub paused: AtomicBool,
}

impl AppState {
    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::SeqCst)
    }
}

pub fn default_model_path() -> PathBuf {
    if let Ok(p) = std::env::var("WHISPER_MODEL_PATH") {
        return PathBuf::from(p);
    }
    let data_dir = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("."));
    data_dir
        .join("WhisperSpeech")
        .join("models")
        .join("ggml-large-v3.bin")
}

pub fn set_state(app: &AppHandle, new: FsmState) {
    {
        let state = app.state::<AppState>();
        let mut fsm = state.fsm.lock().expect("fsm mutex envenenado");
        *fsm = new;
    }
    let app_clone = app.clone();
    if new == FsmState::Recording {
        tauri::async_runtime::spawn_blocking(move || {
            let _ = crate::hotkey::install_cancel_hotkey(&app_clone);
        });
    } else {
        tauri::async_runtime::spawn_blocking(move || {
            crate::hotkey::uninstall_cancel_hotkey(&app_clone);
        });
    }
    let _ = app.emit("fsm-change", new);
}
