use std::time::Duration;

use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut};
use tauri_plugin_notification::NotificationExt;
use thiserror::Error;

use crate::app_state::{AppState, FsmState};
use crate::audio::RecordingSession;
use crate::injection;
use crate::whisper::WhisperOpts;
use crate::window_target;

#[derive(Error, Debug)]
pub enum HotkeyError {
    #[error("não foi possível registrar a hotkey: {0}")]
    Register(String),
}

pub fn default_shortcut() -> Shortcut {
    Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::Space)
}

pub fn install_hotkey(app: &AppHandle) -> Result<(), HotkeyError> {
    let shortcut = default_shortcut();
    app.global_shortcut()
        .register(shortcut)
        .map_err(|e| HotkeyError::Register(e.to_string()))
}

pub fn spawn_watchdog(app: AppHandle) {
    let shortcut = default_shortcut();
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(30));
        loop {
            interval.tick().await;
            if let Err(e) = app.global_shortcut().register(shortcut) {
                notify_error(
                    &app,
                    &format!("watchdog: hotkey perdido - {}", e),
                );
            }
        }
    });
}

pub fn on_hotkey_pressed(app: &AppHandle) {
    let state = app.state::<AppState>();
    let mut fsm = state.fsm.lock().expect("fsm mutex envenenado");

    match *fsm {
        FsmState::Idle => {
            let target = match window_target::capture_foreground() {
                Ok(t) => t,
                Err(e) => {
                    notify_error(app, &format!("captura de janela falhou: {}", e));
                    return;
                }
            };
            let session = match RecordingSession::start() {
                Ok(s) => s,
                Err(e) => {
                    notify_error(app, &format!("áudio: {}", e));
                    return;
                }
            };
            *state.recording.lock().expect("recording mutex envenenado") = Some(session);
            *state.target.lock().expect("target mutex envenenado") = Some(target);
            *fsm = FsmState::Recording;
        }
        FsmState::Recording => {
            *fsm = FsmState::Transcribing;
            drop(fsm);

            let app_clone = app.clone();
            let fsm_arc = state.fsm.clone();
            let recording_arc = state.recording.clone();
            let target_arc = state.target.clone();
            let whisper = state.whisper.clone();

            tauri::async_runtime::spawn_blocking(move || {
                let result: Result<String, String> = (|| {
                    let session =
                        recording_arc
                            .lock()
                            .expect("recording mutex envenenado")
                            .take()
                            .ok_or_else(|| {
                                "sessão de gravação não encontrada".to_string()
                            })?;

                    let target = target_arc
                        .lock()
                        .expect("target mutex envenenado")
                        .take()
                        .ok_or_else(|| "janela alvo não encontrada".to_string())?;

                    let audio = session
                        .stop()
                        .map_err(|e| format!("áudio: {}", e))?;

                    let result = whisper
                        .transcribe(&audio.samples, WhisperOpts::default())
                        .map_err(|e| format!("whisper: {}", e))?;

                    injection::inject(&result.text, &target)
                        .map_err(|e| {
                            if matches!(e, injection::InjectionError::Uipi) {
                                "UIPI: janela alvo elevada".to_string()
                            } else {
                                format!("injeção: {}", e)
                            }
                        })?;

                    Ok(result.text)
                })();

                match result {
                    Ok(text) => {
                        notify_done(&app_clone, &text);
                    }
                    Err(e) => {
                        notify_error(&app_clone, &e);
                    }
                }

                *fsm_arc
                    .lock()
                    .expect("fsm mutex envenenado") = FsmState::Idle;
            });
        }
        FsmState::Transcribing => {}
    }
}

fn notify_error(app: &AppHandle, msg: &str) {
    let _ = app.notification().builder()
        .title("WhisperSpeech")
        .body(msg)
        .show();
}

fn notify_done(app: &AppHandle, preview: &str) {
    const LIMIT: usize = 80;
    let truncated = if preview.chars().count() > LIMIT {
        let end = preview
            .char_indices()
            .nth(LIMIT)
            .map(|(i, _)| i)
            .unwrap_or(preview.len());
        format!("{}…", &preview[..end])
    } else {
        preview.to_string()
    };
    let msg = format!("Transcrição concluída: {}", truncated);
    let _ = app.notification().builder()
        .title("WhisperSpeech")
        .body(msg)
        .show();
}