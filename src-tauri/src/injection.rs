use std::time::Duration;

use enigo::{Enigo, Keyboard, Settings};
use thiserror::Error;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    keybd_event, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VK_CONTROL, VK_V,
};

use crate::clipboard::{self, ClipboardError};
use crate::window_target::{self, WindowTarget, WindowTargetError};

#[derive(Error, Debug)]
pub enum InjectionError {
    #[error("UIPI: janela alvo elevada")]
    Uipi,
    #[error("não foi possível focar a janela alvo")]
    Focus,
    #[error("erro enigo: {0}")]
    Enigo(String),
    #[error("erro no clipboard: {0}")]
    Clipboard(#[from] ClipboardError),
    #[error("falha ao colar texto: {0}")]
    Paste(String),
    #[error("não foi possível restaurar o clipboard original: {0}")]
    RestoreFailed(String),
}

const CHUNK_SIZE: usize = 256;
const BATCH_SLEEP_MS: u64 = 2;
const PASTE_SLEEP_MS: u64 = 120;

pub fn inject(
    text: &str,
    target: &WindowTarget,
    injection_threshold: usize,
) -> Result<(), InjectionError> {
    match window_target::check_uipi(target) {
        Err(WindowTargetError::Elevated) => return Err(InjectionError::Uipi),
        Err(WindowTargetError::Win32(e))
            if e.contains("possível processo elevado") =>
        {
            return Err(InjectionError::Uipi);
        }
        _ => {}
    }

    window_target::restore_focus(target).map_err(|_| InjectionError::Focus)?;

    if text.chars().count() > injection_threshold {
        return paste_text(text);
    }

    let mut enigo =
        Enigo::new(&Settings::default()).map_err(|e| InjectionError::Enigo(e.to_string()))?;

    for chunk in text.chars().collect::<Vec<_>>().chunks(CHUNK_SIZE) {
        let s: String = chunk.iter().collect();
        enigo.text(&s).map_err(|e| InjectionError::Enigo(e.to_string()))?;
        std::thread::sleep(Duration::from_millis(BATCH_SLEEP_MS));
    }

    Ok(())
}

fn paste_text(text: &str) -> Result<(), InjectionError> {
    let snapshot = clipboard::backup_all()?;

    let mut clipboard = arboard::Clipboard::new()
        .map_err(|e| InjectionError::Paste(e.to_string()))?;
    clipboard
        .set_text(text.to_string())
        .map_err(|e| InjectionError::Paste(e.to_string()))?;

    paste_key();
    std::thread::sleep(Duration::from_millis(PASTE_SLEEP_MS));

    clipboard::restore(&snapshot)
        .map_err(|e| InjectionError::RestoreFailed(e.to_string()))?;
    Ok(())
}

fn paste_key() {
    unsafe {
        keybd_event(VK_CONTROL.0 as u8, 0, KEYBD_EVENT_FLAGS(0), 0);
        keybd_event(VK_V.0 as u8, 0, KEYBD_EVENT_FLAGS(0), 0);
        keybd_event(VK_V.0 as u8, 0, KEYEVENTF_KEYUP, 0);
        keybd_event(VK_CONTROL.0 as u8, 0, KEYEVENTF_KEYUP, 0);
    }
}
