use clipboard_win::formats::RawData;
use clipboard_win::raw::{empty, set_without_clear, EnumFormats};
use clipboard_win::{get, Clipboard};
use thiserror::Error;

pub const DEFAULT_INJECTION_THRESHOLD: usize = 200;

#[derive(Debug, Clone)]
pub struct ClipboardEntry {
    pub format: u32,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Default)]
pub struct ClipboardSnapshot {
    pub entries: Vec<ClipboardEntry>,
}

#[derive(Error, Debug)]
pub enum ClipboardError {
    #[error("falha ao abrir o clipboard: {0}")]
    Open(String),
}

pub fn backup_all() -> Result<ClipboardSnapshot, ClipboardError> {
    let _clip = Clipboard::new_attempts(10)
        .map_err(|e| ClipboardError::Open(e.to_string()))?;

    let mut snapshot = ClipboardSnapshot::default();
    for format in EnumFormats::new() {
        let bytes: Vec<u8> = match get(RawData(format)) {
            Ok(b) => b,
            Err(e) => {
                tracing::warn!(
                    "clipboard: não foi possível ler o formato {:#010x} (skipped): {}",
                    format,
                    e
                );
                continue;
            }
        };
        snapshot.entries.push(ClipboardEntry { format, bytes });
    }
    Ok(snapshot)
}

pub fn restore(snapshot: &ClipboardSnapshot) -> Result<(), ClipboardError> {
    let _clip = Clipboard::new_attempts(10)
        .map_err(|e| ClipboardError::Open(e.to_string()))?;

    empty().map_err(|e| ClipboardError::Open(e.to_string()))?;

    for entry in &snapshot.entries {
        if let Err(e) = set_without_clear(entry.format, &entry.bytes) {
            tracing::warn!(
                "clipboard: falha ao restaurar o formato {:#010x} (best-effort): {}",
                entry.format,
                e
            );
        }
    }
    Ok(())
}
