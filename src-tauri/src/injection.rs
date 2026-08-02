use std::time::Duration;

use enigo::{Enigo, Keyboard, Settings};
use thiserror::Error;

use crate::window_target::{self, WindowTarget, WindowTargetError};

#[derive(Error, Debug)]
pub enum InjectionError {
    #[error("UIPI: janela alvo elevada")]
    Uipi,
    #[error("não foi possível focar a janela alvo")]
    Focus,
    #[error("erro enigo: {0}")]
    Enigo(String),
}

const CHUNK_SIZE: usize = 256;
const BATCH_SLEEP_MS: u64 = 2;

pub fn inject(text: &str, target: &WindowTarget) -> Result<(), InjectionError> {
    match window_target::check_uipi(target) {
        Err(WindowTargetError::Elevated) => return Err(InjectionError::Uipi),
        Err(WindowTargetError::Win32(e)) => {
            if e.contains("possível processo elevado") {
                return Err(InjectionError::Uipi);
            }
        }
        _ => {}
    }

    window_target::restore_focus(target).map_err(|_| InjectionError::Focus)?;

    let mut enigo =
        Enigo::new(&Settings::default()).map_err(|e| InjectionError::Enigo(e.to_string()))?;

    for chunk in text.chars().collect::<Vec<_>>().chunks(CHUNK_SIZE) {
        let s: String = chunk.iter().collect();
        enigo.text(&s).map_err(|e| InjectionError::Enigo(e.to_string()))?;
        std::thread::sleep(Duration::from_millis(BATCH_SLEEP_MS));
    }

    Ok(())
}