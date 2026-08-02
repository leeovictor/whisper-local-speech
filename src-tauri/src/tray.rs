use tauri::image::Image;
use tauri::menu::{MenuBuilder, MenuItemBuilder};
use tauri::tray::{TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Listener, Manager};
use tracing::debug;

use crate::app_state::{AppState, FsmState};

const IDLE_BYTES: &[u8] = include_bytes!("../icons/icon-idle.ico");
const RECORDING_BYTES: &[u8] = include_bytes!("../icons/icon-recording.ico");
const TRANSCRIBING_BYTES: &[u8] = include_bytes!("../icons/icon-transcribing.ico");
const ERROR_BYTES: &[u8] = include_bytes!("../icons/icon-error.ico");

pub struct TrayIcons {
    idle: Image<'static>,
    recording: Image<'static>,
    transcribing: Image<'static>,
    error: Image<'static>,
}

impl TrayIcons {
    fn load() -> Self {
        let decode = |bytes: &[u8]| {
            Image::from_bytes(bytes)
                .unwrap_or_else(|e| panic!("falha ao decodificar ícone: {}", e))
        };
        Self {
            idle: decode(IDLE_BYTES),
            recording: decode(RECORDING_BYTES),
            transcribing: decode(TRANSCRIBING_BYTES),
            error: decode(ERROR_BYTES),
        }
    }

    fn for_state(&self, state: FsmState) -> Image<'static> {
        match state {
            FsmState::Idle => self.idle.clone(),
            FsmState::Recording => self.recording.clone(),
            FsmState::Transcribing => self.transcribing.clone(),
            FsmState::Error => self.error.clone(),
            FsmState::Cancel => self.idle.clone(),
        }
    }
}

fn tooltip_for(state: FsmState) -> String {
    match state {
        FsmState::Idle => "WhisperSpeech — pronto".to_string(),
        FsmState::Recording => "Gravando…".to_string(),
        FsmState::Transcribing => "Transcrevendo…".to_string(),
        FsmState::Error => "WhisperSpeech — erro".to_string(),
        FsmState::Cancel => "WhisperSpeech — pronto".to_string(),
    }
}

pub fn build(app: &AppHandle) -> tauri::Result<()> {
    let icons = TrayIcons::load();

    let pause = MenuItemBuilder::with_id("pause", "Pause hotkey").build(app)?;
    let quit = MenuItemBuilder::with_id("quit", "Sair").build(app)?;
    let menu = MenuBuilder::new(app)
        .items(&[&pause, &quit])
        .build()?;

    {
        let app_clone = app.clone();
        let pause_item = pause.clone();
        TrayIconBuilder::with_id("main")
            .icon(icons.for_state(FsmState::Idle))
            .tooltip("WhisperSpeech — pronto")
            .menu(&menu)
            .on_menu_event(move |app, event| match event.id().as_ref() {
                "pause" => toggle_pause(app, &pause_item),
                "quit" => app.exit(0),
                _ => {}
            })
            .on_tray_icon_event(move |_tray, event| {
                if matches!(event, TrayIconEvent::DoubleClick { .. }) {
                    toggle_settings_window(&app_clone);
                }
            })
            .build(app)?;
    }

    app.manage(icons);

    let app_listener = app.clone();
    app.listen("fsm-change", move |event| {
        let state: FsmState = match serde_json::from_str(event.payload()) {
            Ok(s) => s,
            Err(e) => {
                debug!("falha ao interpretar fsm-change: {}", e);
                return;
            }
        };
        on_fsm_change(&app_listener, state);
    });

    Ok(())
}

fn on_fsm_change(app: &AppHandle, state: FsmState) {
    let Some(icons) = app.try_state::<TrayIcons>() else {
        return;
    };
    let Some(tray) = app.tray_by_id("main") else {
        return;
    };
    let icon = icons.for_state(state);
    if let Err(e) = tray.set_icon(Some(icon)) {
        debug!("falha ao atualizar ícone do tray: {}", e);
    }
    if let Err(e) = tray.set_tooltip(Some(tooltip_for(state))) {
        debug!("falha ao atualizar tooltip do tray: {}", e);
    }
}

fn toggle_settings_window(app: &AppHandle) {
    let Some(win) = app.get_webview_window("settings") else {
        debug!("janela settings não encontrada");
        return;
    };
    let visible = win.is_visible().unwrap_or(false);
    if visible {
        let _ = win.hide();
    } else {
        let _ = win.show();
        let _ = win.set_focus();
    }
}

fn toggle_pause(app: &AppHandle, pause_item: &tauri::menu::MenuItem<tauri::Wry>) {
    use std::sync::atomic::Ordering;
    let state = app.state::<AppState>();
    let now_paused = !state.paused.fetch_xor(true, Ordering::SeqCst);
    let label = if now_paused {
        "Resume hotkey"
    } else {
        "Pause hotkey"
    };
    if let Err(e) = pause_item.set_text(label) {
        debug!("falha ao atualizar label do menu: {}", e);
    }
}
