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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn threshold_default_is_200() {
        assert_eq!(DEFAULT_INJECTION_THRESHOLD, 200);
    }

    #[test]
    fn snapshot_default_has_empty_entries() {
        let snap = ClipboardSnapshot::default();
        assert!(snap.entries.is_empty());
    }

    #[test]
    fn clipboard_entry_fields() {
        let entry = ClipboardEntry {
            format: 13,
            bytes: vec![104, 101, 108, 108, 111],
        };
        assert_eq!(entry.format, 13);
        assert_eq!(entry.bytes, b"hello".to_vec());
    }

    #[test]
    fn clipboard_error_display() {
        let err = ClipboardError::Open("teste".into());
        assert!(err.to_string().contains("teste"));
    }
}
