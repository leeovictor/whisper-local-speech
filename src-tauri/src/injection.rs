use std::time::Duration;

use thiserror::Error;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    keybd_event, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VK_CONTROL, VK_V,
};

use crate::clipboard::{self, ClipboardError};
use crate::window_target::{self, WindowTarget, WindowTargetError};
use enigo::Keyboard;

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

const PASTE_SLEEP_MS: u64 = 120;

pub fn injection_threshold() -> usize {
    crate::clipboard::DEFAULT_INJECTION_THRESHOLD
}

pub fn should_use_clipboard_paste(text_len: usize, threshold: usize) -> bool {
    text_len >= threshold
}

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

    if should_use_clipboard_paste(text.len(), injection_threshold) {
        paste_text(text)
    } else {
        type_text_via_sendinput(text)
    }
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

fn type_text_via_sendinput(text: &str) -> Result<(), InjectionError> {
    let mut enigo = enigo::Enigo::new(&enigo::Settings::default())
        .map_err(|e| InjectionError::Enigo(e.to_string()))?;
    enigo
        .text(text)
        .map_err(|e| InjectionError::Enigo(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn threshold_default_is_200() {
        assert_eq!(injection_threshold(), 200);
    }

    #[test]
    fn should_use_clipboard_at_threshold_boundary() {
        assert!(should_use_clipboard_paste(200, 200));
    }

    #[test]
    fn should_use_clipboard_above_threshold() {
        assert!(should_use_clipboard_paste(201, 200));
    }

    #[test]
    fn should_not_use_clipboard_below_threshold() {
        assert!(!should_use_clipboard_paste(199, 200));
    }

    #[test]
    fn should_not_use_clipboard_for_empty_text() {
        assert!(!should_use_clipboard_paste(0, 200));
    }

    #[test]
    fn should_use_clipboard_for_very_large_text() {
        assert!(should_use_clipboard_paste(5_000, 200));
    }
}
