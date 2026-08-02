use std::time::Duration;

use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut};
use tauri_plugin_notification::NotificationExt;
use thiserror::Error;

use crate::app_state::{set_state, AppState, FsmState};
use crate::audio::RecordingSession;
use crate::clipboard;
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

pub fn cancel_shortcut() -> Shortcut {
    Shortcut::new(None, Code::Escape)
}

pub fn install_cancel_hotkey(app: &AppHandle) -> Result<(), HotkeyError> {
    app.global_shortcut()
        .register(cancel_shortcut())
        .map_err(|e| HotkeyError::Register(e.to_string()))
}

pub fn uninstall_cancel_hotkey(app: &AppHandle) {
    let _ = app.global_shortcut().unregister(cancel_shortcut());
}

pub fn on_cancel_pressed(app: &AppHandle) {
    cancel_recording(app);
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
    if state.is_paused() {
        return;
    }
    let current = *state.fsm.lock().expect("fsm mutex envenenado");

    match current {
        FsmState::Idle => {
            let target = match window_target::capture_foreground() {
                Ok(t) => t,
                Err(e) => {
                    notify_error(app, &format!("captura de janela falhou: {}", e));
                    set_error_and_recover(app);
                    return;
                }
            };
            let session = match RecordingSession::start() {
                Ok(s) => s,
                Err(e) => {
                    notify_error(app, &format!("áudio: {}", e));
                    set_error_and_recover(app);
                    return;
                }
            };
            *state.recording.lock().expect("recording mutex envenenado") = Some(session);
            *state.target.lock().expect("target mutex envenenado") = Some(target);
            set_state(app, FsmState::Recording);
        }
        FsmState::Recording => {
            set_state(app, FsmState::Transcribing);

            let app_clone = app.clone();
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

                    injection::inject(
                        &result.text,
                        &target,
                        clipboard::DEFAULT_INJECTION_THRESHOLD,
                    )
                    .map_err(|e| injection_error_msg(&e))?;

                    Ok(result.text)
                })();

                match result {
                    Ok(text) => {
                        notify_done(&app_clone, &text);
                        set_state(&app_clone, FsmState::Idle);
                    }
                    Err(e) => {
                        notify_error(&app_clone, &e);
                        set_error_and_recover(&app_clone);
                    }
                }
            });
        }
        FsmState::Transcribing => {}
        FsmState::Error => {}
        FsmState::Cancel => {}
    }
}

pub fn cancel_recording(app: &AppHandle) {
    let state = app.state::<AppState>();
    {
        let fsm = state.fsm.lock().expect("fsm mutex envenenado");
        if *fsm != FsmState::Recording {
            return;
        }
    }
    {
        let mut recording = state
            .recording
            .lock()
            .expect("recording mutex envenenado");
        if let Some(session) = recording.take() {
            session.cancel();
        }
    }
    *state.target.lock().expect("target mutex envenenado") = None;
    set_state(app, FsmState::Cancel);
    let app_clone = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(2)).await;
        set_state(&app_clone, FsmState::Idle);
    });
}

fn injection_error_msg(e: &injection::InjectionError) -> String {
    match e {
        injection::InjectionError::Uipi => {
            tracing::error!("UIPI: janela alvo elevada — injeção abortada");
            "Não foi possível inserir o texto: a janela alvo é elevada (UIPI).".to_string()
        }
        injection::InjectionError::Focus => {
            tracing::error!("janela alvo perdeu o foco — injeção abortada");
            "Não foi possível inserir o texto: a janela alvo perdeu o foco.".to_string()
        }
        injection::InjectionError::Clipboard(inner) => {
            tracing::error!("falha no clipboard: {inner}");
            format!("Falha ao preparar o clipboard: {inner}.")
        }
        injection::InjectionError::Paste(inner) => {
            tracing::error!("falha ao colar o texto: {inner}");
            format!("Falha ao colar o texto: {inner}.")
        }
        injection::InjectionError::RestoreFailed(inner) => {
            tracing::error!("falha ao restaurar o clipboard original: {inner}");
            "O texto foi colado, mas não foi possível restaurar seu clipboard original.".to_string()
        }
        injection::InjectionError::Enigo(inner) => {
            tracing::error!("falha ao digitar o texto: {inner}");
            format!("Falha ao digitar o texto: {inner}.")
        }
    }
}

fn set_error_and_recover(app: &AppHandle) {
    set_state(app, FsmState::Error);
    let app_clone = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(3)).await;
        set_state(&app_clone, FsmState::Idle);
    });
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